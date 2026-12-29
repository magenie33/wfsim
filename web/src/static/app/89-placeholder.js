// ---- A CATEGORY THE BUILDER DOES NOT HOLD YET ------------------------------
//
// `holds: placeholder` in data/equipment_slots.yaml: the category has its card
// on the home grid and its page at `/<name>`, which lists the cards it takes
// (`/api/catalogue`) and simulates none of them.
// docs/UI.md §A category the builder does not hold yet.
const placeholderSlots = () => ((META && META.equipment_slots) || []).filter((sl) => sl.holds === "placeholder");
/// THE GAME'S OWN NAME, lowercased, as `/operator` is: "Arch-Melee" is
/// `/arch-melee`. The address outlives the placeholder, so it is not the id.
const placeholderPath = (slot) => "/" + String(slot.name).toLowerCase().replace(/ /g, "-");
const CATALOGUE_HEADING = { mod: "Mods", arcane: "Arcanes", avionic: "Avionics" };
let catalogue = null;

async function renderPlaceholder(slot) {
  $("slot-name").textContent = tr(slot.name);
  const block = $("slot-cards-block");
  if (!catalogue) {
    block.hidden = true;
    try { catalogue = await api("/api/catalogue", {}); } catch (e) { return; }
  }
  const c = catalogue[slot.id];
  block.hidden = !c || !c.cards.length;
  if (block.hidden) return;
  const zhName = (I18N && I18N.catalogue) || {};
  const zhText = (I18N && I18N.catalogue_descriptions) || {};
  $("slot-cards-h").textContent = tr(CATALOGUE_HEADING[c.kind] || "Mods");
  $("slot-cards-n").textContent = String(c.cards.length);
  $("slot-cards").innerHTML = c.cards.map((x) => {
    const key = `${slot.id}/${x.id}`;
    const pol = x.polarity && x.polarity !== "universal" ? " " + polGlyph(x.polarity) : "";
    const lines = String(zhText[key] || x.description).split("\n").filter(Boolean).map(escHtml);
    return `<div class="opt rar-${escHtml(x.rarity || "common")}"><div class="info">`
      + `<div class="mn">${escHtml(zhName[key] || x.name)}${pol}</div>${effLines(lines)}</div></div>`;
  }).join("");
}

// ---- IN-SITE ENTITY INSPECTOR & STANDALONE ENTITY PAGES --------------------
//
// Every mod, arcane, weapon, Warframe, companion and enemy stays inside WFSim
// on click. Warframe Wiki (general reference) and warframe.market (trading)
// step back to explicit secondary external links.

function entitySlug(name) { return String(name || "").trim().replace(/\s+/g, "_").replace(/\//g, "_"); }
function entityNormKey(s) { return String(s || "").trim().toLowerCase().replace(/[\s-]+/g, "_"); }
function entityEnglishName(x) { return (x && (x.name_en || x.name || x.id)) || ""; }
function entityUrl(kind, item) {
  const base = kind === "mod" ? "/mods/" : kind === "arcane" ? "/arcanes/" : null;
  if (!base || !item) return null;
  return base + encodeURIComponent(entitySlug(entityEnglishName(item)));
}

/// Secondary link to Warframe Wiki, placed beside headers and inside
/// entity drawers/pages rather than hijacking the item name itself.
function wikiBadgeLink(url, label) {
  return !url ? "" :
    `<a class="wk" href="${escHtml(url)}" target="_blank" rel="noopener" onclick="event.stopPropagation()" title="${escHtml(tr(label || "Warframe Wiki"))}">Wiki ↗</a>`;
}

/// In-site entity anchor preserving `.wl` layout and wrapping rules. Plain left
/// clicks open the inspector drawer; modifier/middle clicks open the standalone
/// `/mods/<Name>` or `/arcanes/<Name>` URL directly.
function modEntityLink(m, opts = {}) {
  if (!m) return "";
  if (m.riven) {
    const wId = $("weapon") && $("weapon").value;
    const href = wId ? localizedAppPath(weaponPath(wId) + "/rivens") : localizedAppPath("/");
    return `<a class="wl" href="${escHtml(href)}" data-entity-kind="riven" data-entity-id="${escHtml(m.id)}" onclick="event.stopPropagation()">${escHtml(m.name)}</a>`;
  }
  const href = localizedAppPath(entityUrl("mod", m) || "/mods");
  const rk = opts.rank != null ? ` data-entity-rank="${Number(opts.rank)}"` : "";
  return `<a class="wl" href="${escHtml(href)}" data-entity-kind="mod" data-entity-id="${escHtml(m.id)}"${rk} onclick="event.stopPropagation()">${escHtml(m.name)}</a>`;
}

function arcaneEntityLink(a, opts = {}) {
  if (!a) return "";
  const href = localizedAppPath(entityUrl("arcane", a) || "/arcanes");
  const rk = opts.rank != null ? ` data-entity-rank="${Number(opts.rank)}"` : "";
  return `<a class="wl" href="${escHtml(href)}" data-entity-kind="arcane" data-entity-id="${escHtml(a.id)}"${rk} onclick="event.stopPropagation()">${escHtml(a.name)}</a>`;
}

function inlineEntityLink(kind, id, label) {
  return `<a class="wl" href="#inspect-${escHtml(kind)}" data-entity-kind="${escHtml(kind)}" data-entity-id="${escHtml(id)}" onclick="event.stopPropagation()">${escHtml(label)}</a>`;
}

const ENTITY_SOURCE_LABEL = {
  weapon: "Weapon",
  warframe: "Warframe",
  aura: "Aura",
  companion: "Companion",
  artifact: "Operator",
};

const ENTITY_POOL_LABEL = {
  rifle: "Rifle", assault_rifle: "Assault Rifle", sniper: "Sniper", bow: "Bow",
  shotgun: "Shotgun", pistol: "Pistol", melee: "Melee", archgun: "Archgun",
  primary: "Primary", secondary: "Secondary", kitgun: "Kitgun", zaw: "Zaw",
  warframe: "Warframe", aura: "Aura", companion: "Companion", operator: "Operator",
  beast_claws: "Beast Claws", glaive: "Glaive", tome: "Tome",
};

const entPoolLabel = (p) => tr(ENTITY_POOL_LABEL[p] || String(p || "").replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase()));

let entityIndexCache = null;
function invalidateEntityIndex() { entityIndexCache = null; }

function buildEntityIndex() {
  const modsById = new Map();
  const arcanesById = new Map();
  const modsBySlug = new Map();
  const arcanesBySlug = new Map();
  const byName = new Map();
  const addName = (ent) => {
    for (const raw of [ent.name, ent.name_en]) {
      if (!raw) continue;
      const k = String(raw).trim().toLowerCase();
      if (k && !byName.has(k)) byName.set(k, ent);
    }
  };
  const pushMod = (raw, source, poolName) => {
    if (!raw || !raw.id || raw.riven) return;
    let ent = modsById.get(raw.id);
    if (ent) {
      if (poolName && !ent.pools.includes(poolName)) ent.pools.push(poolName);
      return;
    }
    const nameEn = entityEnglishName(raw);
    const slug = entitySlug(nameEn);
    ent = {
      kind: "mod",
      source,
      id: raw.id,
      name: raw.name || nameEn,
      name_en: nameEn,
      slug,
      path: "/mods/" + encodeURIComponent(slug),
      image: raw.image || null,
      polarity: raw.polarity || null,
      rarity: raw.rarity || "common",
      drain: raw.drain ?? raw.base_drain ?? 0,
      max_rank: raw.max_rank ?? 0,
      exilus: !!raw.exilus,
      stance: !!raw.stance,
      aura: source === "aura" || raw.slot === "aura",
      family: raw.family || null,
      category: raw.category || source,
      pools: poolName ? [poolName] : [],
      requires_weapon: raw.requires_weapon || null,
      market_slug: raw.market_slug || null,
      wiki: raw.url || wikiUrl(nameEn),
      not_modeled: !!raw.not_modeled,
      out_of_scope: !!raw.out_of_scope,
      lower_ranks_unmodelled: !!raw.lower_ranks_unmodelled,
      unmodeled_effects: raw.unmodeled_effects || [],
      raw,
    };
    modsById.set(raw.id, ent);
    modsBySlug.set(slug.toLowerCase(), ent);
    modsBySlug.set(entityNormKey(raw.id), ent);
    addName(ent);
  };
  const pushArcane = (raw, source, seat) => {
    if (!raw || !raw.id || raw.id === "none") return;
    if (arcanesById.has(raw.id)) return;
    const nameEn = entityEnglishName(raw);
    const slug = entitySlug(nameEn);
    const seats = raw.seats || (raw.slot ? [raw.slot] : seat ? [seat] : []);
    const ent = {
      kind: "arcane",
      source,
      id: raw.id,
      name: raw.name || nameEn,
      name_en: nameEn,
      slug,
      path: "/arcanes/" + encodeURIComponent(slug),
      image: raw.image || null,
      rarity: raw.rarity || "rare",
      max_rank: raw.max_rank ?? 5,
      seats,
      equip_classes: raw.equip_classes || [],
      market_slug: raw.market_slug || null,
      wiki: raw.url || wikiUrl(nameEn),
      not_modeled: !!raw.not_modeled,
      unmodeled_effects: raw.unmodeled_effects || [],
      raw,
    };
    arcanesById.set(raw.id, ent);
    arcanesBySlug.set(slug.toLowerCase(), ent);
    arcanesBySlug.set(entityNormKey(raw.id), ent);
    addName(ent);
  };

  for (const [pool, list] of Object.entries((META && META.mod_pools) || {})) {
    for (const m of list || []) pushMod(m, "weapon", pool);
  }
  for (const a of (META && META.arcanes) || []) pushArcane(a, "weapon");
  if (typeof WFCAT !== "undefined" && WFCAT) {
    for (const m of WFCAT.mods || []) pushMod(m, m.slot === "aura" ? "aura" : "warframe", m.slot === "aura" ? "aura" : "warframe");
    for (const m of WFCAT.companion_mods || []) pushMod(m, "companion", "companion");
    for (const m of WFCAT.artifact_mods || []) pushMod(m, "artifact", "operator");
    for (const a of WFCAT.arcanes || []) pushArcane(a, "warframe", "warframe");
    for (const a of WFCAT.artifact_arcanes || []) pushArcane(a, "artifact", "operator");
  }
  entityIndexCache = {
    lang: LANG,
    wfcat: typeof WFCAT !== "undefined" && !!WFCAT,
    modsById, arcanesById, modsBySlug, arcanesBySlug, byName,
  };
  return entityIndexCache;
}

function entityIndex() {
  const hasWf = typeof WFCAT !== "undefined" && !!WFCAT;
  if (!entityIndexCache || entityIndexCache.lang !== LANG || entityIndexCache.wfcat !== hasWf) {
    return buildEntityIndex();
  }
  return entityIndexCache;
}

async function resolveEntity(kind, idOrSlug, bySlug = false) {
  const look = () => {
    const idx = entityIndex();
    if (kind === "mod") {
      return bySlug
        ? idx.modsBySlug.get(entityNormKey(idOrSlug)) || idx.modsBySlug.get(String(idOrSlug || "").toLowerCase()) || idx.modsById.get(idOrSlug) || null
        : idx.modsById.get(idOrSlug) || idx.modsBySlug.get(entityNormKey(idOrSlug)) || null;
    }
    if (kind === "arcane") {
      return bySlug
        ? idx.arcanesBySlug.get(entityNormKey(idOrSlug)) || idx.arcanesBySlug.get(String(idOrSlug || "").toLowerCase()) || idx.arcanesById.get(idOrSlug) || null
        : idx.arcanesById.get(idOrSlug) || idx.arcanesBySlug.get(entityNormKey(idOrSlug)) || null;
    }
    return null;
  };
  let hit = look();
  if (!hit && typeof loadWarframeCatalog === "function" && !WFCAT) {
    try { await loadWarframeCatalog(); } catch (_) {}
    invalidateEntityIndex();
    hit = look();
  }
  return hit;
}

function entityByDisplayName(name) {
  if (!name) return null;
  const k = String(name).trim().toLowerCase();
  return entityIndex().byName.get(k) || null;
}

function panelSourceLink(raw, label) {
  const ent = entityByDisplayName(raw) || entityByDisplayName(label);
  if (ent && (ent.kind === "mod" || ent.kind === "arcane")) {
    return `<a class="wl" href="${escHtml(localizedAppPath(ent.path))}" data-entity-kind="${ent.kind}" data-entity-id="${escHtml(ent.id)}" onclick="event.stopPropagation()">${escHtml(label)}</a>`;
  }
  return escHtml(label);
}

// ---- Shared lazy caches for Drops & 16-language Dictionary ----------------

let sharedDropsCache = null, sharedDropsAsk = null;
function loadSharedDrops() {
  if (sharedDropsCache) return Promise.resolve(sharedDropsCache);
  if (!sharedDropsAsk) {
    sharedDropsAsk = fetch(DROPS_URL, { signal: timeoutSignal(20000) })
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => {
        if (!raw || !Array.isArray(raw.items)) return null;
        const byEn = new Map();
        for (const it of raw.items) {
          if (it[2] && it[2][0]) byEn.set(String(it[2][0]).toLowerCase(), it);
        }
        sharedDropsCache = { ...raw, byEn };
        return sharedDropsCache;
      })
      .catch(() => null)
      .finally(() => { sharedDropsAsk = null; });
  }
  return sharedDropsAsk;
}

let sharedDictCache = null, sharedDictAsk = null;
function loadSharedDictionary() {
  if (sharedDictCache) return Promise.resolve(sharedDictCache);
  if (!sharedDictAsk) {
    sharedDictAsk = fetch(DICTIONARY_URL, { signal: timeoutSignal(20000) })
      .then((r) => (r.ok ? r.json() : null))
      .then((raw) => {
        if (!raw || !Array.isArray(raw.rows)) return null;
        const enCol = raw.languages.findIndex(([c]) => c === "en");
        const byEn = new Map();
        if (enCol >= 0) {
          for (const row of raw.rows) {
            const en = row[enCol + 2];
            if (en) {
              const k = String(en).trim().toLowerCase();
              if (!byEn.has(k)) byEn.set(k, row);
            }
          }
        }
        sharedDictCache = { languages: raw.languages, byEn };
        return sharedDictCache;
      })
      .catch(() => null)
      .finally(() => { sharedDictAsk = null; });
  }
  return sharedDictAsk;
}

// ---- Effect / Drain / Compatibility / Adoption helpers --------------------

function entityDrainAt(ent, rank) {
  const r = Math.max(0, Math.min(ent.max_rank || 0, rank));
  if (ent.source === "weapon") return typeof modDrain === "function" ? modDrain(ent.raw, r) : (ent.drain + r);
  if (ent.source === "companion") return typeof compDrainAt === "function" ? compDrainAt(ent.raw, r) : (ent.drain + r);
  const base = ent.raw.base_drain ?? ent.drain ?? 0;
  return base + r;
}

function entityDescLines(ent, rank) {
  const r = Math.max(0, Math.min(ent.max_rank || 0, rank));
  if (ent.kind === "mod") {
    if (ent.source === "weapon") {
      const rk = effectsAt(ent.raw, r);
      return officialDesc(ent.raw, r) || (descAt(ent.raw, r) || (rk.length ? rk : (ent.raw.effects || []))).map(tf);
    }
    if (ent.source === "companion") return typeof compLines === "function" ? compLines(ent.raw, r) : (ent.raw.effects || []);
    if (ent.source === "artifact") return ent.raw.effects || [];
    return typeof wfLines === "function" ? wfLines(ent.raw, r) : (ent.raw.effects || []);
  }
  if (ent.kind === "arcane") {
    if (ent.source === "weapon") return officialDesc(ent.raw, r) || (descAt(ent.raw, r) || effectsAt(ent.raw, r) || []).map(tf);
    if (ent.source === "artifact") return ent.raw.effects || [];
    return typeof wfLines === "function" ? wfLines(ent.raw, r) : (ent.raw.effects || []);
  }
  return [];
}

function entityEngineRules(ent, rank) {
  const r = Math.max(0, Math.min(ent.max_rank || 0, rank));
  if (ent.source !== "weapon") return [];
  if (ent.kind === "arcane") return effectsAt(ent.raw, r) || [];
  if (ent.raw.effects && ent.raw.effects.length) {
    const lines = effectsAt(ent.raw, r);
    return lines && lines.length ? lines : ent.raw.effects;
  }
  return [];
}

function entityFamilySiblings(ent) {
  if (ent.kind !== "mod" || !ent.family) return [];
  const out = [];
  for (const m of entityIndex().modsById.values()) {
    if (m.id !== ent.id && m.family === ent.family) out.push(m);
  }
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

function entityExclusiveWeapons(ent) {
  if (ent.source !== "weapon" || !META || !META.weapons) return [];
  const hits = [];
  if (ent.kind === "mod") {
    for (const w of META.weapons) {
      if ((w.mods || []).includes(ent.id)) hits.push(w);
    }
  } else if (ent.kind === "arcane") {
    for (const w of META.weapons) {
      if (arcaneFitsWeapon(w.id, ent.id)) hits.push(w);
    }
  }
  return hits;
}

function entityRelatedMechanics(ent) {
  const blob = `${ent.id} ${ent.name_en} ${(ent.raw.effects || []).join(" ")} ${ent.requires_weapon || ""}`.toLowerCase();
  const guides = [];
  if (ent.requires_weapon === "continuous" || /\bbeam\b/.test(blob)) {
    guides.push(["/mechanics/beam-weapons", "Beam weapons mechanics"]);
  }
  if (/magnetic|electricity|electric/.test(blob)) {
    guides.push(["/mechanics/magnetic-electricity", "Magnetic & Electricity mechanics"]);
  }
  if (/extra hit|extra_hit|additional hit/.test(blob)) {
    guides.push(["/mechanics/extra-hits", "Extra Hits & hidden IPS mechanics"]);
  }
  if (/multishot|acuity|split_flights/.test(blob)) {
    guides.push(["/mechanics/special-multishot", "Special Multishot & Asymmetric Projectiles"]);
  }
  return guides;
}

function entityBoardAdoption(ent, index) {
  if (!index || ent.source !== "weapon" || !META || !META.weapons) return null;
  const cur = (benchList() || [])[0];
  if (!cur) return null;
  const matched = [];
  let measured = 0;
  for (const w of META.weapons) {
    const entry = index[w.id];
    if (!entry) continue;
    const rows = Array.isArray(entry) ? entry : (entry[cur.id] || Object.values(entry).flat());
    const rivenFree = (rows || []).filter((r) => r && !rowHasRiven(r));
    if (!rivenFree.length) continue;
    rivenFree.sort((a, b) => Number(b.score || 0) - Number(a.score || 0));
    const best = rivenFree[0];
    measured++;
    const has = ent.kind === "mod"
      ? (best.mods || []).some((id) => splitRank(id)[0] === ent.id)
        || (best.exilus && splitRank(best.exilus)[0] === ent.id)
        || (best.stance && splitRank(best.stance)[0] === ent.id)
      : (best.arcanes || []).some((id) => splitRank(id)[0] === ent.id);
    if (has) matched.push({ w, row: best, ruler: cur });
  }
  matched.sort((a, b) => Number(b.row.score || 0) - Number(a.row.score || 0));
  return { measured, matched, ruler: cur };
}

// ---- Shared Renderer (used by both Drawer & Standalone Entity Page) --------

let entityAsyncGen = 0;
async function renderEntityBody(container, ent, { mode = "drawer", rank = null } = {}) {
  const gen = ++entityAsyncGen;
  let curRank = rank == null ? (ent.max_rank || 0) : Math.max(0, Math.min(ent.max_rank || 0, Number(rank)));
  const maxR = ent.max_rank || 0;
  const imgSrc = IMG(ent.image);
  const enDiff = ent.name_en && ent.name_en !== ent.name;
  const kindWord = ent.kind === "mod" ? (ent.aura ? "Aura" : "Mod") : "Arcane";
  const srcWord = ENTITY_SOURCE_LABEL[ent.source] || "";

  const tags = [
    `<span class="ent-tag accent">${escHtml(tr(srcWord ? `${srcWord} ${kindWord}` : kindWord))}</span>`,
    ent.rarity ? `<span class="ent-tag">${escHtml(tr(ent.rarity.charAt(0).toUpperCase() + ent.rarity.slice(1)))}</span>` : "",
    ent.polarity ? `<span class="ent-tag">${polGlyph(ent.polarity)}${escHtml(polCap(ent.polarity))}</span>` : "",
    ent.exilus ? `<span class="ent-tag accent">EXILUS</span>` : "",
    ent.stance ? `<span class="ent-tag accent">${escHtml(tr("Stance"))}</span>` : "",
    ent.not_modeled ? `<span class="ent-tag warn">◈ ${escHtml(tr("Not modelled"))}</span>` : "",
    ent.out_of_scope ? `<span class="ent-tag">${escHtml(tr("Out of scope"))}</span>` : "",
  ].filter(Boolean).join("");

  const dropsHref = localizedAppPath(`/utility/drops?q=${encodeURIComponent(ent.name_en)}`);
  const dictHref = localizedAppPath(`/utility/dictionary?q=${encodeURIComponent(ent.name_en)}`);
  const wmHref = ent.market_slug && marketPrefs.on !== false ? marketItemUrl(ent.market_slug) : "";
  const fullHref = localizedAppPath(ent.path);

  const heroHtml = mode === "drawer"
    ? `<div class="ent-hero">
        ${imgSrc ? `<img class="ent-hero-img" src="${escHtml(imgSrc)}" alt="" />` : ""}
        <div class="ent-head">
          <h2 id="ent-drawer-title" class="ent-drawer-title">${escHtml(ent.name)}</h2>
          ${enDiff ? `<div class="ent-en">${escHtml(ent.name_en)}</div>` : ""}
          <div class="ent-tags">${tags}</div>
        </div>
      </div>`
    : "";

  const actionsHtml = `<div class="ent-links">
    <a class="ghost-btn small" href="${escHtml(dropsHref)}" data-ent-nav>${escHtml(tr("Drop table"))}</a>
    <a class="ghost-btn small" href="${escHtml(dictHref)}" data-ent-nav>${escHtml(tr("16-lang Dictionary"))}</a>
    <button type="button" class="ghost-btn small" data-ent-copy="${escHtml(fullHref)}">${escHtml(tr("Copy link"))}</button>
    <div class="ent-ext-group">
      <span class="ent-ext-label">${escHtml(tr("External"))}</span>
      <a class="ghost-btn small" href="${escHtml(ent.wiki)}" target="_blank" rel="noopener">Warframe Wiki ↗</a>
      ${wmHref ? `<a class="ghost-btn small" href="${escHtml(wmHref)}" target="_blank" rel="noopener">warframe.market ↗</a>` : ""}
    </div>
  </div>`;

  const unmodNotes = [];
  if (ent.not_modeled) unmodNotes.push(tr(ent.kind === "mod" ? "this mod's combat effect is not modelled yet" : "this arcane's combat effect is not modelled yet"));
  for (const u of ent.unmodeled_effects || []) unmodNotes.push(tr(u));
  if (ent.lower_ranks_unmodelled) unmodNotes.push(tr("Lower ranks are not individually modelled; max-rank stats are used."));

  const rankBlockHtml = `<section class="ent-card" data-ent-rank-card>
    <div class="ent-card-h">
      <span>${escHtml(tr("Effects & Engine Rules"))}</span>
      <span class="ent-rank-val" data-ent-drain></span>
    </div>
    ${maxR > 0 ? `<div class="ent-rank-row">
      <button type="button" class="ghost-btn small" data-ent-rk="-1">−</button>
      <input type="range" min="0" max="${maxR}" value="${curRank}" data-ent-slider aria-label="${escHtml(tr("Rank"))}" />
      <button type="button" class="ghost-btn small" data-ent-rk="1">+</button>
      <span class="ent-rank-val" data-ent-rk-label>R${curRank} / ${maxR}</span>
    </div>` : ""}
    <div class="ent-lines" data-ent-desc></div>
    <div class="ent-rules" data-ent-rules hidden></div>
    ${unmodNotes.length ? `<div class="ent-warn">${unmodNotes.map((x) => `<div>◈ ${escHtml(x)}</div>`).join("")}</div>` : ""}
  </section>`;

  const pools = ent.kind === "mod" ? (ent.pools || []) : (ent.seats || []);
  const siblings = entityFamilySiblings(ent);
  const exclWeapons = entityExclusiveWeapons(ent);
  const guides = entityRelatedMechanics(ent);
  const showWeaponList = exclWeapons.length > 0 && exclWeapons.length <= 16;

  const compatBits = [];
  if (pools.length) {
    compatBits.push(`<div class="ent-chip-list">${pools.map((p) => `<span class="ent-tag">${escHtml(entPoolLabel(p))}</span>`).join("")}${
      ent.requires_weapon ? `<span class="ent-tag warn">${escHtml(tr("Requires"))}: ${escHtml(entPoolLabel(ent.requires_weapon))}</span>` : ""}</div>`);
  }
  if (ent.equip_classes && ent.equip_classes.length) {
    compatBits.push(`<div class="ent-chip-list">${ent.equip_classes.map((c) => `<span class="ent-tag">${escHtml(entPoolLabel(c))}</span>`).join("")}</div>`);
  }
  if (siblings.length) {
    compatBits.push(`<div class="ent-rules"><div class="ent-rules-h">${escHtml(tr("Mutually exclusive with"))}</div>
      <div class="ent-chip-list">${siblings.map((s) =>
        `<a class="ent-chip" href="${escHtml(localizedAppPath(s.path))}" data-entity-kind="mod" data-entity-id="${escHtml(s.id)}">${
          IMG(s.image) ? `<img src="${escHtml(IMG(s.image))}" alt="">` : ""}<span>${escHtml(s.name)}</span></a>`).join("")}</div></div>`);
  }
  if (showWeaponList) {
    compatBits.push(`<div class="ent-rules"><div class="ent-rules-h">${escHtml(trF("Eligible weapons ({n})", { n: exclWeapons.length }))}</div>
      <div class="ent-chip-list">${exclWeapons.map((w) =>
        `<a class="ent-chip" href="${escHtml(localizedAppPath(weaponPath(w.id)))}" data-ent-nav>${
          IMG(w.image) ? `<img src="${escHtml(IMG(w.image))}" alt="">` : ""}<span>${escHtml(weaponEntryName(w))}</span></a>`).join("")}</div></div>`);
  } else if (exclWeapons.length > 16) {
    compatBits.push(`<div class="ent-en">${escHtml(trF("Equippable on {n} weapons in WFSim", { n: exclWeapons.length }))}</div>`);
  }
  if (guides.length) {
    compatBits.push(`<div class="ent-rules"><div class="ent-rules-h">${escHtml(tr("Related mechanics guides"))}</div>
      <div class="ent-chip-list">${guides.map(([p, label]) =>
        `<a class="ent-chip" href="${escHtml(localizedAppPath(p))}">${escHtml(tr(label))} →</a>`).join("")}</div></div>`);
  }
  const compatHtml = compatBits.length
    ? `<section class="ent-card"><div class="ent-card-h"><span>${escHtml(tr("Compatibility & Rules"))}</span></div>${compatBits.join("")}</section>`
    : "";

  const adoptSlot = ent.source === "weapon"
    ? `<section class="ent-card" data-ent-adopt><div class="ent-card-h"><span>${escHtml(tr("Board Adoption"))}</span></div><div class="ent-en">${escHtml(tr("Loading…"))}</div></section>`
    : "";
  const dropsSlot = `<section class="ent-card" data-ent-drops><div class="ent-card-h"><span>${escHtml(tr("Official Drop Sources"))}</span><a class="ghost-btn small" href="${escHtml(dropsHref)}" data-ent-nav>${escHtml(tr("Drop table"))} →</a></div><div class="ent-en">${escHtml(tr("Loading…"))}</div></section>`;
  const dictSlot = `<section class="ent-card" data-ent-dict><div class="ent-card-h"><span>${escHtml(tr("Official Names"))}</span><a class="ghost-btn small" href="${escHtml(dictHref)}" data-ent-nav>${escHtml(tr("16-lang Dictionary"))} →</a></div><div class="ent-en">${escHtml(tr("Loading…"))}</div></section>`;

  const gridWrap = (body) => mode === "page" ? `<div class="ent-grid">${body}</div>` : body;
  container.innerHTML = heroHtml + actionsHtml + gridWrap(rankBlockHtml + compatHtml + adoptSlot + dropsSlot + dictSlot);

  const paintRank = (r) => {
    curRank = Math.max(0, Math.min(maxR, r));
    const lbl = container.querySelector("[data-ent-rk-label]");
    if (lbl) lbl.textContent = `R${curRank} / ${maxR}`;
    const slider = container.querySelector("[data-ent-slider]");
    if (slider) slider.value = String(curRank);
    const drainEl = container.querySelector("[data-ent-drain]");
    if (drainEl) {
      if (ent.kind === "mod" && ent.source !== "artifact") {
        const d = entityDrainAt(ent, curRank);
        drainEl.textContent = ent.aura ? `+${d} ${tr("capacity")}` : `${d} ${tr("drain")}`;
      } else {
        drainEl.textContent = maxR > 0 ? `R${curRank}` : "";
      }
    }
    const descEl = container.querySelector("[data-ent-desc]");
    if (descEl) {
      const lines = entityDescLines(ent, curRank);
      descEl.innerHTML = lines.length
        ? lines.map((x) => `<div>${escHtml(x)}</div>`).join("")
        : `<div class="ent-en">${escHtml(tr("No description available."))}</div>`;
    }
    const rulesEl = container.querySelector("[data-ent-rules]");
    if (rulesEl) {
      const rules = entityEngineRules(ent, curRank);
      const desc = entityDescLines(ent, curRank).join(" ");
      const distinct = rules.map((l) => tf(l)).filter((l) => l && !desc.includes(l));
      rulesEl.hidden = !distinct.length;
      if (distinct.length) {
        rulesEl.innerHTML = `<div class="ent-rules-h">${escHtml(tr("WFSim engine rules"))}</div>`
          + distinct.map((l) => `<div>• ${escHtml(l)}</div>`).join("");
      }
    }
  };
  paintRank(curRank);

  container.querySelector("[data-ent-slider]")?.addEventListener("input", (e) => paintRank(Number(e.target.value)));
  container.querySelectorAll("[data-ent-rk]").forEach((btn) => {
    btn.addEventListener("click", () => paintRank(curRank + Number(btn.dataset.entRk)));
  });
  container.querySelectorAll("[data-ent-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const full = new URL(btn.dataset.entCopy, location.origin).href;
      try {
        await navigator.clipboard.writeText(full);
        presetToast(tr("link copied"));
      } catch (_) {
        presetToast(full);
      }
    });
  });
  container.querySelectorAll("a[data-ent-nav]").forEach((a) => {
    a.addEventListener("click", (e) => {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
      e.preventDefault();
      closeEntityDrawer(false);
      nav(a.getAttribute("href"));
    });
  });

  // Async enrichment 1: Board adoption on default benchmark.
  const adoptBox = container.querySelector("[data-ent-adopt]");
  if (adoptBox && typeof benchList === "function" && typeof benchIndexOf === "function") {
    const cur = benchList()[0];
    if (cur) {
      const bi = benchIndexOf(cur);
      const renderAdopt = () => {
        if (gen !== entityAsyncGen || !adoptBox.isConnected) return;
        const idx = rulerBoardIndex(cur);
        const res = entityBoardAdoption(ent, idx);
        if (!res || !res.measured) {
          adoptBox.innerHTML = `<div class="ent-card-h"><span>${escHtml(tr("Board Adoption"))}</span></div><div class="ent-en">${escHtml(tr("Published board data unavailable offline."))}</div>`;
          return;
        }
        const pct = (res.matched.length / res.measured) * 100;
        const top = res.matched.slice(0, mode === "page" ? 16 : 8);
        const unit = typeof rulerUnit === "function" ? rulerUnit(tr(cur.name)) : "KPM";
        adoptBox.innerHTML = `<div class="ent-card-h"><span>${escHtml(tr("Board Adoption"))}</span><span>${escHtml(benchShort(cur.id))}</span></div>
          <div class="ent-adopt-stat"><b>${res.matched.length} / ${res.measured} (${pct.toFixed(1)}%)</b><span>${escHtml(tr("riven-free weapon leaders"))}</span></div>
          <div class="ent-adopt-bar"><i style="width:${Math.min(100, pct).toFixed(1)}%"></i></div>
          ${top.length ? `<div class="ent-list">${top.map(({ w, row }) => {
            const href = localizedAppPath(`${weaponPath(w.id)}/builder?bench=${encodeURIComponent(cur.id)}&mode=${encodeURIComponent(row.mode || "base")}&riven=0`);
            const score = row.shown != null ? String(row.shown) : Number(row.score || 0).toFixed(2);
            return `<a class="ent-row" href="${escHtml(href)}" data-ent-nav><span class="ent-row-l">${
              IMG(w.image) ? `<img src="${escHtml(IMG(w.image))}" alt="">` : ""}<span>${escHtml(weaponEntryName(w))}</span></span><span class="ent-row-r">${escHtml(score)} ${escHtml(unit)}</span></a>`;
          }).join("")}</div>` : `<div class="ent-en">${escHtml(tr("Not used in any current riven-free weapon leader on this benchmark."))}</div>`}`;
        adoptBox.querySelectorAll("a[data-ent-nav]").forEach((a) => {
          a.addEventListener("click", (e) => {
            if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
            e.preventDefault();
            closeEntityDrawer(false);
            nav(a.getAttribute("href"));
          });
        });
      };
      if (rulerBoardIndex(cur)) renderAdopt();
      else bi.load().then(renderAdopt, renderAdopt);
    }
  }

  // Async enrichment 2: Official drops from warframe-drops.json.
  const dropsBox = container.querySelector("[data-ent-drops]");
  if (dropsBox) {
    loadSharedDrops().then((d) => {
      if (gen !== entityAsyncGen || !dropsBox.isConnected) return;
      const item = d && d.byEn.get(ent.name_en.toLowerCase());
      if (!item) {
        dropsBox.innerHTML = `<div class="ent-card-h"><span>${escHtml(tr("Official Drop Sources"))}</span><a class="ghost-btn small" href="${escHtml(dropsHref)}" data-ent-nav>${escHtml(tr("Search drops"))} →</a></div>
          <div class="ent-en">${escHtml(tr("Not listed in the active drop table (check syndicates, Baro Ki'Teer, quests, or Nightwave)."))}</div>`;
      } else {
        const [slug, , , drops] = item;
        const langIdx = Math.max(0, (d.langs || []).indexOf(LANG));
        const pick = (arr) => (Array.isArray(arr) ? (arr[langIdx] || arr[0] || "") : String(arr || ""));
        const exactHref = localizedAppPath(`/utility/drops?item=${encodeURIComponent(slug)}`);
        const rows = (drops || []).slice(0, mode === "page" ? 10 : 5).map(([sidx, stage, eff]) => {
          const src = d.sources && d.sources[sidx];
          const sname = src ? pick(src[1]) : "";
          const rot = stage ? ` · ${stage.length === 1 ? trF("Rot {r}", { r: stage }) : stage}` : "";
          const pct = Number(eff || 0).toFixed(eff < 1 ? 2 : 1) + "%";
          return `<div class="ent-drop-row"><span>${escHtml(sname + rot)}</span><span class="ent-drop-pct">${escHtml(pct)}</span></div>`;
        }).join("");
        dropsBox.innerHTML = `<div class="ent-card-h"><span>${escHtml(tr("Official Drop Sources"))} (${(drops || []).length})</span><a class="ghost-btn small" href="${escHtml(exactHref)}" data-ent-nav>${escHtml(tr("Full drop table"))} →</a></div>
          ${rows || `<div class="ent-en">${escHtml(tr("Open the full drop table for relic & mission details."))}</div>`}`;
      }
      dropsBox.querySelectorAll("a[data-ent-nav]").forEach((a) => {
        a.addEventListener("click", (e) => {
          if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
          e.preventDefault();
          closeEntityDrawer(false);
          nav(a.getAttribute("href"));
        });
      });
    });
  }

  // Async enrichment 3: Multi-language official client names from dictionary.
  const dictBox = container.querySelector("[data-ent-dict]");
  if (dictBox) {
    loadSharedDictionary().then((d) => {
      if (gen !== entityAsyncGen || !dictBox.isConnected) return;
      const row = d && d.byEn.get(ent.name_en.toLowerCase());
      if (!row) {
        dictBox.hidden = true;
        return;
      }
      const entryHref = localizedAppPath(`/utility/dictionary?entry=${encodeURIComponent(row[0])}`);
      const priority = ["en", "zh", "cn", "tc", "ja", "ko", "ru", "es", "pt"];
      const pills = [];
      for (const code of priority) {
        const idx = d.languages.findIndex(([c]) => c === code);
        if (idx < 0) continue;
        const val = row[idx + 2];
        if (!val) continue;
        pills.push(`<button type="button" class="ent-dict-pill" data-ent-dict-copy="${escHtml(val)}" title="${escHtml(trF("Copy {name}", { name: val }))}"><em>${escHtml(code.toUpperCase())}</em><span>${escHtml(val)}</span></button>`);
      }
      dictBox.innerHTML = `<div class="ent-card-h"><span>${escHtml(tr("Official Names"))}</span><a class="ghost-btn small" href="${escHtml(entryHref)}" data-ent-nav>${escHtml(tr("All 16 languages"))} →</a></div>
        <div class="ent-dict-pills">${pills.join("")}</div>`;
      dictBox.querySelectorAll("[data-ent-dict-copy]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          try { await navigator.clipboard.writeText(btn.dataset.entDictCopy); presetToast(tr("text copied")); } catch (_) {}
        });
      });
      dictBox.querySelectorAll("a[data-ent-nav]").forEach((a) => {
        a.addEventListener("click", (e) => {
          if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
          e.preventDefault();
          closeEntityDrawer(false);
          nav(a.getAttribute("href"));
        });
      });
    });
  }
}

// ---- Lightweight drawers for Rivens, Enemies, Abilities & Focus Nodes ------

function renderAuxDrawer(kind, id) {
  const body = $("ent-drawer-body");
  const openBtn = $("ent-drawer-open");
  const crumb = $("ent-drawer-crumb");
  if (!body) return false;
  if (openBtn) openBtn.hidden = true;

  if (kind === "riven") {
    const m = typeof modById === "function" ? modById(id) : null;
    if (!m || !m.riven) return false;
    const w = weaponInfo($("weapon") && $("weapon").value) || {};
    if (crumb) crumb.textContent = tr("Riven");
    if (openBtn && w.id) {
      openBtn.href = localizedAppPath(weaponPath(w.id) + "/rivens");
      openBtn.textContent = tr("Riven simulator ↗");
      openBtn.hidden = false;
    }
    const lines = cardLines(m, m.max_rank);
    const wmHref = m.market_url && marketPrefs.on !== false ? m.market_url : "";
    body.innerHTML = `<div class="ent-hero"><div class="ent-head">
      <h2 id="ent-drawer-title" class="ent-drawer-title">${escHtml(m.name)}</h2>
      <div class="ent-tags">
        <span class="ent-tag accent">${escHtml(tr("Riven"))}</span>
        ${w.riven_family ? `<span class="ent-tag">${escHtml(tr("Family"))}: ${escHtml(w.riven_family)}</span>` : ""}
        ${m.polarity ? `<span class="ent-tag">${polGlyph(m.polarity)}${escHtml(polCap(m.polarity))}</span>` : ""}
      </div></div></div>
      <div class="ent-links">
        ${w.id ? `<a class="ghost-btn small" href="${escHtml(localizedAppPath(weaponPath(w.id) + "/riven-analyst"))}" data-ent-nav>${escHtml(tr("Riven Analyst"))}</a>` : ""}
        <div class="ent-ext-group"><span class="ent-ext-label">${escHtml(tr("External"))}</span>
          <a class="ghost-btn small" href="${escHtml(wikiUrl("Riven Mods"))}" target="_blank" rel="noopener">Warframe Wiki ↗</a>
          ${wmHref ? `<a class="ghost-btn small" href="${escHtml(wmHref)}" target="_blank" rel="noopener">warframe.market ↗</a>` : ""}
        </div>
      </div>
      <section class="ent-card"><div class="ent-card-h"><span>${escHtml(tr("Rolled stats"))}</span><span>${modDrain(m, m.max_rank)} ${escHtml(tr("drain"))}</span></div>
        <div class="ent-lines">${lines.map((l) => `<div>${escHtml(l)}</div>`).join("")}</div></section>`;
    return true;
  }

  if (kind === "enemy") {
    const en = ((META && META.enemies) || []).find((e) => e.id === id);
    if (!en) return false;
    const nameEn = entityEnglishName(en);
    if (crumb) crumb.textContent = tr("Targets");
    const imgSrc = en.image ? IMG(en.image) : "";
    const mods = (en.type_modifiers || []).map((x) => `<span class="ent-tag">${DT(x.type)} ×${x.mult}</span>`).join("");
    const gaps = (en.unmodeled || []).map((g) => `<div>◈ ${escHtml(tr(g))}</div>`).join("");
    body.innerHTML = `<div class="ent-hero">${imgSrc ? `<img class="ent-hero-img" src="${escHtml(imgSrc)}" alt="" />` : ""}<div class="ent-head">
      <h2 id="ent-drawer-title" class="ent-drawer-title">${escHtml(en.name)}</h2>
      ${nameEn !== en.name ? `<div class="ent-en">${escHtml(nameEn)}</div>` : ""}
      <div class="ent-tags">${en.faction ? `<span class="ent-tag accent">${escHtml(tr(en.faction))}</span>` : ""}</div></div></div>
      <div class="ent-links">
        <a class="ghost-btn small" href="${escHtml(localizedAppPath(`/utility/dictionary?q=${encodeURIComponent(nameEn)}`))}" data-ent-nav>${escHtml(tr("16-lang Dictionary"))}</a>
        <div class="ent-ext-group"><span class="ent-ext-label">${escHtml(tr("External"))}</span>
          ${!en.synthetic ? `<a class="ghost-btn small" href="${escHtml(wikiUrl(nameEn))}" target="_blank" rel="noopener">Warframe Wiki ↗</a>` : ""}
        </div>
      </div>
      <section class="ent-card"><div class="ent-card-h"><span>${escHtml(tr("Base Stats"))}</span></div>
        <div class="ent-lines">
          ${en.health ? `<div>${escHtml(tr("Health"))}: <b>${en.health}</b></div>` : ""}
          ${en.shield ? `<div>${escHtml(tr("Shield"))}: <b>${en.shield}</b></div>` : ""}
          ${en.armor ? `<div>${escHtml(tr("Armor"))}: <b>${en.armor}</b></div>` : ""}
          ${en.overguard ? `<div>${escHtml(tr("Overguard"))}: <b>${en.overguard}</b></div>` : ""}
        </div>
        ${mods ? `<div class="ent-rules"><div class="ent-rules-h">${escHtml(tr("Damage modifiers"))}</div><div class="ent-chip-list">${mods}</div></div>` : ""}
        ${gaps ? `<div class="ent-warn">${gaps}</div>` : ""}
      </section>`;
    return true;
  }

  if (kind === "ability") {
    const ab = typeof wfAbility === "function" ? wfAbility(id) : null;
    if (!ab) return false;
    const nameEn = entityEnglishName(ab);
    if (crumb) crumb.textContent = tr("Ability");
    const lines = typeof wfLines === "function" ? wfLines(ab, ab.max_rank || 3) : (ab.effects || []);
    body.innerHTML = `<div class="ent-hero"><div class="ent-head">
      <h2 id="ent-drawer-title" class="ent-drawer-title">${escHtml(ab.name)}</h2>
      ${nameEn !== ab.name ? `<div class="ent-en">${escHtml(nameEn)}</div>` : ""}</div></div>
      <div class="ent-links"><div class="ent-ext-group"><span class="ent-ext-label">${escHtml(tr("External"))}</span>
        <a class="ghost-btn small" href="${escHtml(ab.url || wikiUrl(nameEn))}" target="_blank" rel="noopener">Warframe Wiki ↗</a>
      </div></div>
      <section class="ent-card"><div class="ent-card-h"><span>${escHtml(tr("Effects"))}</span></div>
        <div class="ent-lines">${lines.map((l) => `<div>${escHtml(l)}</div>`).join("")}</div></section>`;
    return true;
  }

  return false;
}

// ---- Drawer Open / Close / Global Delegation ------------------------------

let entityDrawerReturnFocus = null;

function closeEntityDrawer(restoreFocus = true) {
  const drawer = $("ent-drawer");
  const back = $("ent-backdrop");
  if (drawer) drawer.hidden = true;
  if (back) back.hidden = true;
  document.body.classList.remove("ent-drawer-open");
  if (restoreFocus && entityDrawerReturnFocus && typeof entityDrawerReturnFocus.focus === "function") {
    try { entityDrawerReturnFocus.focus({ preventScroll: true }); } catch (_) {}
  }
  entityDrawerReturnFocus = null;
}

async function openEntityDrawer(kind, id, opts = {}) {
  const drawer = $("ent-drawer");
  const back = $("ent-backdrop");
  const body = $("ent-drawer-body");
  const openBtn = $("ent-drawer-open");
  const crumb = $("ent-drawer-crumb");
  if (!drawer || !body) return;
  entityDrawerReturnFocus = document.activeElement;
  if (typeof closePopovers === "function") closePopovers();

  if (kind === "riven" || kind === "enemy" || kind === "ability") {
    if (!renderAuxDrawer(kind, id)) return;
    body.querySelectorAll("a[data-ent-nav]").forEach((a) => {
      a.addEventListener("click", (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
        e.preventDefault();
        closeEntityDrawer(false);
        nav(a.getAttribute("href"));
      });
    });
    if (back) back.hidden = false;
    drawer.hidden = false;
    document.body.classList.add("ent-drawer-open");
    $("ent-drawer-close")?.focus({ preventScroll: true });
    return;
  }

  const ent = await resolveEntity(kind, id, false);
  if (!ent) return;
  if (/^[a-z0-9_]{1,64}$/.test(ent.id)) {
    if (ent.kind === "mod") track("view.mod", ent.id);
    else if (ent.kind === "arcane") track("view.arcane", ent.id);
  }
  if (crumb) crumb.textContent = tr(ent.kind === "mod" ? "Mod" : "Arcane");
  if (openBtn) {
    openBtn.href = localizedAppPath(ent.path);
    openBtn.textContent = tr("Full page ↗");
    openBtn.hidden = false;
  }
  if (back) back.hidden = false;
  drawer.hidden = false;
  document.body.classList.add("ent-drawer-open");
  renderEntityBody(body, ent, { mode: "drawer", rank: opts.rank });
  $("ent-drawer-close")?.focus({ preventScroll: true });
}

// ---- Standalone Pages: /mods, /mods/<Name>, /arcanes, /arcanes/<Name> ------

async function showEntityPage(routeSpec) {
  const nameEl = $("ent-name");
  const enEl = $("ent-en");
  const imgEl = $("ent-img");
  const tagsEl = $("ent-tags");
  const actsEl = $("ent-actions");
  const bodyEl = $("ent-body");
  if (!bodyEl) return;

  if (routeSpec.index) {
    if (typeof loadWarframeCatalog === "function" && !WFCAT) {
      try { await loadWarframeCatalog(); } catch (_) {}
      invalidateEntityIndex();
    }
    const isMod = routeSpec.kind === "mod";
    const all = [...(isMod ? entityIndex().modsById.values() : entityIndex().arcanesById.values())]
      .sort((a, b) => a.name.localeCompare(b.name));
    if (nameEl) nameEl.textContent = tr(isMod ? "Mods" : "Arcanes");
    if (enEl) { enEl.hidden = true; enEl.textContent = ""; }
    if (imgEl) imgEl.hidden = true;
    if (tagsEl) tagsEl.innerHTML = `<span class="tag">${all.length}</span>`;
    if (actsEl) {
      actsEl.innerHTML = `<a class="wact" href="${escHtml(localizedAppPath(isMod ? "/arcanes" : "/mods"))}" data-ent-nav>${escHtml(tr(isMod ? "Arcanes" : "Mods"))}</a>`;
    }
    const sources = isMod ? ["all", "weapon", "warframe", "aura", "companion", "artifact"] : ["all", "weapon", "warframe", "artifact"];
    let activeSrc = "all", query = "", shown = 60;
    bodyEl.innerHTML = `<div class="ent-idx-bar">
        <input id="ent-idx-search" type="search" placeholder="${escHtml(tr(isMod ? "Search mods…" : "Search arcanes…"))}" autocomplete="off" />
        <div class="ent-chip-list" id="ent-idx-filters"></div>
      </div>
      <div class="ent-en" id="ent-idx-count"></div>
      <div class="ent-idx-grid" id="ent-idx-grid"></div>
      <div style="margin-top:12px;text-align:center"><button type="button" class="ghost-btn" id="ent-idx-more" hidden>${escHtml(tr("Show more"))}</button></div>`;
    const renderGrid = () => {
      const q = query.trim().toLowerCase();
      const filtered = all.filter((x) => {
        if (activeSrc !== "all" && x.source !== activeSrc) return false;
        if (!q) return true;
        return x.name.toLowerCase().includes(q) || x.name_en.toLowerCase().includes(q) || x.id.toLowerCase().includes(q);
      });
      $("ent-idx-count").textContent = trF("{n} entries", { n: filtered.length });
      $("ent-idx-grid").innerHTML = filtered.slice(0, shown).map((x) => {
        const sub = [ENTITY_SOURCE_LABEL[x.source] ? tr(ENTITY_SOURCE_LABEL[x.source]) : "", x.name_en !== x.name ? x.name_en : ""].filter(Boolean).join(" · ");
        return `<a class="ent-idx-card" href="${escHtml(localizedAppPath(x.path))}" data-ent-nav>${
          IMG(x.image) ? `<img src="${escHtml(IMG(x.image))}" alt="" loading="lazy" />` : ""}<div class="info"><div class="mn">${escHtml(x.name)}</div>${sub ? `<div class="sub">${escHtml(sub)}</div>` : ""}</div></a>`;
      }).join("");
      $("ent-idx-more").hidden = filtered.length <= shown;
      $("ent-idx-grid").querySelectorAll("a[data-ent-nav]").forEach((a) => {
        a.addEventListener("click", (e) => {
          if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
          e.preventDefault();
          nav(a.getAttribute("href"));
        });
      });
    };
    const renderFilters = () => {
      $("ent-idx-filters").innerHTML = sources.map((s) =>
        `<button type="button" class="bchip${activeSrc === s ? " sel" : ""}" data-src="${s}">${escHtml(tr(s === "all" ? "All" : ENTITY_SOURCE_LABEL[s]))}</button>`).join("");
      $("ent-idx-filters").querySelectorAll("button").forEach((b) => {
        b.onclick = () => { activeSrc = b.dataset.src; shown = 60; renderFilters(); renderGrid(); };
      });
    };
    $("ent-idx-search").addEventListener("input", (e) => { query = e.target.value; shown = 60; renderGrid(); });
    $("ent-idx-more").onclick = () => { shown += 60; renderGrid(); };
    renderFilters();
    renderGrid();
    actsEl?.querySelectorAll("a[data-ent-nav]").forEach((a) => {
      a.addEventListener("click", (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
        e.preventDefault();
        nav(a.getAttribute("href"));
      });
    });
    return;
  }

  const ent = routeSpec.entity
    ? ((await resolveEntity(routeSpec.kind, routeSpec.entity.id, false)) || routeSpec.entity)
    : null;
  if (!ent) return;
  const imgSrc = IMG(ent.image);
  if (imgEl) {
    imgEl.hidden = !imgSrc;
    if (imgSrc) imgEl.src = imgSrc;
  }
  if (nameEl) nameEl.textContent = ent.name;
  if (enEl) {
    const showEn = ent.name_en && ent.name_en !== ent.name;
    enEl.hidden = !showEn;
    enEl.textContent = showEn ? ent.name_en : "";
  }
  const kindWord = ent.kind === "mod" ? (ent.aura ? "Aura" : "Mod") : "Arcane";
  const srcWord = ENTITY_SOURCE_LABEL[ent.source] || "";
  if (tagsEl) {
    tagsEl.innerHTML = [
      `<span class="tag">${escHtml(tr(srcWord ? `${srcWord} ${kindWord}` : kindWord))}</span>`,
      ent.rarity ? `<span class="tag">${escHtml(tr(ent.rarity.charAt(0).toUpperCase() + ent.rarity.slice(1)))}</span>` : "",
      ent.polarity ? `<span class="tag">${polGlyph(ent.polarity)}${escHtml(polCap(ent.polarity))}</span>` : "",
      ent.exilus ? `<span class="tag">EXILUS</span>` : "",
    ].filter(Boolean).join("");
  }
  if (actsEl) {
    actsEl.innerHTML = `<a class="wact" href="${escHtml(localizedAppPath(ent.kind === "mod" ? "/mods" : "/arcanes"))}" data-ent-nav>${escHtml(tr(ent.kind === "mod" ? "All Mods" : "All Arcanes"))}</a>`;
    actsEl.querySelectorAll("a[data-ent-nav]").forEach((a) => {
      a.addEventListener("click", (e) => {
        if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
        e.preventDefault();
        nav(a.getAttribute("href"));
      });
    });
  }
  await renderEntityBody(bodyEl, ent, { mode: "page" });
}

// Wire drawer controls and document-level click delegation once at boot.
(function initEntityInspector() {
  $("ent-drawer-close")?.addEventListener("click", () => closeEntityDrawer(true));
  $("ent-backdrop")?.addEventListener("click", () => closeEntityDrawer(true));
  $("ent-drawer-open")?.addEventListener("click", (e) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    e.preventDefault();
    const href = e.currentTarget.getAttribute("href");
    closeEntityDrawer(false);
    if (href) nav(href);
  });
  document.addEventListener("keydown", (e) => {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === "Escape" && $("ent-drawer") && !$("ent-drawer").hidden) {
      closeEntityDrawer(true);
    }
  });
  document.addEventListener("click", (e) => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || e.button !== 0) return;
    const link = e.target.closest("a[data-entity-kind]");
    if (link) {
      e.preventDefault();
      e.stopPropagation();
      const kind = link.dataset.entityKind;
      const id = link.dataset.entityId;
      const rank = link.dataset.entityRank != null ? Number(link.dataset.entityRank) : null;
      // Navigating between sibling entities while already on the standalone
      // entity page uses normal history navigation so Back/Forward works.
      if (document.body.classList.contains("on-entity") && link.closest("#entity-page") && (kind === "mod" || kind === "arcane")) {
        nav(link.getAttribute("href"));
        return;
      }
      openEntityDrawer(kind, id, { rank });
      return;
    }
    const chip = e.target.closest("[data-entity]");
    if (chip) {
      const raw = chip.dataset.entity || "";
      const sep = raw.indexOf(":");
      if (sep > 0) {
        const prefix = raw.slice(0, sep);
        const id = raw.slice(sep + 1);
        const kind = prefix === "arc" ? "arcane" : prefix;
        if (kind === "mod" || kind === "arcane") {
          e.preventDefault();
          e.stopPropagation();
          openEntityDrawer(kind, id);
        }
      }
    }
  }, true);
})();
