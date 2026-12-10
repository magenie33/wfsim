// ---- UTILITY › DROP TABLES & CRAFTING PLANNER (LAZY MODULE) ----------------
//
// Loaded on demand when `/utility/drops` opens (`27-utility.js`). Holds:
//  - Unified lookup across DE official drop tables, Export Plus recipes,
//    Clan Dojo / Syndicate / NPC shops, planet resources, and reverse Used-In.
//  - Multi-account game profiles (`wfsim-farm-profiles-v1`) keyed by DE
//    canonical `uniqueName`, ready for future desktop inventory sync.
//  - Pure Net BOM solver deducting owned components/resources and ranking
//    overlapping farm spots under the active profile's booster modifiers.

const DROPS_PAGE_SIZE = 10;
const DROPS_ROW_LIMIT = 8;
const PROFILES_KEY = "wfsim-farm-profiles-v1";

const KINDS = [
  ["all", "All"], ["5", "Weapon"], ["6", "Warframe"], ["0", "Mod"],
  ["1", "Relic"], ["2", "Resource"], ["3", "Prime / Blueprint"],
  ["4", "Arcane"], ["7", "Companion"],
];
const KIND_NAMES = [
  "Mod", "Relic", "Resource", "Prime / Blueprint", "Arcane",
  "Weapon", "Warframe", "Companion", "Item",
];
const SRC_NAMES = [
  "Mission", "Bounty", "Quest / Key", "Activity",
  "Enemy", "Enemy", "Enemy", "Enemy", "Enemy",
];
const SHOP_NAMES = ["Clan Dojo", "Syndicate", "Vendor", "Market"];
const RARITY_NAMES = ["Common", "Uncommon", "Rare"];
const EXAMPLES = ["Torid", "Wisp Prime", "Caustic Trigger", "Galvanized Chamber", "Argon Crystal", "Orokin Cell"];
const MODIFIER_DEFS = [
  ["res_booster", "Resource Booster ×2"],
  ["res_chance", "Resource Drop Chance ×2"],
  ["mod_chance", "Mod Drop Chance ×2"],
  ["steel_path", "Steel Path"],
  ["loot_frame", "Loot Abilities"],
];

function defaultProfile(id, name) {
  return {
    id,
    name,
    source: "manual",
    inventory: {},
    goals: [],
    modifiers: {
      res_booster: false,
      res_chance: false,
      mod_chance: false,
      steel_path: false,
      loot_frame: false,
    },
    updated_at_ms: Date.now(),
  };
}

function loadStore(defaultName) {
  try {
    const raw = JSON.parse(localStorage.getItem(PROFILES_KEY));
    if (raw && raw.version === 1 && raw.profiles && Object.keys(raw.profiles).length) {
      if (!raw.profiles[raw.activeProfileId]) raw.activeProfileId = Object.keys(raw.profiles)[0];
      return raw;
    }
  } catch (_) { /* fresh browser */ }
  const first = defaultProfile("p_main", defaultName);
  return { version: 1, activeProfileId: first.id, profiles: { [first.id]: first } };
}

function saveStore(store) {
  try { localStorage.setItem(PROFILES_KEY, JSON.stringify(store)); } catch (_) { /* ignore */ }
}

function formatDuration(sec) {
  if (!sec || sec <= 0) return "";
  const h = Math.round(sec / 3600);
  if (h >= 24 && h % 24 === 0) return `${h / 24}d`;
  if (h >= 1) return `${h}h`;
  return `${Math.max(1, Math.round(sec / 60))}m`;
}

function effectiveDropChance(eff, stype, bmask, mods) {
  if (!mods) return eff;
  const isEnemy = stype >= 4;
  if (!isEnemy) return eff;
  let mult = 1;
  if ((bmask & 16) && (stype === 4 || stype === 6 || stype === 7)) {
    if (mods.mod_chance) mult *= 2;
    if (mods.steel_path) mult *= 2;
  } else if ((bmask & 4) && stype === 6) {
    if (mods.res_chance) mult *= 2;
    if (mods.steel_path) mult *= 2;
  }
  return Math.min(100, Number((eff * mult).toFixed(2)));
}

/// Pure Net BOM solver: recursively unfolds `profile.goals`, deducts
/// `profile.inventory[uid]` at EVERY layer (so owned crafted parts skip their
/// sub-ingredients), and computes deficits, ready-to-craft components, and
/// overlapping farm spots.
function solvePlan(data, profile) {
  const stock = { ...(profile.inventory || {}) };
  const remaining = (uid) => Math.max(0, Number(stock[uid]) || 0);
  const consume = (uid, need) => {
    const have = remaining(uid);
    const used = Math.min(have, need);
    stock[uid] = have - used;
    return need - used;
  };

  const deficit = new Map();       // itemIdx -> net missing qty
  const totalNeed = new Map();     // itemIdx -> gross qty touched by goals
  const craftSteps = new Map();    // itemIdx -> qty to craft
  const involved = new Set();      // every itemIdx touched (for quick stock edit)
  let totalCredits = 0;

  function unfold(itemIdx, qty, visiting) {
    if (qty <= 0 || visiting.has(itemIdx)) return;
    const it = data.items[itemIdx];
    if (!it) return;
    const uid = it[8];
    involved.add(itemIdx);
    totalNeed.set(itemIdx, (totalNeed.get(itemIdx) || 0) + qty);
    const short = consume(uid, qty);
    if (short <= 0) return;

    const recipe = it[9];
    if (recipe && recipe[3] && recipe[3].length) {
      craftSteps.set(itemIdx, (craftSteps.get(itemIdx) || 0) + short);
      totalCredits += (recipe[1] || 0) * short;
      const nextVisit = new Set(visiting);
      nextVisit.add(itemIdx);
      const bpIdx = recipe[0];
      if (bpIdx >= 0) {
        const bpIt = data.items[bpIdx];
        if (bpIt) {
          involved.add(bpIdx);
          totalNeed.set(bpIdx, (totalNeed.get(bpIdx) || 0) + short);
          const bpShort = consume(bpIt[8], short);
          if (bpShort > 0) deficit.set(bpIdx, (deficit.get(bpIdx) || 0) + bpShort);
        }
      }
      for (const [ingIdx, perUnit] of recipe[3]) {
        unfold(ingIdx, perUnit * short, nextVisit);
      }
    } else {
      deficit.set(itemIdx, (deficit.get(itemIdx) || 0) + short);
    }
  }

  for (const g of profile.goals || []) {
    const idx = data.uidToIdx.get(g.id);
    if (idx === undefined) continue;
    unfold(idx, Math.max(1, Number(g.qty) || 1), new Set());
  }

  // Determine which craftable items have ALL their ingredients & blueprint already satisfied
  const readyToCraft = [];
  for (const [prodIdx, cQty] of craftSteps) {
    const it = data.items[prodIdx];
    const recipe = it[9];
    const bpOk = recipe[0] < 0 || !deficit.has(recipe[0]);
    const ingOk = recipe[3].every(([ingIdx]) => !deficit.has(ingIdx) && !craftSteps.has(ingIdx));
    if (bpOk && ingOk) readyToCraft.push([prodIdx, cQty]);
  }

  // Categorize deficits: shops, relics, drops/planets
  const shopDeficits = [];
  const relicDeficits = [];
  const farmDeficits = [];
  for (const [idx, miss] of deficit) {
    const it = data.items[idx];
    const drops = it[3] || [];
    const rrefs = it[4] || [];
    const shops = it[10] || [];
    const planets = it[11] || [];
    if (shops.length && !drops.length && !rrefs.length && !planets.length) {
      shopDeficits.push([idx, miss]);
    } else if (rrefs.length && !drops.length) {
      relicDeficits.push([idx, miss]);
    } else {
      farmDeficits.push([idx, miss]);
    }
  }

  // Overlap finder: score drop sources & planets that cover multiple deficits
  const spotMap = new Map(); // spotKey -> { labelNames, stype, items: [{idx, eff, stage}] }
  for (const [idx, miss] of deficit) {
    const it = data.items[idx];
    const bmask = it[7] || 0;
    const seenForItem = new Set();
    for (const dr of (it[3] || []).slice(0, 25)) {
      const [sidx, stage, eff] = dr;
      const [stype, snames] = data.sources[sidx];
      const key = `s:${sidx}`;
      if (seenForItem.has(key)) continue;
      seenForItem.add(key);
      const effBoost = effectiveDropChance(eff, stype, bmask, profile.modifiers);
      if (!spotMap.has(key)) spotMap.set(key, { stype, names: snames, items: [] });
      spotMap.get(key).items.push({ idx, miss, eff: effBoost, stage });
    }
    for (const [pnames, rc] of (it[11] || [])) {
      const key = `p:${pnames[0]}`;
      if (seenForItem.has(key)) continue;
      seenForItem.add(key);
      if (!spotMap.has(key)) spotMap.set(key, { stype: -1, names: pnames, items: [] });
      spotMap.get(key).items.push({ idx, miss, eff: rc === 0 ? 30 : rc === 1 ? 15 : 5, stage: RARITY_NAMES[rc] || "" });
    }
  }
  const overlaps = [...spotMap.values()]
    .filter((s) => s.items.length >= 2 || deficit.size === 1)
    .sort((a, b) => b.items.length - a.items.length
      || b.items.reduce((acc, x) => acc + x.eff, 0) - a.items.reduce((acc, x) => acc + x.eff, 0))
    .slice(0, 8);

  return {
    deficit, totalNeed, craftSteps, involved, totalCredits,
    readyToCraft, shopDeficits, relicDeficits, farmDeficits, overlaps,
  };
}

export function mountDropsPlanner(ctx) {
  const {
    $, tr, trF, escHtml, dictionaryKey, worldOf, worldName,
    fissureListName, utilityLeft, onTyped, presetToast, filterChip,
    timeoutSignal, LANG, LIVE_ORIGIN, DROPS_URL,
  } = ctx;

  const host = $("utility-drops");
  const modeBar = $("drops-mode-bar");
  const lookupPane = $("drops-lookup-pane");
  const plannerPane = $("drops-planner-pane");
  const input = $("drops-search"), filters = $("drops-filters");
  const status = $("drops-status"), results = $("drops-results");
  const more = $("drops-more"), retry = $("drops-retry");

  let data = null, langIdx = 0, mode = "lookup", kindFilter = "all";
  let openItem = undefined, matches = [], shown = DROPS_PAGE_SIZE;
  let profileAction = null; // null | "new" | "rename"
  let plannerSearchText = "";
  const expanded = new Set();

  const store = loadStore(tr("Main Account"));
  const activeProfile = () => store.profiles[store.activeProfileId];
  const persist = () => {
    activeProfile().updated_at_ms = Date.now();
    saveStore(store);
  };

  const pickName = (names) => (names && ((langIdx > 0 && names[langIdx]) || names[0])) || "";
  const pctStr = (v) => `${Number(Number(v).toFixed(2))}%`;
  const rarityClass = (intact) => intact <= 4 ? "rare" : intact <= 15 ? "uncommon" : "common";
  const ownedOf = (uid) => Math.max(0, Number(activeProfile().inventory[uid]) || 0);

  function setOwned(uid, val) {
    const n = Math.max(0, Math.floor(Number(val) || 0));
    const inv = activeProfile().inventory;
    if (n > 0) inv[uid] = n;
    else delete inv[uid];
    persist();
  }

  function addGoal(uid, delta = 1) {
    const p = activeProfile();
    const hit = p.goals.find((g) => g.id === uid);
    if (hit) hit.qty = Math.max(1, (Number(hit.qty) || 1) + delta);
    else p.goals.push({ id: uid, qty: Math.max(1, delta) });
    persist();
    renderModeBar();
  }

  function setGoalQty(uid, qty) {
    const p = activeProfile();
    const n = Math.floor(Number(qty) || 0);
    if (n <= 0) p.goals = p.goals.filter((g) => g.id !== uid);
    else {
      const hit = p.goals.find((g) => g.id === uid);
      if (hit) hit.qty = n;
      else p.goals.push({ id: uid, qty: n });
    }
    persist();
    renderModeBar();
  }

  function openFissuresForEra(eraCode) {
    if (!data || eraCode < 0 || !data.eras[eraCode]) return [];
    const tier = data.eras[eraCode];
    return (worldOf("fissure") || []).filter((f) => f.attributes?.tier === tier);
  }

  function renderModeBar() {
    if (!modeBar) return;
    const p = activeProfile();
    const goalCount = p.goals.length;
    const profileOpts = Object.values(store.profiles).map((pr) =>
      `<option value="${escHtml(pr.id)}"${pr.id === p.id ? " selected" : ""}>${escHtml(pr.name)}</option>`).join("");
    let actionHtml = "";
    if (profileAction === "new" || profileAction === "rename") {
      const initVal = profileAction === "rename" ? p.name : "";
      const ph = profileAction === "new" ? tr("Account name (e.g. Alt)") : tr("New account name");
      actionHtml = `<form class="drops-prof-form" data-prof-form>
        <input type="text" class="drops-prof-input" maxlength="40" value="${escHtml(initVal)}" placeholder="${escHtml(ph)}" required />
        <button type="submit" class="ghost-btn small">${escHtml(tr("Save"))}</button>
        <button type="button" class="ghost-btn small" data-prof-cancel>${escHtml(tr("Cancel"))}</button>
      </form>`;
    } else {
      const canDel = Object.keys(store.profiles).length > 1;
      actionHtml = `<div class="drops-prof-ctrl">
        <label class="drops-muted" for="drops-profile-select">${escHtml(tr("Game Account"))}</label>
        <select id="drops-profile-select" class="drops-prof-select">${profileOpts}</select>
        <button type="button" class="ghost-btn small" data-prof-act="new">+ ${escHtml(tr("Account"))}</button>
        <button type="button" class="ghost-btn small" data-prof-act="rename">${escHtml(tr("Rename"))}</button>
        ${canDel ? `<button type="button" class="ghost-btn small" data-prof-act="delete">${escHtml(tr("Delete"))}</button>` : ""}
      </div>`;
    }
    modeBar.innerHTML = `<div class="drops-mode-tabs">
      ${filterChip(tr("Lookup"), mode === "lookup", 'data-dmode="lookup"')}
      ${filterChip(tr("Farm Planner"), mode === "planner", 'data-dmode="planner"', goalCount || undefined)}
    </div>${actionHtml}`;
    lookupPane.hidden = mode !== "lookup";
    plannerPane.hidden = mode !== "planner";
  }

  function renderFilters() {
    filters.innerHTML = `<div class="slotf-row">${KINDS.map(([k, label]) =>
      filterChip(tr(label), kindFilter === k, `data-dkind="${k}"`)).join("")}</div>`;
  }

  function clearItemParam() {
    const url = new URL(location.href);
    if (url.searchParams.has("item")) {
      url.searchParams.delete("item");
      history.replaceState(history.state, "", url);
      openItem = data ? null : undefined;
    }
  }

  function openBySlug(slug) {
    mode = "lookup";
    renderModeBar();
    const url = new URL(location.href);
    url.searchParams.set("item", slug);
    history.pushState({}, "", url);
    openItem = undefined;
    syncRoute();
  }

  function renderBoosters(mask, hasRelics) {
    if (!mask) return "";
    const pills = [];
    if (mask & 1) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Resource Booster ×2"))}</span>`);
    if (mask & 2) pills.push(`<span class="drops-boost no">✕ ${escHtml(tr("No Resource Booster"))}</span>`);
    if (mask & 4) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Resource Drop Chance (Steel Path ×4)"))}</span>`);
    if (mask & 8) pills.push(`<span class="drops-boost no">✕ ${escHtml(tr("No Resource Drop Chance"))}</span>`);
    if (mask & 16) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Mod Drop Chance (Steel Path ×4)"))}</span>`);
    if (mask & 32) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Loot Abilities (Nekros / Khora)"))}</span>`);
    if (mask & 64) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Credit Booster ×2"))}</span>`);
    if (mask & 128) {
      const msg = hasRelics ? "Relic refinement only (no drop boosters)" : "Mission/reward table only (no drop boosters)";
      pills.push(`<span class="drops-boost no">✕ ${escHtml(tr(msg))}</span>`);
    }
    if (!pills.length) return "";
    const note = (mask & 127)
      ? `<span class="drops-boost-note">${escHtml(tr("Pickups and regular enemy drops only; mission rewards and bosses excluded."))}</span>` : "";
    return `<div class="drops-boosters">${pills.join("")}${note}</div>`;
  }

  function renderFissureStrip(eraCode) {
    const tier = data.eras[eraCode];
    const open = openFissuresForEra(eraCode);
    if (!tier || !open.length) return "";
    const now = Date.now();
    const rows = open.slice(0, 3).map((f) => `<a class="drops-fissure-pill" href="/utility/fissures?tier=${tier}">
      <span>${escHtml(worldName(f.names.tier, tier))} · ${escHtml(worldName(f.names.mission, f.attributes.mission))}</span>
      <span class="drops-muted">${escHtml(worldName(f.names.node, f.attributes.node))}${f.attributes.list !== "normal" ? ` · ${escHtml(fissureListName(f.attributes.list))}` : ""}</span>
      <span class="drops-time" data-ends="${f.ends_at_ms}">${utilityLeft(f.ends_at_ms - now)}</span>
    </a>`).join("");
    const extra = open.length > 3 ? `<a class="drops-more-link" href="/utility/fissures?tier=${tier}">${escHtml(trF("All {n} open fissures", { n: open.length }))}</a>` : "";
    return `<div class="drops-sub"><h3 class="drops-sub-h">${escHtml(tr("Open Void Fissures"))}</h3><div class="drops-fissures">${rows}${extra}</div></div>`;
  }

  function computeGrossBom(itemIdx) {
    const totals = new Map();
    const walk = (idx, mult, seen) => {
      if (seen.has(idx)) return;
      const it = data.items[idx];
      const rec = it && it[9];
      if (!rec || !rec[3] || !rec[3].length) {
        totals.set(idx, (totals.get(idx) || 0) + mult);
        return;
      }
      const next = new Set(seen);
      next.add(idx);
      for (const [ingIdx, cnt] of rec[3]) walk(ingIdx, mult * cnt, next);
    };
    walk(itemIdx, 1, new Set());
    return [...totals.entries()].sort((a, b) => b[1] - a[1]);
  }

  function renderCard(item) {
    const [slug, kind, names, drops, rrefs, locs, selfRelicIdx, bmask, uid, recipe, shops, planets, usedIn] = item;
    const primary = pickName(names);
    const enSub = langIdx > 0 && names[0] && names[0] !== primary ? `<span class="drops-en">${escHtml(names[0])}</span>` : "";
    const badges = [`<span class="dictionary-kind">${escHtml(tr(KIND_NAMES[kind] || "Item"))}</span>`];
    const mods = activeProfile().modifiers;
    const owned = ownedOf(uid);
    const inGoal = activeProfile().goals.find((g) => g.id === uid);

    let relicHtml = "", fissureStripHtml = "";
    if (typeof selfRelicIdx === "number" && selfRelicIdx >= 0) {
      const rel = data.relics[selfRelicIdx];
      const active = rel[2] === 1;
      badges.push(`<span class="drops-badge ${active ? "active" : "vaulted"}">${escHtml(tr(active ? "Unvaulted" : "Vaulted"))}</span>`);
      fissureStripHtml = renderFissureStrip(rel[1]);
      const rewardRows = rel[3].map(([rewIdx, p0, , , p3]) => {
        const rew = data.items[rewIdx];
        return `<li class="drops-row">
          <button type="button" class="drops-jump" data-drops-jump="${rew[0]}">
            <span class="drops-dot ${rarityClass(p0)}" aria-hidden="true"></span>
            <span>${escHtml(pickName(rew[2]))}</span>
          </button>
          <span class="drops-pct">${pctStr(p0)} → ${pctStr(p3)}</span>
        </li>`;
      }).join("");
      relicHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Relic Rewards"))}</h3><span class="drops-muted">${escHtml(tr("Intact → Radiant"))}</span></div>
        <ul class="drops-list">${rewardRows}</ul>
      </div>`;
    }

    if (kind === 5 && usedIn && usedIn.length) {
      badges.push(`<span class="drops-badge warn">${escHtml(tr("Crafting Prerequisite"))}</span>`);
    }

    const locText = locs && ((langIdx > 0 && locs[langIdx]) || locs[0]);
    const planetPills = (planets || []).map(([pnames, rc]) =>
      `<span class="drops-planet-pill">${escHtml(pickName(pnames))} <span class="drops-muted">${escHtml(tr(RARITY_NAMES[rc] || "Common"))}</span></span>`).join("");
    const locHtml = (locText || planetPills)
      ? `<div class="drops-loc">${locText ? `<div><strong>${escHtml(tr("Location"))}</strong>: ${escHtml(locText)}</div>` : ""}${planetPills ? `<div class="drops-planets">${planetPills}</div>` : ""}</div>` : "";
    const boostHtml = renderBoosters(bmask || 0, (rrefs || []).length > 0 && !(drops || []).length && !(shops || []).length);

    let recipeHtml = "";
    if (recipe && recipe[3] && recipe[3].length) {
      const [bpIdx, bprice, btime, ings, ducats] = recipe;
      const meta = [];
      if (bprice > 0) meta.push(`${bprice.toLocaleString()} ${tr("Credits")}`);
      if (btime > 0) meta.push(formatDuration(btime));
      if (ducats > 0) meta.push(`${ducats} ${tr("Ducats")}`);
      const bpRow = bpIdx >= 0 && data.items[bpIdx]
        ? `<li class="drops-row">
            <span class="drops-src-main">
              <span class="drops-stype">${escHtml(tr("Blueprint"))}</span>
              <button type="button" class="drops-jump" data-drops-jump="${data.items[bpIdx][0]}">${escHtml(pickName(data.items[bpIdx][2]))}</button>
            </span>
            <span class="drops-muted">${escHtml(trF("Have {n}", { n: ownedOf(data.items[bpIdx][8]) }))}</span>
          </li>` : "";
      const ingRows = ings.map(([ingIdx, cnt]) => {
        const ing = data.items[ingIdx];
        if (!ing) return "";
        const have = ownedOf(ing[8]);
        const subTag = ing[9] ? ` <span class="drops-muted">· ${escHtml(tr("Craftable"))}</span>` : "";
        return `<li class="drops-row">
          <span class="drops-src-main">
            <button type="button" class="drops-jump" data-drops-jump="${ing[0]}">${escHtml(pickName(ing[2]))}</button>${subTag}
          </span>
          <span class="drops-pct${have >= cnt ? " ok" : ""}">${have.toLocaleString()} / ${cnt.toLocaleString()}</span>
        </li>`;
      }).join("");
      const hasSubRecipes = ings.some(([ingIdx]) => data.items[ingIdx]?.[9]);
      let bomHtml = "";
      if (hasSubRecipes) {
        const bom = computeGrossBom(data.uidToIdx.get(uid));
        const bomPills = bom.map(([bIdx, cnt]) => {
          const bit = data.items[bIdx];
          return `<button type="button" class="drops-bom-chip" data-drops-jump="${bit[0]}">${escHtml(pickName(bit[2]))} ×${cnt.toLocaleString()}</button>`;
        }).join("");
        bomHtml = `<div class="drops-bom"><span class="drops-muted">${escHtml(tr("Total base materials"))}:</span> ${bomPills}</div>`;
      }
      recipeHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Crafting Recipe"))}</h3><span class="drops-muted">${escHtml(meta.join(" · "))}</span></div>
        <ul class="drops-list">${bpRow}${ingRows}</ul>${bomHtml}
      </div>`;
    }

    let shopsHtml = "";
    if (shops && shops.length) {
      const sRows = shops.map(([stype, snames, cost]) => `<li class="drops-row">
        <span class="drops-src-main">
          <span class="drops-stype">${escHtml(tr(SHOP_NAMES[stype] || "Vendor"))}</span>
          <span class="drops-sname">${escHtml(pickName(snames))}</span>
        </span>
        <span class="drops-pct">${escHtml(cost)}</span>
      </li>`).join("");
      shopsHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Shops, Syndicates & Dojo"))}</h3></div>
        <ul class="drops-list">${sRows}</ul>
      </div>`;
    }

    let fromRelicsHtml = "";
    if (rrefs && rrefs.length) {
      const showAll = expanded.has(`r:${slug}`);
      const shownRefs = showAll ? rrefs : rrefs.slice(0, DROPS_ROW_LIMIT);
      const rows = shownRefs.map(([ridx, p0, , , p3]) => {
        const rel = data.relics[ridx];
        const rSlug = data.relicSlug.get(ridx);
        const active = rel[2] === 1;
        const openCount = active ? openFissuresForEra(rel[1]).length : 0;
        const tier = data.eras[rel[1]];
        const fBadge = openCount && tier
          ? `<a class="drops-fissure-tag" href="/utility/fissures?tier=${tier}">${escHtml(trF("{n} open", { n: openCount }))}</a>` : "";
        return `<li class="drops-row">
          <span class="drops-src-main">
            <span class="drops-dot ${rarityClass(p0)}" aria-hidden="true"></span>
            <button type="button" class="drops-jump" data-drops-jump="${rSlug}">${escHtml(pickName(rel[0]))}</button>
            <span class="drops-badge ${active ? "active" : "vaulted"}">${escHtml(tr(active ? "Unvaulted" : "Vaulted"))}</span>
            ${fBadge}
          </span>
          <span class="drops-pct">${pctStr(p0)} → ${pctStr(p3)}</span>
        </li>`;
      }).join("");
      const expBtn = !showAll && rrefs.length > DROPS_ROW_LIMIT
        ? `<button type="button" class="ghost-btn small drops-expand" data-drops-expand="r:${slug}">${escHtml(trF("Show all {n}", { n: rrefs.length }))}</button>` : "";
      fromRelicsHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Relics"))} (${rrefs.length})</h3><span class="drops-muted">${escHtml(tr("Intact → Radiant"))}</span></div>
        <ul class="drops-list">${rows}</ul>${expBtn}
      </div>`;
    }

    let dropsHtml = "";
    if (drops && drops.length) {
      const showAll = expanded.has(`d:${slug}`);
      const shownDrops = showAll ? drops : drops.slice(0, DROPS_ROW_LIMIT);
      const rows = shownDrops.map(([sidx, stage, eff, base, qty]) => {
        const [stype, snames] = data.sources[sidx];
        const effNow = effectiveDropChance(eff, stype, bmask || 0, mods);
        const tags = [];
        if (stage) tags.push(stage.length === 1 ? trF("Rot {r}", { r: stage }) : stage);
        if (qty) tags.push(/^\d/.test(qty) ? `×${qty}` : tr(qty));
        const tagHtml = tags.length ? ` <span class="drops-muted">· ${escHtml(tags.join(" · "))}</span>` : "";
        const baseHint = base && base !== eff ? ` title="${escHtml(trF("Drop chance {b}%", { b: pctStr(base) }))}"` : "";
        const pctLabel = effNow !== eff ? `${pctStr(effNow)} <span class="drops-muted">(${pctStr(eff)})</span>` : pctStr(eff);
        return `<li class="drops-row">
          <span class="drops-src-main">
            <span class="drops-stype">${escHtml(tr(SRC_NAMES[stype] || "Mission"))}</span>
            <span class="drops-sname">${escHtml(pickName(snames))}${tagHtml}</span>
          </span>
          <span class="drops-pct"${baseHint}>${pctLabel}</span>
        </li>`;
      }).join("");
      const expBtn = !showAll && drops.length > DROPS_ROW_LIMIT
        ? `<button type="button" class="ghost-btn small drops-expand" data-drops-expand="d:${slug}">${escHtml(trF("Show all {n}", { n: drops.length }))}</button>` : "";
      const heading = typeof selfRelicIdx === "number" && selfRelicIdx >= 0 ? tr("Where to Farm This Relic") : tr("Drop Sources");
      dropsHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(heading)} (${drops.length})</h3><span class="drops-muted">${escHtml(tr("Drop chance"))}</span></div>
        <ul class="drops-list">${rows}</ul>${expBtn}
      </div>`;
    }

    let usedInHtml = "";
    if (usedIn && usedIn.length) {
      const showAll = expanded.has(`u:${slug}`);
      const list = showAll ? usedIn : usedIn.slice(0, DROPS_ROW_LIMIT);
      const chips = list.map(([pIdx, cnt]) => {
        const pit = data.items[pIdx];
        return pit ? `<button type="button" class="drops-bom-chip" data-drops-jump="${pit[0]}">${escHtml(pickName(pit[2]))}${cnt > 1 ? ` ×${cnt}` : ""}</button>` : "";
      }).join("");
      const expBtn = !showAll && usedIn.length > DROPS_ROW_LIMIT
        ? `<button type="button" class="ghost-btn small drops-expand" data-drops-expand="u:${slug}">${escHtml(trF("Show all {n}", { n: usedIn.length }))}</button>` : "";
      usedInHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Used in Crafting"))} (${usedIn.length})</h3></div>
        <div class="drops-bom">${chips}</div>${expBtn}
      </div>`;
    }

    const noneHtml = !locHtml && !recipeHtml && !shopsHtml && !relicHtml && !fromRelicsHtml && !dropsHtml && !usedInHtml
      ? `<p class="drops-muted">${escHtml(tr("No active drop table entry."))}</p>` : "";

    return `<li class="dictionary-card drops-card" data-drops-item="${slug}">
      <div class="dictionary-card-head">
        <div>
          <div class="drops-badges">${badges.join("")}</div>
          <h2>${escHtml(primary)}${enSub}</h2>
        </div>
        <div class="drops-card-actions">
          <label class="drops-owned-box" title="${escHtml(tr("Amount owned in active account"))}">
            <span>${escHtml(tr("Owned"))}</span>
            <input type="number" min="0" step="1" value="${owned}" data-drops-owned="${escHtml(uid)}" />
          </label>
          <button type="button" class="ghost-btn small${inGoal ? " active" : ""}" data-drops-add-goal="${escHtml(uid)}">${
            escHtml(inGoal ? trF("In Plan ({n})", { n: inGoal.qty }) : tr("+ Add to Plan"))}</button>
          <button type="button" class="ghost-btn small" data-drops-share="${slug}">${escHtml(tr("copy link"))}</button>
        </div>
      </div>
      <input class="dictionary-share-link" type="url" readonly hidden aria-label="${escHtml(tr("copy link"))}" />
      ${locHtml}${boostHtml}${fissureStripHtml}${recipeHtml}${shopsHtml}${relicHtml}${fromRelicsHtml}${dropsHtml}${usedInHtml}${noneHtml}
    </li>`;
  }

  function searchItems(queryText, pool) {
    const key = dictionaryKey(queryText);
    if (!key) return [];
    const compact = /\p{Script=Han}/u.test(key);
    const needle = compact ? key.replaceAll(" ", "") : key;
    const exact = [], prefix = [], contains = [];
    for (const it of pool) {
      const keys = data.itemKeys.get(it[0]);
      let rank = 3;
      for (const k of keys) {
        const s = compact ? k.replaceAll(" ", "") : k;
        if (s === needle) { rank = 0; break; }
        if (s.startsWith(needle)) rank = Math.min(rank, 1);
        else if (s.includes(needle)) rank = Math.min(rank, 2);
      }
      if (rank === 0) exact.push(it);
      else if (rank === 1) prefix.push(it);
      else if (rank === 2) contains.push(it);
    }
    return [...exact, ...prefix, ...contains];
  }

  function renderExamples() {
    const chips = EXAMPLES.map((en) => data.byEn.get(en.toLowerCase())).filter(Boolean).map((it) =>
      `<button type="button" class="ghost-btn small" data-drops-jump="${it[0]}">${escHtml(pickName(it[2]))}</button>`).join("");
    results.innerHTML = `<li class="drops-empty">
      <p>${escHtml(tr("Search any Weapon, Warframe, Mod, Relic, Resource, or Arcane to see its crafting recipe, shops, drops, and booster rules."))}</p>
      <div class="drops-examples">${chips}</div>
    </li>`;
    more.hidden = true;
  }

  function renderLookupResults() {
    if (!matches.length && !dictionaryKey(input.value) && kindFilter === "all" && openItem == null) {
      renderExamples();
      return;
    }
    results.innerHTML = matches.slice(0, shown).map(renderCard).join("");
    more.hidden = matches.length <= shown;
  }

  function searchLookup() {
    if (!data) return;
    const key = dictionaryKey(input.value);
    const kindCode = kindFilter === "all" ? null : Number(kindFilter);
    if (!key && kindCode === null) {
      matches = [];
      status.textContent = trF("{n} items · {r} relics", { n: data.items.length, r: data.relics.length });
      renderLookupResults();
      return;
    }
    const pool = kindCode === null ? data.items : data.items.filter((it) => it[1] === kindCode);
    if (!key) {
      matches = pool;
      shown = DROPS_PAGE_SIZE;
      status.textContent = trF("{n} items", { n: matches.length });
      renderLookupResults();
      return;
    }
    matches = searchItems(input.value, pool);
    shown = DROPS_PAGE_SIZE;
    status.textContent = matches.length ? trF("{n} drop entries", { n: matches.length }) : tr("No matching items.");
    renderLookupResults();
  }

  function renderPlanner() {
    if (!data || !plannerPane) return;
    const p = activeProfile();
    const solved = solvePlan(data, p);

    const modChips = MODIFIER_DEFS.map(([k, label]) =>
      filterChip(tr(label), !!p.modifiers[k], `data-pmod="${k}"`)).join("");

    const quickHits = plannerSearchText ? searchItems(plannerSearchText, data.items).slice(0, 6) : [];
    const quickSuggestHtml = quickHits.length
      ? `<ul class="drops-suggest">${quickHits.map((it) => `<li>
          <button type="button" class="drops-suggest-btn" data-plan-pick="${escHtml(it[8])}">
            <span>${escHtml(pickName(it[2]))} <span class="drops-muted">${escHtml(tr(KIND_NAMES[it[1]] || "Item"))}</span></span>
            <span class="drops-muted">+ ${escHtml(tr("Add"))}</span>
          </button></li>`).join("")}</ul>` : "";

    const goalsHtml = p.goals.length
      ? `<ul class="drops-list">${p.goals.map((g) => {
          const idx = data.uidToIdx.get(g.id);
          const it = idx !== undefined ? data.items[idx] : null;
          if (!it) return "";
          const have = ownedOf(g.id);
          return `<li class="drops-row drops-goal-row">
            <span class="drops-src-main">
              <span class="drops-stype">${escHtml(tr(KIND_NAMES[it[1]] || "Item"))}</span>
              <button type="button" class="drops-jump" data-drops-jump="${it[0]}">${escHtml(pickName(it[2]))}</button>
            </span>
            <span class="drops-goal-ctrls">
              <label class="drops-owned-box"><span>${escHtml(tr("Target"))}</span>
                <input type="number" min="1" step="1" value="${g.qty}" data-goal-qty="${escHtml(g.id)}" /></label>
              <label class="drops-owned-box"><span>${escHtml(tr("Owned"))}</span>
                <input type="number" min="0" step="1" value="${have}" data-drops-owned="${escHtml(g.id)}" /></label>
              <button type="button" class="ghost-btn small" data-goal-del="${escHtml(g.id)}" aria-label="${escHtml(tr("Remove"))}">×</button>
            </span>
          </li>`;
        }).join("")}</ul>`
      : `<p class="drops-muted">${escHtml(tr("No goals yet. Add any Weapon, Warframe, Mod, or Resource quantity above to plan your farm."))}</p>`;

    const readyHtml = solved.readyToCraft.length
      ? `<div class="dictionary-card drops-card">
          <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Ready to Craft Now"))} (${solved.readyToCraft.length})</h3></div>
          <ul class="drops-list">${solved.readyToCraft.map(([idx, qty]) => {
            const it = data.items[idx];
            return `<li class="drops-row">
              <button type="button" class="drops-jump" data-drops-jump="${it[0]}">${escHtml(pickName(it[2]))} ×${qty}</button>
              <span class="drops-badge active">${escHtml(tr("Ready"))}</span>
            </li>`;
          }).join("")}</ul>
        </div>` : "";

    const renderDeficitRow = ([idx, miss]) => {
      const it = data.items[idx];
      const have = ownedOf(it[8]);
      const need = solved.totalNeed.get(idx) || miss;
      const topShop = (it[10] || [])[0];
      const topRelic = (it[4] || [])[0];
      const topDrop = (it[3] || [])[0];
      let hint = "";
      if (topShop) {
        hint = `${pickName(topShop[1])}${topShop[2] ? ` · ${topShop[2]}` : ""}`;
      } else if (topRelic) {
        const rel = data.relics[topRelic[0]];
        const openN = rel[2] ? openFissuresForEra(rel[1]).length : 0;
        hint = `${pickName(rel[0])} (${tr(rel[2] ? "Unvaulted" : "Vaulted")}${openN ? ` · ${trF("{n} open", { n: openN })}` : ""})`;
      } else if ((it[11] || []).length) {
        hint = it[11].slice(0, 3).map(([pn]) => pickName(pn)).join(", ");
      } else if (topDrop) {
        const [st, sn] = data.sources[topDrop[0]];
        hint = `${pickName(sn)} (${pctStr(effectiveDropChance(topDrop[2], st, it[7] || 0, p.modifiers))})`;
      }
      return `<li class="drops-row drops-goal-row">
        <span class="drops-src-main">
          <button type="button" class="drops-jump" data-drops-jump="${it[0]}">${escHtml(pickName(it[2]))}</button>
          <span class="drops-muted">${escHtml(hint)}</span>
        </span>
        <span class="drops-goal-ctrls">
          <span class="drops-deficit-num">${escHtml(trF("Need {n}", { n: miss.toLocaleString() }))}</span>
          <label class="drops-owned-box"><span>${escHtml(tr("Owned"))}</span>
            <input type="number" min="0" step="1" value="${have}" data-drops-owned="${escHtml(it[8])}" title="${escHtml(trF("Total needed: {n}", { n: need.toLocaleString() }))}" /></label>
        </span>
      </li>`;
    };

    const deficitTotalCount = solved.deficit.size;
    const summaryLine = solved.totalCredits > 0
      ? `<span class="drops-muted">${escHtml(trF("Foundry credits: {n}", { n: solved.totalCredits.toLocaleString() }))}</span>` : "";

    let deficitPanels = "";
    if (p.goals.length) {
      if (!deficitTotalCount) {
        deficitPanels = `<div class="dictionary-card drops-card"><p class="drops-ok-msg">✓ ${escHtml(tr("All goals are covered by your current inventory!"))}</p></div>`;
      } else {
        const secBlock = (title, list) => list.length
          ? `<div class="drops-sub"><div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(title)} (${list.length})</h3></div><ul class="drops-list">${list.map(renderDeficitRow).join("")}</ul></div>` : "";
        deficitPanels = `<div class="dictionary-card drops-card">
          <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Net Deficit"))} (${deficitTotalCount})</h3>${summaryLine}</div>
          ${secBlock(tr("Shops, Syndicates & Dojo"), solved.shopDeficits)}
          ${secBlock(tr("Relics to Crack"), solved.relicDeficits)}
          ${secBlock(tr("Resources & Drops to Farm"), solved.farmDeficits)}
        </div>`;
      }
    }

    const overlapHtml = solved.overlaps.length
      ? `<div class="dictionary-card drops-card">
          <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Recommended Farm Spots"))}</h3><span class="drops-muted">${escHtml(tr("Covers multiple missing items"))}</span></div>
          <ul class="drops-list">${solved.overlaps.map((spot) => {
            const typeLabel = spot.stype < 0 ? tr("Planet") : tr(SRC_NAMES[spot.stype] || "Mission");
            const covered = spot.items.map((x) => `${pickName(data.items[x.idx][2])}${spot.stype >= 0 ? ` (${pctStr(x.eff)})` : ""}`).join(" · ");
            return `<li class="drops-row">
              <span class="drops-src-main">
                <span class="drops-stype">${escHtml(typeLabel)}</span>
                <span class="drops-sname"><strong>${escHtml(pickName(spot.names))}</strong> <span class="drops-muted">— ${escHtml(covered)}</span></span>
              </span>
              <span class="drops-badge active">${escHtml(trF("{n} items", { n: spot.items.length }))}</span>
            </li>`;
          }).join("")}</ul>
        </div>` : "";

    plannerPane.innerHTML = `<div class="dictionary-card drops-card">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Active Boosters & Mode"))}</h3></div>
        <div class="slotf-row">${modChips}</div>
        <div class="drops-sub">
          <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Goals"))} (${p.goals.length})</h3></div>
          <div class="drops-plan-add">
            <input id="drops-plan-search" type="search" maxlength="160" value="${escHtml(plannerSearchText)}" placeholder="${escHtml(tr("Add Weapon, Warframe, Mod, or Resource goal…"))}" autocomplete="off" spellcheck="false" />
            ${quickSuggestHtml}
          </div>
          ${goalsHtml}
        </div>
      </div>${readyHtml}${deficitPanels}${overlapHtml}`;

    const pSearch = $("drops-plan-search");
    if (pSearch) {
      onTyped(pSearch, () => {
        plannerSearchText = pSearch.value;
        const pos = pSearch.selectionStart;
        renderPlanner();
        const again = $("drops-plan-search");
        if (again) { again.focus(); again.setSelectionRange(pos, pos); }
      });
    }
  }

  function renderActiveView() {
    renderModeBar();
    if (!data) return;
    if (mode === "planner") renderPlanner();
    else renderLookupResults();
  }

  function syncRoute() {
    if (!data) return;
    const params = new URLSearchParams(location.search);
    if (params.get("view") === "planner") {
      mode = "planner";
      renderActiveView();
      return;
    }
    const wanted = params.get("item");
    if (wanted === openItem) {
      renderActiveView();
      return;
    }
    openItem = wanted;
    if (wanted === null) { searchLookup(); return; }
    const hit = data.bySlug.get(wanted) || data.byUid.get(wanted);
    input.value = hit ? pickName(hit[2]) : "";
    matches = hit ? [hit] : [];
    shown = DROPS_PAGE_SIZE;
    status.textContent = hit ? "" : tr("This drop entry could not be found.");
    renderActiveView();
  }

  async function load() {
    retry.hidden = true;
    status.textContent = tr("Loading…");
    renderModeBar();
    renderFilters();
    try {
      const response = await fetch(DROPS_URL, { signal: timeoutSignal(25000) });
      if (!response.ok) throw new Error("drops unavailable");
      const raw = await response.json();
      const bySlug = new Map(), byUid = new Map(), uidToIdx = new Map();
      const byEn = new Map(), itemKeys = new Map(), relicSlug = new Map();
      raw.items.forEach((it, idx) => {
        bySlug.set(it[0], it);
        if (it[8]) { byUid.set(it[8], it); uidToIdx.set(it[8], idx); }
        if (it[2][0]) byEn.set(it[2][0].toLowerCase(), it);
        const ks = new Set(it[2].filter(Boolean).map(dictionaryKey));
        ks.delete("");
        itemKeys.set(it[0], [...ks]);
        if (typeof it[6] === "number" && it[6] >= 0) relicSlug.set(it[6], it[0]);
      });
      data = { ...raw, bySlug, byUid, uidToIdx, byEn, itemKeys, relicSlug };
      langIdx = Math.max(0, raw.langs.indexOf(LANG));
      syncRoute();
    } catch (_) {
      status.textContent = tr("Drop tables could not be loaded.");
      retry.hidden = false;
    }
  }

  // Wire delegated events on host
  onTyped(input, () => { clearItemParam(); if (data) searchLookup(); });
  retry.onclick = load;
  more.onclick = () => { shown += DROPS_PAGE_SIZE; renderLookupResults(); };

  filters.onclick = (event) => {
    const btn = event.target.closest("[data-dkind]");
    if (!btn) return;
    kindFilter = btn.dataset.dkind;
    clearItemParam();
    renderFilters();
    searchLookup();
  };

  host.addEventListener("change", (event) => {
    const sel = event.target.closest("#drops-profile-select");
    if (sel && store.profiles[sel.value]) {
      store.activeProfileId = sel.value;
      saveStore(store);
      renderActiveView();
      return;
    }
    const ownedEl = event.target.closest("[data-drops-owned]");
    if (ownedEl) {
      setOwned(ownedEl.dataset.dropsOwned, ownedEl.value);
      if (mode === "planner") renderPlanner();
      else renderLookupResults();
      return;
    }
    const gQty = event.target.closest("[data-goal-qty]");
    if (gQty) {
      setGoalQty(gQty.dataset.goalQty, gQty.value);
      renderPlanner();
    }
  });

  host.addEventListener("submit", (event) => {
    const form = event.target.closest("[data-prof-form]");
    if (!form) return;
    event.preventDefault();
    const name = form.querySelector(".drops-prof-input")?.value.trim();
    if (!name) return;
    if (profileAction === "new") {
      const id = `p_${Date.now().toString(36)}`;
      store.profiles[id] = defaultProfile(id, name);
      store.activeProfileId = id;
    } else if (profileAction === "rename") {
      activeProfile().name = name;
    }
    profileAction = null;
    persist();
    renderActiveView();
  });

  host.addEventListener("click", async (event) => {
    const mbtn = event.target.closest("[data-dmode]");
    if (mbtn) {
      mode = mbtn.dataset.dmode;
      renderActiveView();
      return;
    }
    const pact = event.target.closest("[data-prof-act]");
    if (pact) {
      const act = pact.dataset.profAct;
      if (act === "delete") {
        const ids = Object.keys(store.profiles);
        if (ids.length > 1) {
          delete store.profiles[store.activeProfileId];
          store.activeProfileId = Object.keys(store.profiles)[0];
          saveStore(store);
          renderActiveView();
        }
      } else {
        profileAction = act;
        renderModeBar();
        modeBar.querySelector(".drops-prof-input")?.focus();
      }
      return;
    }
    if (event.target.closest("[data-prof-cancel]")) {
      profileAction = null;
      renderModeBar();
      return;
    }
    const pmod = event.target.closest("[data-pmod]");
    if (pmod) {
      const k = pmod.dataset.pmod;
      activeProfile().modifiers[k] = !activeProfile().modifiers[k];
      persist();
      renderPlanner();
      return;
    }
    const pick = event.target.closest("[data-plan-pick]");
    if (pick) {
      addGoal(pick.dataset.planPick, 1);
      plannerSearchText = "";
      renderPlanner();
      return;
    }
    const gdel = event.target.closest("[data-goal-del]");
    if (gdel) {
      setGoalQty(gdel.dataset.goalDel, 0);
      renderPlanner();
      return;
    }
    const addBtn = event.target.closest("[data-drops-add-goal]");
    if (addBtn) {
      addGoal(addBtn.dataset.dropsAddGoal, 1);
      presetToast(tr("Added to Farm Planner"));
      renderLookupResults();
      return;
    }
    const exp = event.target.closest("[data-drops-expand]");
    if (exp) {
      expanded.add(exp.dataset.dropsExpand);
      renderLookupResults();
      return;
    }
    const jump = event.target.closest("[data-drops-jump]");
    if (jump) {
      openBySlug(jump.dataset.dropsJump);
      return;
    }
    const share = event.target.closest("[data-drops-share]");
    if (share) {
      const origin = window.__WFSIM_DESKTOP__ || location.hostname === "wfsim.localhost" ? LIVE_ORIGIN : location.origin;
      const url = new URL("/utility/drops", origin);
      url.searchParams.set("item", share.dataset.dropsShare);
      try {
        await navigator.clipboard.writeText(url.href);
        presetToast(tr("link copied"));
      } catch (_) {
        const link = share.closest("li").querySelector(".dictionary-share-link");
        link.value = url.href;
        link.hidden = false;
        link.select();
        presetToast(tr("Copy the selected text"));
      }
    }
  });

  load();
  return { syncRoute };
}
