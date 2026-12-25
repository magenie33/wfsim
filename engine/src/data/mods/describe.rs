use super::*;

/// Display info for a mod's DESCRIPTION at any rank: the X-templated game
/// text plus the (rank0, rankMax) pair of every rank-VARYING effect, in
/// yaml order. The description's `X`s map to these in order (extra varying
/// effects beyond the X count are hidden stats — Amalgam Barrel Diffusion's
/// acrobatic speed — and are correctly left unconsumed at the tail).
#[derive(Debug, Clone)]
pub struct ModDescInfo {
    pub description: crate::prose::Prose,
    pub xvals: Vec<(f64, f64)>,
    pub max_rank: u32,
    exact_ladders: Vec<(usize, Vec<f64>)>,
}

impl ModDescInfo {
    /// Fill each placeholder from its exact ladder or interpolate its endpoints.
    pub fn at(&self, rank: u32) -> String {
        let r = rank.min(self.max_rank) as f64;
        let m = self.max_rank.max(1) as f64;
        let mut vals: Vec<f64> = self.xvals.iter().map(|(a, b)| a + (b - a) * r / m).collect();
        for (slot, values) in &self.exact_ladders {
            vals[*slot] = values[rank.min(self.max_rank) as usize];
        }
        crate::model::fill_x(self.description.shown(), &vals)
    }
}

/// Description info by mod id — the VERBATIM in-game text with each `X`
/// filled, which is what the picker and a configured slot display.
///
/// Covers EVERY class. Scanning one directory silently falls every other pool
/// back to the engine's modeled effect lines, which state only what the ENGINE
/// models — so anything unmodeled on a mod vanishes from the UI and the card
/// reads as doing less than it does. None means the file genuinely has no
/// `description`, and the caller falls back to the effect lines.
/// Where in `hay` this effect is SPOKEN ABOUT, if it is at all.
///
/// A kind reads `<what>_<qualifiers>` and a card names the `<what>`:
/// `life_steal_on_own_damage` is written "Life Steal", `status_chance_bonus` is
/// written "Status Chance". So the longest form is tried first and trailing
/// words are dropped until one is found — never below two words, because a lone
/// word matches too easily to be evidence of anything.
///
/// A syndicate radial is named by its SYNDICATE (Purity, Truth); "syndicate
/// radial" appears on no card.
pub(crate) fn effect_spoken_at(e: &Value, hay: &str) -> Option<usize> {
    let kind = e.get("kind").and_then(Value::as_str)?;
    if ["elemental_damage_bonus", "combined_element_bonus", "post_coalesce_element"].contains(&kind) {
        if let Some(at) = e.get("element").and_then(Value::as_str).and_then(|name| hay.find(name)) {
            return Some(at);
        }
    }
    if kind == "syndicate_radial" {
        let sy = e.get("syndicate").and_then(Value::as_str)?.to_lowercase();
        return hay.find(&sy);
    }
    let words: Vec<&str> = kind
        .trim_end_matches("_bonus")
        .trim_end_matches("_reduction")
        .split('_')
        .collect();
    let floor = if words.len() <= 1 { 1 } else { 2 };
    (floor..=words.len())
        .rev()
        .find_map(|take| hay.find(&words[..take].join(" ")))
}

/// The effect kinds on this mod that the loader DROPPED — what the card must
/// admit it does not do.
///
/// `effect()` is a `filter_map`, so an effect it cannot build simply vanishes
/// and the mod loads as one that silently does less than its card says. Two
/// kinds say so on purpose (`unmodeled`, `out_of_scope`) and the ModDef carries
/// a flag for each; this covers the third case, a mod that is PARTLY modelled.
///
/// DERIVED, never listed: it re-asks `effect()` the same question the loader
/// asked, so a mod that starts dropping an effect discloses it without anyone
/// noticing they should come back here (memory: derive triggers, don't list
/// them).
pub fn unmodeled_effects(id: &str) -> &'static [String] {
    static MAP: OnceLock<std::collections::HashMap<String, Vec<String>>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for (_, text) in crate::data::files_under("mods/") {
            let Ok(mf) = serde_norway::from_str::<ModFile>(text) else { continue };
            let dropped: Vec<String> = mf
                .effects
                .iter()
                .filter(|e| effect(&mf.id, e).is_none())
                .filter_map(|e| e.get("kind").and_then(Value::as_str))
                // The two that already have their own flag and their own line
                // on the card.
                .filter(|k| *k != "unmodelled" && *k != "out_of_scope")
                // `life_steal_on_own_damage` -> "life steal on own damage": the
                // kind IS the description, in the vocabulary the yaml chose.
                .map(|k| k.replace('_', " "))
                .collect();
            if !dropped.is_empty() {
                map.insert(mf.id.clone(), dropped);
            }
        }
        map
    })
    .get(id)
    .map_or(&[], |v| v.as_slice())
}

/// Explicit unsupported clauses on a card whose other effects are simulated.
pub fn unmodeled_clauses(id: &str) -> &'static [String] {
    static MAP: OnceLock<BTreeMap<String, Vec<String>>> = OnceLock::new();
    MAP.get_or_init(|| {
        crate::data::files_under("mods/")
            .filter_map(|(path, text)| {
                let mf: ModFile = serde_norway::from_str(text).ok()?;
                if !mf.effects.iter().any(|e| effect(&mf.id, e).is_some()) {
                    return None;
                }
                let clauses = mf.effects.iter()
                    .filter(|e| e.get("kind").and_then(Value::as_str) == Some("unmodelled"))
                    .map(|e| crate::prose::Prose::read(e, "clause")
                        .unwrap_or_else(|| panic!("{path}: a partly modelled card names its unsupported clause"))
                        .shown().to_string())
                    .collect::<Vec<_>>();
                Some((mf.id, clauses))
            })
            .collect()
    }).get(split_rank(id).0).map_or(&[], |clauses| clauses.as_slice())
}

pub fn desc_info(id: &str) -> Option<&'static ModDescInfo> {
    static INFO: OnceLock<std::collections::HashMap<String, ModDescInfo>> = OnceLock::new();
    INFO.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        for (_, text) in crate::data::files_under("mods/") {
            let Ok(mut mf) = serde_norway::from_str::<ModFile>(text) else { continue };
            let Some(desc) = mf.description else { continue };
            mf.effects = mf.effects.iter().map(|e| super::parse::description_inputs(e, mf.max_rank)).collect();
            // Values are matched to placeholders by KIND and by SENTENCE,
            // never by position in a flat queue.
            //
            // A `X%`-style placeholder opens the next effect that has a
            // rank-varying value; "for Xs" and "up to Xx" then describe THAT
            // effect. Position alone put Galvanized Crosshairs' 12-second
            // duration into its crit slot — "+1200% Critical Chance" — because
            // that description spells its duration out and offers no slot for
            // it, so everything after shifted up one. A flat per-kind queue
            // gets Galvanized Scope wrong the same way: its first buff carries
            // `max_stacks: 1` that the text never mentions, and the one "Xx"
            // in the sentence belongs to the second buff.
            //
            // Constants ride as (v, v) so `at(rank)` interpolates them to
            // themselves. A placeholder with nothing to fill it STOPS the fill,
            // so it stays visible and
            // `desc_info_fills_every_x_across_the_pool` fails, rather than a
            // wrong-kind value quietly taking the slot.
            let varying = |e: &Value| {
                if e.get("weapons").is_some() {
                    return None;
                }
                match (
                    f(e, "card_rank0").or_else(|| f(e, "rank0")),
                    f(e, "card_rankMax").or_else(|| f(e, "rankMax")),
                ) {
                    (Some(a), Some(b)) if (a - b).abs() > 1e-12 => Some((a, b)),
                    _ => None,
                }
            };
            // EVERY LADDER an effect has, in order: its value, then each
            // `<field>_rank0` the fight reads (`parse::field_ladders`) — so one
            // effect can answer several placeholders, Dreamer's Wrath's chance
            // and its crit damage, the way the fight reads both.
            let ladders = |e: &Value| -> Vec<(f64, f64)> {
                varying(e)
                    .into_iter()
                    .chain(
                        super::parse::field_ladders(e)
                            .into_iter()
                            .map(|(_, a, b)| (a, b))
                            .filter(|(a, b)| (a - b).abs() > 1e-12),
                    )
                    .collect()
            };
            // `duration` (buff) and `duration_seconds` (on_equip_buff) are the
            // same slot in the sentence; a mod carries one or neither. A
            // duration that RAMPS with rank (Argon Scope: 2s -> 9s) also states
            // `duration_rank0` — without it the card read "for 9s" at every
            // rank, a rank-varying value shown as a constant.
            let dur = |e: &Value| {
                let d = n(e, "duration").or_else(|| n(e, "duration_seconds"))?;
                Some((n(e, "duration_rank0").unwrap_or(d), d))
            };
            // The card's own lines, lowercased once: a `Value` placeholder asks
            // about the effect its LINE names, and only falls back to position
            // when the line names nothing.
            let lines: Vec<String> = desc.shown().lines().map(str::to_lowercase).collect();
            let x_line = crate::model::x_lines(desc.shown());
            let mut xvals: Vec<(f64, f64)> = Vec::new();
            let mut exact_ladders = Vec::new();
            let mut ei: Option<usize> = None; // the effect the sentence is on
            let mut used: Vec<usize> = Vec::new();
            for (xi, kind) in crate::model::x_kinds(desc.shown()).into_iter().enumerate() {
                use crate::model::XKind;
                // Seek forward to an effect that can answer this placeholder;
                // a `Value` always moves on, the others stay put once the
                // sentence has an effect to describe.
                let seek = |from: usize, pick: &dyn Fn(&Value) -> bool| {
                    (from..mf.effects.len()).find(|&i| pick(&mf.effects[i]))
                };
                let used_before = used.len();
                let next = match kind {
                    XKind::Value => {
                        // BY NAME FIRST. Position alone made the yaml's effect
                        // ORDER an unwritten part of the card's meaning, and
                        // Winds of Purity broke it the day it was written: its
                        // radial was listed first while the card says "+X% Life
                        // Steal" first, so the two ladders landed in each
                        // other's slots and it printed "+100% Life Steal /
                        // +0.2 Purity" for the wiki's "+20% / +1". Both wrong,
                        // both the kind of number a mod could have.
                        let left = |i: usize, used: &[usize]| {
                            ladders(&mf.effects[i]).len() > used.iter().filter(|&&u| u == i).count()
                        };
                        let named = x_line.get(xi).and_then(|&l| lines.get(l)).and_then(|line| {
                            (0..mf.effects.len()).find(|&i| {
                                left(i, &used) && effect_spoken_at(&mf.effects[i], line).is_some()
                            })
                        });
                        ei = named.or_else(|| {
                            (ei.unwrap_or(0)..mf.effects.len()).find(|&i| left(i, &used))
                        });
                        ei.map(|i| {
                            let k = used.iter().filter(|&&u| u == i).count();
                            used.push(i);
                            ladders(&mf.effects[i])[k]
                        })
                    }
                    XKind::Duration => {
                        if ei.is_none() {
                            ei = seek(0, &|e| dur(e).is_some());
                        }
                        // SECONDS THAT ARE THE VALUE — Body Count's "+Xs Combo
                        // Duration" — where no effect lasts for them: the next
                        // rank-varying value, the way a stack cap falls back.
                        ei.and_then(|i| dur(&mf.effects[i])).or_else(|| {
                            let left = |i: usize| {
                                ladders(&mf.effects[i]).len() > used.iter().filter(|&&u| u == i).count()
                            };
                            ei = (0..mf.effects.len()).find(|&i| left(i));
                            ei.map(|i| {
                                let k = used.iter().filter(|&&u| u == i).count();
                                used.push(i);
                                ladders(&mf.effects[i])[k]
                            })
                        })
                    }
                    XKind::Stacks => {
                        if ei.is_none() {
                            ei = seek(0, &|e| n(e, "max_stacks").is_some());
                        }
                        if let Some(values) = ei
                            .and_then(|i| mf.effects[i].get("max_stacks_by_rank"))
                            .and_then(Value::as_sequence)
                        {
                            exact_ladders.push((
                                xi,
                                values.iter().map(|v| v.as_f64().expect("numeric stack cap")).collect(),
                            ));
                        }
                        // A stack CAP that scales with rank (Aerial Ace's
                        // 1x -> 6x) is a rank-varying value, not a constant.
                        ei.and_then(|i| n(&mf.effects[i], "max_stacks"))
                            .map(|s| (s, s))
                            .or_else(|| {
                                ei = seek(ei.map_or(0, |i| i + 1), &|e| varying(e).is_some());
                                ei.and_then(|i| varying(&mf.effects[i]))
                            })
                    }
                };
                match next {
                    Some(v) => {
                        if used.len() > used_before {
                            let i = used[used_before];
                            let e = &mf.effects[i];
                            let ordinal = used[..used_before].iter().filter(|&&u| u == i).count();
                            if ordinal == 0 && varying(e).is_some() && e.get("card_rank0").is_none() {
                                if let Some(values) = e.get("rank_values").and_then(Value::as_sequence) {
                                    exact_ladders.push((xi, values.iter().map(|v| v.as_f64().expect("numeric rank value")).collect()));
                                }
                            }
                            if let Some(index) = ordinal.checked_sub(usize::from(varying(e).is_some())) {
                                if let Some((field, _, _)) = super::parse::field_ladders(e).into_iter()
                                    .filter(|(_, a, b)| (a - b).abs() > 1e-12).nth(index)
                                {
                                    if let Some(values) = e.get(format!("{field}_by_rank")).and_then(Value::as_sequence) {
                                        exact_ladders.push((xi, values.iter().map(|v| v.as_f64().expect("numeric field ladder")).collect()));
                                    }
                                }
                            }
                        }
                        xvals.push(v);
                    }
                    None => break,
                }
            }
            map.insert(
                mf.id,
                ModDescInfo { description: desc, xvals, exact_ladders, max_rank: mf.max_rank },
            );
        }
        map
    })
    .get(id)
}

/// Whether the card deliberately refuses every rank below its maximum.
pub fn lower_ranks_unmodelled(id: &str) -> bool {
    static CARDS: OnceLock<std::collections::BTreeSet<String>> = OnceLock::new();
    CARDS.get_or_init(|| crate::data::files_under("mods/")
        .filter_map(|(_, text)| serde_norway::from_str::<ModFile>(text).ok())
        .filter(|mf| mf.lower_ranks_unmodelled)
        .map(|mf| mf.id)
        .collect()).contains(split_rank(id).0)
}

/// Modeled engine effect lines at every rank `0..=max_rank`, using the exact
/// `effect_at_rank` + `effect` + `ModEffect::describe` pipeline as [`at_rank`]
/// without leaking ranked `ModDef` instances. Absent for single-rank cards,
/// `lower_ranks_unmodelled` cards, and cards whose modeled lines do not vary.
pub fn describe_ranks(id: &str) -> Option<&'static [Vec<String>]> {
    static RANKS: OnceLock<BTreeMap<String, Vec<Vec<String>>>> = OnceLock::new();
    RANKS
        .get_or_init(|| {
            let mut map = BTreeMap::new();
            for (_, text) in crate::data::files_under("mods/") {
                let Ok(mf) = serde_norway::from_str::<ModFile>(text) else { continue };
                if mf.max_rank == 0 || mf.lower_ranks_unmodelled || mf.effects.is_empty() {
                    continue;
                }
                let ranks: Vec<Vec<String>> = (0..=mf.max_rank)
                    .map(|r| {
                        mf.effects
                            .iter()
                            .map(|e| super::parse::effect_at_rank(e, r, mf.max_rank))
                            .filter_map(|e| super::parse::effect(&mf.id, &e))
                            .map(|e| e.describe())
                            .collect()
                    })
                    .collect();
                if ranks.windows(2).any(|w| w[0] != w[1]) {
                    map.insert(mf.id, ranks);
                }
            }
            map
        })
        .get(split_rank(id).0)
        .map(Vec::as_slice)
}
