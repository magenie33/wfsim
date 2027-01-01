// ---- Shared riven input: official names, typed cards and screenshots ----

/// A riven stat's English name off its card template — `|val|` and the unit go.
const rivenStatNameEn = (s) =>
  s.text.replace("|val|", "").replace(/^\s*[%s]\s*/, "").replace(/\s+/g, " ").trim();

/// Display spliced bonuses first and the malus last without changing stored slots or rolls.
function rivenDisplayOrder(pool, rows) {
  const spliced = new Set(pool.filter((s) => s.spliced).map((s) => s.id));
  const group = (s) => s.slot === "malus" || s.malus === true ? 2 : spliced.has(s.id) ? 0 : 1;
  return rows.slice().sort((a, b) => group(a) - group(b));
}

// ---- reading a riven off a screenshot ---------------------------------------
//
// The OCR's lines in, a riven out: which stat each line names and the number it
// shows. A card's words are a CLOSED list — the stats of one pool — so a line
// is matched against every name each stat goes by rather than read as free
// text, and an OCR slip (Z00m, 暴击伤吉) still lands on its stat. The value goes
// to `/api/riven` as typed, which turns it into the roll it implies.

/// Lowercase, no spaces or punctuation, and the digits OCR puts for letters.
const ocrFold = (x) => String(x || "").normalize("NFKC").toLowerCase()
  .replace(/0/g, "o").replace(/1/g, "l").replace(/[^\p{L}]/gu, "");

/// EVERY NAME A STAT GOES BY: its English card template, and each locale's
/// phrase table run over it — the way the page translates the same line.
function rivenStatLabels(pool, locales) {
  const tables = (locales || []).map((l) => (l.effect_phrases || []).flatMap(([pat, out, flags]) => {
    try { return [[new RegExp(pat, flags || "gi"), out]]; } catch (_) { return []; }
  }));
  return pool.map((s) => {
    const line = s.text.replace("|val|", "+1");
    const names = [rivenStatNameEn(s)].concat(tables.map((t) =>
      t.reduce((x, [re, out]) => x.replace(re, out), line).replace(/^[+\-]?\d+(?:\.\d+)?(?:%|s)?\s*/, "")));
    return { stat: s, names: [...new Set(names.concat(names.map((n) => n.replace(/\s*[（(][^()（）]*[)）]\s*$/, ""))))] };
  });
}

/// OCR folds are only for screenshots; typed names retain their digits.
const rivenStatNames = (pool, locales) => rivenStatLabels(pool, locales).map(({ stat, names }) =>
  ({ stat, names: [...new Set(names.map(ocrFold).filter((n) => n.length >= 2))] }));

const rivenInputFold = (x) => String(x || "").normalize("NFKC").toLowerCase()
  .replace(/[−–]/g, "-").replace(/[^\p{L}\p{N}.%+×-]/gu, "");

/// Full card names win a collision with a shorthand. Longest names are atomic:
/// the 2 in Fire Rate (x2 for Bows) is part of the name, never a rolled value.
function rivenStatWords(pool, locales) {
  const words = rivenStatLabels(pool, locales).flatMap(({ stat, names }) =>
    names.map((name) => ({ w: rivenInputFold(name), ids: [stat.id], official: true })));
  // The faction phrase also accepts the omitted particle: 对 Infested 伤害.
  for (const { w, ids } of words.slice()) {
    if (/^对.+的伤害$/.test(w)) words.push({ w: w.replace(/的伤害$/, "伤害"), ids, official: false });
  }
  for (const l of locales || []) for (const [name, ids] of Object.entries(l.riven_words || {})) {
    words.push({ w: rivenInputFold(name), ids: ids.filter((id) => pool.some((s) => s.id === id)), official: false });
  }
  return words.sort((a, b) => b.w.length - a.w.length || Number(b.official) - Number(a.official));
}

/// M71: a malus-only stat's base already points toward its malus. A faction
/// multiplier is neutral at 1; every other printed value is neutral at 0.
const rivenValueMalus = (stat, value) =>
  ((value > (stat.unit === "x" ? 1 : 0)) !== (stat.base > 0)) !== (stat.bonus === false);

/// A typed card in either order: stat + value, or the card's value + stat.
/// 正/负 mean +/− wherever the sign precedes the name or number. Slot direction
/// follows the stat's base; an unsigned value has its literal positive sign.
function readRivenLines(text, pool, locales) {
  const src = rivenInputFold(text), words = rivenStatWords(pool, locales), lines = [];
  const nameAt = (at) => words.find((w) => w.w && src.startsWith(w.w, at));
  const numberAt = (at) => {
    const m = src.slice(at).match(/^([+正负-]?)([x×]?)(\d+(?:\.\d+)?|\.\d+)(%?)/);
    const sign = m && (m[1] === "负" ? "-" : m[1] === "正" ? "+" : m[1]);
    return m && { sign, times: m[2], value: Number(m[3]), percent: m[4], end: at + m[0].length };
  };
  const no = (error, at) => ({ error, word: src.slice(at) });
  let at = 0;
  while (at < src.length) {
    const start = at;
    let said = null;
    if (/^[正负]/.test(src.slice(at))) said = src[at++] === "负" ? "-" : "+";
    let n = numberAt(at), hit;
    if (n) {
      at = n.end;
      hit = nameAt(at);
      if (src[at] === "s") {
        const seconds = nameAt(at + 1);
        if (seconds && seconds.ids.every((id) => pool.find((s) => s.id === id).text.includes("|val|s"))) {
          at++;
          hit = seconds;
        }
      }
      if (!hit) return no(!src[at] || /^[\d.+-]/.test(src.slice(at)) ? "format" : "unread", at);
      at += hit.w.length;
    } else {
      if (/^[+-]/.test(src.slice(at))) {
        const sign = src[at++];
        if (said !== null && said !== sign) return no("contradicts", start);
        said = sign;
      }
      hit = nameAt(at);
      if (!hit) return no("unread", at);
      at += hit.w.length;
      n = numberAt(at);
      if (!n) return no("format", at);
      at = n.end;
      if (src[at] === "s" && (!nameAt(at) || nameAt(at + 1))
          && hit.ids.every((id) => pool.find((s) => s.id === id).text.includes("|val|s"))) at++;
    }
    if (!hit.ids.length) return no("unread", start);
    if (hit.ids.length !== 1) return no("ambiguous", start);
    const stat = pool.find((s) => s.id === hit.ids[0]);
    if ((n.times && stat.unit !== "x") || (n.percent && stat.unit === "x")) return no("format", start);
    if (said !== null && n.sign && said !== n.sign) return no("contradicts", start);
    const sign = n.sign || said;
    const malus = rivenValueMalus(stat, sign === "-" ? -n.value : n.value);
    lines.push({ id: stat.id, value: n.value, malus, word: hit.w });
  }
  return lines.length ? { lines } : no("format", 0);
}

/// One line's sign and number, as printed: `+51.0%`, `-22.3%`, `x0.84`.
function ocrNumber(text) {
  const m = String(text).replace(/,/g, ".").match(/([+\-−–]?)\s*([x×]?)\s*(\d+(?:\.\d+)?)/i);
  if (!m) return null;
  const v = Number(m[3]);
  return { value: m[1] && m[1] !== "+" ? -v : v, rest: String(text).replace(m[0], "") };
}

/// THE RIVEN ON A SCREENSHOT, from the OCR's lines: `{ bonuses, malus }` with
/// each stat's id and shown value, and the lines that carried a number but
/// named no stat. A line is a malus when its number points the way a bonus
/// never does — below 1 on a multiplier, against the base's sign elsewhere.
function rivenFromOcr(pool, locales, lines) {
  const named = rivenStatNames(pool, locales);
  const found = [];
  const unread = [];
  for (const line of lines) {
    const n = ocrNumber(line);
    if (!n) continue;
    const rest = ocrFold(n.rest);
    let best = null;
    for (const { stat, names } of named) {
      for (const name of names) {
        const hit = rest === name ? 3 : rest.includes(name) ? 2 : name.includes(rest) && rest.length >= 3 ? 1 : 0;
        // THE LONGEST NAME, THEN THE EARLIEST: 暴击伤害 is Critical Damage and
        // not Damage, and 病毒伤害 is Viral, whose name leads the line.
        const at = Math.max(0, rest.indexOf(name));
        if (hit && (!best || hit > best.hit || (hit === best.hit
          && (name.length > best.len || (name.length === best.len && at < best.at))))) {
          best = { stat, hit, len: name.length, at };
        }
      }
    }
    if (!best) { unread.push(line); continue; }
    if (found.some((f) => f.stat.id === best.stat.id)) continue;
    found.push({ stat: best.stat, value: n.value });
  }
  const isBonus = (f) => (f.stat.unit === "x" ? f.value > 1 : f.value > 0) === (f.stat.base > 0);
  const bonuses = found.filter((f) => isBonus(f) && f.stat.bonus !== false).slice(0, 3);
  const malus = found.find((f) => !bonuses.includes(f) && f.stat.malus) || null;
  return {
    bonuses: bonuses.map((f) => ({ id: f.stat.id, value: f.value })),
    malus: malus ? { id: malus.stat.id, value: malus.value } : null,
    unread,
  };
}

// ---- asking for a riven in words ---------------------------------------------
//
// `双暴 负任意`: the stats a card must have and what its malus may be, read
// greedily, longest word first, against the same names a screenshot is read
// by plus each locale's `riven_words` (what players type) and
// `riven_query_words` (the grammar). Only stats of the weapon's pool count.

/// Folded like a card's line, retaining literal signs.
const rivenQueryFold = (x) => String(x || "").normalize("NFKC").toLowerCase()
  .replace(/[−–]/g, "-").replace(/[^\p{L}+-]/gu, "");

/// `{ bonuses: [ids], malus: id | "any" | "none" | null, unread }`.
function rivenQuery(pool, locales, text) {
  const words = [];
  for (const w of rivenStatWords(pool, locales)) words.push({ ...w, w: rivenQueryFold(w.w) });
  for (const l of [{riven_query_words:{any_malus:["any negative","any malus"],no_malus:["no negative","no malus"]}}, ...(locales || [])]) {
    for (const [role, ws] of Object.entries(l.riven_query_words || {})) for (const w of ws) words.push({ w: rivenQueryFold(w), role });
  }
  words.sort((a, b) => b.w.length - a.w.length);
  const q = rivenQueryFold(text);
  const out = { bonuses: [], malus: null, unread: [] };
  let next = null;
  for (let i = 0; i < q.length;) {
    const hit = words.find((x) => x.w && q.startsWith(x.w, i));
    if (/^[+正-]/.test(q.slice(i)) || (hit && hit.role === "malus")) {
      const sign = /^[+正]/.test(q.slice(i)) ? "+" : "-";
      if (next !== null && next !== sign) out.unread.push(q[i]);
      next = sign;
      i += hit && hit.role === "malus" ? hit.w.length : 1;
      continue;
    }
    if (!hit) { out.unread.push(q[i]); i += 1; continue; }
    i += hit.w.length;
    if (hit.role) { out.malus = hit.role === "any_malus" ? "any" : "none"; continue; }
    if (!hit.ids.length) { out.unread.push(hit.w); continue; }
    for (const id of hit.ids) {
      const stat = pool.find((s) => s.id === id);
      const malus = next !== null && rivenValueMalus(stat, next === "-" ? -1 : stat.unit === "x" ? 2 : 1);
      if (malus) out.malus = id;
      else if (!out.bonuses.includes(id)) out.bonuses.push(id);
    }
    next = null;
  }
  if (next !== null) out.unread.push(next);
  out.unread = out.unread.join("") ? [out.unread.join("")] : [];
  return out;
}

/// Whether a riven `{ bonuses, malus }` of ids answers a query's ask.
const rivenMatches = (r, ask) => (ask.bonuses || []).every((id) => r.bonuses.includes(id))
  && (!ask.malus || (ask.malus === "any" ? !!r.malus : ask.malus === "none" ? !r.malus : r.malus === ask.malus));

/// Data-driven warm-start strategy, expanded into explicit starts over the
/// existing multi-start quick descent when a riven-free board leader exists.
const HEADLESS_SMART_WARM_STRATEGY = {
  id: "smart_warm",
  name: "Smart warm-start strategy",
  description: "Start from the board's riven-free leader and explore archetype branches (modes, acuity/multishot, fire-rate lock, non-crit evolutions, and melee arcanes). Falls back to Four elements when no board leader is available. Keeps your pins and limits.",
};

/// Best riven-free published board row for `weapon`, preferring `ruler`, then
/// the primary benchmark, then any benchmark. Null when no leader exists.
function headlessBoardLeader(meta, weapon, rows, ruler) {
  const w = headlessWeaponOf(meta, weapon);
  if (!w || !Array.isArray(rows) || !rows.length) return null;
  const modes = new Set(w.modes || []);
  const valid = rows.filter((r) => r && !r.riven && Number(r.score) > 0 && (!modes.size || !r.mode || modes.has(r.mode)));
  if (!valid.length) return null;
  const primary = (meta.benchmarks || []).find((b) => b.primary)?.id || "standard_single_target";
  const pick = (list) => list.slice().sort((a, b) => (Number(b.score) - Number(a.score))
    || JSON.stringify(a.mods || []).localeCompare(JSON.stringify(b.mods || [])))[0] || null;
  if (ruler) {
    const exact = pick(valid.filter((r) => r.benchmark === ruler));
    if (exact) return exact;
  }
  if (primary && primary !== ruler) {
    const fallback = pick(valid.filter((r) => r.benchmark === primary));
    if (fallback) return fallback;
  }
  return pick(valid);
}

/// Fetch the best riven-free leader for `(weapon, ruler)` with fallback to the
/// primary benchmark, returning null when the board is absent or unreachable.
async function headlessFetchBoardLeader(meta, weapon, ruler, readBoard) {
  if (!readBoard || !weapon) return null;
  const load = async (r) => {
    try { return await readBoard(weapon, r); } catch (_) { return null; }
  };
  const rows = await load(ruler);
  const direct = headlessBoardLeader(meta, weapon, rows, ruler);
  if (direct) return direct;
  const primary = (meta.benchmarks || []).find((b) => b.primary)?.id || "standard_single_target";
  if (primary && primary !== ruler) {
    const primaryRows = await load(primary);
    return headlessBoardLeader(meta, weapon, primaryRows, primary);
  }
  return null;
}

/// Build data-driven warm-start candidates `{ build, fixed }` from a riven-free
/// board leader, preserving user pins, rivens, and search limits.
function headlessWarmStarts(meta, weaponId, leader, opts = {}) {
  const w = headlessWeaponOf(meta, weaponId);
  if (!w || !leader) return [];
  const { userStart = null, rivenMod = null, rivenCard = null, limits = null, includeColdNet, includeAsIs = true } = opts;
  const cardOf = headlessModOf(meta);
  const exMods = new Set(limits?.exclude?.mods || []);
  const exArc = new Set(limits?.exclude?.arcanes || []);
  const exEvo = new Set(limits?.exclude?.evolutions || []);
  const exModes = new Set(limits?.exclude?.modes || []);
  const exVal = new Set(limits?.exclude?.valence || []);
  const maxMods = Math.max(0, Math.min(8, limits?.mods != null ? limits.mods : 8));
  const allowExilus = limits?.exilus !== false;
  const reqMods = (limits?.require?.mods || []).filter(Boolean);
  const allowedIds = Array.isArray(w.mods) && w.mods.length ? new Set(w.mods) : null;
  const legalMods = [];
  const legalSet = new Set();
  for (const p of w.mod_pools || []) {
    for (const m of (meta.mod_pools || {})[p] || []) {
      if (m.not_modeled || m.out_of_scope) continue;
      if (allowedIds && !allowedIds.has(m.id)) continue;
      if (exMods.has(m.id) || legalSet.has(m.id)) continue;
      legalSet.add(m.id);
      legalMods.push(m);
    }
  }
  const isLegalId = (id) => {
    if (!id || id === BOARD_RIVEN_SLOT) return false;
    if (String(id).startsWith("riven:")) return !exMods.has(id);
    const [base] = headlessSplitRank(id);
    return legalSet.has(base) && !exMods.has(id) && !exMods.has(base);
  };
  const modDesc = (m) => String((m?.desc_ranks || []).at(-1) || "").toLowerCase();
  const modEff = (m) => (m?.effects || []).join(" ").toLowerCase();
  const modFam = (id) => {
    const [base] = headlessSplitRank(id);
    return (cardOf(base) || {}).family || base;
  };
  const modElem = (m) => (Array.isArray(m?.element) ? m.element[0] : m?.element) || null;
  const isMelee = w.slot === "melee" || w.weapon_class === "melee";
  const allowedModes = (w.modes || []).filter((m) => !exModes.has(m));
  const arcanePools = w.arcane_pools || [];
  const arcaneCount = arcanePools.length;
  const arcaneById = new Map((meta.arcanes || []).map((a) => [a.id, a]));
  const arcaneAllowed = (seatIdx, id) => {
    if (!id || id === "none" || seatIdx >= arcaneCount) return false;
    if (limits?.arcane_seats?.[seatIdx] === false || exArc.has(id)) return false;
    const a = arcaneById.get(id);
    if (!a) return false;
    if (Array.isArray(w.arcanes) && w.arcanes.length && !w.arcanes.includes(id)) return false;
    return headlessArcaneSeats(a).includes(arcanePools[seatIdx]);
  };
  const allowedValences = (w.valence?.elements || []).filter((e) => !exVal.has(e));
  const evoTiers = w.evolutions || [];
  const evoAllowed = (id) => !exEvo.has(id) && evoTiers.some((t) => (t.options || []).some((o) => o.id === id));

  // Parse pins and explicit choices from `userStart` when present.
  const userFixed = (userStart?.fixed || []).slice();
  const userSlots = userStart?.build?.slots || [];
  const pinnedMain = new Map();
  let pinnedExilus = undefined, pinnedStance = undefined;
  let pinMode = false, pinEvo = false, pinValence = false, pinAssembly = false;
  const pinnedArcanes = new Set();
  for (const k of userFixed) {
    const [kind, rawIdx] = String(k).split(":");
    const idx = Number(rawIdx);
    if ((kind === "mods" || kind === "slots") && idx >= 0 && idx < 8) {
      const s = userSlots[idx];
      pinnedMain.set(idx, s && s.mod ? headlessRankedId(meta, s.mod, s.rank) : null);
    } else if ((kind === "mods" || kind === "slots") && idx === HEADLESS_EXILUS) {
      const s = userSlots[HEADLESS_EXILUS];
      pinnedExilus = s && s.mod ? headlessRankedId(meta, s.mod, s.rank) : null;
    } else if ((kind === "mods" || kind === "slots") && idx === HEADLESS_STANCE) {
      const s = userSlots[HEADLESS_STANCE];
      pinnedStance = s && s.mod ? headlessRankedId(meta, s.mod, s.rank) : null;
    } else if (kind === "arcane") {
      pinnedArcanes.add(idx);
    } else if (kind === "evo") {
      pinEvo = true;
    } else if (kind === "mode") {
      pinMode = true;
    } else if (kind === "valence") {
      pinValence = true;
    } else if (kind === "assembly") {
      pinAssembly = true;
    }
  }
  const effectiveRivenMod = rivenMod || [...pinnedMain.values()].find((id) => String(id || "").startsWith("riven:")) || null;
  const fixedList = rivenMod && !userFixed.length ? ["mods:0"] : userFixed.slice();
  if (rivenMod && !pinnedMain.size) pinnedMain.set(0, rivenMod);
  const pinnedModIds = new Set([...pinnedMain.values()].filter(Boolean));
  const pinnedFams = new Set([...pinnedModIds].map(modFam));
  const requiredFams = new Set(reqMods.map(modFam));
  const isPinnedModId = (id) => pinnedModIds.has(id);

  // Extract clean leader components.
  const rawLeaderMods = (leader.mods || []).slice();
  let leaderStance = leader.stance || null;
  const leaderMain = [];
  for (const id of rawLeaderMods) {
    const [base] = headlessSplitRank(id);
    const m = cardOf(base);
    if (m?.stance) {
      if (!leaderStance) leaderStance = id;
    } else if (id !== BOARD_RIVEN_SLOT && id !== leader.exilus && isLegalId(id)) {
      leaderMain.push(id);
    }
  }
  const baseEx = pinnedExilus !== undefined ? pinnedExilus
    : (allowExilus && leader.exilus && leader.exilus !== "none" && isLegalId(leader.exilus) ? leader.exilus : null);
  const baseStance = pinnedStance !== undefined ? pinnedStance
    : (w.fixed_stance || (isMelee && leaderStance && isLegalId(leaderStance) ? leaderStance : null));
  const baseArc = Array.from({ length: arcaneCount }, (_, i) => {
    if (pinnedArcanes.has(i)) return userStart?.build?.arcane?.[i] || "none";
    const cand = (leader.arcanes || [])[i];
    return arcaneAllowed(i, cand) ? cand : "none";
  });
  const baseArcRank = Array.from({ length: arcaneCount }, (_, i) =>
    (pinnedArcanes.has(i) ? (userStart?.build?.arcaneRank?.[i] ?? null) : null));
  const baseEvos = pinEvo
    ? Object.values(userStart?.build?.evoSel || {}).filter(Boolean)
    : evoTiers.map((t) => {
      const fromLeader = (leader.evolutions || []).find((id) => !exEvo.has(id) && (t.options || []).some((o) => o.id === id));
      if (fromLeader) return fromLeader;
      return ((t.options || []).find((o) => !exEvo.has(o.id)) || t.options?.[0])?.id || null;
    }).filter(Boolean);
  const baseMode = pinMode
    ? (userStart?.build?.mode || null)
    : (allowedModes.includes(leader.mode) ? leader.mode : (allowedModes[0] || headlessDefaultMode(meta, weaponId, null)));
  const baseVal = pinValence
    ? (userStart?.build?.valence?.element || null)
    : (leader.valence && allowedValences.includes(leader.valence) ? leader.valence : null);
  const leaderAssembly = leader.grip ? { grip: leader.grip, ...(leader.link ? { link: leader.link } : { loader: leader.loader }) } : null;
  const baseAssembly = pinAssembly
    ? (userStart?.build?.assembly || null)
    : (w.assembly ? headlessDefaultAssembly(meta, weaponId, leaderAssembly) : null);

  // Clean unpinned leader mods, respecting pins, families, riven overlap, and slot cap.
  const openSlotCount = Math.max(0, maxMods - pinnedMain.size);
  const rivenNeedles = ((rivenCard?.bonuses || rivenCard?.positives || []).filter((b) => b?.id).map((b) => {
    const s = String(b.id).replace(/_/g, " ");
    return s.replace("critical ", "crit ");
  }));
  const cleanUnpinned = (list, evos = baseEvos) => {
    const forbidden = new Set(evos.flatMap((e) => (w.evo_forbids || {})[e] || []));
    const seenFam = new Set(pinnedFams);
    const out = [];
    for (const id of list) {
      if (!id || !isLegalId(id) || isPinnedModId(id)) continue;
      const [base] = headlessSplitRank(id);
      if (forbidden.has(base)) continue;
      const fam = modFam(id);
      if (seenFam.has(fam)) continue;
      if (requiredFams.has(fam) && !reqMods.includes(id)) continue;
      seenFam.add(fam);
      out.push(id);
    }
    return out;
  };
  let baseUnpinned = cleanUnpinned(leaderMain);
  if (effectiveRivenMod && baseUnpinned.length > openSlotCount) {
    while (baseUnpinned.length > openSlotCount) {
      let dropIdx = baseUnpinned.length - 1;
      for (const needle of rivenNeedles) {
        const idx = baseUnpinned.findIndex((id) => modEff(cardOf(headlessSplitRank(id)[0])).includes(needle));
        if (idx >= 0) { dropIdx = idx; break; }
      }
      baseUnpinned.splice(dropIdx, 1);
    }
  } else if (baseUnpinned.length > openSlotCount) {
    baseUnpinned = baseUnpinned.slice(0, openSlotCount);
  }

  // Seat pinned slots at their exact indices and fill unpinned mods into remaining slots.
  const makeStart = ({ unpinned = baseUnpinned, exilus = baseEx, stance = baseStance, arcanes = baseArc,
    arcaneRank = baseArcRank, evolutions = baseEvos, mode = baseMode, valence = baseVal, assembly = baseAssembly, fixed = fixedList }) => {
    const clean = cleanUnpinned(unpinned, evolutions).slice(0, openSlotCount);
    const slotIds = Array(8).fill(null);
    for (const [idx, id] of pinnedMain.entries()) slotIds[idx] = id;
    let cursor = 0;
    for (let i = 0; i < 8 && cursor < clean.length; i++) {
      if (!pinnedMain.has(i)) slotIds[i] = clean[cursor++];
    }
    const mods = slotIds.filter(Boolean);
    const exInMain = exilus && slotIds.includes(exilus);
    if (exilus && allowExilus && !exInMain) mods.push(exilus);
    if (stance) mods.push(stance);
    const hasSparsePins = slotIds.some((id, i) => !id && slotIds.slice(i + 1).some(Boolean));
    const axes = headlessStateAxes(meta, {
      mods,
      ...(hasSparsePins ? { mod_slots: slotIds } : {}),
      evolutions,
      arcane: arcanes,
      arcane_rank: arcaneRank,
      mode,
      valence_element: valence,
      valence_bonus: w.valence?.max || 0,
      assembly,
    }, weaponId, exInMain ? "none" : (exilus || "none"));
    if (!valence && w.valence) axes.valence = null;
    if (userStart?.build?.emissive_element) axes.emissive_element = userStart.build.emissive_element;
    return { build: { weapon: weaponId, ...axes }, fixed: fixed.slice() };
  };

  const out = [];
  const seen = new Set();
  const push = (start) => {
    const p = headlessStartPayload(meta, start);
    const key = JSON.stringify({
      slots: p.slots, arcane: p.arcane, evolutions: p.evolutions.slice().sort(),
      mode: p.mode, valence: p.valence_element, assembly: p.assembly, fixed: p.fixed,
    });
    if (!seen.has(key)) { seen.add(key); out.push(start); }
  };

  // Preserve an explicit multi-mod custom user start alongside the warm leader.
  const userNonRivenCount = (userStart?.build?.slots || []).slice(0, 8).filter((s) => s?.mod && !String(s.mod).startsWith("riven:")).length;
  if (userStart && userNonRivenCount >= 4) push(JSON.parse(JSON.stringify(userStart)));

  // 0. Cleaned board leader as-is.
  if (includeAsIs) push(makeStart({}));

  // 1. Mode branches (guns: alternative modes; melee: light <-> heavy + influence <-> exposure).
  if (!isMelee) {
    if (!pinMode) {
      for (const m of allowedModes) {
        if (m !== baseMode) push(makeStart({ mode: m }));
      }
    }
  } else {
    if (!pinMode && allowedModes.length > 1) {
      const isHeavy = baseMode === "heavy" || baseMode === "heavy_slam";
      const heavyMods = new Set(legalMods.filter((m) => !m.stance && !m.exilus
        && (modDesc(m).includes("heavy attack") || modDesc(m).includes("initial combo"))).map((m) => m.id));
      const comboMods = new Set(legalMods.filter((m) => !m.stance && !m.exilus
        && (modDesc(m).includes("stacks with combo") || modEff(m).includes("per melee combo"))).map((m) => m.id));
      if (isHeavy) {
        const target = allowedModes.includes("base") ? "base" : allowedModes.find((m) => !m.includes("heavy"));
        if (target) push(makeStart({ mode: target, unpinned: baseUnpinned.filter((id) => !heavyMods.has(headlessSplitRank(id)[0])) }));
      } else {
        const target = allowedModes.includes("heavy") ? "heavy" : allowedModes.find((m) => m.includes("heavy"));
        if (target) push(makeStart({ mode: target, unpinned: baseUnpinned.filter((id) => !comboMods.has(headlessSplitRank(id)[0])) }));
      }
    }
    if (arcaneCount > 0 && !pinnedArcanes.has(0) && arcaneAllowed(0, "melee_influence")) {
      const isElec = (m) => m && modElem(m) === "electricity";
      const elecMod = legalMods.filter((m) => !m.stance && !m.exilus && isElec(m) && !pinnedFams.has(m.family || m.id))
        .sort((a, b) => (b.drain || 0) - (a.drain || 0))[0];
      if (baseArc[0] === "melee_influence") {
        const altArc = arcaneAllowed(0, "melee_exposure") ? "melee_exposure" : "none";
        push(makeStart({ arcanes: [altArc, ...baseArc.slice(1)] }));
      } else if (elecMod && openSlotCount > 0) {
        const hasElec = [...pinnedModIds, ...baseUnpinned].some((id) => isElec(cardOf(headlessSplitRank(id)[0])));
        const next = baseUnpinned.slice();
        if (!hasElec) {
          if (next.length >= openSlotCount) next.pop();
          next.push(elecMod.id);
        }
        push(makeStart({ unpinned: next, arcanes: ["melee_influence", ...baseArc.slice(1)] }));
      }
    }
  }

  // 2. Multishot-lock (Acuity) <-> Multishot branch.
  const msLockMod = legalMods.find((m) => !m.exilus && modDesc(m).includes("multishot cannot be modified"));
  if (msLockMod && openSlotCount > 0) {
    const msMods = legalMods.filter((m) => !m.exilus && modEff(m).includes("multishot") && !modDesc(m).includes("cannot be modified"));
    const msSet = new Set(msMods.map((m) => m.id));
    const topMs = msMods.filter((m) => !pinnedFams.has(m.family || m.id)).sort((a, b) => (b.drain || 0) - (a.drain || 0))[0];
    const hasLock = [...pinnedModIds, ...baseUnpinned].some((id) => headlessSplitRank(id)[0] === msLockMod.id);
    const lockPinned = [...pinnedModIds].some((id) => headlessSplitRank(id)[0] === msLockMod.id);
    const msPinned = [...pinnedModIds].some((id) => msSet.has(headlessSplitRank(id)[0]));
    if (hasLock && !lockPinned && topMs) {
      push(makeStart({ unpinned: baseUnpinned.map((id) => (headlessSplitRank(id)[0] === msLockMod.id ? topMs.id : id)) }));
    } else if (!hasLock && !msPinned && !pinnedFams.has(msLockMod.family || msLockMod.id)) {
      const cleaned = baseUnpinned.filter((id) => !msSet.has(headlessSplitRank(id)[0]));
      if (cleaned.length >= openSlotCount) cleaned.pop();
      cleaned.push(msLockMod.id);
      push(makeStart({ unpinned: cleaned }));
    }
  }

  // 3. Fire-rate-lock (Cannonade) <-> Fire-rate + Base-damage joint branch.
  const frLockMod = legalMods.find((m) => !m.exilus && modDesc(m).includes("fire rate cannot be modified"));
  if (frLockMod && openSlotCount > 0) {
    const frAll = legalMods.filter((m) => !m.exilus && modEff(m).includes("fire rate") && !modDesc(m).includes("cannot be modified"));
    const frClean = frAll.filter((m) => !modEff(m).includes("\u2212") && !pinnedFams.has(m.family || m.id));
    const frSet = new Set(frAll.map((m) => m.id));
    const topFr = (frClean.length ? frClean : frAll.filter((m) => !pinnedFams.has(m.family || m.id)))
      .sort((a, b) => (b.drain || 0) - (a.drain || 0))[0];
    const topDmg = legalMods.filter((m) => !m.exilus && modEff(m).includes("base damage")
      && !modDesc(m).includes("cannot be modified") && !modEff(m).includes("\u2212") && !pinnedFams.has(m.family || m.id))
      .sort((a, b) => (b.drain || 0) - (a.drain || 0))[0];
    const hasLock = [...pinnedModIds, ...baseUnpinned].some((id) => headlessSplitRank(id)[0] === frLockMod.id);
    const lockPinned = [...pinnedModIds].some((id) => headlessSplitRank(id)[0] === frLockMod.id);
    const frPinned = [...pinnedModIds].some((id) => frSet.has(headlessSplitRank(id)[0]));
    if (hasLock && !lockPinned) {
      const cleaned = baseUnpinned.filter((id) => headlessSplitRank(id)[0] !== frLockMod.id);
      if (topFr && !cleaned.includes(topFr.id)) {
        if (cleaned.length >= openSlotCount) cleaned.pop();
        cleaned.push(topFr.id);
      }
      if (topDmg && !cleaned.includes(topDmg.id)) {
        if (cleaned.length >= openSlotCount) cleaned.pop();
        cleaned.push(topDmg.id);
      }
      push(makeStart({ unpinned: cleaned }));
    } else if (!hasLock && !frPinned && !pinnedFams.has(frLockMod.family || frLockMod.id)) {
      const cleaned = baseUnpinned.filter((id) => !frSet.has(headlessSplitRank(id)[0]));
      if (cleaned.length >= openSlotCount) cleaned.pop();
      cleaned.push(frLockMod.id);
      push(makeStart({ unpinned: cleaned }));
    }
  }

  // 4. Non-crit evolution <-> Crit branch (clearing unpinned crit mods and arcanes).
  if (!pinEvo) {
    const nonCritTier = evoTiers.find((t) => (t.options || []).some((o) =>
      (o.desc || []).join(" ").toLowerCase().includes("non-critical")));
    if (nonCritTier) {
      const nonCritOpt = nonCritTier.options.find((o) => (o.desc || []).join(" ").toLowerCase().includes("non-critical"));
      const altOpt = nonCritTier.options.find((o) => o.id !== nonCritOpt.id && evoAllowed(o.id));
      const tierIds = new Set(nonCritTier.options.map((o) => o.id));
      const critSet = new Set(legalMods.filter((m) => !m.exilus
        && (modEff(m).includes("crit chance") || modEff(m).includes("crit damage") || modEff(m).includes("critical"))).map((m) => m.id));
      const clearedArcanes = baseArc.map((a, i) => (pinnedArcanes.has(i) ? a : "none"));
      if (baseEvos.includes(nonCritOpt.id) && altOpt) {
        const evos = baseEvos.filter((e) => !tierIds.has(e)).concat(altOpt.id);
        push(makeStart({ evolutions: evos, arcanes: clearedArcanes }));
      } else if (!baseEvos.includes(nonCritOpt.id) && evoAllowed(nonCritOpt.id)) {
        const evoDescById = new Map(evoTiers.flatMap((t) => (t.options || []).map((o) => [o.id, (o.desc || []).join(" ").toLowerCase()])));
        const evos = evoTiers.map((t) => {
          if (t === nonCritTier) return nonCritOpt.id;
          const cur = baseEvos.find((id) => (t.options || []).some((o) => o.id === id));
          if (cur && !(evoDescById.get(cur) || "").includes("critical chance")) return cur;
          const nonCritOther = (t.options || []).find((o) => evoAllowed(o.id) && !(evoDescById.get(o.id) || "").includes("critical chance"));
          return nonCritOther?.id || cur || (t.options || []).find((o) => evoAllowed(o.id))?.id || null;
        }).filter(Boolean);
        const cleaned = baseUnpinned.filter((id) => !critSet.has(headlessSplitRank(id)[0]));
        push(makeStart({ unpinned: cleaned, evolutions: evos, arcanes: clearedArcanes }));
      }
    }
  }

  // 5. Sparse-archetype elemental/valence coverage (single-mode guns without lock/attrition flips).
  if (!isMelee && out.length <= 2 && openSlotCount > 0) {
    const presentElems = new Set([...pinnedModIds, ...baseUnpinned]
      .map((id) => modElem(cardOf(headlessSplitRank(id)[0]))).filter(Boolean));
    const rows = meta.search_presets?.element_starts || [];
    const ordered = [rows[1], rows[0], rows[3], rows[2]].filter(Boolean);
    let added = 0;
    for (const row of ordered) {
      if (added >= 2) break;
      const card = row.find((id) => isLegalId(id) && !pinnedFams.has(modFam(id)));
      if (!card) continue;
      const el = modElem(cardOf(card));
      if (el && presentElems.has(el)) continue;
      const next = baseUnpinned.slice();
      if (next.length >= openSlotCount) next.pop();
      next.push(card);
      push(makeStart({ unpinned: next, valence: pinValence ? baseVal : null }));
      added++;
    }
  }

  // 6. Blank pinned safety net (default on for non-melee riven searches so inverse rivens never miss).
  const wantNet = includeColdNet !== undefined ? includeColdNet : Boolean(effectiveRivenMod && !isMelee);
  if (wantNet) {
    const blankArcanes = Array.from({ length: arcaneCount }, (_, i) => (pinnedArcanes.has(i) ? baseArc[i] : "none"));
    const blankEvos = pinEvo ? baseEvos : evoTiers.map((t) => ((t.options || []).find((o) => !exEvo.has(o.id)) || t.options?.[0])?.id).filter(Boolean);
    push(makeStart({
      unpinned: [],
      exilus: pinnedExilus !== undefined ? pinnedExilus : null,
      stance: pinnedStance !== undefined ? pinnedStance : (w.fixed_stance || null),
      arcanes: blankArcanes,
      evolutions: blankEvos,
      mode: pinMode ? baseMode : (allowedModes[0] || headlessDefaultMode(meta, weaponId, null)),
      valence: pinValence ? baseVal : null,
      assembly: pinAssembly ? baseAssembly : (w.assembly ? headlessDefaultAssembly(meta, weaponId, null) : null),
    }));
  }

  return out;
}

/// Resolve the client-side `smart_warm` strategy into a wire-compatible plan
/// (`regular` with warm starts, or `four_elements` fallback when no leader exists).
function headlessResolveWarmPlan(meta, { weapon, leader, starts = [], limits = null, rivens = [] }) {
  const fallback = () => ({
    warm: false,
    search_strategy: "four_elements",
    starts: (starts || []).map((s) => headlessStartPayload(meta, s)),
  });
  if (!leader) return fallback();
  const rivenMap = new Map((rivens || []).map((r) => ["riven:" + r.id, r.spec]));
  const expanded = [];
  const seen = new Set();
  for (const s of starts || []) {
    const pinnedRiven = (s.fixed || []).map((k) => {
      const [kind, idx] = String(k).split(":");
      if ((kind !== "mods" && kind !== "slots") || Number(idx) >= 8) return null;
      const mod = s.build?.slots?.[Number(idx)]?.mod;
      return mod && String(mod).startsWith("riven:") ? mod : null;
    }).find(Boolean) || null;
    const warm = headlessWarmStarts(meta, weapon, leader, {
      userStart: s,
      rivenCard: pinnedRiven ? rivenMap.get(pinnedRiven) : null,
      limits,
    });
    for (const item of warm) {
      const payload = headlessStartPayload(meta, item);
      const key = JSON.stringify({
        slots: payload.slots, arcane: payload.arcane, evolutions: payload.evolutions.slice().sort(),
        mode: payload.mode, valence: payload.valence_element, assembly: payload.assembly, fixed: payload.fixed,
      });
      if (!seen.has(key)) { seen.add(key); expanded.push(payload); }
    }
  }
  if (!expanded.length) return fallback();
  return { warm: true, search_strategy: "regular", starts: expanded };
}

/// A built-in riven appraisal plan: warm starts from `leader` under `regular`
/// when available, otherwise one riven-pinned start under `four_elements`.
function headlessBuiltinRivenPlan(meta, weapon, rivenMod, card, leader, evoSel) {
  const preset = ((meta.search_presets || {}).presets || []).find((p) => p.riven);
  if (leader && rivenMod) {
    const warm = headlessWarmStarts(meta, weapon, leader, { rivenMod, rivenCard: card });
    if (warm.length) return { warm: true, search_strategy: "regular", starts: warm };
  }
  return {
    warm: false,
    search_strategy: preset?.search_strategy || "four_elements",
    starts: headlessBuiltinStarts(meta, weapon, rivenMod, evoSel),
  };
}

async function headlessResolveRivenText(meta, w, text, host) {
  if (w.no_riven) return headlessNo("no_riven", { because: "this weapon cannot equip a riven" });
  const pool = (meta.riven_stats || {})[w.riven_class] || [];
  const read = readRivenLines(text, pool, host.names());
  if (read.error) return headlessNo(`riven_${read.error}`, { word: read.word });
  const bonuses = read.lines.filter((x) => !x.malus);
  const maluses = read.lines.filter((x) => x.malus);
  if (bonuses.length < 2 || bonuses.length > 3 || maluses.length > 1) {
    return headlessNo("riven_shape", { because: "a riven needs 2 or 3 bonuses and at most 1 malus" });
  }
  const rank = (meta.riven_rules || {}).max_rank ?? 8;
  const base = await host.api("/api/riven", { weapon: w.id, rank, polarity: "madurai",
    bonuses: bonuses.map((b) => ({ id: b.id, roll: 1 })), malus: maluses[0] ? { id: maluses[0].id, roll: 1 } : null });
  if (!base || base.ok === false) return headlessNo("riven_failed", { because: (base && base.error) || "no answer" });
  if ((base.illegal || []).length) return headlessNo("riven_illegal", { illegal: base.illegal });
  const slots = bonuses.map((b, i) => ({ ...b, slot: String(i) })).concat(maluses.map((m) => ({ ...m, slot: "malus" })));
  const values = [];
  for (const sl of slots) {
    const st = (base.stats || []).find((x) => x.slot === sl.slot);
    if (!st) return headlessNo("riven_unread", { word: sl.word });
    const value = st.unit === "x" ? sl.value : Math.sign(Number(st.shown)) * sl.value;
    const slack = 0.5 * 10 ** -(st.decimals ?? 1) + 1e-9;
    const [min, max] = [Number(st.min), Number(st.max)].sort((a, b) => a - b);
    if (value < min - slack || value > max + slack) {
      return headlessNo("riven_out_of_range", { stat: sl.id, value: sl.value, min: Number(st.min), max: Number(st.max) });
    }
    values.push({ id: sl.id, value, malus: sl.slot === "malus" });
  }
  const malusVal = values.find((s) => s.malus);
  const resolved = await host.api("/api/riven", { weapon: w.id, rank, polarity: "madurai",
    bonuses: values.filter((s) => !s.malus).map(({ id, value }) => ({ id, value })),
    malus: malusVal ? { id: malusVal.id, value: malusVal.value } : null });
  if (!resolved || resolved.ok === false) return headlessNo("riven_failed", { because: (resolved && resolved.error) || "no answer" });
  const rolled = slots.map((sl) => ({ id: sl.id, roll: (resolved.stats || []).find((s) => s.slot === sl.slot)?.roll,
    malus: sl.slot === "malus" }));
  if (rolled.some((s) => !Number.isFinite(s.roll))) return headlessNo("riven_failed", { because: "could not resolve riven rolls" });
  const spec = headlessWithDrafts(meta, {
    bonuses: rolled.filter((x) => !x.malus).map(({ id, roll }) => ({ id, roll })),
    malus: rolled.filter((x) => x.malus).map(({ id, roll }) => ({ id, roll }))[0] || null,
    rank, polarity: "madurai",
  });
  const say = headlessSpeaker({}, {}, "en");
  const name = headlessBoardRivenName(say, { bonuses: spec.bonuses.map((x) => x.id), malus: spec.malus ? spec.malus.id : null });
  return {
    ok: true, name, spec,
    summary: {
      name: resolved.name || name, shape: spec.shape, rank,
      lines: slots.map((sl) => (resolved.stats || []).find((s) => s.slot === sl.slot)?.text).filter(Boolean),
      bonuses: spec.bonuses.map((b) => ({ id: b.id, roll: Math.round(b.roll * 1000) / 1000 })),
      malus: spec.malus ? { id: spec.malus.id, roll: Math.round(spec.malus.roll * 1000) / 1000 } : null,
    },
  };
}

// ---- headless capacity, polarity and Forma math for build info cards --------
const HEADLESS_POL_ART = new Set(["Madurai", "Naramon", "Vazarin", "Zenurik", "Unairu", "Penjaga", "Umbra", "Omni"]);
const headlessPolCap = (s) => (s ? String(s).replace(/^./, (c) => c.toUpperCase()) : "");
const headlessPolUrl = (p) => `/pol/${p === "Omni" ? "Any" : p}_Pol.${p === "Omni" ? "png" : "svg"}`;
const headlessPolGlyph = (pol) => {
  const p = headlessPolCap(pol);
  if (!p) return "";
  return HEADLESS_POL_ART.has(p)
    ? `<img class="pol" src="${headlessPolUrl(p)}" alt="${headlessEsc(p)}"/>`
    : `<span class="pol pol-txt">${headlessEsc(p.slice(0, 1))}</span>`;
};
function headlessSlotDrain(base, modPol, slotPol) {
  const sp = headlessPolCap(slotPol), mp = headlessPolCap(modPol);
  if (!sp) return base;
  if (sp === "Omni") return mp === "Umbra" ? base : Math.ceil(base / 2);
  if (sp === mp) return Math.ceil(base / 2);
  return Math.round(base * 1.25);
}
function headlessModDrain(m, rank) {
  if (!m) return 0;
  if (m.riven) return m.drain;
  const max = m.max_rank || 0;
  const r = rank == null ? max : Math.max(0, Math.min(max, rank));
  return (m.drain || 0) - max + r;
}
function headlessGrantDrain(base, modPol, slotPol) {
  const sp = headlessPolCap(slotPol), mp = headlessPolCap(modPol);
  if (!sp) return base;
  return sp === mp || sp === "Omni" ? base * 2 : Math.floor(base * 0.8);
}
function headlessSlotFit(modPol, slotPol) {
  const sp = headlessPolCap(slotPol), mp = headlessPolCap(modPol);
  if (!sp) return "";
  if (sp === "Omni") return mp === "Umbra" ? "" : "matched";
  return sp === mp ? "matched" : "mismatched";
}
function headlessFormaText(f) {
  if (!f) return "";
  return [`${f.regular} Forma`, f.umbra ? `${f.umbra} Umbra` : null, f.omni ? `${f.omni} Omni` : null]
    .filter(Boolean).join(" · ");
}
function headlessPoolForma(slots, innatePols) {
  const need = {}, pool = {};
  let umbra = 0, omni = 0, innateUmbra = 0, innateOmni = 0;
  (slots || []).forEach((s) => {
    const p = headlessPolCap(s && s.pol);
    if (!p) return;
    if (p === "Omni") omni++;
    else if (p === "Umbra") umbra++;
    else need[p] = (need[p] || 0) + 1;
  });
  (innatePols || []).forEach((raw) => {
    const p = headlessPolCap(raw);
    if (!p) return;
    if (p === "Omni") innateOmni++;
    else if (p === "Umbra") innateUmbra++;
    else pool[p] = (pool[p] || 0) + 1;
  });
  let added = 0, removed = 0;
  for (const p of new Set([...Object.keys(need), ...Object.keys(pool)])) {
    const d = (need[p] || 0) - (pool[p] || 0);
    if (d > 0) added += d; else removed -= d;
  }
  return { regular: Math.max(added, removed), umbra: Math.max(0, umbra - innateUmbra), omni: Math.max(0, omni - innateOmni) };
}
function headlessWeaponForma(w, slots, rules = {}) {
  const base = headlessPoolForma((slots || []).filter((_, i) => i !== HEADLESS_STANCE), (w.innate_polarities || []).slice(0, 9));
  const stancePol = headlessPolCap((slots || [])[HEADLESS_STANCE]?.pol) || "";
  const innateStance = headlessPolCap(w.stance_polarity) || "";
  const stanceForma = w.fixed_stance ? 0 : (stancePol !== innateStance ? 1 : 0);
  const regular = base.regular + stanceForma;
  const owed = rules.reach_max_rank !== false ? (w.forma_min || 0) : 0;
  const floor = Math.max(0, owed - regular - base.umbra - base.omni);
  return { regular: regular + floor, umbra: base.umbra, omni: base.omni };
}
function headlessWeaponInvestment(say, w, slots, riven, rules = {}) {
  const card = headlessModOf(say.meta);
  const has = new Set(w.mods || []);
  const hasExilus = w.has_exilus_slot !== false;
  let used = 0;
  for (let i = 0; i < (hasExilus ? 9 : 8); i++) {
    const s = (slots || [])[i];
    if (!s || !s.mod) continue;
    if (String(s.mod).startsWith("riven:")) {
      const spec = (riven && riven(s.mod)?.spec) || {};
      const r = spec.rank ?? s.rank ?? 8;
      used += headlessSlotDrain(2 + 2 * r, spec.polarity || "madurai", s.pol);
    } else if (has.has(s.mod)) {
      const m = card(s.mod);
      if (m) used += headlessSlotDrain(headlessModDrain(m, s.rank), m.polarity, s.pol);
    }
  }
  const st = (slots || [])[HEADLESS_STANCE];
  const stMod = st && st.mod && has.has(st.mod) ? card(st.mod) : null;
  const grant = stMod ? headlessGrantDrain(5, stMod.polarity, st.pol) : 0;
  const forma = headlessWeaponForma(w, slots, rules);
  const maxRank = w.max_rank || 30;
  const total = forma.regular + forma.umbra + forma.omni;
  const rank = rules.reach_max_rank !== false ? maxRank : Math.min(maxRank, 30 + 2 * total);
  const cap = rank * (rules.catalyst !== false ? 2 : 1) + grant;
  return { used, cap, forma };
}
/// Plan single-loadout slot polarities for an unpolarized weapon build
/// (mirroring `engine::rules::capacity::fit`), keeping each mod in its slot
/// and parking leftover innate polarities on empty slots.
function headlessPlanWeaponSlots(meta, w, rawSlots, riven, rules = {}) {
  const card = headlessModOf(meta);
  const has = new Set(w.mods || []);
  const hasExilus = w.has_exilus_slot !== false;
  const slotCount = hasExilus ? 9 : 8;
  const slots = Array.from({ length: 10 }, (_, i) => {
    const s = (rawSlots || [])[i];
    return s ? { mod: s.mod || null, pol: null, rank: s.rank ?? null } : { mod: null, pol: null, rank: null };
  });
  if (w.fixed_stance && !slots[HEADLESS_STANCE].mod) {
    slots[HEADLESS_STANCE] = { mod: w.fixed_stance, pol: headlessPolCap(w.stance_polarity) || null, rank: null };
  }
  const innateSlots = Array.from({ length: slotCount }, (_, i) => headlessPolCap((w.innate_polarities || [])[i]) || null);
  const mods = [];
  for (let i = 0; i < slotCount; i++) {
    const s = slots[i];
    if (!s.mod) continue;
    if (String(s.mod).startsWith("riven:")) {
      const spec = (riven && riven(s.mod)?.spec) || {};
      const rank = spec.rank ?? s.rank ?? 8;
      mods.push({ idx: i, baseDrain: 2 + 2 * rank, polarity: headlessPolCap(spec.polarity || "Madurai") });
    } else if (has.has(s.mod)) {
      const m = card(s.mod);
      if (m) mods.push({ idx: i, baseDrain: headlessModDrain(m, s.rank), polarity: headlessPolCap(m.polarity) });
    }
  }
  const stSlot = slots[HEADLESS_STANCE];
  const stMod = stSlot.mod && has.has(stSlot.mod) ? card(stSlot.mod) : null;
  const innateStance = headlessPolCap(w.stance_polarity) || null;
  const stance = stMod ? { modPol: headlessPolCap(stMod.polarity), slotPol: innateStance, fixed: !!w.fixed_stance } : null;
  const baseMaxRank = w.max_rank || 30;
  const maxForma = Math.ceil(Math.max(0, baseMaxRank - 30) / 2);
  const catalyst = rules.catalyst !== false;
  const polarizeToMax = rules.reach_max_rank !== false;
  const grantFirst = rules.grant_slot_first !== false;
  const useOmni = rules.omni_forma === "preferred";
  const umbraMode = rules.umbra_forma || "when_needed";
  const rankAfter = (f) => Math.min(baseMaxRank, 30 + 2 * f);
  const capFor = (rank, granted) => rank * (catalyst ? 2 : 1) + granted;
  const order = mods.map((_, i) => i).sort((a, b) => mods[b].baseDrain - mods[a].baseDrain);
  const basePool = innateSlots.filter(Boolean);
  const poolSize = basePool.length;
  const spareSlots = slotCount - mods.length;

  function planSpending(cap, useUmbra, atLeast) {
    if (mods.length > slotCount) return null;
    const pool = basePool.slice();
    const matched = Array(mods.length).fill(false);
    const innateMatch = Array(mods.length).fill(false);
    for (const i of order) {
      const pos = pool.indexOf(mods[i].polarity);
      if (pos >= 0) { pool.splice(pos, 1); matched[i] = true; innateMatch[i] = true; }
    }
    const placedPol = (m) => (useOmni && m.polarity !== "Umbra" ? "Omni" : m.polarity);
    let regular = 0, omni = 0, umbra = 0;
    const buildLayout = () => {
      const taken = matched.reduce((n, x) => n + Number(x), 0);
      const forced = Math.max(0, poolSize - (taken + spareSlots));
      const victims = mods.map((_, i) => i).filter((i) => !matched[i])
        .sort((a, b) => mods[a].baseDrain - mods[b].baseDrain).slice(0, forced);
      const out = mods.map((m, i) => (!matched[i] ? null : innateMatch[i] ? m.polarity : placedPol(m)));
      victims.forEach((i, n) => { out[i] = pool[n]; });
      const keepEmpty = Math.min(spareSlots, Math.max(0, pool.length - forced - regular));
      return { out, leftover: pool.slice(forced, forced + keepEmpty) };
    };
    const totalDrain = () => {
      const { out } = buildLayout();
      return mods.reduce((sum, m, i) => sum + headlessSlotDrain(m.baseDrain, m.polarity, out[i]), 0);
    };
    const affordable = (m) => m.polarity !== "Umbra" || useUmbra;
    const buy = (i) => {
      matched[i] = true;
      if (mods[i].polarity === "Umbra") umbra++;
      else if (useOmni) omni++;
      else regular++;
    };
    while (totalDrain() > cap) {
      const next = order.find((i) => !matched[i] && affordable(mods[i]));
      if (next == null) return null;
      buy(next);
    }
    while (regular + omni + umbra < atLeast) {
      const next = order.find((i) => !matched[i] && affordable(mods[i]));
      if (next == null) break;
      buy(next);
    }
    const { out, leftover } = buildLayout();
    return { out, leftover, total: regular + omni + umbra };
  }

  function fitExactly(useUmbra, stanceSlot) {
    const granted = stanceSlot ? headlessGrantDrain(5, stanceSlot.modPol, stanceSlot.slotPol) : 0;
    const extraStance = stanceSlot && stanceSlot.slotPol !== innateStance ? 1 : 0;
    const stancePol = stanceSlot ? stanceSlot.slotPol : innateStance;
    const planAt = (f) => {
      const p = planSpending(capFor(rankAfter(f), granted), useUmbra, 0);
      return p ? { ...p, total: p.total + extraStance, stancePol } : null;
    };
    if (maxForma === 0 || polarizeToMax) {
      const spend = polarizeToMax ? maxForma : 0;
      const p = planSpending(capFor(rankAfter(spend), granted), useUmbra, Math.max(0, spend - extraStance));
      return p ? { ...p, total: p.total + extraStance, stancePol } : null;
    }
    const atMax = planAt(maxForma);
    if (atMax && atMax.total >= maxForma) return atMax;
    for (let f = extraStance; f <= maxForma; f++) {
      const p = planAt(f);
      if (p && p.total === f) return p;
    }
    return atMax;
  }

  function tryPlan(useUmbra) {
    if (!stance) return fitExactly(useUmbra, null);
    const asIs = fitExactly(useUmbra, stance);
    if (!grantFirst || stance.fixed || stance.slotPol === stance.modPol || stance.slotPol === "Omni") return asIs;
    const polarized = fitExactly(useUmbra, { ...stance, slotPol: useOmni ? "Omni" : stance.modPol });
    if (asIs && polarized) return asIs.total === 0 ? asIs : polarized;
    return asIs || polarized;
  }

  const initUmbra = umbraMode === "allowed";
  let fitted = tryPlan(initUmbra);
  if (!fitted && !initUmbra && umbraMode !== "never" && mods.some((m) => m.polarity === "Umbra")) {
    fitted = tryPlan(true);
  }
  if (fitted) {
    mods.forEach((m, i) => { slots[m.idx].pol = fitted.out[i]; });
    const rest = fitted.leftover.slice();
    const emptyIdx = [];
    for (let i = 0; i < slotCount; i++) if (!slots[i].mod) emptyIdx.push(i);
    for (const i of emptyIdx) {
      const pos = innateSlots[i] ? rest.indexOf(innateSlots[i]) : -1;
      if (pos >= 0) slots[i].pol = rest.splice(pos, 1)[0];
    }
    for (const i of emptyIdx) {
      if (!slots[i].pol && rest.length) slots[i].pol = rest.shift();
    }
    slots[HEADLESS_STANCE].pol = fitted.stancePol;
  } else {
    for (let i = 0; i < slotCount; i++) slots[i].pol = innateSlots[i];
    slots[HEADLESS_STANCE].pol = innateStance;
  }
  return { slots, investment: headlessWeaponInvestment({ meta }, w, slots, riven, rules) };
}
function headlessModTooltip(c) {
  const parts = [];
  if (c.slot != null) parts.push(`#${c.slot}`);
  if (c.label) parts.push(c.label);
  if (c.maxRank > 0 && c.rank != null) parts.push(`R${c.rank}/${c.maxRank}`);
  if (c.grant != null) {
    parts.push(c.baseDrain != null && c.baseDrain !== c.grant ? `${c.baseDrain} → +${c.grant}` : `+${c.grant}`);
  } else if (c.drain != null) {
    parts.push(c.baseDrain != null && c.baseDrain !== c.drain ? `${c.baseDrain} → ${c.drain}` : String(c.drain));
  }
  if (c.pol) parts.push(headlessPolCap(c.pol));
  return parts.join(" · ");
}

function headlessFindMods({ weapon, query = "", slot, limit = 12 }, host) {
  const w = headlessWeapon(host, weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  const card = headlessModOf(meta);
  const onScreen = host.screen_weapon() === w.id;
  const pool = onScreen && host.screen_mods ? host.screen_mods() : (w.mods || []).map(card).filter(Boolean);
  const i = slot == null ? null : headlessSeatIndex(slot);
  const locales = host.names();
  const q = String(query || "").normalize("NFKC");
  const hits = pool.filter((m) => (i == null || headlessModFits(m, i))
    && (!q || headlessHit(headlessItemAliases("mods", m, locales).map((s) => String(s).normalize("NFKC")), q)));
  return {
    weapon: w.id,
    found: hits.length,
    rows: hits.slice(0, limit).map((m) => ({
      id: m.id, name: m.name, polarity: m.polarity, max_rank: m.max_rank,
      drain: onScreen && host.screen_mod_drain ? host.screen_mod_drain(m) : m.drain,
      ...(m.exilus ? { exilus: true } : {}), ...(m.stance ? { stance: true } : {}),
      effects: (m.effects || []).slice(0, 4),
    })),
    ...(hits.length > limit ? { more: hits.length - limit } : {}),
  };
}

function headlessFindArcanes({ weapon, query = "", seat = 0, limit = 12 }, host) {
  const w = headlessWeapon(host, weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  const poolName = (w.arcane_pools || [])[seat];
  const allowed = w.arcanes;
  const pool = !poolName ? [] : (meta.arcanes || []).filter((a) =>
    a.id !== "none" && headlessArcaneSeats(a).includes(poolName)
    && (allowed ? allowed.includes(a.id) : !(a.equip_classes || []).length || a.equip_classes.includes(w.class)));
  const locales = host.names();
  const q = String(query || "").normalize("NFKC");
  const hits = pool.filter((a) => !q || headlessHit(
    headlessItemAliases("arcanes", a, locales).concat(headlessArcaneEffects(a, a.max_rank))
      .map((s) => String(s).normalize("NFKC")), q));
  return {
    weapon: w.id, seat,
    found: hits.length,
    rows: hits.slice(0, limit).map((a) => ({
      id: a.id, name: a.name, max_rank: a.max_rank,
      effects: headlessArcaneEffects(a, a.max_rank).slice(0, 4),
    })),
    ...(hits.length > limit ? { more: hits.length - limit } : {}),
  };
}

async function headlessBuildLink({ build, exilus, riven }, host) {
  const b = build || host.screen_build();
  if (!b) return headlessNo("missing_argument", { argument: "build", wants: "object" });
  const w = headlessWeapon(host, b.weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  let rivenEntry = null;
  const cleanMods = (b.mods || []).filter((x) => x && x !== BOARD_RIVEN_SLOT);
  const hadPlaceholder = (b.mods || []).includes(BOARD_RIVEN_SLOT);
  if (riven) {
    const res = await headlessResolveRivenText(meta, w, riven, host);
    if (res.ok === false) return res;
    rivenEntry = res;
  }
  let axes;
  try {
    axes = headlessStateAxes(meta, { ...b, mods: cleanMods }, w.id, exilus);
  } catch (e) {
    return headlessNo("invalid_build", { because: String((e && e.message) || e) });
  }
  if (rivenEntry) {
    const empty = axes.slots.slice(0, 8).findIndex((s) => !s.mod);
    if (empty < 0) {
      return headlessNo("slots_full", {
        because: hadPlaceholder ? "too many mods alongside the riven placeholder"
          : "all 8 main mod slots are occupied; remove one mod to seat the riven",
      });
    }
    axes.slots[empty] = { mod: "riven:link", pol: null, rank: rivenEntry.spec.rank };
  }
  const wire = {
    ...headlessSeat(meta, { weapon: w.id, ...axes }),
    ...(rivenEntry ? { rivens: [{ id: "link", name: rivenEntry.name, spec: rivenEntry.spec }] } : {}),
  };
  const panel = await host.api("/api/panel", wire);
  if (!panel || panel.ok === false) {
    return headlessNo("invalid_build", { because: panel ? panel.error : "no answer" });
  }
  const code = headlessShareCode(meta, w, axes, rivenEntry);
  const url = `${host.origin}${headlessWeaponPath(meta.weapons || [], w.id)}?b=${code}`;
  return {
    weapon: w.id,
    url,
    ...(rivenEntry ? { riven: rivenEntry.summary } : {}),
    note: "Open this link in WFSim to simulate the fight, optimize locally in the browser, or save the build to a WFSim account.",
  };
}
