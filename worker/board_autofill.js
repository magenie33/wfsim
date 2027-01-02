// SPDX-License-Identifier: AGPL-3.0-or-later
// Scientific, watermark-bounded cross-scenario board coverage auto-fill:
// propagates top rivenless and riven builds across base benchmarks (zone 20)
// and same-family variant scenarios (zone 21), then continues in zone 22
// through deeper ranked winners and complete library builds across all
// applicable rulers without preempting zones 00..19 or growing open queues
// past the configured watermark.
import { iso } from "./instant.js";
import { dialsOf } from "./dials.js";
import { BOARD_ORDER_CATALOG } from "./board_order_catalog.js";
import { admitsBuildForRuler, readWeaponPopularity, simulateComputationId } from "./board_order_planner.js";
import { materializeBoardOrder, readyBounds } from "./board_orders.js";
import { computationCanon } from "./computation_input.js";

export const AUTOFILL_BASE_ZONE = 20;
export const AUTOFILL_FAMILY_ZONE = 21;
export const AUTOFILL_LIBRARY_ZONE = 22;
export const AUTOFILL_ORDER_PREFIX = "autofill-";
export const AUTOFILL_CURSOR_FINDING = "board_autofill_cursor";

const DEFAULT_MAX_FLOORS_PER_QUERY = 512;
const DEFAULT_MAX_PAGES_PER_STEP = 10;
const DEFAULT_DEEP_PAGE_SIZE = 128;
const DEFAULT_LIBRARY_PAGE_SIZE = 32;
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

  const orderedRulers = [
    ...baseRulers,
    ...[...variantsByBase.values()].flat().sort(
      (a, b) => a.aimTier - b.aimTier || a.cellDepth - b.cellDepth || a.catalogIdx - b.catalogIdx,
    ),
  ];

  return { rulerById, rulerRank, baseRulers, variantsByBase, orderedRulers };
}

/// Build the priority wave schedule for a sweep:
/// 1. Zone 20: #1 rivenless -> #1 riven -> top-K base cross-fill across all base benchmarks.
/// 2. Zone 21: #1 rivenless -> #1 riven -> top-K same-family variants, grouped by aim tier.
/// 3. Zone 22 (when `includeLibrary` is true): deep ranked winners beyond top-K
///    (base -> aim tiers 0/1/2), followed by complete library coverage across all rulers.
export function buildAutofillWaves({
  topBase = 3,
  topFamily = 2,
  baseRulers = [],
  variantsByBase = new Map(),
  includeLibrary = false,
}) {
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

  if (includeLibrary) {
    if (baseRulers.length >= 2) {
      waves.push({ zone: AUTOFILL_LIBRARY_ZONE, tier: "deep_base", aimTier: null, rankMin: kBase + 1, rankMax: null, riven: null, label: "deep-base" });
    }
    for (const aimTier of aimTiers) {
      waves.push({ zone: AUTOFILL_LIBRARY_ZONE, tier: "deep_family", aimTier, rankMin: kFamily + 1, rankMax: null, riven: null, label: `deep-a${aimTier}` });
    }
    waves.push({ zone: AUTOFILL_LIBRARY_ZONE, tier: "library", aimTier: null, rankMin: null, rankMax: null, riven: null, label: "lib-all" });
  }

  return waves;
}

function compareAutofillItems(a, b) {
  if (a.missing_partition !== b.missing_partition) return a.missing_partition ? -1 : 1;
  if (a.is_base !== b.is_base) return a.is_base ? -1 : 1;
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
  if (wave.tier === "base" || wave.tier === "deep_base") return topology.baseRulers;
  if (wave.tier === "family" || wave.tier === "deep_family") {
    return topology.baseRulers.filter((b) =>
      (topology.variantsByBase.get(b.id) || []).some((v) => v.aimTier === wave.aimTier)
    );
  }
  return [];
}

function targetRulersForSource(wave, sourceRulerId, topology) {
  if (wave.tier === "base" || wave.tier === "deep_base") {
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

/// Count genuinely open Zone 20..22 scheduling tasks plus un-admitted
/// auto-fill items, excluding withdrawn rows so retired items never hold
/// back the watermark while staying index-only on `compute_scheduling_zone`.
export async function countOpenAutofillItems(db) {
  const row = await db.prepare(
    `SELECT (
       (SELECT count(*) FROM state_compute_scheduling
        WHERE state = 'open'
          AND coalesce(zone, factory_default_zone(producer)) BETWEEN ?1::bigint AND ?3::bigint)
       +
       (SELECT count(*) FROM entity_board_orders o
        JOIN relation_board_order_items i ON i.order_id = o.id
        WHERE o.state IN ('admitting', 'active')
          AND o.zone IN (?1::bigint, ?2::bigint, ?3::bigint)
          AND o.id LIKE (?4::text || '%')
          AND i.state = 'pending')
     )::bigint AS n`
  ).bind(AUTOFILL_BASE_ZONE, AUTOFILL_FAMILY_ZONE, AUTOFILL_LIBRARY_ZONE, AUTOFILL_ORDER_PREFIX).first();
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

/// Shared bounded pipeline that drops already-measured, ineligible, and
/// already-queued/open candidates, boosts missing partitions, and sorts
/// remaining items scientifically.
async function filterMissingCandidates(db, rawCandidates, {
  weaponById,
  topology,
  stanceMods,
  mainSlots,
  knownOccupied = null,
  preloadRecords = null,
  engine = "",
  validateOrder = null,
}) {
  const candidates = knownOccupied?.size
    ? rawCandidates.filter((c) => !knownOccupied.has(`${c.identity}|${c.ruler}|${c.mode}`))
    : rawCandidates;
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

  // Load canonical build records by PK (skipping records already in hand) and check target-ruler admission.
  const uniqueIds = [...new Set(unmeasured.map((c) => c.identity))];
  const recordMap = new Map();
  const canonMap = new Map();
  const toFetch = [];
  for (const id of uniqueIds) {
    const pre = preloadRecords?.get(id);
    if (pre) {
      recordMap.set(id, pre);
      canonMap.set(id, computationCanon(pre));
    } else {
      toFetch.push(id);
    }
  }
  for (let i = 0; i < toFetch.length; i += 512) {
    const { results } = await db.prepare(
      `SELECT id, record FROM entity_weapon_builds
       WHERE id IN (SELECT value FROM jsonb_array_elements_text((?1::text)::jsonb))`
    ).bind(JSON.stringify(toFetch.slice(i, i + 512))).all();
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
    if (typeof validateOrder === "function" && !(await validateOrder(rec, c.ruler, c.mode, c.identity))) continue;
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
       )
       OR (?2::text <> '' AND EXISTS (
         SELECT 1 FROM record_refusal_withdrawals w
         WHERE w.question = x.computation AND w.engine = ?2::text
       ))`
    ).bind(JSON.stringify(uniqueComputations.slice(i, i + 512)), engine || "").all();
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

/// Inspect one bounded slice of weapons for a top-K wave and return scientifically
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
  engine = "",
  validateOrder = null,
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
            is_base: target.isBase,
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

  return filterMissingCandidates(db, [...candidateMap.values()], {
    weaponById,
    topology,
    stanceMods,
    mainSlots,
    knownOccupied,
    engine,
    validateOrder,
  });
}

/// Keyset-paginated scan of deeper ranked winners beyond top-K for one
/// `(weapon, sourceRuler)` pair using `board_rank_winner_order`.
async function scanDeepWinnersPage(db, {
  wave,
  weaponMeta,
  sourceRuler,
  cursor = null,
  pageSize = DEFAULT_DEEP_PAGE_SIZE,
  topology,
  popularity,
  stanceMods,
  mainSlots,
  knownOccupied = null,
  engine = "",
  validateOrder = null,
}) {
  const targets = targetRulersForSource(wave, sourceRuler.id, topology);
  if (!targets.length || !weaponMeta.board_calibrated || !weaponMeta.modes.length) {
    return { items: [], nextCursor: null, exhausted: true };
  }

  const query = cursor
    ? db.prepare(
        `SELECT w.identity, w.mode, w.riven, w.score, w.def, w.mode_order
         FROM state_board_rank_winners w
         WHERE w.weapon = ?1::text AND w.ruler = ?2::text
           AND (
             w.score < ?3::double precision
             OR (w.score = ?3::double precision AND (
               (w.def = false AND ?4::boolean = true)
               OR (w.def = ?4::boolean AND (
                 w.identity > ?5::text
                 OR (w.identity = ?5::text AND w.mode_order > ?6::bigint)
               ))
             ))
           )
         ORDER BY w.score DESC, w.def DESC, w.identity ASC, w.mode_order ASC
         LIMIT ?7::bigint`
      ).bind(weaponMeta.id, sourceRuler.id, cursor.score, cursor.def, cursor.identity, cursor.mode_order, pageSize)
    : db.prepare(
        `SELECT w.identity, w.mode, w.riven, w.score, w.def, w.mode_order
         FROM state_board_rank_winners w
         WHERE w.weapon = ?1::text AND w.ruler = ?2::text
         ORDER BY w.score DESC, w.def DESC, w.identity ASC, w.mode_order ASC
         LIMIT ?3::bigint`
      ).bind(weaponMeta.id, sourceRuler.id, pageSize);

  const { results } = await query.all();
  if (!results.length) return { items: [], nextCursor: null, exhausted: true };

  const last = results[results.length - 1];
  const nextCursor = {
    score: Number(last.score),
    def: !!last.def,
    identity: last.identity,
    mode_order: Number(last.mode_order || 0),
  };
  const exhausted = results.length < pageSize;

  const weaponById = new Map([[weaponMeta.id, weaponMeta]]);
  const pop = popularity.get(weaponMeta.id) || 0;
  const candidateMap = new Map();
  let ordinal = 0;
  for (const row of results) {
    if (!weaponMeta.modes.includes(row.mode)) continue;
    ordinal++;
    for (const target of targets) {
      const cellKey = `${row.identity}|${target.id}|${row.mode}`;
      if (candidateMap.has(cellKey)) continue;
      candidateMap.set(cellKey, {
        identity: row.identity,
        weapon: weaponMeta.id,
        ruler: target.id,
        mode: row.mode,
        riven: !!row.riven,
        is_base: target.isBase,
        rank: ordinal,
        score: Number(row.score),
        aim_tier: target.aimTier,
        cell_depth: target.cellDepth,
        ruler_rank: target.catalogIdx,
        popularity: pop,
        missing_partition: false,
      });
    }
  }

  const items = await filterMissingCandidates(db, [...candidateMap.values()], {
    weaponById,
    topology,
    stanceMods,
    mainSlots,
    knownOccupied,
    engine,
    validateOrder,
  });
  return { items, nextCursor, exhausted };
}

/// Keyset-paginated scan of `entity_weapon_builds` (`builds_pkey`) generating
/// missing measurements across all applicable rulers in scientific order
/// (base benchmarks -> full-aim variants -> half-aim -> body-aim).
async function scanLibraryBuildsPage(db, {
  afterId = "",
  pageSize = DEFAULT_LIBRARY_PAGE_SIZE,
  weaponById,
  topology,
  popularity,
  stanceMods,
  mainSlots,
  knownOccupied = null,
  engine = "",
  validateOrder = null,
}) {
  const { results } = await db.prepare(
    `SELECT id, at, record
     FROM entity_weapon_builds
     WHERE id > ?1::text
     ORDER BY id ASC
     LIMIT ?2::bigint`
  ).bind(afterId, pageSize).all();
  if (!results.length) return { items: [], nextAfterId: afterId, exhausted: true };

  const nextAfterId = results[results.length - 1].id;
  const exhausted = results.length < pageSize;
  const preloadRecords = new Map();
  const candidates = [];

  for (const row of results) {
    let rec;
    try {
      rec = typeof row.record === "string" ? JSON.parse(row.record) : row.record;
    } catch (_) {
      continue;
    }
    if (!rec || typeof rec.weapon !== "string") continue;
    const wMeta = weaponById.get(rec.weapon);
    if (!wMeta || !wMeta.board_calibrated || !wMeta.modes.length) continue;
    preloadRecords.set(row.id, rec);
    const hasRiven = Array.isArray(rec.riven_pos) && rec.riven_pos.length > 0;
    const pop = popularity.get(wMeta.id) || 0;

    for (const ruler of topology.orderedRulers) {
      if (!admitsBuildForRuler(rec, wMeta, ruler, stanceMods, mainSlots)) continue;
      for (const mode of wMeta.modes) {
        candidates.push({
          identity: row.id,
          weapon: wMeta.id,
          ruler: ruler.id,
          mode,
          riven: hasRiven,
          is_base: ruler.isBase,
          rank: 1,
          score: 0,
          aim_tier: ruler.aimTier,
          cell_depth: ruler.cellDepth,
          ruler_rank: ruler.catalogIdx,
          popularity: pop,
          missing_partition: false,
        });
      }
    }
  }

  const items = await filterMissingCandidates(db, candidates, {
    weaponById,
    topology,
    stanceMods,
    mainSlots,
    knownOccupied,
    preloadRecords,
    engine,
    validateOrder,
  });
  return { items, nextAfterId, exhausted };
}

async function loadSavedCursor(db) {
  try {
    const row = await db.prepare(
      "SELECT body FROM state_factory_findings WHERE kind = ?1::text"
    ).bind(AUTOFILL_CURSOR_FINDING).first();
    if (!row?.body) return null;
    const parsed = JSON.parse(row.body);
    return parsed && typeof parsed === "object" ? parsed : null;
  } catch (_) {
    return null;
  }
}

async function saveCursor(db, state, now) {
  try {
    await db.prepare(
      `INSERT INTO state_factory_findings (kind, body, at)
       VALUES (?1::text, ?2::text, ?3::text)
       ON CONFLICT (kind) DO UPDATE SET body = excluded.body, at = excluded.at`
    ).bind(AUTOFILL_CURSOR_FINDING, JSON.stringify(state), iso(now)).run();
  } catch (_) {
    // Non-fatal in read-only or minimal test schemas.
  }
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
  if (wave.tier === "family") {
    const aim = wave.aimTier === 0 ? "100% aim" : wave.aimTier === 1 ? "50% aim" : "0% aim";
    return `auto-fill same-family ${aim} scenarios (${wave.riven ? "riven" : "rivenless"} rank ${wave.rankMin}..${wave.rankMax})`;
  }
  if (wave.tier === "deep_base") {
    return `auto-fill deep ranked base benchmarks (rank ${wave.rankMin}+)`;
  }
  if (wave.tier === "deep_family") {
    const aim = wave.aimTier === 0 ? "100% aim" : wave.aimTier === 1 ? "50% aim" : "0% aim";
    return `auto-fill deep ranked ${aim} scenarios (rank ${wave.rankMin}+)`;
  }
  return "auto-fill complete library coverage across all official scenarios";
}

/// Cursor-driven controller for `wfsim-factoryd` that discovers missing
/// cross-scenario measurements in bounded, index-only pages and schedules
/// watermark-capped Zone 20/21/22 board orders without preempting Zones 00..19.
export function createBoardCoverageFill({
  catalog = BOARD_ORDER_CATALOG,
  maxFloorsPerQuery = DEFAULT_MAX_FLOORS_PER_QUERY,
  maxPagesPerStep = DEFAULT_MAX_PAGES_PER_STEP,
  deepPageSize = DEFAULT_DEEP_PAGE_SIZE,
  libraryPageSize = DEFAULT_LIBRARY_PAGE_SIZE,
  recheckMs = DEFAULT_RECHECK_MS,
  baseRescanMs = DEFAULT_BASE_RESCAN_MS,
  popularityTtlMs = DEFAULT_POPULARITY_TTL_MS,
  validateOrder = null,
} = {}) {
  const topology = classifyRulers(catalog);
  const stanceMods = new Set(catalog.stance_mods || []);
  const mainSlots = catalog.main_slots || 8;
  const calibratedWeapons = catalog.weapons.filter((w) => w.board_calibrated && Array.isArray(w.modes) && w.modes.length > 0);
  const calibratedWeaponById = new Map(calibratedWeapons.map((w) => [w.id, w]));

  let waveIdx = 0;
  let weaponIdx = 0;
  let deepRulerIdx = 0;
  let deepCursor = null;
  let libAfterId = "";
  let nextSweepAt = 0;
  let baseCompletedAt = 0;
  let lowerStepsSinceBase = 0;
  let resumeAfterBase = null;
  let refilling = false;
  let activeEngine = "";
  let cursorLoadedFor = "";
  let cachedPop = new Map();
  let cachedPopAt = -Infinity;
  let sortedWeapons = calibratedWeapons;
  let wavesKey = "";
  let waves = [];
  const knownOccupied = new Set();

  const clearWaveCursors = () => {
    weaponIdx = 0;
    deepRulerIdx = 0;
    deepCursor = null;
    libAfterId = "";
  };

  const resetCursor = () => {
    waveIdx = 0;
    clearWaveCursors();
    nextSweepAt = 0;
    baseCompletedAt = 0;
    lowerStepsSinceBase = 0;
    resumeAfterBase = null;
    refilling = false;
    knownOccupied.clear();
  };

  const ensureWaves = (topBase, topFamily, libraryOn) => {
    const includeLibrary = libraryOn === 1;
    const key = `${topBase}:${topFamily}:${includeLibrary ? 1 : 0}`;
    if (key !== wavesKey) {
      wavesKey = key;
      waves = buildAutofillWaves({
        topBase,
        topFamily,
        baseRulers: topology.baseRulers,
        variantsByBase: topology.variantsByBase,
        includeLibrary,
      });
      resetCursor();
      cursorLoadedFor = "";
    }
  };

  const snapshotCursor = () => ({
    engine: activeEngine,
    wavesKey,
    waveLabel: waves[waveIdx]?.label || null,
    weaponIdx,
    deepRulerIdx,
    deepCursor,
    libAfterId,
    resumeAfterBase,
  });

  const maybeRestoreCursor = async (db) => {
    const loadKey = `${activeEngine}|${wavesKey}`;
    if (cursorLoadedFor === loadKey) return;
    cursorLoadedFor = loadKey;
    const saved = await loadSavedCursor(db);
    if (!saved || saved.engine !== activeEngine || saved.wavesKey !== wavesKey || !saved.waveLabel) return;
    const idx = waves.findIndex((w) => w.label === saved.waveLabel);
    if (idx < 0 || waves[idx].zone !== AUTOFILL_LIBRARY_ZONE) return;
    waveIdx = idx;
    weaponIdx = Number.isInteger(saved.weaponIdx) && saved.weaponIdx >= 0 ? saved.weaponIdx : 0;
    deepRulerIdx = Number.isInteger(saved.deepRulerIdx) && saved.deepRulerIdx >= 0 ? saved.deepRulerIdx : 0;
    deepCursor = saved.deepCursor && typeof saved.deepCursor === "object" ? saved.deepCursor : null;
    libAfterId = typeof saved.libAfterId === "string" ? saved.libAfterId : "";
    resumeAfterBase = saved.resumeAfterBase && typeof saved.resumeAfterBase === "object" ? saved.resumeAfterBase : null;
    baseCompletedAt = Date.now();
  };

  const advanceWave = (now) => {
    const prevZone = waves[waveIdx]?.zone;
    waveIdx++;
    clearWaveCursors();
    if (waveIdx >= waves.length) {
      waveIdx = 0;
      resumeAfterBase = null;
      baseCompletedAt = 0;
      lowerStepsSinceBase = 0;
      knownOccupied.clear();
      nextSweepAt = now + recheckMs;
      return true;
    }
    if (prevZone === AUTOFILL_BASE_ZONE && waves[waveIdx]?.zone !== AUTOFILL_BASE_ZONE) {
      baseCompletedAt = now;
      lowerStepsSinceBase = 0;
      if (resumeAfterBase && resumeAfterBase.waveIdx >= waveIdx && resumeAfterBase.waveIdx < waves.length) {
        waveIdx = resumeAfterBase.waveIdx;
        weaponIdx = resumeAfterBase.weaponIdx || 0;
        deepRulerIdx = resumeAfterBase.deepRulerIdx || 0;
        deepCursor = resumeAfterBase.deepCursor || null;
        libAfterId = resumeAfterBase.libAfterId || "";
      }
      resumeAfterBase = null;
    }
    return false;
  };

  const emitBatch = async (env, wave, collected, budget, openAutofill, pages, now, targetEngine) => {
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
        riven: wave.riven === null ? "any" : wave.riven ? "with_riven" : "rivenless",
        label: wave.label,
      },
      items: batch,
      admit_limit: batch.length,
    }, now);

    if (!created.ok) return null;
    for (const item of batch) {
      if (knownOccupied.size < MAX_KNOWN_OCCUPIED) {
        knownOccupied.add(`${item.identity}|${item.ruler}|${item.mode}`);
      }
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
  };

  return {
    state: () => ({
      waveIdx,
      weaponIdx,
      deepRulerIdx,
      deepCursor: deepCursor ? { ...deepCursor } : null,
      libAfterId,
      waveCount: waves.length,
      scanning: nextSweepAt === 0,
      nextSweepAt,
      refilling,
      familyResume: resumeAfterBase ? { ...resumeAfterBase } : null,
      engine: activeEngine,
    }),
    changed: (nextEngine = "") => {
      activeEngine = typeof nextEngine === "string" ? nextEngine.trim() : "";
      cursorLoadedFor = "";
      resetCursor();
    },
    reset: () => {
      cachedPopAt = -Infinity;
      wavesKey = "";
      waves = [];
      cursorLoadedFor = "";
      resetCursor();
    },
    step: async (env, { engine = null, now = Date.now(), dials = null } = {}) => {
      const targetEngine = typeof engine === "string" ? engine.trim() : "";
      if (!targetEngine) return { mode: "no_engine", created: 0 };
      if (targetEngine !== activeEngine) {
        activeEngine = targetEngine;
        cursorLoadedFor = "";
        resetCursor();
      }

      const d = dials || await dialsOf(env, now);
      if (d.board_autofill_on !== 1) {
        refilling = false;
        return { mode: "disabled", created: 0 };
      }

      ensureWaves(d.board_autofill_top_base, d.board_autofill_top_family, d.board_autofill_library_on ?? 0);
      if (now < nextSweepAt) {
        return { mode: "idle", next_sweep_at: nextSweepAt, created: 0 };
      }

      if (!(await hasRankWinnersTable(env.LIBRARY))) {
        nextSweepAt = now + recheckMs;
        return { mode: "no_rank_index", created: 0 };
      }

      await maybeRestoreCursor(env.LIBRARY);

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

      // Periodically recheck Zone 20 after sustained Zone 21/22 progress so newly
      // submitted #1 builds and new benchmarks propagate promptly, while saving
      // the lower-zone cursor to resume without starving.
      if (waveIdx > 0 && waves[waveIdx]?.zone > AUTOFILL_BASE_ZONE
          && lowerStepsSinceBase > 0
          && baseCompletedAt > 0 && now - baseCompletedAt >= baseRescanMs) {
        resumeAfterBase = { waveIdx, weaponIdx, deepRulerIdx, deepCursor, libAfterId };
        waveIdx = 0;
        clearWaveCursors();
        lowerStepsSinceBase = 0;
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

      // Zone 22 Wave 4B: complete library backfill across all official rulers.
      if (wave.tier === "library") {
        const collected = [];
        const seenComp = new Set();
        let pages = 0;
        let cursorId = libAfterId;
        let lastPageStart = cursorId;
        let exhausted = false;
        let truncated = false;

        while (pages < maxPagesPerStep && !exhausted && collected.length < budget) {
          lastPageStart = cursorId;
          const res = await scanLibraryBuildsPage(env.LIBRARY, {
            afterId: cursorId,
            pageSize: libraryPageSize,
            weaponById: calibratedWeaponById,
            topology,
            popularity: cachedPop,
            stanceMods,
            mainSlots,
            knownOccupied,
            engine: targetEngine,
            validateOrder,
          });
          pages++;
          exhausted = res.exhausted;
          for (const item of res.items) {
            if (seenComp.has(item.computation)) continue;
            seenComp.add(item.computation);
            collected.push(item);
          }
          if (collected.length >= budget) {
            truncated = collected.length > budget;
            cursorId = truncated ? lastPageStart : res.nextAfterId;
            if (truncated) exhausted = false;
            break;
          }
          cursorId = res.nextAfterId;
        }

        if (collected.length > 0) {
          const out = await emitBatch(env, wave, collected, budget, openAutofill, pages, now, targetEngine);
          if (out) {
            lowerStepsSinceBase++;
            if (exhausted && !truncated) {
              advanceWave(now);
            } else {
              libAfterId = cursorId;
            }
            await saveCursor(env.LIBRARY, snapshotCursor(), now);
            return out;
          }
        }

        lowerStepsSinceBase++;
        if (exhausted) {
          const done = advanceWave(now);
          await saveCursor(env.LIBRARY, snapshotCursor(), now);
          if (done) return { mode: "complete", wave: wave.label, created: 0, pages };
        } else {
          libAfterId = cursorId;
          await saveCursor(env.LIBRARY, snapshotCursor(), now);
        }
        return { mode: "scanning", wave: wave.label, after_id: libAfterId, created: 0, pages };
      }

      const sourceRulers = sourceRulersForWave(wave, topology);
      if (!sourceRulers.length) {
        if (wave.zone > AUTOFILL_BASE_ZONE) lowerStepsSinceBase++;
        if (advanceWave(now)) return { mode: "complete", created: 0 };
        return { mode: "scanning", wave: wave.label, created: 0 };
      }

      // Zone 22 Wave 4A: deep ranked winners beyond top-K using keyset pagination.
      if (wave.tier === "deep_base" || wave.tier === "deep_family") {
        const collected = [];
        const seenComp = new Set();
        let pages = 0;
        let wIdx = weaponIdx;
        let rIdx = deepRulerIdx;
        let dCursor = deepCursor;
        let lastStart = { wIdx, rIdx, dCursor };
        let truncated = false;

        while (pages < maxPagesPerStep && wIdx < sortedWeapons.length && collected.length < budget) {
          lastStart = { wIdx, rIdx, dCursor };
          const res = await scanDeepWinnersPage(env.LIBRARY, {
            wave,
            weaponMeta: sortedWeapons[wIdx],
            sourceRuler: sourceRulers[rIdx],
            cursor: dCursor,
            pageSize: deepPageSize,
            topology,
            popularity: cachedPop,
            stanceMods,
            mainSlots,
            knownOccupied,
            engine: targetEngine,
            validateOrder,
          });
          pages++;
          for (const item of res.items) {
            if (seenComp.has(item.computation)) continue;
            seenComp.add(item.computation);
            collected.push(item);
          }

          let nextW = wIdx;
          let nextR = rIdx;
          let nextC = res.nextCursor;
          if (res.exhausted) {
            nextC = null;
            nextR++;
            if (nextR >= sourceRulers.length) {
              nextR = 0;
              nextW++;
            }
          }

          if (collected.length >= budget) {
            truncated = collected.length > budget;
            if (truncated) {
              wIdx = lastStart.wIdx;
              rIdx = lastStart.rIdx;
              dCursor = lastStart.dCursor;
            } else {
              wIdx = nextW;
              rIdx = nextR;
              dCursor = nextC;
            }
            break;
          }
          wIdx = nextW;
          rIdx = nextR;
          dCursor = nextC;
        }

        if (collected.length > 0) {
          const out = await emitBatch(env, wave, collected, budget, openAutofill, pages, now, targetEngine);
          if (out) {
            lowerStepsSinceBase++;
            if (!truncated && wIdx >= sortedWeapons.length) {
              advanceWave(now);
            } else {
              weaponIdx = wIdx;
              deepRulerIdx = rIdx;
              deepCursor = dCursor;
            }
            await saveCursor(env.LIBRARY, snapshotCursor(), now);
            return out;
          }
        }

        lowerStepsSinceBase++;
        if (wIdx >= sortedWeapons.length) {
          const done = advanceWave(now);
          await saveCursor(env.LIBRARY, snapshotCursor(), now);
          if (done) return { mode: "complete", wave: wave.label, created: 0, pages };
        } else {
          weaponIdx = wIdx;
          deepRulerIdx = rIdx;
          deepCursor = dCursor;
          await saveCursor(env.LIBRARY, snapshotCursor(), now);
        }
        return { mode: "scanning", wave: wave.label, weapon_idx: weaponIdx, created: 0, pages };
      }

      // Zones 20 & 21: top-K base and same-family scenario variant waves.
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
          engine: targetEngine,
          validateOrder,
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
        const out = await emitBatch(env, wave, collected, budget, openAutofill, pages, now, targetEngine);
        if (out) {
          if (wave.zone > AUTOFILL_BASE_ZONE) lowerStepsSinceBase++;
          if (truncated) {
            weaponIdx = lastSliceStart;
          } else if (cursor >= sortedWeapons.length) {
            advanceWave(now);
          } else {
            weaponIdx = cursor;
          }
          return out;
        }
      }

      if (wave.zone > AUTOFILL_BASE_ZONE) lowerStepsSinceBase++;
      if (cursor >= sortedWeapons.length) {
        if (advanceWave(now)) return { mode: "complete", wave: wave.label, created: 0, pages };
      } else {
        weaponIdx = cursor;
      }
      return { mode: "scanning", wave: wave.label, weapon_idx: weaponIdx, created: 0, pages };
    },
  };
}
