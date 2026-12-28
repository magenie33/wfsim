// SPDX-License-Identifier: AGPL-3.0-or-later
// Scientific, non-preempting cross-scenario board coverage auto-fill:
// propagates top rivenless and riven builds across all base benchmarks in
// zone 20 and across same-family variant scenarios in zone 21, automatically
// discovering newly added benchmarks and ladder rungs without starving zones
// 00 or 01.
import { iso } from "./instant.js";
import { dialsOf } from "./dials.js";
import { BOARD_ORDER_CATALOG } from "./board_order_catalog.js";
import { admitsBuildForRuler, readWeaponPopularity, simulateComputationId } from "./board_order_planner.js";
import { materializeBoardOrder, readyBounds } from "./board_orders.js";
import { computationCanon } from "./computation_input.js";

export const AUTOFILL_BASE_ZONE = 20;
export const AUTOFILL_FAMILY_ZONE = 21;
export const AUTOFILL_ORDER_PREFIX = "autofill-";

const DEFAULT_MAX_FLOORS_PER_QUERY = 512;
const DEFAULT_MAX_PAGES_PER_STEP = 10;
const DEFAULT_RECHECK_MS = 10 * 60_000;
const DEFAULT_BASE_RESCAN_MS = 60 * 60_000;
const DEFAULT_POPULARITY_TTL_MS = 10 * 60_000;
const MAX_KNOWN_OCCUPIED = 500_000;

function rulerBaseOf(ruler) {
  if (typeof ruler.base === "string" && ruler.base) return ruler.base;
  return String(ruler.id || "").split("__")[0];
}

function rulerCellOf(ruler) {
  if (Array.isArray(ruler.cell)) return ruler.cell;
  const parts = String(ruler.id || "").split("__").slice(1);
  return parts.map((tag) => ["cell", tag]);
}

export function variantAimTier(ruler) {
  const cell = rulerCellOf(ruler);
  for (const entry of cell) {
    const tag = Array.isArray(entry) ? entry[1] : "";
    if (tag === "aimed_body") return 2;
    if (tag === "aimed_half") return 1;
  }
  return 0;
}

/// Partition official rulers into base benchmarks and same-family variant
/// scenarios, ordered scientifically so full-aim level variants precede
/// reduced weak-point aim variants and any newly added ruler or ladder rung
/// is discovered automatically from the catalog.
export function classifyRulers(catalog = BOARD_ORDER_CATALOG) {
  const rulerById = new Map();
  const rulerRank = new Map();
  const baseRulers = [];
  const variantsByBase = new Map();

  for (let idx = 0; idx < catalog.rulers.length; idx++) {
    const raw = catalog.rulers[idx];
    const base = rulerBaseOf(raw);
    const cell = rulerCellOf(raw);
    const isBase = base === raw.id && cell.length === 0;
    const enriched = {
      ...raw,
      base,
      cell,
      isBase,
      aimTier: isBase ? 0 : variantAimTier({ ...raw, cell }),
      cellDepth: cell.length,
      catalogIdx: idx,
    };
    rulerById.set(raw.id, enriched);
    rulerRank.set(raw.id, idx);
    if (isBase) {
      baseRulers.push(enriched);
      if (!variantsByBase.has(raw.id)) variantsByBase.set(raw.id, []);
    } else {
      if (!variantsByBase.has(base)) variantsByBase.set(base, []);
      variantsByBase.get(base).push(enriched);
    }
  }

  baseRulers.sort((a, b) => (b.primary ? 1 : 0) - (a.primary ? 1 : 0) || a.catalogIdx - b.catalogIdx);
  for (const list of variantsByBase.values()) {
    list.sort((a, b) => a.aimTier - b.aimTier || a.cellDepth - b.cellDepth || a.catalogIdx - b.catalogIdx);
  }

  return { rulerById, rulerRank, baseRulers, variantsByBase };
}

/// Build the priority wave schedule for a sweep:
/// 1. Zone 20: #1 rivenless -> #1 riven -> top-K base cross-fill across all base benchmarks.
/// 2. Zone 21: #1 rivenless -> #1 riven -> top-K same-family variants, grouped by aim tier.
export function buildAutofillWaves({ topBase = 3, topFamily = 2, baseRulers = [], variantsByBase = new Map() }) {
  const waves = [];
  const kBase = Math.max(1, Math.trunc(Number(topBase) || 1));
  const kFamily = Math.max(1, Math.trunc(Number(topFamily) || 1));

  if (baseRulers.length >= 2) {
    waves.push({ zone: AUTOFILL_BASE_ZONE, tier: "base", aimTier: null, rankMin: 1, rankMax: 1, riven: false, label: "base-r1-nl" });
    waves.push({ zone: AUTOFILL_BASE_ZONE, tier: "base", aimTier: null, rankMin: 1, rankMax: 1, riven: true, label: "base-r1-rv" });
    if (kBase > 1) {
      waves.push({ zone: AUTOFILL_BASE_ZONE, tier: "base", aimTier: null, rankMin: 2, rankMax: kBase, riven: false, label: "base-top-nl" });
      waves.push({ zone: AUTOFILL_BASE_ZONE, tier: "base", aimTier: null, rankMin: 2, rankMax: kBase, riven: true, label: "base-top-rv" });
    }
  }

  const aimTiers = [...new Set([...variantsByBase.values()].flat().map((v) => v.aimTier))].sort((a, b) => a - b);
  for (const aimTier of aimTiers) {
    waves.push({ zone: AUTOFILL_FAMILY_ZONE, tier: "family", aimTier, rankMin: 1, rankMax: 1, riven: false, label: `fam-a${aimTier}-r1-nl` });
    waves.push({ zone: AUTOFILL_FAMILY_ZONE, tier: "family", aimTier, rankMin: 1, rankMax: 1, riven: true, label: `fam-a${aimTier}-r1-rv` });
  }
  if (kFamily > 1) {
    for (const aimTier of aimTiers) {
      waves.push({ zone: AUTOFILL_FAMILY_ZONE, tier: "family", aimTier, rankMin: 2, rankMax: kFamily, riven: false, label: `fam-a${aimTier}-top-nl` });
      waves.push({ zone: AUTOFILL_FAMILY_ZONE, tier: "family", aimTier, rankMin: 2, rankMax: kFamily, riven: true, label: `fam-a${aimTier}-top-rv` });
    }
  }

  return waves;
}

function compareAutofillItems(a, b) {
  if (a.missing_partition !== b.missing_partition) return a.missing_partition ? -1 : 1;
  if (a.rank !== b.rank) return a.rank - b.rank;
  if (a.riven !== b.riven) return a.riven ? 1 : -1;
  if (a.aim_tier !== b.aim_tier) return a.aim_tier - b.aim_tier;
  if (a.cell_depth !== b.cell_depth) return a.cell_depth - b.cell_depth;
  if (b.popularity !== a.popularity) return b.popularity - a.popularity;
  if (a.ruler_rank !== b.ruler_rank) return a.ruler_rank - b.ruler_rank;
  if (a.weapon !== b.weapon) return a.weapon < b.weapon ? -1 : 1;
  if (a.identity !== b.identity) return a.identity < b.identity ? -1 : 1;
  return a.mode < b.mode ? -1 : a.mode > b.mode ? 1 : 0;
}

function sourceRulersForWave(wave, topology) {
  if (wave.tier === "base") return topology.baseRulers;
  return topology.baseRulers.filter((b) =>
    (topology.variantsByBase.get(b.id) || []).some((v) => v.aimTier === wave.aimTier)
  );
}

function targetRulersForSource(wave, sourceRulerId, topology) {
  if (wave.tier === "base") {
    return topology.baseRulers.filter((r) => r.id !== sourceRulerId);
  }
  return (topology.variantsByBase.get(sourceRulerId) || []).filter((v) => v.aimTier === wave.aimTier);
}

function nextWeaponSlice(weapons, startIdx, sourceRulersCount, maxFloors) {
  if (startIdx >= weapons.length) return { slice: [], nextIdx: startIdx };
  const slice = [];
  let floors = 0;
  let idx = startIdx;
  const perModeFloors = Math.max(1, sourceRulersCount);
  while (idx < weapons.length) {
    const w = weapons[idx];
    const cost = Math.max(1, w.modes.length) * perModeFloors;
    if (slice.length > 0 && floors + cost > maxFloors) break;
    slice.push(w);
    floors += cost;
    idx++;
  }
  return { slice, nextIdx: idx };
}

async function hasRankWinnersTable(db) {
  const row = await db.prepare("SELECT to_regclass('state_board_rank_winners') IS NOT NULL AS ok").first();
  return !!row?.ok;
}

export async function countOpenAutofillItems(db) {
  const row = await db.prepare(
    `SELECT count(*)::bigint AS n
     FROM entity_board_orders o
     JOIN relation_board_order_items i ON i.order_id = o.id
     WHERE o.state IN ('admitting', 'active')
       AND o.zone IN (?1::bigint, ?2::bigint)
       AND o.id LIKE (?3::text || '%')
       AND i.state IN ('pending', 'queued')`
  ).bind(AUTOFILL_BASE_ZONE, AUTOFILL_FAMILY_ZONE, AUTOFILL_ORDER_PREFIX).first();
  return Number(row?.n || 0);
}

async function fetchTopWinnersByFloor(db, floors, limitPerFloor, maxFloorsPerQuery) {
  if (!floors.length) return [];
  const out = [];
  for (let i = 0; i < floors.length; i += maxFloorsPerQuery) {
    const chunk = floors.slice(i, i + maxFloorsPerQuery);
    const { results } = await db.prepare(
      `SELECT f.weapon, f.ruler, x.identity, x.mode, x.riven, x.score
       FROM jsonb_to_recordset((?1::text)::jsonb) AS f(weapon text, ruler text, floor text)
       CROSS JOIN LATERAL (
         SELECT w.identity, w.mode, w.riven, w.score
         FROM state_board_rank_winners w
         WHERE w.weapon = f.weapon AND w.ruler = f.ruler AND w.floor = f.floor
         ORDER BY w.score DESC
         LIMIT ?2::bigint
       ) x`
    ).bind(JSON.stringify(chunk), limitPerFloor).all();
    for (const row of results) out.push(row);
  }
  return out;
}

/// Inspect one bounded slice of weapons for a wave and return scientifically
/// ordered missing `(identity, ruler, mode)` items not already measured or queued.
export async function scanAutofillSlice(db, {
  wave,
  weaponsSlice,
  topology,
  popularity,
  stanceMods,
  mainSlots,
  maxFloorsPerQuery = DEFAULT_MAX_FLOORS_PER_QUERY,
  knownOccupied = null,
}) {
  const sourceRulers = sourceRulersForWave(wave, topology);
  if (!weaponsSlice.length || !sourceRulers.length) return [];

  const weaponById = new Map(weaponsSlice.map((w) => [w.id, w]));
  const floors = [];
  for (const w of weaponsSlice) {
    if (!w.board_calibrated || !w.modes.length) continue;
    for (const r of sourceRulers) {
      for (const mode of w.modes) {
        floors.push({ weapon: w.id, ruler: r.id, floor: JSON.stringify([w.id, mode, wave.riven]) });
      }
    }
  }
  if (!floors.length) return [];

  const rawWinners = await fetchTopWinnersByFloor(db, floors, wave.rankMax, maxFloorsPerQuery);
  if (!rawWinners.length) return [];

  // Rank distinct builds per (weapon, sourceRuler) across all valid modes.
  const byWeaponRuler = new Map();
  for (const row of rawWinners) {
    const wMeta = weaponById.get(row.weapon);
    if (!wMeta || !wMeta.modes.includes(row.mode)) continue;
    const key = `${row.weapon}|${row.ruler}`;
    let list = byWeaponRuler.get(key);
    if (!list) { list = []; byWeaponRuler.set(key, list); }
    list.push({
      weapon: row.weapon,
      sourceRuler: row.ruler,
      identity: row.identity,
      mode: row.mode,
      riven: !!row.riven,
      score: Number(row.score),
    });
  }

  const candidateMap = new Map();
  for (const list of byWeaponRuler.values()) {
    list.sort((a, b) => b.score - a.score || (a.identity < b.identity ? -1 : a.identity > b.identity ? 1 : a.mode < b.mode ? -1 : 1));
    const seenBuilds = new Set();
    let rank = 0;
    for (const entry of list) {
      if (seenBuilds.has(entry.identity)) continue;
      seenBuilds.add(entry.identity);
      rank++;
      if (rank > wave.rankMax) break;
      if (rank < wave.rankMin) continue;

      const targets = targetRulersForSource(wave, entry.sourceRuler, topology);
      for (const target of targets) {
        const cellKey = `${entry.identity}|${target.id}|${entry.mode}`;
        const prev = candidateMap.get(cellKey);
        if (!prev || rank < prev.rank || (rank === prev.rank && entry.score > prev.score)) {
          candidateMap.set(cellKey, {
            identity: entry.identity,
            weapon: entry.weapon,
            ruler: target.id,
            mode: entry.mode,
            riven: entry.riven,
            rank,
            score: entry.score,
            aim_tier: target.aimTier,
            cell_depth: target.cellDepth,
            ruler_rank: target.catalogIdx,
            popularity: popularity.get(entry.weapon) || 0,
            missing_partition: false,
          });
        }
      }
    }
  }

  const candidates = knownOccupied?.size
    ? [...candidateMap.values()].filter((c) => !knownOccupied.has(`${c.identity}|${c.ruler}|${c.mode}`))
    : [...candidateMap.values()];
  if (!candidates.length) return [];

  // Drop triples already measured in state_board_measurement_selection.
  const measured = new Set();
  for (let i = 0; i < candidates.length; i += 512) {
    const slice = candidates.slice(i, i + 512).map(({ identity, ruler, mode }) => ({ identity, ruler, mode }));
    const { results } = await db.prepare(
      `SELECT x.identity, x.ruler, x.mode
       FROM jsonb_to_recordset((?1::text)::jsonb) AS x(identity text, ruler text, mode text)
       WHERE EXISTS (
         SELECT 1 FROM state_board_measurement_selection s
         WHERE s.identity = x.identity AND s.ruler = x.ruler AND s.mode = x.mode
       )`
    ).bind(JSON.stringify(slice)).all();
    for (const r of results) {
      const triple = `${r.identity}|${r.ruler}|${r.mode}`;
      measured.add(triple);
      if (knownOccupied && knownOccupied.size < MAX_KNOWN_OCCUPIED) {
        knownOccupied.add(triple);
      }
    }
  }
  const unmeasured = candidates.filter((c) => !measured.has(`${c.identity}|${c.ruler}|${c.mode}`));
  if (!unmeasured.length) return [];

  // Load canonical build records by PK and check target-ruler admission.
  const uniqueIds = [...new Set(unmeasured.map((c) => c.identity))];
  const recordMap = new Map();
  const canonMap = new Map();
  for (let i = 0; i < uniqueIds.length; i += 512) {
    const { results } = await db.prepare(
      `SELECT id, record FROM entity_weapon_builds
       WHERE id IN (SELECT value FROM jsonb_array_elements_text((?1::text)::jsonb))`
    ).bind(JSON.stringify(uniqueIds.slice(i, i + 512))).all();
    for (const r of results) {
      const parsed = typeof r.record === "string" ? JSON.parse(r.record) : r.record;
      recordMap.set(r.id, parsed);
      canonMap.set(r.id, computationCanon(parsed));
    }
  }

  const admitted = [];
  for (const c of unmeasured) {
    const rec = recordMap.get(c.identity);
    const wMeta = weaponById.get(c.weapon);
    const rMeta = topology.rulerById.get(c.ruler);
    if (!rec || !wMeta || !rMeta) continue;
    if (!admitsBuildForRuler(rec, wMeta, rMeta, stanceMods, mainSlots)) continue;
    admitted.push(c);
  }
  if (!admitted.length) return [];

  // Hash canonical simulate computation IDs and drop already-queued/open work.
  for (let i = 0; i < admitted.length; i += 256) {
    const slice = admitted.slice(i, i + 256);
    const ids = await Promise.all(slice.map((c) => simulateComputationId(canonMap.get(c.identity), c.ruler, c.mode)));
    for (let j = 0; j < slice.length; j++) slice[j].computation = ids[j];
  }

  const uniqueComputations = [...new Set(admitted.map((c) => c.computation))];
  const occupied = new Set();
  for (let i = 0; i < uniqueComputations.length; i += 512) {
    const { results } = await db.prepare(
      `SELECT x.computation
       FROM jsonb_array_elements_text((?1::text)::jsonb) AS x(computation)
       WHERE EXISTS (
         SELECT 1 FROM relation_board_order_items i
         JOIN entity_board_orders o ON o.id = i.order_id
         WHERE i.computation = x.computation
           AND i.state IN ('pending', 'queued')
           AND o.state IN ('admitting', 'active')
       )
       OR EXISTS (
         SELECT 1 FROM state_compute_effective_open q
         WHERE q.id = x.computation
       )`
    ).bind(JSON.stringify(uniqueComputations.slice(i, i + 512))).all();
    for (const r of results) occupied.add(r.computation);
  }
  const pending = [];
  for (const c of admitted) {
    if (occupied.has(c.computation)) {
      if (knownOccupied && knownOccupied.size < MAX_KNOWN_OCCUPIED) {
        knownOccupied.add(`${c.identity}|${c.ruler}|${c.mode}`);
      }
    } else {
      pending.push(c);
    }
  }
  if (!pending.length) return [];

  // Boost missing (weapon, ruler) partitions so new weapons and newly added
  // benchmarks publish their first rankings ahead of already-populated boards.
  const partitionPairs = [...new Map(pending.map((c) => [`${c.weapon}|${c.ruler}`, { weapon: c.weapon, ruler: c.ruler }])).values()];
  const existingPartitions = new Set();
  try {
    for (let i = 0; i < partitionPairs.length; i += 512) {
      const { results } = await db.prepare(
        `SELECT x.weapon, x.ruler
         FROM jsonb_to_recordset((?1::text)::jsonb) AS x(weapon text, ruler text)
         WHERE EXISTS (
           SELECT 1 FROM state_board_rank_partitions p
           WHERE p.weapon = x.weapon AND p.ruler = x.ruler
         )`
      ).bind(JSON.stringify(partitionPairs.slice(i, i + 512))).all();
      for (const r of results) existingPartitions.add(`${r.weapon}|${r.ruler}`);
    }
    for (const c of pending) {
      c.missing_partition = !existingPartitions.has(`${c.weapon}|${c.ruler}`);
    }
  } catch (error) {
    if (error?.code !== "42P01") throw error;
  }

  // Deduplicate by computation ID in case two records share a canonical fight.
  pending.sort(compareAutofillItems);
  const seenComp = new Set();
  const deduped = [];
  for (const item of pending) {
    if (seenComp.has(item.computation)) continue;
    seenComp.add(item.computation);
    deduped.push(item);
  }
  return deduped;
}

function autofillOrderId(wave, now) {
  const day = iso(now).slice(0, 10).replace(/-/g, "");
  const rand = crypto.randomUUID().slice(0, 6);
  return `${AUTOFILL_ORDER_PREFIX}z${String(wave.zone).padStart(2, "0")}-${wave.label}-${day}-${rand}`;
}

function autofillWhy(wave) {
  if (wave.tier === "base") {
    return `auto-fill base benchmarks (${wave.riven ? "riven" : "rivenless"} rank ${wave.rankMin}..${wave.rankMax})`;
  }
  const aim = wave.aimTier === 0 ? "100% aim" : wave.aimTier === 1 ? "50% aim" : "0% aim";
  return `auto-fill same-family ${aim} scenarios (${wave.riven ? "riven" : "rivenless"} rank ${wave.rankMin}..${wave.rankMax})`;
}

/// Cursor-driven controller for `wfsim-factoryd` that discovers missing
/// cross-scenario measurements for top builds in bounded, index-only pages and
/// schedules small Zone 20/21 board orders without preempting Zones 00 or 01.
export function createBoardCoverageFill({
  catalog = BOARD_ORDER_CATALOG,
  maxFloorsPerQuery = DEFAULT_MAX_FLOORS_PER_QUERY,
  maxPagesPerStep = DEFAULT_MAX_PAGES_PER_STEP,
  recheckMs = DEFAULT_RECHECK_MS,
  baseRescanMs = DEFAULT_BASE_RESCAN_MS,
  popularityTtlMs = DEFAULT_POPULARITY_TTL_MS,
} = {}) {
  const topology = classifyRulers(catalog);
  const stanceMods = new Set(catalog.stance_mods || []);
  const mainSlots = catalog.main_slots || 8;
  const calibratedWeapons = catalog.weapons.filter((w) => w.board_calibrated && Array.isArray(w.modes) && w.modes.length > 0);

  let waveIdx = 0;
  let weaponIdx = 0;
  let nextSweepAt = 0;
  let baseCompletedAt = 0;
  let familyStepsSinceBase = 0;
  let familyResume = null;
  let refilling = false;
  let activeEngine = "";
  let cachedPop = new Map();
  let cachedPopAt = -Infinity;
  let sortedWeapons = calibratedWeapons;
  let wavesKey = "";
  let waves = [];
  const knownOccupied = new Set();

  const ensureWaves = (topBase, topFamily) => {
    const key = `${topBase}:${topFamily}`;
    if (key !== wavesKey) {
      wavesKey = key;
      waves = buildAutofillWaves({
        topBase,
        topFamily,
        baseRulers: topology.baseRulers,
        variantsByBase: topology.variantsByBase,
      });
      waveIdx = 0;
      weaponIdx = 0;
      nextSweepAt = 0;
      baseCompletedAt = 0;
      familyStepsSinceBase = 0;
      familyResume = null;
      knownOccupied.clear();
    }
  };

  const resetCursor = () => {
    waveIdx = 0;
    weaponIdx = 0;
    nextSweepAt = 0;
    baseCompletedAt = 0;
    familyStepsSinceBase = 0;
    familyResume = null;
    refilling = false;
    knownOccupied.clear();
  };

  const advanceWave = (now) => {
    const prevZone = waves[waveIdx]?.zone;
    waveIdx++;
    weaponIdx = 0;
    if (waveIdx >= waves.length) {
      waveIdx = 0;
      familyResume = null;
      baseCompletedAt = 0;
      familyStepsSinceBase = 0;
      knownOccupied.clear();
      nextSweepAt = now + recheckMs;
      return true;
    }
    if (prevZone === AUTOFILL_BASE_ZONE && waves[waveIdx]?.zone === AUTOFILL_FAMILY_ZONE) {
      baseCompletedAt = now;
      familyStepsSinceBase = 0;
      if (familyResume && familyResume.waveIdx >= waveIdx && familyResume.waveIdx < waves.length) {
        waveIdx = familyResume.waveIdx;
        weaponIdx = familyResume.weaponIdx;
      }
      familyResume = null;
    }
    return false;
  };

  return {
    state: () => ({
      waveIdx,
      weaponIdx,
      waveCount: waves.length,
      scanning: nextSweepAt === 0,
      nextSweepAt,
      refilling,
      familyResume: familyResume ? { ...familyResume } : null,
      engine: activeEngine,
    }),
    changed: (nextEngine = "") => {
      activeEngine = typeof nextEngine === "string" ? nextEngine.trim() : "";
      resetCursor();
    },
    reset: () => {
      cachedPopAt = -Infinity;
      wavesKey = "";
      waves = [];
      resetCursor();
    },
    step: async (env, { engine = null, now = Date.now(), dials = null } = {}) => {
      const targetEngine = typeof engine === "string" ? engine.trim() : "";
      if (!targetEngine) return { mode: "no_engine", created: 0 };
      if (targetEngine !== activeEngine) {
        activeEngine = targetEngine;
        resetCursor();
      }

      const d = dials || await dialsOf(env, now);
      if (d.board_autofill_on !== 1) {
        refilling = false;
        return { mode: "disabled", created: 0 };
      }

      ensureWaves(d.board_autofill_top_base, d.board_autofill_top_family);
      if (now < nextSweepAt) {
        return { mode: "idle", next_sweep_at: nextSweepAt, created: 0 };
      }

      if (!(await hasRankWinnersTable(env.LIBRARY))) {
        nextSweepAt = now + recheckMs;
        return { mode: "no_rank_index", created: 0 };
      }

      const bounds = await readyBounds(env.LIBRARY);
      if (bounds && bounds.min >= d.board_autofill_queue_ceiling) {
        refilling = false;
        return { mode: "queue_full", ready_min: bounds.min, ceiling: d.board_autofill_queue_ceiling, created: 0 };
      }

      const openAutofill = await countOpenAutofillItems(env.LIBRARY);
      const maxOpen = d.board_autofill_max_open;
      const minOpen = Math.min(Math.max(0, Number(d.board_autofill_min_open) || 0), Math.max(0, maxOpen - 1));
      if (openAutofill >= maxOpen) {
        refilling = false;
        return { mode: "buffer_full", open: openAutofill, min_open: minOpen, max_open: maxOpen, refilling, created: 0 };
      }
      if (minOpen > 0) {
        if (!refilling) {
          if (openAutofill >= minOpen) {
            return { mode: "buffer_ok", open: openAutofill, min_open: minOpen, max_open: maxOpen, refilling, created: 0 };
          }
          refilling = true;
        }
      } else {
        refilling = true;
      }

      if (!waves.length || !calibratedWeapons.length) {
        nextSweepAt = now + recheckMs;
        return { mode: "complete", created: 0 };
      }

      // Periodically recheck Zone 20 after sustained Zone 21 progress so newly
      // submitted #1 builds propagate across base benchmarks promptly, while
      // saving the Zone 21 cursor so family waves resume without starving.
      if (waveIdx > 0 && waves[waveIdx]?.zone === AUTOFILL_FAMILY_ZONE
          && familyStepsSinceBase > 0
          && baseCompletedAt > 0 && now - baseCompletedAt >= baseRescanMs) {
        familyResume = { waveIdx, weaponIdx };
        waveIdx = 0;
        weaponIdx = 0;
        familyStepsSinceBase = 0;
      }

      if (now - cachedPopAt >= popularityTtlMs) {
        try {
          cachedPop = await readWeaponPopularity(env.LIBRARY);
        } catch (error) {
          if (error?.code !== "42P01") throw error;
          cachedPop = new Map();
        }
        cachedPopAt = now;
        sortedWeapons = [...calibratedWeapons].sort((a, b) =>
          (cachedPop.get(b.id) || 0) - (cachedPop.get(a.id) || 0) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
        );
      }

      const budget = Math.min(d.board_autofill_batch, d.board_autofill_max_open - openAutofill);
      const wave = waves[waveIdx];
      const sourceRulers = sourceRulersForWave(wave, topology);
      if (!sourceRulers.length) {
        if (wave.zone === AUTOFILL_FAMILY_ZONE) familyStepsSinceBase++;
        if (advanceWave(now)) return { mode: "complete", created: 0 };
        return { mode: "scanning", wave: wave.label, created: 0 };
      }

      const collected = [];
      const seenComp = new Set();
      let pages = 0;
      let cursor = weaponIdx;
      let truncated = false;
      let lastSliceStart = cursor;

      while (pages < maxPagesPerStep && cursor < sortedWeapons.length && collected.length < budget) {
        const sliceStart = cursor;
        const { slice, nextIdx } = nextWeaponSlice(sortedWeapons, cursor, sourceRulers.length, maxFloorsPerQuery);
        if (!slice.length) break;
        const found = await scanAutofillSlice(env.LIBRARY, {
          wave,
          weaponsSlice: slice,
          topology,
          popularity: cachedPop,
          stanceMods,
          mainSlots,
          maxFloorsPerQuery,
          knownOccupied,
        });
        pages++;
        lastSliceStart = sliceStart;
        for (const item of found) {
          if (seenComp.has(item.computation)) continue;
          seenComp.add(item.computation);
          collected.push(item);
        }
        if (collected.length >= budget) {
          truncated = collected.length > budget;
          cursor = truncated ? sliceStart : nextIdx;
          break;
        }
        cursor = nextIdx;
      }

      if (collected.length > 0) {
        collected.sort(compareAutofillItems);
        const batch = collected.slice(0, budget).map((item, idx) => ({
          ordinal: idx + 1,
          computation: item.computation,
          identity: item.identity,
          ruler: item.ruler,
          mode: item.mode,
          force_recalculation: false,
        }));
        const orderId = autofillOrderId(wave, now);
        const created = await materializeBoardOrder(env, {
          order_id: orderId,
          why: autofillWhy(wave),
          policy: "missing",
          zone: wave.zone,
          placement: "tail",
          engine: targetEngine,
          specification: {
            auto_fill: true,
            tier: wave.tier,
            aim_tier: wave.aimTier,
            rank_min: wave.rankMin,
            rank_max: wave.rankMax,
            riven: wave.riven ? "with_riven" : "rivenless",
            label: wave.label,
          },
          items: batch,
          admit_limit: batch.length,
        }, now);

        if (created.ok) {
          for (const item of batch) {
            if (knownOccupied.size < MAX_KNOWN_OCCUPIED) {
              knownOccupied.add(`${item.identity}|${item.ruler}|${item.mode}`);
            }
          }
          if (wave.zone === AUTOFILL_FAMILY_ZONE) familyStepsSinceBase++;
          if (truncated) {
            weaponIdx = lastSliceStart;
          } else if (cursor >= sortedWeapons.length) {
            advanceWave(now);
          } else {
            weaponIdx = cursor;
          }
          return {
            mode: "created",
            order_id: created.order_id,
            zone: wave.zone,
            wave: wave.label,
            created: batch.length,
            admitted: created.admitted,
            open_after: openAutofill + batch.length,
            pages,
          };
        }
      }

      if (wave.zone === AUTOFILL_FAMILY_ZONE) familyStepsSinceBase++;
      if (cursor >= sortedWeapons.length) {
        if (advanceWave(now)) return { mode: "complete", wave: wave.label, created: 0, pages };
      } else {
        weaponIdx = cursor;
      }
      return { mode: "scanning", wave: wave.label, weapon_idx: weaponIdx, created: 0, pages };
    },
  };
}
