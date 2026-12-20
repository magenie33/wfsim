// SPDX-License-Identifier: AGPL-3.0-or-later
//! `/api/optimize` and `/api/opt-buffs`: the scoped search, validated up front
//! and run to completion by the caller's transport.

use serde_json::{json, Value};
use wfsim_engine::model::WeaponBase;
use wfsim_engine::model::{ModDef, StackPolicy};
use wfsim_optimizer::{
    enumerate_candidates_observed, run_funnel, schedule_to, Candidate, Constraints, FunnelState,
    Job, Scenario,
};
use wfsim_engine::fight::Summary;
use crate::buffs::{BuffMeta, arcane_at_rank, arcane_in_pools, buffs_json, enumerate_buffs, evo_buffs};
use crate::fight::parse_fight;
use crate::weapon_options::valence_element_of;
use crate::registry::{WeaponInfo, form_unlock_evo, innate_slots_for, mod_not_here, weapon, wspec};
use crate::request::{err_json, get_u32};
use crate::rivens::{mod_pool_with_rivens, riven_stat_ids_ok};
use crate::tenno::tenno_from;

mod quick;
mod requirements;
mod final_constraints;
mod builds;
mod prepared;
mod stance;
pub mod final_dispatch;
mod final_round;
mod carry;

pub use builds::BuildStream;
pub use final_round::{FinalRound, FinalScore};

/// Numeric shard/shards are the legacy search partition; array-valued shards belong to the scene.
pub(crate) fn search_partition(v: &Value) -> (u32, u32) {
    let partition = &v["search_partition"];
    let count = partition["count"].as_u64().or_else(|| v["shards"].as_u64()).unwrap_or(1);
    let index = partition["index"].as_u64().or_else(|| v["shard"].as_u64()).unwrap_or(0);
    (index.min(63) as u32, count.clamp(1, 64) as u32)
}

pub(crate) fn task_request(v: &Value) -> Result<Value, Value> {
    let plan = parse_optimize(v)?;
    let mut out = v.clone();
    for (key, value) in [("candidate_runs", json!(plan.candidate_runs)), ("finalists", json!(plan.finalists)),
        ("max_evals", json!(plan.max_evals)), ("search_partition", json!({"index": plan.shard, "count": plan.shards}))] {
        out[key] = value;
    }
    Ok(out)
}

pub fn optimize_check_json(v: &Value) -> Value { final_constraints::check(v) }
#[cfg(test)]
mod requirements_tests;
#[cfg(test)]
mod stance_tests;

// All buffs the scope could produce (union over every fixed/search mod + every
// searched arcane + the weapon passive) — the optimizer's buff panel enumerates
// over the WHOLE scope, not one build. `apply_buff_config` applies each per
// candidate where present.
pub fn opt_buffs_json(v: &Value) -> Value {
    if v.get("global").and_then(Value::as_bool) == Some(true) {
        return crate::scenario_catalog::buff_catalog_json();
    }
    let info = match crate::registry::weapon_of(v) {
        Ok(info) => info,
        Err(no) => return no,
    };
    fn merge(out: &mut Vec<BuffMeta>, list: Vec<BuffMeta>) {
        for b in list {
            if !out.iter().any(|x| x.id == b.id) {
                out.push(b);
            }
        }
    }
    let mut ids: Vec<String> = Vec::new();
    // REQUIRED mods, kept apart: only a mod in every build may lock a stat and
    // suppress another mod's buff card. A "search" mark is a candidate, and one
    // candidate's `disables:` says nothing about the builds without it.
    let mut required: Vec<String> = Vec::new();
    if let Some(obj) = v.get("mods").and_then(|x| x.as_object()) {
        for (id, st) in obj {
            if matches!(st.as_str(), Some("fixed") | Some("search")) {
                ids.push(id.clone());
            }
            if st.as_str() == Some("fixed") {
                required.push(id.clone());
            }
        }
    }
    ids.sort();
    ids.dedup();
    required.sort();
    required.dedup();
    // Rivens the request carries join the searchable pool like any mod.
    if let Err(e) = riven_stat_ids_ok(v, info) {
        return err_json(e);
    }
    // The WIDEST pool (nothing installed): this lists the buffs a scope could
    // produce, and a mod only some evolution variants can equip still produces
    // its buff in the variants that can.
    let full = mod_pool_with_rivens(v, info, &[]);
    let refs: Vec<&ModDef> = full
        .iter()
        .filter(|m| ids.iter().any(|id| id.as_str() == m.id))
        .collect();
    let mut out: Vec<BuffMeta> = Vec::new();
    let none = wfsim_engine::data::arcanes::ArcaneFx::none();
    let arc_base = crate::buffs::arcane_base(info);
    let tenno = tenno_from(v, info);
    let always: Vec<&ModDef> = full
        .iter()
        .filter(|m| required.iter().any(|id| id.as_str() == m.id))
        .collect();
    merge(&mut out, enumerate_buffs(&refs, &always, &none, info, &tenno));
    // The scope is a MARK MAP (id -> "search" | "fixed"), the same shape as
    // `mods`; every marked arcane's buffs are configurable, pins included.
    if let Some(obj) = v.get("arcanes").and_then(|x| x.as_object()) {
        for a in obj.keys().filter(|k| k.as_str() != "none") {
            if let Some(def) = arcane_in_pools(info, a) {
                let fx = def.fx(def.max_rank, StackPolicy::Emergent, arc_base.traits, &tenno);
                merge(&mut out, enumerate_buffs(&[], &[], &fx, info, &tenno));
            }
        }
    }
    // Evolution-granted buffs across the scope (every tier option listed —
    // Fevered Frenzy's permanent stacks show whenever it could be searched).
    if let Some(obj) = v.get("evolutions").and_then(|x| x.as_object()) {
        let evo_ids: Vec<String> = obj
            .values()
            .filter_map(|a| a.as_array())
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        merge(&mut out, evo_buffs(&evo_ids));
    }
    json!({ "ok": true, "buffs": buffs_json(&out) })
}

// ---- /api/optimize -----------------------------------------------------
//
// Scoped-subset search (devlog thread #4): the user fixes some mods/arcanes/
// evolutions, opens others to SEARCH, and gets the top-10 builds ranked by
// kills-in-duration. Reuses the optimizer lib's `enumerate_candidates` +
// `run_funnel`, with the same per-buff configured policy as the Sim panel.
// No cap (user directive): the funnel's cheap early rounds cull the space.
//
// Transport-independent split: [`parse_optimize`] validates the request
// synchronously (bad input still fails fast) into an [`OptimizePlan`];
// [`run_optimize`] does the heavy work — enumerate + funnel — publishing
// live progress through the caller's `FunnelState` and honoring its
// `cancel` flag. The native server wraps this pair in a background-job
// registry; the wasm build runs it inside a Web Worker.

/// ONE MODE, resolved into the weapon entries it fires.
///
/// Everything here is derived from `data::weapons::play_modes` — a mode names
/// the entry it fires and, for a cycle, the one it returns to — plus the
/// evolution that unlocks a second form and what to fire without it. It is the
/// same resolution `parse_fight` does for the single mode a simulate names,
/// which is why the two agree on what "cycle" means.
#[derive(Debug, Clone)]
pub(crate) struct ModeForms {
    /// The mode's own id (`base`, `cycle`, `alternate`, `transformed`) — what a
    /// build names and what a result row reports back.
    id: String,
    /// The entry that FIRES. For a cycle this is the transformed half.
    fire_id: String,
    /// The evolution that unlocks the second form, and what to fire without it.
    /// Evolutions are their own dimension, so one scope holds sets that
    /// transform and sets that cannot — and which of the two a candidate is
    /// depends on ITS set, not on the mode.
    unlock_evo: Option<String>,
    untransformed_id: String,
}

/// Resolve one mode into the entries it fires — the optimizer's counterpart of
/// what `parse_fight` does for a simulate.
pub(crate) fn mode_forms(info: &WeaponInfo, mode_id: &str) -> ModeForms {
    let modes = wfsim_engine::data::weapons::play_modes(&info.id);
    let m = modes.iter().find(|m| m.id == mode_id).or(modes.first());
    let registered = wfsim_engine::data::weapons::forms_of(&info.id);
    let untransformed = registered
        .iter()
        .find(|f| f.is_default)
        .or(registered.first())
        .map(|f| f.weapon_id)
        .unwrap_or(info.id.as_str())
        .to_string();
    match m {
        // A CYCLE fires the transformed half and returns to the other one.
        Some(m) if m.other_id.is_some() => ModeForms {
            id: m.id.to_string(),
            fire_id: m.other_id.unwrap().to_string(),
            unlock_evo: form_unlock_evo(info).map(String::from),
            untransformed_id: untransformed,
        },
        Some(m) => ModeForms {
            id: m.id.to_string(),
            fire_id: m.weapon_id.to_string(),
            // A mode that fires the weapon's OWN default entry needs no
            // unlocking; any other one is a second form, and the tier-1
            // evolution is what installs it.
            unlock_evo: (m.weapon_id != untransformed)
                .then(|| form_unlock_evo(info).map(String::from))
                .flatten(),
            untransformed_id: untransformed,
        },
        None => ModeForms {
            id: "base".into(),
            fire_id: info.id.clone(),
            unlock_evo: None,
            untransformed_id: untransformed,
        },
    }
}

/// THE BASE ONE VARIANT FIRES: the entry it fires — or, when its evolution
/// set lacks the unlock, the weapon untransformed. A candidate's panel is read
/// for legality and dedup only; how the variant FIGHTS (a cycle, a melee
/// Incarnon's window) is the simulator's, from the candidate's request.
fn variant_base(
    m: &ModeForms,
    refs: &[&str],
    val: &str,
    assembly: &Value,
    deployed: &impl Fn(&str, &[&str], &str, &Value) -> WeaponBase,
) -> WeaponBase {
    if m.unlock_evo.as_deref().is_some_and(|u| !refs.contains(&u)) {
        return deployed(&m.untransformed_id, refs, val, assembly);
    }
    deployed(&m.fire_id, refs, val, assembly)
}

/// THE REQUEST A CANDIDATE IS: the optimize request with the axes the search
/// ranges over overwritten. A row carries it as `replay`, and EVERY candidate
/// is scored through it — `simulate::ready` on this request is the search's
/// fight — so what a row says and what the simulator runs cannot differ.
type ReplayVariant = (String, Vec<String>, Option<String>, Value, Option<String>);

#[derive(Clone)]
pub(crate) struct Replay {
    base: Value,
    mods: Vec<&'static str>,
    exilus: Vec<Option<&'static str>>,
    /// Per arcane index: the cards and their ranks, one per seat.
    arcanes: Vec<(Vec<String>, Vec<u32>)>,
    /// Per variant: mode, evolutions, progenitor element, modular parts and emissive element.
    variants: Vec<ReplayVariant>,
    builds: BuildStream,
    /// Only a retained fleet plan enables this small cross-batch input cache.
    entrants: std::sync::Arc<std::sync::OnceLock<Prepared>>,
    riven_specs: std::collections::HashMap<&'static str, wfsim_engine::build::rivens::RivenSpec>,
}

impl Replay {
    /// Only a candidate's build axes; the ranking and encounter export share it.
    fn build_axes(&self, c: &Candidate, ai: usize) -> Value {
        let (ids, ranks) = self.arcane(ai);
        let (mode, evos, valence, assembly, emissive) = &self.variants[c.variant as usize];
        let mut out = json!({
            "mods": c.ordered.iter().map(|&i| self.mods[i]).collect::<Vec<_>>(),
            "arcane": ids, "arcane_rank": ranks, "evolutions": evos,
            "mode": mode, "valence": valence.as_deref().unwrap_or(""),
            "exilus": self.exilus[c.exilus as usize].unwrap_or("none"), "assembly": assembly,
        });
        if let Some(el) = emissive.as_deref().filter(|s| !s.is_empty()) {
            out["emissive_element"] = json!(el);
        }
        out
    }

    pub(super) fn variant_emissive(&self, variant: u32) -> Option<&str> {
        self.variants
            .get(variant as usize)
            .and_then(|v| v.4.as_deref())
            .filter(|s| !s.is_empty())
    }

    pub(crate) fn arcane(&self, ai: usize) -> (&[String], &[u32]) {
        self.arcanes.get(ai).map_or((&[], &[]), |(ids, ranks)| (ids.as_slice(), ranks.as_slice()))
    }

    /// ONE FLAT LIST OF MOD IDS, exilus included — the shape `simulate_json`
    /// reads and the shape the builder's own payload has.
    pub(crate) fn mod_ids(&self, c: &Candidate) -> Vec<&'static str> {
        let mut all: Vec<&'static str> = c.ordered.iter().map(|&i| self.mods[i]).collect();
        if let Some(Some(x)) = self.exilus.get(c.exilus as usize) {
            all.push(x);
        }
        all
    }

    pub(crate) fn request(&self, c: &Candidate, ai: usize) -> Value {
        let mut r = self.with(c.variant, ai, &self.mod_ids(c));
        if let Some(slots) = c.slots {
            r["mod_slots"] = json!(slots.map(|i| i.map(|i| self.mods[i])));
        }
        r
    }

    /// THE SHAPE every candidate of one variant and arcane shares: the
    /// request with EVERY card of the scope named, so the pool an `Entrant`
    /// prepares from it holds each rank any candidate can seat.
    pub(crate) fn shape(&self, variant: u32, ai: usize) -> Value {
        let every: Vec<&'static str> = self.mods.iter().copied().chain(self.exilus.iter().flatten().copied()).collect();
        self.with(variant, ai, &every)
    }

    fn with(&self, variant: u32, ai: usize, mods: &[&str]) -> Value {
        let mut r = self.base.clone();
        let Some(o) = r.as_object_mut() else { return r };
        o.remove("mod_slots");
        o.insert("mods".into(), json!(mods));
        let (ids, ranks) = self.arcane(ai);
        o.insert("arcane".into(), json!(ids));
        o.insert("arcane_rank".into(), json!(ranks));
        if let Some((mode, evos, valence, assembly, emissive)) = self.variants.get(variant as usize) {
            o.insert("evolutions".into(), json!(evos));
            o.insert("mode".into(), json!(mode));
            o.insert("assembly".into(), assembly.clone());
            // The ELEMENT is the axis; the BONUS is the scope's and rode in
            // with the request.
            if let Some(el) = valence {
                o.insert("valence_element".into(), json!(el));
            }
            if let Some(el) = emissive.as_deref().filter(|s| !s.is_empty()) {
                crate::tenno::with_wielder_emissive(&mut r, el);
            }
        }
        r
    }
}

/// The simulator's fight per (variant, arcane index), prepared on first use;
/// `None` = the simulator refuses that shape, so every candidate of it does.
type Prepared = std::sync::Mutex<std::collections::HashMap<(u32, usize), Option<std::sync::Arc<crate::simulate::Entrant>>>>;

/// Everything the heavy phase needs, validated up front.
pub struct OptimizePlan {
    /// Only a transport with independent finalist workers installs a dispatcher.
    pub dispatch_finals: Option<fn(FinalRound) -> Value>,
    weapon_id: String,
    pool: Vec<ModDef>,
    stances: Vec<Option<usize>>,
    /// The scope's largest available capacity for validating required cards.
    /// Each candidate uses its own stance's grant when planning Forma.
    cap: u32,
    constraints: Constraints,
    min_slots: usize,
    build_size: usize,
    evo_sets: Vec<Vec<String>>,
    /// Per evolution set, which `pool` indices that set cannot EQUIP. An equip
    /// rule is asked of every firing mode a weapon has, and installing the
    /// Incarnon form adds one — so a Cannonade belongs to the variants that
    /// leave tier 1 out and to no others. Same length as `evo_sets`, each entry
    /// as long as `pool`.
    variant_forbids: Vec<Vec<bool>>,
    exilus_defs: Vec<Option<ModDef>>,
    arcanes: Vec<wfsim_engine::data::arcanes::ArcaneFx>,
    /// What each entry of `arcanes` IS, in pool order — one id per slot,
    /// "none" for an empty one. The effects are merged and cannot be read
    /// back apart, so the naming travels beside them.
    arcane_sets: Vec<Vec<String>>,
    /// THE VALENCE ELEMENTS this scope searches, and the roll they are all
    /// built at. A SET, because the progenitor element is a dimension like the
    /// mode: a different element is a different build, so a scope may ask which
    /// of them wins.
    ///
    /// One entry is the ordinary case and reproduces exactly what a pinned
    /// element did; an empty list is a weapon with no valence at all, and the
    /// variant table still holds one slot for it.
    valences: Vec<String>,
    valence_bonus: f64,
    emissive_elements: Vec<String>,
    pub(crate) scenario: Scenario,
    final_runs: u32,
    finalists: usize,
    headshot_pct: f64,
    duration: f64,
    target_name: String,
    level: u32,
    steel_path: bool,
    /// EVERY WAY THE SEARCH MAY PLAY IT, one entry per mode in the scope.
    ///
    /// Mode is a search dimension like the mods, the arcane and the evolution
    /// set — "which of these is the better Phantasma, the
    /// charged one or the plain one" is the same question as "which of these is
    /// the better mod", and it is the one axis the builder had and the search
    /// did not. Before this the whole plan fired ONE mode, taken from the
    /// request's `mode`, and the optimizer tab did not send it — so picking
    /// charged there searched the base form and said nothing.
    modes: Vec<ModeForms>,
    /// `Candidate::variant` indexes mode, evolution set, valence, assembly and emissive element.
    variants: Vec<(usize, usize, usize, usize, usize)>,
    assemblies: Vec<Value>,
    final_required: Vec<String>,
    /// Worker-thread budget; 0 = auto (all cores minus two).
    threads: usize,
    /// Screen evaluations the SEARCH may spend before it hands its elites to
    /// the funnel. 0 = uncapped, and then the host's clock is the only bound
    /// (the browser sets one; a native run has a Cancel button instead).
    max_evals: u64,
    /// `"strategy": "exhaust"` walks the whole space instead of descending —
    /// [`walks_whole`]. The page never sends it.
    strategy: Option<String>,
    /// Where the descent begins — [`parse_starts`]. Empty = one start per
    /// primary element.
    starts: Vec<wfsim_optimizer::descent::Start>,
    /// Runs per candidate in the quick descent (`"candidate_runs"`). 10 by
    /// default, the quick calc's own count: with ONE answer per start there is
    /// no funnel behind a step to undo a noisy one, and at 1 run a Viral+Heat
    /// build lost to a Magnetic+Heat one 5% below it on Boar Prime. 1 is the
    /// fast option, and a coarse one.
    candidate_runs: u32,
    /// The browser fleet's part in a quick descent (`"quick_fleet"`): `lead`
    /// with the scores returned so far, or `score` with a slice to score.
    /// `Null` everywhere else.
    fleet: Value,
    /// This run's STRIDE of the search space, of `shards` total. The browser
    /// buys coverage by running several Web Workers over disjoint strides and
    /// merging their leaderboards; a native run is one shard of one.
    shard: u32,
    shards: u32,
    /// THE REQUEST THIS PLAN CAME FROM, so every ranked row can carry a
    /// simulate request that reproduces it.
    ///
    /// THE SIMULATOR IS THE TRUTH, and a search's number is only worth
    /// something if the simulator will say it back. That was a claim about the
    /// engine — which holds, `parse_fight` sees to it — and it said nothing
    /// about the PAGE, which had its own hand-written translation of a ranked
    /// row into a build and dropped an axis out of it four times. The last one
    /// a player measured: 22.34 KPM on the ranking, 17.44 in the simulator, the
    /// same eight cards on the wrong progenitor element.
    ///
    /// So the row stops DESCRIBING a build and starts CARRYING one. The base is
    /// the optimize request itself rather than a list of build fields, which is
    /// what makes it forget-proof: every field that reaches the optimizer rides
    /// along, including ones nobody has invented yet, and `entry` overwrites
    /// only the axes the search ranged over. `runs` becomes the FINAL ROUND's,
    /// because that is the precision the row's number was measured at.
    replay_base: Value,
    replay: std::sync::Arc<Replay>,
    forms: std::sync::Arc<std::sync::OnceLock<Vec<WeaponBase>>>,
}

impl OptimizePlan {
    /// Subscribe to complete, admitted builds encountered by this search.
    /// Read batches with a persisted cursor; acknowledging releases their records.
    pub fn build_stream(&self) -> BuildStream {
        self.replay.builds.enable();
        self.replay.builds.clone()
    }
}

/// Validate an optimize request. `Err` is the ready-to-send error response.
pub fn parse_optimize(v: &Value) -> Result<OptimizePlan, Value> {
    prepared::parse(v)
}

fn parse_uncached(v: &Value) -> Result<OptimizePlan, Value> {
    if let Some(strategy) = v.get("search_strategy") {
        if !matches!(strategy.as_str(), Some("regular" | "four_elements")) || v["strategy"] != "quick" {
            return Err(err_json("unknown search strategy or incompatible search algorithm"));
        }
    }
    let constrained = final_constraints::apply(v)?;
    let v = &constrained;
    // A quick request that names no scope searches the quick calc's whole one.
    let whole = quick::whole_scope(v);
    let v = whole.as_ref().unwrap_or(v);
    // THE FIGHT FIRST, and everything below derives from it. Nothing here reads
    // the request for anything the simulator already decided — not the weapon,
    // not the player, not the run count. The optimizer parses its SCOPE and its
    // BUDGET, and that is the whole of its own business.
    let fight = parse_fight(v)?;
    let info = fight.info;
    // ---- mod scope (MAIN 8 slots): fixed ∪ search = pool; fixed = required.
    // Exilus-flagged mods MAY appear here too — all 9 slots accept them
    // (game rule), so putting one in the main scope makes it compete for a
    // main slot like any other mod.
    let mut fixed_ids: Vec<String> = Vec::new();
    let mut search_ids: Vec<String> = Vec::new();
    if let Some(obj) = v.get("mods").and_then(|x| x.as_object()) {
        for (id, st) in obj {
            match st.as_str() {
                Some("fixed") => fixed_ids.push(id.clone()),
                Some("search") => search_ids.push(id.clone()),
                _ => {}
            }
        }
    }
    fixed_ids.sort();
    fixed_ids.dedup();
    search_ids.retain(|s| !fixed_ids.contains(s)); // fixed wins over search
    // Rivens the request carries join the searchable pool like any mod.
    if let Err(e) = riven_stat_ids_ok(v, info) {
        return Err(err_json(e));
    }
    // The WIDEST pool (nothing installed). Evolutions are a search DIMENSION, so
    // a mod can be legal in one variant and not in the next — which variant is
    // decided per candidate, below, not by narrowing the scope here.
    let full = mod_pool_with_rivens(v, info, &[]);
    for id in fixed_ids.iter().chain(search_ids.iter()) {
        if !full.iter().any(|m| m.id == id.as_str()) {
            return Err(err_json(mod_not_here(id, info, &[])));
        }
    }

    let stance_ids = stance::choices(v, &full, &info.id)?;
    if fixed_ids.iter().chain(&search_ids).any(|id| full.iter().any(|m| m.id == id && m.stance.is_some())) {
        return Err(err_json("choose stances in the stance slot"));
    }
    // Validation uses the available headroom; each candidate plans its own stance.
    let cap = stance_ids.iter().map(|id| stance::capacity(&info.id,
        id.as_ref().and_then(|id| full.iter().find(|m| m.id == id)))).max().unwrap_or(60);

    // ---- exilus scope (the +1 slot, exilus-eligible mods only): its own
    // block. "search" entries are slot OPTIONS alongside "leave empty"; a
    // "fixed" one pins the slot (max one — there is only one exilus slot).
    // Absent/empty = the slot stays empty. A mod listed in BOTH scopes is
    // fine unless double-required: enumeration never equips it twice (the
    // exilus option is skipped for subsets that already contain it).
    let mut ex_fixed: Vec<String> = Vec::new();
    let mut ex_search: Vec<String> = Vec::new();
    if let Some(obj) = v.get("exilus").and_then(|x| x.as_object()) {
        for (id, st) in obj {
            match st.as_str() {
                Some("fixed") => ex_fixed.push(id.clone()),
                Some("search") => ex_search.push(id.clone()),
                _ => {}
            }
        }
    }
    ex_fixed.sort();
    ex_fixed.dedup();
    ex_search.retain(|s| !ex_fixed.contains(s));
    if !wfsim_engine::data::weapons::has_exilus_slot(&info.id) && ex_fixed.iter().chain(ex_search.iter()).any(|id| id != "none") {
        return Err(err_json(format!("{} has no exilus slot", info.id)));
    }
    // "none" is a first-class option id: pool it to keep "leave empty" among
    // the searched options, req it to pin the slot empty.
    for id in ex_fixed
        .iter()
        .chain(ex_search.iter())
        .filter(|id| id.as_str() != "none")
    {
        let Some(m) = full.iter().find(|m| m.id == id.as_str()) else {
            return Err(err_json(format!("unknown exilus mod id: {id}")));
        };
        if !m.exilus {
            return Err(err_json(format!("{id} is not exilus-eligible")));
        }
    }
    if ex_fixed.len() > 1 {
        return Err(err_json(format!(
            "only one exilus slot — {} cannot all be required",
            ex_fixed.join(", ")
        )));
    }
    if let Some(f) = ex_fixed.first() {
        if fixed_ids.contains(f) {
            return Err(err_json(format!(
                "{f} is required in both a main slot and the exilus slot — a mod equips once"
            )));
        }
    }
    // Marked pools OCCUPY the slot (same rule as the main block's pool
    // group): the empty option exists only when NOTHING is marked or when
    // "none" itself is pooled/req'd — never implicitly next to pooled mods.
    let exilus_ids: Vec<Option<String>> = match ex_fixed.first() {
        Some(f) if f == "none" => vec![None],
        Some(f) => vec![Some(f.clone())],
        None if ex_search.is_empty() => vec![None],
        None => ex_search
            .iter()
            .map(|id| if id == "none" { None } else { Some(id.clone()) })
            .collect(),
    };
    let exilus_defs: Vec<Option<ModDef>> = exilus_ids
        .iter()
        .map(|o| {
            o.as_ref()
                .and_then(|id| full.iter().find(|m| m.id == id.as_str()).cloned())
        })
        .collect();

    // The MAXIMUM main slots a build may fill (0..=8; the exilus slot is the
    // +1 on top). Slots may stay empty — sizes 0..=build_size all enumerate,
    // so a scope smaller than the cap is legal.
    //
    // ZERO IS ONE OF THEM. Every other axis can be set to
    // "search this slot empty, and keep the marks"; this one was clamped to 1,
    // so the only way to reach the bare weapon was to unmark everything —
    // which costs the reader exactly what 0–0 exists to protect. It also makes
    // the ceiling mean the same thing on all five axes, which is the point of
    // there being one control.
    let build_size = get_u32(v, "build_size", 8).clamp(0, 8) as usize;
    let mut pool_ids: Vec<String> = fixed_ids.iter().chain(search_ids.iter()).cloned().collect();
    pool_ids.sort();
    pool_ids.dedup();
    if fixed_ids.len() > build_size {
        return Err(err_json(format!(
            "more required mods ({}) than build slots ({build_size})",
            fixed_ids.len()
        )));
    }
    // The pool GROUP occupies ≥1 slot whenever anything is pooled — every
    // searched build then uses at least one pooled mod (mark no pools for an
    // exactly-required build). Hence required can fill at most size−1 slots
    // while pools exist, and enumeration starts above the required count.
    //
    // …UNLESS THE CEILING IS 0, which is the reader saying "not this time, but
    // keep the marks" — the same 0–0 every other axis has. This guard is the
    // derived floor in refusal form, so it must give way to the same rule
    // `min_slots` does below, or a legal scope comes back as a contradiction.
    if build_size > 0 && !search_ids.is_empty() && fixed_ids.len() >= build_size {
        return Err(err_json(format!(
            "pooled mods occupy at least one of the {build_size} slots — required ({}) leaves none",
            fixed_ids.len()
        )));
    }
    // How FULL a build must be, as its own axis.
    // `build_size` is the ceiling and `build_min` the floor, so "exactly 8" is
    // (8, 8), "up to 8" is (1, 8) and "up to 7" is (1, 7) — three settings
    // rather than three behaviours.
    //
    // The DERIVED floor stays a floor: pooling mods is the statement that they
    // should be used, so at least one pooled mod is in every searched build,
    // and every required mod is in all of them. A `build_min` below that is
    // raised to it rather than rejected — it asks for builds the scope itself
    // has already ruled out.
    //
    // THE FLOOR STARTS AT 0, AND 0 IS THE DEFAULT. Every
    // other axis of a search reads "nothing marked" as the EMPTY option — an
    // unmarked exilus slot stays empty (see `exilus_ids` above), an unmarked
    // arcane seat searches no arcane — and the mods axis alone answered it with
    // "no legal builds in this scope". The page has claimed "an empty scope =
    // the bare weapon, still a legal search" since the estimate was written,
    // and a floor of 1 made that sentence false.
    // It changes nothing else, by arithmetic: the moment anything is marked,
    // `derived_min` is at least 1 and wins, so 0 and 1 differ in exactly the
    // one case above — pinned by `an_empty_scope_searches_the_bare_weapon`.
    let derived_min = fixed_ids.len() + usize::from(!search_ids.is_empty());
    let build_min = get_u32(v, "build_min", 0).clamp(0, 8) as usize;
    if build_min > build_size {
        return Err(err_json(format!(
            "a build cannot hold at least {build_min} mods and at most {build_size}"
        )));
    }
    // A CEILING OF 0 OUTRANKS THE DERIVED FLOOR, and it has to: `derived_min`
    // is "the marks say use these", and 0–0 is the reader saying "not this
    // time, but keep them". Without this the two contradict and the space is
    // empty — `SubsetSpace::new(1, 0)` enumerates nothing, which would report
    // a legal request as "no legal builds in this scope". It is the same rule
    // `slotRange` writes as a pinned empty mark on every single-slot axis.
    let min_slots = if build_size == 0 { 0 } else { derived_min.max(build_min) };
    pool_ids.extend(stance_ids.iter().flatten().cloned());
    let pool: Vec<ModDef> = full
        .iter()
        .filter(|m| pool_ids.iter().any(|id| id.as_str() == m.id))
        .cloned()
        .collect();
    let stances: Vec<Option<usize>> = stance_ids.iter().map(|id|
        id.as_ref().and_then(|id| pool.iter().position(|m| m.id == id))).collect();
    let constraints = Constraints {
        require: fixed_ids.clone(),
        forbid: Vec::new(),
    };

    // ---- evolution scope: per-tier options → the Cartesian product ----
    // The tier COUNT is per weapon (DT 4, Laetum 5) — read it from the data.
    // EVERY TIER IS FILLED: an unmarked tier holds its default, the same rule
    // `chosen_evolutions` applies to the replay.
    let evo_req = v.get("evolutions").and_then(|x| x.as_object());
    let evo_group = wspec(&info.id).transform_group.as_deref().unwrap_or(&info.id);
    let mut evo_sets: Vec<Vec<String>> = vec![Vec::new()];
    let evo_tiers = wfsim_engine::data::evolutions::tier_count(evo_group);
    for tier in 1u32..=evo_tiers {
        let marked = evo_req.and_then(|o| o.get(&tier.to_string())).and_then(|a| a.as_array());
        let picks: Vec<String> = marked
            .map(|a| a.iter().filter_map(|x| x.as_str()).filter(|s| *s != "none").map(String::from).collect())
            .unwrap_or_default();
        // A TIER NAMED WITH NOTHING LEFT IN IT is every option excluded, and a
        // tier cannot be empty — so it is refused, not given its default.
        if marked.is_some() && picks.is_empty() {
            return Err(err_json(format!(
                "every evolution of tier {tier} is excluded, and a tier is never empty — keep at least one"
            )));
        }
        let mut next = Vec::new();
        for base in &evo_sets {
            for pick in picks.iter().map(Some).chain(picks.is_empty().then_some(None)) {
                let mut e = base.clone();
                e.extend(pick.cloned());
                next.push(e);
            }
        }
        evo_sets = next;
    }
    for set in &evo_sets {
        for id in set {
            if wfsim_engine::data::evolutions::get(id).is_none() {
                return Err(err_json(format!("unknown evolution id: {id}")));
            }
        }
    }
    for set in evo_sets.iter_mut() {
        *set = wfsim_engine::data::evolutions::complete(evo_group, set);
    }
    evo_sets.sort();
    evo_sets.dedup();

    // ---- what each variant may not EQUIP -----------------------------------
    //
    // An equip rule is asked of every firing mode a weapon has, and an
    // evolution can change them — so what a variant may equip is a
    // per-CANDIDATE fact, not a per-scope one: narrowing the pool to what
    // every variant can equip would throw away the builds where the mod is the
    // point, and leaving it alone would crown a build the game refuses.
    //
    // Same rule the simulator applies, from the same engine call — the pool the
    // sim resolves a build against IS `pool_for_build` (hard rule: the optimizer
    // obeys the simulator).
    let variant_pools: Vec<Vec<ModDef>> = evo_sets
        .iter()
        .map(|set| {
            let refs: Vec<&str> = set.iter().map(String::as_str).collect();
            mod_pool_with_rivens(v, info, &refs)
        })
        .collect();
    // Per variant, which SCOPE indices it cannot equip — the shape the walk
    // wants, resolved once instead of per subset.
    let variant_forbids: Vec<Vec<bool>> = variant_pools
        .iter()
        .map(|legal| {
            pool.iter().map(|m| !legal.iter().any(|x| x.id == m.id)).collect()
        })
        .collect();
    // A REQUIRED mod no variant can equip is a contradiction the search cannot
    // resolve by choosing differently — say it now rather than answer with an
    // empty leaderboard.
    for (i, m) in pool.iter().enumerate() {
        if constraints.require.iter().any(|r| r == m.id) && variant_forbids.iter().all(|f| f[i]) {
            return Err(err_json(format!(
                "{} is required, and no evolution set in this scope can equip it — \
                 it needs the same trigger on every firing mode",
                m.name
            )));
        }
    }
    // The EXILUS table is shared across variants (a candidate stores its option
    // by INDEX, and the index has to name the same option in every one), so an
    // exilus option must be equippable under all of them. Vacuous today — no
    // exilus mod carries an equip rule — and stated so it stays a rule rather
    // than an accident if one ever does.
    for d in exilus_defs.iter().flatten() {
        if let Some(legal) = variant_pools
            .iter()
            .find(|legal| !legal.iter().any(|x| x.id == d.id))
        {
            let _ = legal;
            return Err(err_json(format!(
                "{} cannot be equipped under every evolution set in this scope, so it \
                 cannot be an exilus option — pin the evolutions, or drop it",
                d.name
            )));
        }
    }

    // ---- arcane scope ----
    // The same shape as `mods` and `exilus`: id -> "search" | "fixed". A pin
    // says "this slot is settled", which a flat list of ids cannot say.
    let arc_marks: Vec<(String, String)> = v
        .get("arcanes")
        .and_then(|x| x.as_object())
        .map(|o| {
            o.iter()
                .filter_map(|(k, m)| m.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let arc_base = crate::buffs::arcane_base(info);
    // The FIGHT's player, not a second one built the same way. Identical today
    // — same function, same request — which is exactly why it was easy to leave
    // and exactly why it should not be: two constructions of one fact is how
    // they come to differ.
    let tenno = &fight.tenno;
    // ONE AXIS PER SLOT, then their CROSS PRODUCT — a weapon that seats two
    // arcanes is searched over pairs, because "the best Primary" and "the
    // best Secondary" are not independent questions: an on-kill Secondary is
    // worth more next to a Primary that gets you the kill.
    //
    // The funnel is untouched by this. Its arcane axis has always been a flat
    // `Vec<ArcaneFx>` indexed by a job, and a merged pair IS one `ArcaneFx`
    // (see `ArcaneFx::merged`) — so the product is built here and nothing
    // downstream learns that a weapon can seat two.
    //
    // An arcane the weapon cannot equip is DROPPED from the scope, not mapped
    // to the empty slot: collapsing it would search "no arcane" once per
    // rejected id and report those runs as if they had been real options.
    // Each slot also always offers the EMPTY choice, so "one arcane, not two"
    // stays reachable — the scope says what MAY be worn, not what must be.
    // A weapon that seats no arcane in the simulator (`arcane_fx_for`) seats
    // none here either.
    let per_slot: Vec<Vec<(String, wfsim_engine::data::arcanes::ArcaneFx)>> = info
        .arcane_pools
        .iter()
        .filter(|_| info.uses_arcane)
        .map(|pool| {
            // THE EMPTY CHOICE IS AN OPTION LIKE ANY OTHER, and it is marked
            // like any other — `none:<pool>`. The id names
            // its POOL because a weapon can seat two arcanes and the marks are
            // one flat map: a bare "none" could not say which seat it is about.
            // It is the exilus slot's own `none` mechanism, made per seat.
            let empty_id = format!("none:{pool}");
            let empty_mark = arc_marks
                .iter()
                .find(|(id, _)| *id == empty_id || (info.arcane_pools.len() == 1 && id == "none"))
                .map(|(_, m)| m.as_str());
            // AN ARCANE BELOW ITS MAX RANK IS `<id>@<rank>`, the mods' spelling.
            let mine: Vec<(&String, &String)> = arc_marks
                .iter()
                .filter(|(id, _)| arcane_at_rank(pool, id).is_some())
                .map(|(id, m)| (id, m))
                .collect();
            let fx = |id: &str| {
                arcane_at_rank(pool, id)
                    .map(|(d, rank)| d.fx(rank, fight.policy, arc_base.traits, tenno))
                    .unwrap_or_else(wfsim_engine::data::arcanes::ArcaneFx::none)
            };
            let empty = || {
                ("none".to_string(), wfsim_engine::data::arcanes::ArcaneFx::none())
            };
            // A PIN settles the slot: one option, and no other choice —
            // including a pinned EMPTY, which is "search this seat unworn"
            // while the candidates stay marked for later.
            if empty_mark == Some("fixed") {
                return vec![empty()];
            }
            if let Some((id, _)) = mine.iter().find(|(_, m)| m.as_str() == "fixed") {
                return vec![((*id).clone(), fx(id))];
            }
            // EMPTY IS NOT ADDED BY ITSELF, and that has not changed: an arcane
            // slot costs nothing — no capacity, no Forma — so leaving it empty
            // can never beat filling it with something that helps, and marking
            // a candidate IS the statement that the seat should be filled. Keeping `none` alongside doubled the space
            // per slot and put builds with a hole in them on the results
            // board, where they can only ever tie the same build with the
            // arcane in it.
            //
            // WHAT CHANGED IS THAT IT CAN BE ASKED FOR.
            // That decision was against the empty seat being a DEFAULT, and a
            // scope is now allowed to say "0–1" out loud — which is the same
            // thing the exilus slot has always been able to say, and the page
            // draws all four axes as one range control. The derived answer is
            // untouched, so no search grows unless somebody widens it.
            //
            // A slot with nothing marked still resolves to `none`, which is
            // what an empty slot IS — that case is the `else` below.
            let marked: Vec<_> = mine.iter().filter(|(_, m)| m.as_str() == "search").collect();
            if marked.is_empty() {
                return vec![empty()];
            }
            let mut opts: Vec<(String, wfsim_engine::data::arcanes::ArcaneFx)> =
                if empty_mark == Some("search") { vec![empty()] } else { Vec::new() };
            opts.extend(marked.into_iter().map(|(id, _)| ((*id).clone(), fx(id))));
            opts
        })
        .collect();
    // The product, in pool order: `arcane_sets[i]` names what `arcanes[i]` is.
    // THE VALENCE AXIS. `valence` is a MARK MAP (element -> "search"), the same
    // shape `modes` and `arcanes` use; `valence_element` is what a request with
    // no axis pins, and what every caller written before the axis existed sends.
    let valence_bonus = crate::weapon_options::valence_bonus_of(v, &info.id);
    let valences: Vec<String> = {
        let spec = wfsim_engine::data::weapons::valence_of(&info.id);
        let marked: Vec<String> = v
            .get("valence")
            .and_then(|x| x.as_object())
            .map(|o| {
                o.iter()
                    .filter(|(_, m)| m.as_str().is_some_and(|s| s != "off"))
                    .map(|(k, _)| k.clone())
                    .filter(|k| spec.is_some_and(|s| s.elements.iter().any(|e| e == k)))
                    .collect()
            })
            .unwrap_or_default();
        if !marked.is_empty() {
            let mut m = marked;
            m.sort();
            m
        } else {
            // No axis: the pinned element, or the single empty slot an ordinary
            // weapon has. A one-entry table is what every scope had before.
            // Through the same resolver the panel uses, so a search that names
            // no element scores the weapon the replay will fire.
            vec![valence_element_of(v, &info.id)]
        }
    };
    let mut arcane_sets: Vec<Vec<String>> = vec![Vec::new()];
    let mut arcanes: Vec<wfsim_engine::data::arcanes::ArcaneFx> =
        vec![wfsim_engine::data::arcanes::ArcaneFx::none()];
    for slot in &per_slot {
        let mut ids = Vec::new();
        let mut fxs = Vec::new();
        for (set, fx) in arcane_sets.iter().zip(arcanes.iter()) {
            for (id, add) in slot {
                let mut s = set.clone();
                s.push(id.clone());
                ids.push(s);
                fxs.push(wfsim_engine::data::arcanes::ArcaneFx::merged(&[
                    fx.clone(),
                    add.clone(),
                ]));
            }
        }
        arcane_sets = ids;
        arcanes = fxs;
    }

    // No cap (allow spending local resources). The funnel handles large
    // spaces by culling obviously-bad combos in cheap early rounds.

    // ---- final-round contract: the last round is
    // guaranteed `finalists` candidates × `final_runs` runs; everything
    // before only whittles the field down (schedule + adaptive racing).
    //
    // `final_runs` FALLS BACK TO THE SCENARIO'S `runs`.
    // THE FINAL ROUND IS THE SIMULATOR'S RUN COUNT, and nothing else may set
    // it: a winner crowned at another precision is a number the reader's own
    // simulation of that build does not reproduce.
    let final_runs = fight.runs.clamp(1, 100_000);
    let finalists = get_u32(v, "finalists", 10).clamp(1, 100) as usize;

    // ---- THE FIGHT: the simulator's, not a second reading of it ----------
    //
    // Parsing every field below a second time here gives two readings that
    // drift (see `parse_fight`). The optimizer's winner is replayed under the
    // simulator's fight, so the only safe number of places to decide what that
    // fight IS, is one.
    //
    // What stays here is what is genuinely the optimizer's: the scope to
    // search and the budget to spend.
    let fight = parse_fight(v)?;
    // ---- MODE IS A SEARCH DIMENSION ---------------------------------------
    //
    // Marked like the arcanes and the evolutions: `search` puts a mode in the
    // scope, `fixed` pins it and drops the rest, absent means the axis was not
    // sent at all — and then the run plays the ONE mode the request named,
    // which is what every caller written before this does and what a share
    // link or a board submission means.
    let playable = wfsim_engine::data::weapons::play_modes(&info.id);
    let mode_ids: Vec<String> = match v.get("modes").and_then(Value::as_object) {
        Some(m) => {
            let pinned: Vec<String> = m
                .iter()
                .filter(|(_, s)| s.as_str() == Some("fixed"))
                .map(|(k, _)| k.clone())
                .collect();
            let searched: Vec<String> = if pinned.is_empty() {
                m.iter()
                    .filter(|(_, s)| s.as_str() == Some("search"))
                    .map(|(k, _)| k.clone())
                    .collect()
            } else {
                pinned
            };
            // Only modes this weapon actually has. A scope carried over from
            // another weapon names modes that do not exist here, and a search
            // over none of them is not a scope.
            let mut keep: Vec<String> = searched
                .into_iter()
                .filter(|id| playable.iter().any(|p| p.id == id))
                .collect();
            keep.sort();
            keep.dedup();
            if keep.is_empty() { vec![fight.mode.clone()] } else { keep }
        }
        None => vec![fight.mode.clone()],
    };
    // Use Entrant's availability rule so search never ranks an input that
    // simulation refuses, with either a seated stance or the native tree.
    let unplayable = |m: &ModeForms| {
        wfsim_engine::data::weapons::spec(&m.fire_id).is_some_and(|s| {
            !stances.iter().any(|i| stance::supported(&info.id, s.form_kind(), i.map(|i| &pool[i])))
        })
    };
    let modes: Vec<ModeForms> =
        mode_ids.iter().map(|id| mode_forms(info, id)).filter(|m| !unplayable(m)).collect();
    if modes.is_empty() {
        return Err(err_json(if stances.iter().any(Option::is_some) {
            wfsim_engine::data::weapons::STANCE_LACKS_COMBO
        } else {
            wfsim_engine::data::weapons::STANCELESS_COMBO
        }));
    }
    let assemblies = quick::assemblies(v, &info.id)?;
    let final_required = requirements::ids(v);
    requirements::validate(v, requirements::Scope {
        pool: &pool, exilus: &exilus_defs, required: &final_required, legacy: &constraints.require,
        slots: build_size, forbids: &variant_forbids, stances: &stances, modes: &modes,
        evos: &evo_sets, assemblies: &assemblies, arcanes: &arcane_sets, cap,
    })?;
    let emissive_elements: Vec<String> = match crate::tenno::weapon_emissive_option(v, info) {
        Some(opt) => {
            let marked: Vec<String> = v
                .get("emissive_elements")
                .and_then(|x| x.as_object())
                .map(|o| {
                    opt.kind
                        .choices()
                        .iter()
                        .filter(|&&e| o.get(e).and_then(Value::as_str).is_some_and(|s| s != "off"))
                        .map(|&e| e.to_string())
                        .collect()
                })
                .unwrap_or_default();
            if !marked.is_empty() { marked } else { vec![opt.value.to_string()] }
        }
        None => vec![String::new()],
    };
    let n_val = valences.len().max(1);
    let n_em = emissive_elements.len().max(1);
    let mut variants = Vec::new();
    for mi in 0..modes.len() {
        for ei in 0..evo_sets.len() {
            for li in 0..n_val {
                for ai in 0..assemblies.len() {
                    for emi in 0..n_em { variants.push((mi, ei, li, ai, emi)); }
                }
            }
        }
    }
    // Read off the fight before the arena is moved into the scenario. These
    // are what the PLAN reports about itself, not decisions it makes.
    let (headshot_pct, duration, level, steel_path) =
        (fight.headshot_pct, fight.duration, fight.level, fight.steel_path);
    let fight_enemy_name = fight.enemy_name.clone();
    // The roster is the simulator's to seat, per candidate (`simulate::ready`);
    // asking once here refuses a fight with a seat it cannot resolve before
    // any search starts.
    crate::simulate::seats_beside(v, &fight.arena, info)?;
    let replay_base = {
        // A CLONE, not a rebuild. Listing the fields to copy is the mistake
        // this exists to end — the whole request is the fight plus the
        // build, `simulate_json` reads exactly the keys it knows and
        // ignores the rest, so the optimizer's own marks (`arcanes`,
        // `modes`, `valence`, `exilus`, the budget) simply ride along
        // inert while `entry` overwrites the axes that differ per row.
        let mut r = v.clone();
        if let Some(o) = r.as_object_mut() {
            // The FINAL ROUND's precision, because that is what the row's
            // number is the mean of. The fight's own count is what the
            // replay would otherwise use, and a row measured at one
            // precision re-run at another is a comparison of two things.
            o.insert("runs".into(), json!(final_runs));
            if !valences.is_empty() {
                o.insert("valence_bonus".into(), json!(valence_bonus));
            }
            // The one field worth stripping: a resume checkpoint is the
            // whole surviving field, and twenty rows would each carry a
            // copy of it.
            o.remove("__resume");
            // …and the fleet's traffic, which is the search's, never the build's.
            o.remove("quick_fleet");
            o.remove("search_partition");
            o.remove("shard");
            if o.get("shards").is_some_and(Value::is_number) { o.remove("shards"); }
            o.remove("assemblies");
            // …and a whole scope this parse filled in, which is every card.
            if whole.is_some() {
                for k in ["mods", "exilus", "arcanes", "evolutions", "modes", "valence", "emissive_elements"] {
                    o.remove(k);
                }
            }
        }
        r
    };
    let replay = std::sync::Arc::new(Replay {
        base: replay_base.clone(),
        mods: pool.iter().map(|m| m.id).collect(),
        exilus: exilus_defs.iter().map(|x| x.as_ref().map(|m| m.id)).collect(),
        // One id per seat, with its rank — the builder's own shape.
        arcanes: arcane_sets
            .iter()
            .map(|set| {
                set.iter()
                    .map(|id| {
                        let card = wfsim_engine::data::mods::split_rank(id).0;
                        let rank = wfsim_engine::data::arcanes::slot_of(card)
                            .and_then(|s| arcane_at_rank(s, id))
                            .map_or(0, |(_, r)| r);
                        (card.to_string(), rank)
                    })
                    .unzip()
            })
            .collect(),
        variants: variants
            .iter()
            .map(|&(mi, ei, li, ai, emi)| (
                modes[mi].id.clone(),
                evo_sets[ei].clone(),
                valences.get(li).cloned(),
                assemblies[ai].clone(),
                emissive_elements.get(emi).filter(|s| !s.is_empty()).cloned(),
            ))
            .collect(),
        builds: BuildStream::default(),
        entrants: Default::default(),
        riven_specs: crate::rivens::riven_specs_from(&replay_base, info).into_iter().collect(),
    });
    // THE OPTIMIZER BUILDS NO FIGHT: a candidate is scored in the fight the
    // simulator builds from its request (`simulate::Entrant`), prepared once per
    // variant and arcane, and a build it refuses scores nothing.
    let scenario = Scenario {
        metric: fight.metric,
        params: prepared::params(replay.clone()),
        arena: fight.arena,
        policy: fight.policy,
    };

    let starts = parse_starts(v, &pool, &arcane_sets).map_err(err_json)?;
    let (partition_index, partition_count) = search_partition(v);
    Ok(OptimizePlan {
        dispatch_finals: None,
        weapon_id: info.id.clone(),
        pool,
        stances,
        cap,
        constraints,
        min_slots,
        build_size,
        evo_sets,
        variant_forbids,
        modes,
        variants,
        assemblies,
        final_required,
        exilus_defs,
        arcanes,
        arcane_sets,
        valences: valences.clone(),
        valence_bonus,
        emissive_elements,
        scenario,
        final_runs,
        finalists,
        headshot_pct,
        duration,
        target_name: fight_enemy_name,
        level,
        steel_path,
        threads: v
            .get("threads")
            .and_then(|x| x.as_u64())
            .unwrap_or(0)
            .min(256) as usize,
        max_evals: v.get("max_evals").and_then(|x| x.as_u64()).unwrap_or(0),
        strategy: v.get("strategy").and_then(|x| x.as_str()).map(str::to_string),
        candidate_runs: v.get("candidate_runs").and_then(|x| x.as_u64()).unwrap_or(10).clamp(1, 1000) as u32,
        fleet: v.get("quick_fleet").cloned().unwrap_or(Value::Null),
        starts,
        shards: partition_count,
        shard: partition_index,
        replay_base,
        replay,
        forms: Default::default(),
    })
}

/// Where a previous session stopped: the round to start at, and the field that
/// round takes as input, each entry the IDENTITY of a job — (ordered pool
/// indices, evolution-set index, exilus choice, arcane index). Identities only:
/// resolved panels are rebuilt, so a checkpoint stays small and cannot drift
/// from what the enumerator would produce.
#[derive(Debug, Clone)]
pub enum ResumeFrom {
    /// After a completed funnel ROUND.
    Round {
        round: usize,
        alive: Vec<JobIdentity>,
        /// The job count the ORIGINAL run's schedule was built from. The round
        /// plan is a function of it, so replaying round N needs the same
        /// number — deriving it from the (already narrowed) survivor list
        /// would shorten the schedule and change what round N means.
        jobs_at_start: usize,
    },
}

/// One surviving job, by identity: (ordered pool indices, evolution-set index,
/// exilus choice, arcane index).
pub type JobIdentity = (Vec<usize>, u32, u32, usize);

/// Where a completed round publishes its field: `(next_round, jobs the
/// schedule was built from, survivors, that round's leaderboard)`. The
/// leaderboard rides along because the same snapshot answers both questions a
/// killed run leaves open — where to continue, and what it had found.
pub type CheckpointSink<'a> = dyn Fn(usize, usize, &[JobIdentity], &Value) + 'a;

/// Where the SEARCH publishes its best-so-far. Result-shaped, so a cancel
/// renders it through the same path a finished run takes. Display only: the
/// screen is one pass over the whole scope, so a snapshot of it is NOT a
/// resume point — continuing from one would silently drop the unwalked part.
pub type BoardSink<'a> = dyn Fn(&Value) + 'a;

/// EVERY SCOPE IS DESCENDED, whatever its size: one search on every scope
/// means the answer always depends on the same thing — the starts — and a
/// small scope is not answered by a different rule than a big one. Walking
/// the whole space is a tool's request (`"strategy": "exhaust"`), never the
/// page's.
fn walks_whole(strategy: Option<&str>) -> bool {
    strategy == Some("exhaust")
}

/// The descent's starts. Each is a list of mod ids, or an object that also
/// pins: `{"mods": [...], "locked": [...], "arcane": id | [ids], "lock_arcane":
/// bool}` — a locked card or arcane is never swapped out of THAT start. An id
/// the scope does not hold is refused, not dropped: a start that silently lost
/// its pin searches something the player did not ask for.
fn parse_starts(
    v: &Value,
    pool: &[ModDef],
    arcane_sets: &[Vec<String>],
) -> Result<Vec<wfsim_optimizer::descent::Start>, String> {
    let ids = |x: Option<&Value>| -> Vec<String> {
        match x {
            Some(Value::String(s)) => vec![s.clone()],
            Some(Value::Array(a)) => a.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
            _ => Vec::new(),
        }
    };
    let mod_ix = |id: &str| -> Result<usize, String> {
        pool.iter()
            .position(|m| m.id == id)
            .ok_or_else(|| format!("start: {id} is not in this search's mod scope"))
    };
    let mut out = Vec::new();
    for s in v.get("starts").and_then(Value::as_array).into_iter().flatten() {
        // A BUILD-SHAPED start (`slots`, `fixed`) is the quick descent's, read
        // over the plan's tables by `quick::QuickCtx::starts`.
        if s.get("slots").is_some() {
            continue;
        }
        let (mods, locked, arcane, lock_arcane) = match s {
            Value::Array(_) => (ids(Some(s)), Vec::new(), Vec::new(), false),
            _ => (
                ids(s.get("mods")),
                ids(s.get("locked")),
                ids(s.get("arcane")),
                s.get("lock_arcane").and_then(Value::as_bool).unwrap_or(false),
            ),
        };
        // An arcane start names the WORN arcanes; the set it matches may fill
        // its other seats with "none".
        let arcane = if arcane.is_empty() {
            None
        } else {
            let mut want = arcane.clone();
            want.sort();
            let found = arcane_sets.iter().position(|set| {
                let mut worn: Vec<String> = set.iter().filter(|a| *a != "none").cloned().collect();
                worn.sort();
                worn == want
            });
            Some(found.ok_or_else(|| {
                format!("start: arcane {} is not in this search's arcane scope", arcane.join(" + "))
            })?)
        };
        out.push(wfsim_optimizer::descent::Start {
            mods: mods.iter().map(|m| mod_ix(m)).collect::<Result<_, _>>()?,
            locked: locked.iter().map(|m| mod_ix(m)).collect::<Result<_, _>>()?,
            arcane,
            lock_arcane,
        });
    }
    Ok(out)
}

/// GRADE the search against ground truth — the same request, the same plan,
/// the same fight, answered twice: once by the production search and once by
/// exhausting the scope and evaluating every job flat.
///
/// This goes through [`parse_optimize`] rather than assembling a scenario of
/// its own, because a grader that builds its own fight grades a different one
/// — the exact failure this repo has already been bitten by (OPTIMIZER.md,
/// "The search and the replay must be the SAME fight").
///
/// It REFUSES a scope it cannot exhaust. A reference that samples is not a
/// reference; if the scope is too big to enumerate, the honest answer is to
/// say so and let the caller narrow it, not to grade against a guess.
/// The rounds a screened field goes through. A quick descent's contenders go
/// STRAIGHT TO THE FINAL ROUND: they were chosen on the paired stream at
/// `candidate_runs` and cut at the tie band, so a 1-run round in front of the
/// final would re-rank them on less than they were chosen by.
fn rounds_for(strategy: Option<&str>, n_jobs: usize, final_runs: u32, finalists: usize) -> Vec<(u32, usize)> {
    if strategy == Some("quick") {
        return vec![(final_runs.max(1), finalists.max(1))];
    }
    schedule_to(n_jobs, final_runs, finalists)
}

pub fn grade_optimize(
    v: &Value,
    truth_runs: u32,
    max_jobs: usize,
    search_evals: u64,
) -> Value {
    use wfsim_optimizer::truth::{judge, Truth};
    let plan = match parse_optimize(v) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let OptimizePlan {
        pool,
        stances,
        cap: _,
        constraints,
        min_slots,
        build_size,
        evo_sets,
        variant_forbids,
        exilus_defs,
        arcanes,
        scenario,
        final_runs,
        finalists,
        valences,
        valence_bonus,
        emissive_elements,
        modes,
        variants,
        assemblies,
        final_required,
        weapon_id,
        threads,
        strategy,
        starts,
        candidate_runs,
        arcane_sets,
        replay_base,
        ..
    } = plan;
    wfsim_optimizer::set_worker_threads(threads);
    let info = weapon(&weapon_id);
    // THE WEAPON'S OWN SLOTS, exilus included: a polarity belongs to the weapon
    // and not to the slot it sits on, so the exilus one is in the pool whether or
    // not a candidate seats an exilus mod (docs/INVESTMENT.md). The search read
    // the eight main slots alone and charged a Forma the board did not.
    let innate = innate_slots_for(&info.id);
    let exilus_refs: Vec<Option<&ModDef>> = exilus_defs.iter().map(|o| o.as_ref()).collect();
    // THE VALENCE IS PER VARIANT, so this takes it rather than capturing one:
    // a scope searching three progenitor elements builds three different
    // weapons, and a closure that knew only one would score all of them as the
    // first.
    // THE SIMULATOR'S BASE (`registry::base_for`) for this variant's element:
    // parts, deployment and valence exactly as a simulate of the build reads them.
    let deployed = |id: &str, refs: &[&str], val: &str, assembly: &Value| {
        let mut r = v.clone();
        r["assembly"] = assembly.clone();
        if !val.is_empty() { r["valence_element"] = json!(val); }
        crate::registry::base_for(&r, id, refs)
    };

    // ---- exhaust the scope (the same walk the search starts from) ----
    let state = FunnelState::default();
    let mut cands: Vec<Candidate> = Vec::new();
    for (vi, &(mi, ei, li, ai, emi)) in variants.iter().enumerate() {
        let (m, set) = (&modes[mi], &evo_sets[ei]);
        let val: &str = valences.get(li).map_or("", String::as_str);
        let tenno = crate::tenno::tenno_with_emissive(&scenario.arena.tenno, emissive_elements.get(emi).map(String::as_str));
        let refs: Vec<&str> = set.iter().map(String::as_str).collect();
        let base = variant_base(m, &refs, val, &assemblies[ai], &deployed);
        // What THIS variant cannot equip is a forbid like any other: a mod that
        // needs the same trigger on every firing mode is out of the sets that
        // install a second one. The grader must walk exactly the space the
        // search walks, so it applies the same list.
        let vc = Constraints {
            require: constraints.require.clone(),
            forbid: constraints
                .forbid
                .iter()
                .cloned()
                .chain(
                    variant_forbids[ei]
                        .iter()
                        .enumerate()
                        .filter(|(_, &f)| f)
                        .map(|(i, _)| pool[i].id.to_string()),
                )
                .collect(),
        };
        // A required mod this variant cannot equip empties it — `parse_optimize`
        // has already refused a scope where NO variant can, so this is the
        // ordinary "this set is not the one" case.
        if vc.require.iter().any(|r| vc.forbid.iter().any(|f| f == r)) {
            continue;
        }
        for &stance in &stances {
            let seated = stance.map(|i| &pool[i]);
            if !stance::supported(&info.id, base.form, seated) { continue; }
            let mut vc = vc.clone();
            vc.forbid.extend(pool.iter().enumerate().filter(|(i, m)| m.stance.is_some() && Some(*i) != stance).map(|(_, m)| m.id.to_string()));
            if let Some(m) = seated { vc.require.push(m.id.to_string()); }
            if vc.require.iter().any(|r| vc.forbid.contains(r)) { continue; }
            let offset = u32::from(stance.is_some());
            let (mut c, _stats, complete) = enumerate_candidates_observed(
                &pool,
                &base,
                None,
                vi as u32,
                min_slots as u32 + offset,
                build_size as u32 + offset,
                stance::capacity(&info.id, seated),
                &innate,
                &vc,
                &exilus_refs,
                Some(&state),
                max_jobs.saturating_sub(cands.len()).max(1),
                &tenno,
                scenario.policy,
            );
            c.retain(|c| requirements::contains(&final_required, &pool, &exilus_defs, c));
            cands.append(&mut c);
            if !complete || cands.len() >= max_jobs {
                return err_json(format!(
                    "this scope is too big to grade: it does not fit {max_jobs} candidates. \
                     Ground truth means evaluating EVERY build, so narrow the scope \
                     (fewer pooled mods, or pin some) and grade that."
                ));
            }
        }
    }
    if cands.is_empty() {
        return err_json("no legal builds in this scope");
    }
    let jobs: Vec<Job> = (0..cands.len())
        .flat_map(|i| (0..arcanes.len()).map(move |a| (i, a)))
        .collect();
    if jobs.len() > max_jobs {
        return err_json(format!(
            "{} jobs ({} builds x {} arcane sets) exceeds the {max_jobs} the grader will exhaust",
            jobs.len(),
            cands.len(),
            arcanes.len()
        ));
    }

    // ---- the reference, twice: a reference that cannot reproduce itself
    // under a second seed has not established anything.
    let mut a = Truth::measure(&cands, &jobs, &scenario, truth_runs, 0xA11CE);
    // ONE BUILD TO THE FIGHT IS ONE ROW: jobs that are `one_build` on a paired
    // stream are twins, so a top `k` holding two copies of one build is not
    // counted as knowing two.
    let paired: Vec<(&Candidate, usize)> = jobs.iter().map(|&(ci, ai)| (&cands[ci], ai)).collect();
    a.merge_twins(&wfsim_optimizer::descent::evaluate_paired(&paired, &scenario, 10, 0x7715));
    let b = Truth::measure(&cands, &jobs, &scenario, truth_runs, 0xB0B);
    let answer = a.indistinguishable(3.0);
    let settled = answer.contains(&b.best()) && b.indistinguishable(3.0).contains(&a.best());
    let overlap = a.agrees_with(&b, finalists);

    // ---- the PRODUCTION PIPELINE, on the same scope ----
    //
    // Search AND funnel, not just the funnel. Grading the funnel alone was
    // grading the half that was already good: it is handed a job list, and the
    // half that decides WHAT IS IN that list is the half that could lose the
    // winner. `search_evals` is the budget under test — 0 runs the search to
    // the end of the space, which is what a scope small enough to exhaust gets
    // in production too.
    let families: Vec<Option<&'static str>> = pool.iter().map(|m| m.family).collect();
    let usable: Vec<usize> = (0..pool.len()).filter(|&i| pool[i].stance.is_none()).collect();
    let required: Vec<usize> = constraints
        .require
        .iter()
        .filter_map(|r| pool.iter().position(|m| m.id == *r))
        .collect();
    let space =
        wfsim_optimizer::space::SubsetSpace::new(&families, &usable, &required, min_slots, build_size);
    let forms: Vec<WeaponBase> = variants
        .iter()
        .map(|&(mi, ei, li, ai, _)| {
            let (m, set) = (&modes[mi], &evo_sets[ei]);
            let val: &str = valences.get(li).map_or("", String::as_str);
            let refs: Vec<&str> = set.iter().map(String::as_str).collect();
            variant_base(m, &refs, val, &assemblies[ai], &deployed)
        })
        .collect();
    let expand = |subset: &[usize]| -> Vec<Candidate> {
        let mut out = Vec::new();
        for (vi, base) in forms.iter().enumerate() {
            // A mod this variant cannot equip vetoes the (subset, variant)
            // PAIR, not the subset: the same eight mods are a legal build under
            // an evolution set that leaves the Incarnon form out. Indexed by
            // the EVOLUTION SET rather than by the variant: an equip rule is
            // asked of every firing mode the weapon has, so which mode is being
            // played cannot change the answer — only which forms are installed.
            if subset.iter().any(|&i| variant_forbids[variants[vi].1][i]) {
                continue;
            }
            let tenno = crate::tenno::tenno_with_emissive(
                &scenario.arena.tenno,
                emissive_elements.get(variants[vi].4).map(String::as_str),
            );
            stance::expand(&pool, &info.id, &stances, base, vi as u32,
                &variant_forbids[variants[vi].1], &innate, &exilus_refs, subset, &tenno, scenario.policy, &mut out);
        }
        out.retain(|c| requirements::contains(&final_required, &pool, &exilus_defs, c));
        out
    };
    let cfg = wfsim_optimizer::search::SearchConfig {
        max_evals: search_evals,
        keep: 65_536,
        seed: 0xDEAD_BEEF,
        ..Default::default()
    };
    let (screened, sstats) = if strategy.as_deref() == Some("quick") {
        let ctx = quick::QuickCtx {
            weapon_id: &info.id,
            pool: &pool,
            stances: &stances,
            usable: (0..pool.len()).map(|i| usable.contains(&i)).collect(),
            required: required.clone(),
            forms: &forms,
            variants: &variants,
            assemblies: &assemblies,
            final_required: &final_required,
            variant_forbids: &variant_forbids,
            evo_sets: &evo_sets,
            mode_ids: modes.iter().map(|m| m.id.clone()).collect(),
            valences: &valences,
            valence_bonus,
            emissive_elements: &emissive_elements,
            arcane_sets: &arcane_sets,
            exilus_defs: &exilus_defs,
            exilus_refs: &exilus_refs,
            innate: &innate,
            scenario: &scenario,
            request: &replay_base,
            runs: candidate_runs,
            seed: 0xDEAD_BEEF,
            best: Default::default(),
            spread: Default::default(),
            sims: Default::default(),
            work: Default::default(),
            progress: None,
            lead: false,
            mod_slots: build_size.min(8),
            screen_ratio: replay_base.get("screen_ratio").and_then(Value::as_f64).unwrap_or(quick::SCREEN_RATIO),
            keep_ratio: replay_base.get("keep_ratio").and_then(Value::as_f64).unwrap_or(quick::KEEP_RATIO),
            orders_of: Default::default(),
            screened_runs: Default::default(),
            best_runs: Default::default(),
        };
        let st = ctx.starts(&starts, wfsim_optimizer::descent::seeds(&space, &pool));
        let (sj, stats, _) = quick::run_quick(&ctx, st, search_evals, None, 0, 1, space.len(), finalists, None);
        (sj, stats)
    } else if !walks_whole(strategy.as_deref()) {
        wfsim_optimizer::descent::descent(
            &space, &pool, &starts, &expand, &arcanes, &scenario, &cfg, None, None,
        )
    } else {
        wfsim_optimizer::search::search(&space, &expand, &arcanes, &scenario, &cfg, None, None)
    };
    let mut sc: Vec<Candidate> = Vec::new();
    let mut by_ptr: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut sjobs: Vec<Job> = Vec::new();
    for sj in &screened {
        let key = std::sync::Arc::as_ptr(&sj.cand) as usize;
        let ci = *by_ptr.entry(key).or_insert_with(|| {
            sc.push((*sj.cand).clone());
            sc.len() - 1
        });
        sjobs.push((ci, sj.ai));
    }
    let rounds = rounds_for(strategy.as_deref(), sjobs.len(), final_runs, finalists);
    let planned: u64 = {
        let mut field = sjobs.len() as u64;
        let mut n = sstats.evals;
        for &(r, keep) in &rounds {
            n += field * u64::from(r);
            field = field.min(keep as u64);
        }
        n
    };
    let last = run_funnel(
        &sc, &scenario, sjobs, &rounds, 0xDEAD_BEEF, false,
        None, None, 0, None, None,
    );
    // Map each result back to its position in the exhaustive job list BY
    // CANONICAL IDENTITY: the same cards in any order, the same resolved damage
    // vector, the same variant, exilus and arcane. The walk keeps one element
    // order per distinct vector, so this is exact; a search that seats cards in
    // slot order (the quick descent) still finds its job.
    let canon = |c: &Candidate| -> String {
        let mut ids = c.ordered.clone();
        ids.sort_unstable();
        let v: Vec<String> =
            c.panel.damage.iter_nonzero().map(|(t, x)| format!("{t:?}:{x:.3}")).collect();
        format!("{ids:?}|{v:?}")
    };
    let ix_of: std::collections::HashMap<(String, u32, u32, usize), usize> = jobs
        .iter()
        .enumerate()
        .map(|(ji, &(ci, ai))| {
            ((canon(&cands[ci]), cands[ci].variant, cands[ci].exilus, ai), ji)
        })
        .collect();
    let mut board: Vec<usize> = Vec::new();
    let mut unmatched = 0usize;
    for &((ci, ai), _) in last.iter() {
        let k = (canon(&sc[ci]), sc[ci].variant, sc[ci].exilus, ai);
        match ix_of.get(&k) {
            Some(&ji) => board.push(ji),
            None => unmatched += 1,
        }
    }
    if board.is_empty() {
        return err_json(
            "the search returned nothing the exhaustive enumeration contains —              the two disagree about the scope, which is a bug in one of them",
        );
    }
    let verdict = judge(&a, &board, finalists, planned);

    let row = |ji: usize| -> Value {
        let (ci, ai) = jobs[ji];
        let c = &cands[ci];
        json!({
            "mods": c.ordered.iter().map(|&i| pool[i].id).collect::<Vec<_>>(),
            "arcane": ai,
            "vector": c.panel.damage.iter_nonzero()
                .map(|(t, v)| format!("{t:?} {v:.0}")).collect::<Vec<_>>(),
            "mean": a.est[ji].mean,
            "se": a.est[ji].se,
        })
    };
    json!({
        "ok": true,
        "scope": { "builds": cands.len(), "jobs": jobs.len(), "exhaustive": true },
        "reference": {
            "runs": truth_runs,
            "distinct": (0..jobs.len()).filter(|&j| a.twin[j] == j).count(),
            "sims": verdict.reference_sims,
            "answer_set": answer.len(),
            "settled": settled,
            "cross_seed_overlap": overlap,
            "top": a.order.iter().take(finalists).map(|&j| row(j)).collect::<Vec<_>>(),
        },
        "search": {
            "unmatched": unmatched,
            "coverage": sstats.coverage(),
            "space": sstats.space as f64,
            "exhaustive": sstats.exhaustive,
            "subsets": sstats.subsets,
            "strategy": if sstats.starts > 0 { "descent" } else { "walk" },
            "starts": sstats.starts,
            "cut": sstats.cut,
            "screen_evals": sstats.evals,
            "rank": verdict.rank,
            "regret": verdict.regret,
            "within_noise": verdict.within_noise,
            "top_within_noise": verdict.top_within_noise,
            "recall": verdict.recall,
            "sims": verdict.sims,
            "top": board.iter().take(finalists).map(|&j| row(j)).collect::<Vec<_>>(),
        },
    })
}

/// The heavy phase: enumerate candidates, run the funnel, build the result
/// payload. Blocking — the caller decides where it runs (a worker thread on
/// the native server, a Web Worker under wasm). Progress is published
/// through `state` (poll it from another thread, or — single-threaded —
/// read it inside `on_round`, which fires after every completed funnel
/// round); cancellation is `state.cancel`. `on_enumerated(candidates,
/// jobs)` fires once when enumeration finishes and the funnel is about to
/// start. Native callers poll and pass `on_round: None`; the wasm build has
/// no second thread to poll from, so the callback is its progress channel.
/// The uninterrupted entry point — no checkpointing, no resume.
pub fn run_optimize(
    plan: OptimizePlan,
    state: &FunnelState,
    on_enumerated: impl FnOnce(usize, usize),
    on_round: Option<&dyn Fn()>,
) -> Value {
    run_optimize_resumable(plan, state, on_enumerated, on_round, None, None, None)
}

/// A blocking call for native or wasm compute hosts without a progress channel.
/// Quick-fleet leaders keep their caller thread between rounds; scorers are independent.
pub(crate) fn compute_optimize_json(body: &Value) -> Value {
    compute_optimize(body, false)
}

pub(crate) fn compute_optimize_host_json(body: &Value) -> Value {
    if let Some(out) = final_dispatch::operation(body) {
        return out;
    }
    let fleet = &body["quick_fleet"];
    let lead = body["strategy"] == "quick" && fleet["lead"] == true;
    if lead && fleet["fresh"] == true {
        final_dispatch::clear();
    }
    compute_optimize(body, lead && fleet["split_finals"] == true)
}

fn compute_optimize(body: &Value, split_finals: bool) -> Value {
    let mut request = body.clone();
    if let Some(object)=request.as_object_mut(){object.insert("threads".into(),json!(1));}
    match parse_optimize(&request) {
        Ok(mut plan) => {
            if split_finals {
                plan.dispatch_finals = Some(final_dispatch::dispatch);
            }
            run_optimize(plan, &FunnelState::default(), |_, _| {}, None)
        }
        Err(error) => error,
    }
}

#[cfg(test)]
mod compute_host_tests {
    use super::*;
    #[test]
    fn compute_door_uses_the_same_quick_leader_and_score_protocol() {
        let fixture:Value=serde_json::from_str(include_str!("../../tests/client_search.json")).unwrap();
        let mut request=fixture["request"].clone();
        request["quick_fleet"]=json!({"lead":true,"fresh":true,"scores":[]});
        request["threads"]=json!(256);
        let via_route=crate::route("/api/compute/optimize",&request).expect("compute door");
        assert_ne!(via_route["ok"],false,"{via_route}");
        assert!(via_route["pending"].as_array().is_some_and(|x|!x.is_empty()));
        request["threads"]=json!(1);
        let direct=run_optimize(parse_optimize(&request).unwrap(),&FunnelState::default(),|_,_|{},None);
        assert_eq!(via_route["pending"],direct["pending"]);
        request["quick_fleet"]=json!({"score":direct["pending"]});
        let scored=crate::route("/api/compute/optimize",&request).unwrap();
        assert_ne!(scored["ok"],false,"{scored}");
        assert!(scored["scores"].as_array().is_some_and(|x|!x.is_empty()));
        assert!(scored["work"].as_u64().is_some_and(|n|n>0));
    }
    #[test]
    fn invalid_compute_request_is_an_engine_error() {
        let r=crate::route("/api/compute/optimize",&json!({"weapon":"__no_such_weapon__"})).unwrap();
        assert_eq!(r["ok"],false);assert!(r["error"].is_string());
    }
}

/// As [`run_optimize`], plus the two halves of resumability: `resume` skips
/// straight to a saved round, and `on_checkpoint` publishes the field after
/// every completed round.
#[allow(clippy::too_many_arguments)]
pub fn run_optimize_resumable(
    plan: OptimizePlan,
    state: &FunnelState,
    on_enumerated: impl FnOnce(usize, usize),
    on_round: Option<&dyn Fn()>,
    resume: Option<ResumeFrom>,
    // (next_round, jobs_at_start, identities). The funnel hands back candidate
    // INDICES, which mean nothing outside this call — translate them here,
    // where the candidate table is, so a caller can persist something that
    // survives the process.
    on_checkpoint: Option<&CheckpointSink<'_>>,
    // Best-so-far during the screen. A browser cancel TERMINATES the worker,
    // so a leaderboard that has not already left it is lost (:
    // 20 minutes, cancelled, nothing shown).
    on_board: Option<&BoardSink<'_>>,
) -> Value {
    let OptimizePlan {
        pool,
        stances,
        cap: _,
        constraints,
        min_slots,
        build_size,
        evo_sets,
        variant_forbids,
        exilus_defs,
        arcanes,
        arcane_sets,
        valences,
        valence_bonus,
        emissive_elements,
        scenario,
        final_runs,
        finalists,
        headshot_pct,
        duration,
        target_name,
        level,
        steel_path,
        weapon_id,
        modes,
        variants,
        assemblies,
        final_required,
        threads,
        max_evals,
        strategy,
        starts,
        candidate_runs,
        fleet,
        dispatch_finals,
        shard,
        shards,
        replay_base,
        replay,
        forms,
    } = plan;
    let _build_producer = replay.builds.producer();
    // Compute budget: 0 = auto (all cores minus two — the machine must stay
    // usable while the search runs). Applies to the screen and every round.
    wfsim_optimizer::set_worker_threads(threads);
    let info = weapon(&weapon_id);

    // How many screened jobs survive the search into the funnel. The search
    // holds a heap this size, so memory is O(SCREEN_KEEP) whatever the scope.
    const SCREEN_KEEP: usize = 65_536;
    // THE WEAPON'S OWN SLOTS, exilus included: a polarity belongs to the weapon
    // and not to the slot it sits on, so the exilus one is in the pool whether or
    // not a candidate seats an exilus mod (docs/INVESTMENT.md). The search read
    // the eight main slots alone and charged a Forma the board did not.
    let innate = innate_slots_for(&info.id);
    let exilus_refs: Vec<Option<&ModDef>> = exilus_defs.iter().map(|o| o.as_ref()).collect();
    // The form(s) an evolution set resolves to, decided once in
    // `parse_optimize`. A single-form weapon has NO second panel — handing
    // the enumerator a duplicate of the first would tell it there was a cycle
    // to simulate, and the scenario says there is not.
    // Every base the worker builds sits in the run's DEPLOYMENT, so a search
    // scores the same environment the sim would replay it in.
    // THE VALENCE IS PER VARIANT, so this takes it rather than capturing one:
    // a scope searching three progenitor elements builds three different
    // weapons, and a closure that knew only one would score all of them as the
    // first.
    // THE SIMULATOR'S BASE (`registry::base_for`) for this variant's element:
    // parts, deployment and valence exactly as a simulate of the build reads them.
    let deployed = |id: &str, refs: &[&str], val: &str, assembly: &Value| {
        let mut r = replay_base.clone();
        r["assembly"] = assembly.clone();
        if !val.is_empty() { r["valence_element"] = json!(val); }
        crate::registry::base_for(&r, id, refs)
    };
    // The mode and evolutions select the fired entry; element and parts compose it.
    let forms_for = |vi: usize, _set: &[String], refs: &[&str]| {
        let m = &modes[variants[vi].0];
        let val: &str = valences.get(variants[vi].2).map_or("", String::as_str);
        variant_base(m, refs, val, &assemblies[variants[vi].3], &deployed)
    };
    let cancelled_json = |n_cands: usize| {
        // Cancelled before anything was ranked — a clean empty cancellation.
        json!({
            "ok": true, "cancelled": true,
            "candidates": n_cands, "jobs": 0,
            "final_runs": final_runs, "finalists": finalists,
            "headshot_pct": headshot_pct, "duration": duration, "metric": scenario.metric.id,
            "results": [],
            "target": { "name": target_name, "level": level, "steel_path": steel_path },
        })
    };

    // One leaderboard row. The finished result and every best-so-far snapshot
    // both go through this, so a cancelled run renders in exactly the same UI
    // as a completed one — same fields, same renderer.
    let entry = |rank: usize, c: &Candidate, ai: usize, s: &Summary| -> Value {
        let mut row = replay.build_axes(c, ai);
        // THE ROW, AS A REQUEST THAT REPRODUCES IT — the one every candidate
        // was scored through (`Replay`). POST it to `/api/simulate` and the
        // answer is this row's number.
        let request = replay.request(c, ai);
        // Shards share the encounter. Only the candidate axes and physical layout distinguish rows.
        let candidate_id = wfsim_engine::board::builds::identity_id(&json!([row, request.get("mod_slots")]).to_string());
        row.as_object_mut().expect("build axes").extend(json!({
            "rank": rank + 1,
            "candidate_id": candidate_id,
            "kills": s.mean_kills,
            "kill_progress": s.mean_kill_progress,
            "score": s.mean_kill_progress,
            "score_se": s.std_kill_progress / f64::from(s.runs.max(1)).sqrt(),
            "rank_pair": scenario.measured(s).0,
            "dps_se": s.std_effective_damage / f64::from(s.runs.max(1)).sqrt() / duration.max(1e-9),
            // HOW WELL THE ROW KNOWS ITS OWN NUMBER: the simulator's own
            // `score_se` once the simulator has measured the row.
            "kill_progress_se": s.std_kill_progress / f64::from(s.runs.max(1)).sqrt(),
            "dps": s.effective_dps,
            "kills_min": s.min_kills,
            "kills_max": s.max_kills,
            "forma": { "used": c.plan.forma_used, "total_drain": c.plan.total_drain },
            "replay": request,
        }).as_object().expect("ranking fields").clone());
        row
    };
    // A whole result payload. Snapshots carry `cancelled: true` — a board only
    // ever gets shown because a run stopped early, and the flag is what makes
    // the UI label it best-so-far (lower precision than a full run).
    let board_json = |rows: Vec<Value>, n_cands: usize, n_jobs: usize| -> Value {
        json!({
            "ok": true, "cancelled": true,
            "candidates": n_cands, "jobs": n_jobs,
            "final_runs": final_runs, "finalists": finalists,
            "headshot_pct": headshot_pct, "duration": duration, "metric": scenario.metric.id,
            "results": rows,
            "target": { "name": target_name, "level": level, "steel_path": steel_path },
        })
    };

    // ---- ONE PATH, at every scope ----
    //
    // NOT two regimes split by a candidate threshold — materialize-then-funnel
    // below it, walk-and-screen above. Both walk the space depth-first, so both
    // leave a lexicographic CORNER behind when they are cut short, and being
    // cut short is the normal case (docs/OPTIMIZER.md). Two regimes are also
    // two sets of bugs; the
    // tenno/policy leak of 2026-08-03 existed in exactly one of them.
    //
    // Now the subset space is an INDEX RANGE and the search walks a
    // pseudorandom bijection over it: run it to the end and it is an
    // exhaustive enumeration, stop it early and what it has is a uniform
    // sample. Same loop, same code, no threshold.
    let usable: Vec<usize> = (0..pool.len())
        .filter(|&i| pool[i].stance.is_none() && !constraints.forbid.iter().any(|f| f == pool[i].id))
        .collect();
    let required: Vec<usize> = constraints
        .require
        .iter()
        .filter_map(|r| pool.iter().position(|m| m.id == *r))
        .collect();
    let families: Vec<Option<&'static str>> = pool.iter().map(|m| m.family).collect();
    let space =
        wfsim_optimizer::space::SubsetSpace::new(&families, &usable, &required, min_slots, build_size);

    // The bases each VARIANT resolves to, built ONCE. `forms_for` reads data
    // and applies the deployment, which is far too expensive to repeat per
    // proposal.
    let form_cache = forms;
    let forms = form_cache.get_or_init(|| variants
        .iter()
        .enumerate()
        .map(|(vi, &(_, ei, _, _, _))| {
            let set = &evo_sets[ei];
            let refs: Vec<&str> = set.iter().map(String::as_str).collect();
            forms_for(vi, set, &refs)
        })
        .collect());
    // One subset -> every candidate it can produce. The axes INSIDE a subset
    // (element order, exilus option, evolution set) stay exhaustive: a couple
    // of dozen cheap combinations, and handing an exact subproblem to a
    // stochastic search is how an answer gets lost for no reason.
    let expand = |subset: &[usize]| -> Vec<Candidate> {
        let mut out = Vec::new();
        for (vi, base) in forms.iter().enumerate() {
            // A mod this variant cannot equip vetoes the (subset, variant)
            // PAIR, not the subset: the same eight mods are a legal build under
            // an evolution set that leaves the Incarnon form out. Indexed by
            // the EVOLUTION SET rather than by the variant: an equip rule is
            // asked of every firing mode the weapon has, so which mode is being
            // played cannot change the answer — only which forms are installed.
            if subset.iter().any(|&i| variant_forbids[variants[vi].1][i]) {
                continue;
            }
            let tenno = crate::tenno::tenno_with_emissive(
                &scenario.arena.tenno,
                emissive_elements.get(variants[vi].4).map(String::as_str),
            );
            stance::expand(&pool, &info.id, &stances, base, vi as u32,
                &variant_forbids[variants[vi].1], &innate, &exilus_refs, subset, &tenno, scenario.policy, &mut out);
        }
        out.retain(|c| requirements::contains(&final_required, &pool, &exilus_defs, c));
        out
    };

    // MID-SEARCH RESUME IS GONE, and only the ROUND checkpoint survives. The
    // old one stored a position in a depth-first walk plus the survivors at
    // that cut; the search walks a shuffled index range and climbs from an
    // elite pool, so a position alone no longer describes where it was. It is
    // also worth much less than it was: the screen it protected could run for
    // twenty minutes, while the search runs to a stated budget and publishes a
    // best-so-far the whole way. Restoring it means checkpointing the elite
    // pool by identity and re-screening it on resume — a follow-up, recorded
    // here so it reads as a decision and not as an omission.
    let round_resume = match resume {
        Some(ResumeFrom::Round { round, alive, jobs_at_start }) => {
            Some((round, alive, jobs_at_start))
        }
        _ => None,
    };
    // What the search covered — `None` on a round resume, which does not search.
    let mut search_stats: Option<wfsim_optimizer::search::SearchStats> = None;
    let mut quick_report: Option<quick::QuickReport> = None;
    let collect_board_candidates = |cands: &[Candidate], items: &[((usize, usize), Summary)], fallback: &[((usize, usize), Summary)]| -> Vec<(String, Value)> {
        let best = items.first().or_else(|| fallback.first()).map_or(0.0, |(_, s)| scenario.measured(s).0.0);
        if best <= 0.0 { return Vec::new(); }
        let floor = best * wfsim_engine::data::boards::KEEP_LEADER_SHARE;
        let cap = finalists.saturating_add(builds::BOARD_CANDIDATES_MAX);
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for &((ci, ai), ref s) in items.iter().chain(fallback.iter()) {
            if out.len() >= cap { break; }
            let primary = scenario.measured(s).0.0;
            if primary <= 0.0 || primary < floor { continue; }
            let Some((key, record)) = replay.board_eligible_build(&cands[ci], ai) else { continue };
            if seen.insert(key.clone()) { out.push((key, record)); }
        }
        out
    };
    let (cands, last, cancelled, n_jobs, extra_board_candidates) = if let Some((r_round, r_alive, r_jobs_at_start)) = round_resume {
        // ---- RESUME: no walk at all. The checkpoint holds identities, so the
        // candidates are rebuilt with the same plan_forma / resolve_with the
        // enumerator uses and come out bit-identical. Seeds key off the
        // absolute round index, so the numbers match an uninterrupted run.
        let mut cands: Vec<Candidate> = Vec::new();
        let mut jobs: Vec<Job> = Vec::new();
        for (ordered, variant, exilus, ai) in &r_alive {
            // A checkpoint written when the variant table had a different shape
            // — before mode joined it, say — names variants that no longer
            // exist. Dropping those is the same answer the walk would give now;
            // if that empties the list, the error below says so.
            let Some(&(_, ei, _, _, emi)) = variants.get(*variant as usize) else { continue };
            let set = &evo_sets[ei];
            // A checkpoint predating an equip rule can name a build this variant
            // can no longer wear.
            let Some(forbid) = variant_forbids.get(ei) else { continue };
            if ordered.iter().any(|&i| forbid.get(i).copied().unwrap_or(false)) {
                continue;
            }
            let refs: Vec<&str> = set.iter().map(String::as_str).collect();
            let base = forms_for(*variant as usize, set, &refs);
            let tenno = crate::tenno::tenno_with_emissive(
                &scenario.arena.tenno,
                emissive_elements.get(emi).map(String::as_str),
            );
            let Some(c) = wfsim_optimizer::rebuild_candidate(
                &pool, &base, None, &innate,
                stance::capacity(&info.id, ordered.iter().find_map(|&i| pool[i].stance.is_some().then_some(&pool[i]))),
                &tenno, scenario.policy,
                ordered, *variant, *exilus, &exilus_refs,
            ) else { continue };
            if *ai >= arcanes.len() || !requirements::contains(&final_required, &pool, &exilus_defs, &c) {
                continue;
            }
            cands.push(c);
            jobs.push((cands.len() - 1, *ai));
        }
        if jobs.is_empty() {
            // A checkpoint that survives a pool or Forma change resolves to
            // nothing: say so rather than returning an empty leaderboard.
            return err_json("this saved run no longer matches the current scope — start a new one");
        }
        let n_jobs = jobs.len();
        on_enumerated(cands.len(), n_jobs);
        // The schedule is a function of the ORIGINAL field size, which the
        // checkpoint's round index indexes into — rebuild it the same way so
        // round N means the same thing it did before the reload.
        let rounds = rounds_for(strategy.as_deref(), r_jobs_at_start.max(n_jobs), final_runs, finalists);
        let ids_at = |alive: &[(Job, Summary)]| -> Vec<JobIdentity> {
            alive.iter()
                .map(|&((ci, ai), _)| (cands[ci].ordered.clone(), cands[ci].variant, cands[ci].exilus, ai))
                .collect()
        };
        let board_of = |alive: &[(Job, Summary)], nc: usize, nj: usize| -> Value {
            board_json(
                alive.iter().take(finalists).enumerate()
                    .map(|(rank, ((ci, ai), s))| entry(rank, &cands[*ci], *ai, s))
                    .collect(),
                nc, nj,
            )
        };
        let started_with = r_jobs_at_start.max(n_jobs);
        let n_cands = cands.len();
        // A round is ONE blocking call, and round 1 is the whole field before
        // any culling — round boundaries are too coarse to answer a cancel.
        let rboard = on_board.map(|b| move |top: &[(Job, Summary)]| {
            b(&board_of(top, n_cands, n_jobs));
        });
        let wrap = on_checkpoint.map(|cp| move |round: usize, alive: &[(Job, Summary)]| {
            cp(round, started_with, &ids_at(alive), &board_of(alive, n_cands, n_jobs));
        });
        let last = run_funnel(
            &cands, &scenario, jobs, &rounds, 0xDEAD_BEEF, false,
            Some(state), on_round, r_round,
            wrap.as_ref().map(|f| f as &wfsim_optimizer::CheckpointFn<'_>),
            rboard.as_ref().map(|f| f as &wfsim_optimizer::RoundBoardFn<'_>),
        );
        let c = state.cancel.load(std::sync::atomic::Ordering::Relaxed);
        let extra = if c { Vec::new() } else { collect_board_candidates(&cands, &last, &[]) };
        (cands, last, c, n_jobs, extra)
    } else {
        // ---- THE SEARCH ----
        if space.is_empty() {
            return err_json("no builds in this scope (the size range leaves nothing to search)");
        }
        let board = on_board.map(|f| {
            move |top: &[wfsim_optimizer::ScreenedJob]| {
                let rows: Vec<Value> = top.iter().take(finalists).enumerate()
                    .map(|(rank, sj)| entry(rank, &sj.cand, sj.ai, &sj.summary))
                    .collect();
                let walked = state.enumerated.load(std::sync::atomic::Ordering::Relaxed) as usize;
                let screened = state.sims_done.load(std::sync::atomic::Ordering::Relaxed) as usize;
                f(&board_json(rows, walked, screened));
            }
        });
        let cfg = wfsim_optimizer::search::SearchConfig {
            max_evals,
            keep: SCREEN_KEEP,
            seed: 0xDEAD_BEEF,
                shard,
            shards,
            ..Default::default()
        };
        let board = board.as_ref().map(|f| f as &wfsim_optimizer::ScreenBoardFn<'_>);
        let (screened, stats) = if strategy.as_deref() == Some("quick") {
            let ctx = quick::QuickCtx {
            weapon_id: &info.id,
            pool: &pool,
            stances: &stances,
            usable: (0..pool.len()).map(|i| usable.contains(&i)).collect(),
            required: required.clone(),
            forms,
            variants: &variants,
            assemblies: &assemblies,
            final_required: &final_required,
            variant_forbids: &variant_forbids,
            evo_sets: &evo_sets,
            mode_ids: modes.iter().map(|m| m.id.clone()).collect(),
            valences: &valences,
            valence_bonus,
            emissive_elements: &emissive_elements,
            arcane_sets: &arcane_sets,
            exilus_defs: &exilus_defs,
            exilus_refs: &exilus_refs,
            innate: &innate,
            scenario: &scenario,
            request: &replay_base,
            runs: candidate_runs,
            seed: 0xDEAD_BEEF,
            best: Default::default(),
            spread: Default::default(),
            sims: Default::default(),
            work: Default::default(),
            progress: Some(state),
            lead: fleet.get("lead").is_some(),
            mod_slots: build_size.min(8),
            screen_ratio: replay_base.get("screen_ratio").and_then(Value::as_f64).unwrap_or(quick::SCREEN_RATIO),
            keep_ratio: replay_base.get("keep_ratio").and_then(Value::as_f64).unwrap_or(quick::KEEP_RATIO),
            orders_of: Default::default(),
            screened_runs: Default::default(),
            best_runs: Default::default(),
        };
            // A FLEET WORKER'S SHARE: score these builds and nothing else.
            if let Some(builds) = fleet.get("score").and_then(Value::as_array) {
                return ctx.score_json(builds, &replay.builds, fleet["compact_shards"] == 1);
            }
            if ctx.lead {
                let scores = fleet.get("scores").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
                quick::QuickCtx::lead_take(scores, fleet.get("fresh").and_then(Value::as_bool).unwrap_or(false), &form_cache);
            }
            let st = ctx.starts(&starts, wfsim_optimizer::descent::seeds(&space, &pool));
            let (sj, stats, report) =
                quick::run_quick(&ctx, st, max_evals, Some(state), shard, shards, space.len(), finalists, Some(&replay));
            // THE LEADER'S PAUSE: the builds its starts wait for go back to the page.
            if let Some(p) = ctx.lead.then(quick::QuickCtx::lead_pending).flatten() {
                return p;
            }
            quick_report = Some(report);
            (sj, stats)
        } else if !walks_whole(strategy.as_deref()) {
            wfsim_optimizer::descent::descent(
                &space, &pool, &starts, &expand, &arcanes, &scenario, &cfg, Some(state), board,
            )
        } else {
            wfsim_optimizer::search::search(&space, &expand, &arcanes, &scenario, &cfg, Some(state), board)
        };
        search_stats = Some(stats);
        if screened.is_empty() {
            if state.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return cancelled_json(0);
            }
            // AN EMPTY SHARD IS NOT A FAILURE. With more workers than index
            // positions — 8 workers over a scope holding one build — every
            // shard but the first owns no ground at all, and each of them used
            // to answer "no legal builds in this scope (Forma / family
            // constraints eliminated all)", a sentence about the pool that was
            // really about the arithmetic. The fleet then surfaced one of those
            // as the whole run's error.
            //
            // Walking nothing is different from walking and finding nothing.
            // Only the second is the Forma/family case.
            if stats.sampled > 0 {
                return err_json(
                    "no legal builds in this scope (Forma / family constraints eliminated all)",
                );
            }
            return json!({
                "ok": true, "cancelled": false,
                "exhaustive": true, "coverage": 0.0,
                "space": stats.space as f64, "searched": 0, "sampled": 0.0,
                "shard": shard, "shards": shards,
                "candidates": 0, "jobs": 0,
                "final_runs": final_runs, "finalists": finalists,
                "headshot_pct": headshot_pct, "duration": duration, "metric": scenario.metric.id,
                "results": [],
                "target": { "name": target_name, "level": level, "steel_path": steel_path },
            });
        }
        // Survivors -> a deduplicated candidate table (one build survives under
        // several arcanes) + (job, screen summary) pairs, best first.
        let mut sc: Vec<Candidate> = Vec::new();
        let mut by_ptr: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        let mut slast = Vec::new();
        for sj in &screened {
            let key = std::sync::Arc::as_ptr(&sj.cand) as usize;
            let ci = *by_ptr.entry(key).or_insert_with(|| {
                sc.push((*sj.cand).clone());
                sc.len() - 1
            });
            slast.push(((ci, sj.ai), sj.summary));
        }
        if state.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            // Cancelled mid-search: the screen's own ranking (1-run precision)
            // is the best-so-far leaderboard.
            let n = slast.len();
            (sc, slast, true, n, Vec::new())
        } else if strategy.as_deref() == Some("quick") {
            // THE DESCENT'S CONTENDERS GO STRAIGHT TO THE SIMULATOR
            // (`FinalScore::simulate`), which is the final round.
            let n = slast.len();
            on_enumerated(sc.len(), n);
            (sc, slast, false, n, Vec::new())
        } else {
            let jobs: Vec<Job> = slast.iter().map(|(j, _)| *j).collect();
            let n = jobs.len();
            state.sims_done.store(0, std::sync::atomic::Ordering::Relaxed); // fresh % for the funnel
            on_enumerated(sc.len(), n);
            let rounds = rounds_for(strategy.as_deref(), n, final_runs, finalists);
            let ids_at = |alive: &[(Job, Summary)]| -> Vec<JobIdentity> {
                alive.iter()
                    .map(|&((ci, ai), _)| (sc[ci].ordered.clone(), sc[ci].variant, sc[ci].exilus, ai))
                    .collect()
            };
            let board_of_sc = |alive: &[(Job, Summary)], nc: usize, nj: usize| -> Value {
                board_json(
                    alive.iter().take(finalists).enumerate()
                        .map(|(rank, ((ci, ai), s))| entry(rank, &sc[*ci], *ai, s))
                        .collect(),
                    nc, nj,
                )
            };
            let n_sc = sc.len();
            let rboard = on_board.map(|b| move |top: &[(Job, Summary)]| {
                b(&board_of_sc(top, n_sc, n));
            });
            let wrap = on_checkpoint.map(|cp| move |round: usize, alive: &[(Job, Summary)]| {
                cp(round, n, &ids_at(alive), &board_of_sc(alive, n_sc, n));
            });
            let last = run_funnel(
                &sc, &scenario, jobs, &rounds, 0xDEAD_BEEF, false,
                Some(state), on_round,
                0, // the search always screens first, so the funnel starts fresh
                wrap.as_ref().map(|f| f as &wfsim_optimizer::CheckpointFn<'_>),
                rboard.as_ref().map(|f| f as &wfsim_optimizer::RoundBoardFn<'_>),
            );
            let c = state.cancel.load(std::sync::atomic::Ordering::Relaxed);
            let extra = if c { Vec::new() } else { collect_board_candidates(&sc, &last, &slast) };
            (sc, last, c, n, extra)
        }
    };

    // ---- the finalists leaderboard (on cancel: the last completed
    // round's top slice — intermediate rounds can be huge) ----
    let measure = strategy.as_deref() == Some("quick") && !cancelled;
    let take_rows = if measure { usize::MAX } else { finalists };
    let row_board_keys: Vec<Option<String>> = last
        .iter()
        .take(take_rows)
        .map(|((ci, ai), _)| replay.row_board_key(&cands[*ci], *ai))
        .collect();
    let results: Vec<Value> = last
        .iter()
        .take(take_rows)
        .enumerate()
        .map(|(rank, ((ci, ai), s))| {
            let mut row = entry(rank, &cands[*ci], *ai, s);
            // WHICH STARTS SETTLED HERE, each from its own score and in how
            // many changes — or, for a runner-up no start settled on, the
            // answer it is nearest to and what differs.
            let c = &cands[*ci];
            let job = ((c.ordered.clone(), c.variant, c.exilus, *ai), c.slots);
            if let Some(r) = quick_report.as_ref() {
                if let Some(lanes) = r.from_starts.get(&job) {
                    row["from_starts"] = lanes.clone();
                }
                if let Some(near) = r.near.get(&job) {
                    row["near"] = near.clone();
                }
            }
            row
        })
        .collect();
    // WHAT THE SEARCH ACTUALLY COVERED. A run that did not reach the end of
    // its space has not searched the scope it was given, and it must not read
    // like one that did. `cancelled` cannot carry this — that means "you
    // stopped it" — and neither can a bare flag, because the useful question
    // is HOW MUCH. `exhaustive` says the search reached the end of the index
    // range, in which case its winner is THE winner and not a best-so-far.
    let (exhaustive, coverage, space_size, searched, sampled) = match search_stats {
        Some(st) => (
            st.exhaustive,
            st.coverage(),
            // A space can exceed f64's integer range only in absurd scopes; the
            // UI prints an order of magnitude either way.
            st.space as f64,
            st.subsets,
            st.sampled as f64,
        ),
        // A round resume did not search: it continues a funnel over a field
        // some earlier run already chose, and claiming coverage for it would
        // be claiming credit for a search this call never ran.
        None => (false, 0.0, 0.0, 0, 0.0),
    };
    // WHICH SEARCH RAN. A walk's `coverage` is a share of the space; a
    // descent has none to report — it says how many starts it ran from and
    // whether the budget stopped it before every one converged.
    let (strategy_ran, starts_run, cut) = match search_stats {
        Some(st) if st.starts > 0 => ("descent", st.starts, st.cut),
        Some(_) => ("walk", 0, false),
        None => ("resume", 0, false),
    };
    let board_candidates = if cancelled {
        Vec::new()
    } else if let Some(ref mut qr) = quick_report {
        std::mem::take(&mut qr.board_candidates)
    } else {
        extra_board_candidates
    };
    let report = json!({
        "ok": true,
        "candidates": cands.len(),
        "jobs": n_jobs,
        "cancelled": cancelled,
        "strategy": strategy_ran,
        "starts": starts_run,
        "search_strategy": replay_base.get("search_strategy"),
        "branches": quick_report.as_ref().map(|r| r.branches),
        "cut": cut,
        "exhaustive": exhaustive,
        "coverage": coverage,
        "space": space_size,
        "searched": searched,
        // INDEX POSITIONS this shard consumed. Coverage above is this shard's
        // alone; a sharded run sums these and divides by `space` to get the
        // coverage of the whole fleet.
        "sampled": sampled,
        "shard": shard,
        "shards": shards,
        "final_runs": final_runs,
        "finalists": finalists,
        "headshot_pct": headshot_pct,
        "duration": duration,
        "metric": scenario.metric.id,
        "failed_branches": quick_report.as_ref().map(|r| &r.branch_failures).cloned().unwrap_or_default(),
        "failed_starts": quick_report.map(|r| r.failures).unwrap_or_default(),
        "target": { "name": target_name, "level": level, "steel_path": steel_path },
    });
    let pilot_work = if measure {
        last.iter().map(|(_, summary)| summary.work).collect()
    } else {
        Vec::new()
    };
    let round = FinalRound {
        metric: scenario.metric,
        report,
        rows: results,
        pilot_work,
        row_board_keys,
        board_candidates,
    };
    if !measure { return round.report(0); }
    if let Some(dispatch) = dispatch_finals.filter(|_| round.rows.len() > 1) { return dispatch(round); }
    let measure_row = |row: &Value| FinalScore::simulate(&row["replay"], &mut |_, _| {
        state.sims_done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        wfsim_optimizer::tick();
    });
    #[cfg(not(target_arch = "wasm32"))]
    let scores = if threads == 1 {
        round.rows.iter().map(measure_row).collect()
    } else {
        let order = round.dispatch_order();
        let scores = wfsim_optimizer::descent::map_ordered(&order, threads, |&index| {
            measure_row(&round.rows[index])
        });
        let mut indexed: Vec<_> = order.into_iter().zip(scores).collect();
        indexed.sort_unstable_by_key(|(index, _)| *index);
        indexed.into_iter().map(|(_, score)| score).collect()
    };
    #[cfg(target_arch = "wasm32")]
    let scores = round.rows.iter().map(measure_row).collect();
    round.measured(scores)
}

/// A SEARCH'S PROGRESS, as both transports report it: the native
/// `/api/optimize/status` and the wasm worker's progress message. Each adds
/// only what it alone owns — the native job id and result, the worker's
/// `rewalking` — so the shared fields cannot drift between the two.
pub fn funnel_status_json(
    state: &FunnelState,
    phase: &str,
    counts: Option<(usize, usize)>,
    elapsed_s: f64,
) -> Value {
    use std::sync::atomic::Ordering;
    let notes: Vec<Value> = state
        .notes
        .lock()
        .unwrap()
        .iter()
        .map(|n| {
            json!({
                "round": n.round, "jobs": n.jobs, "runs": n.runs,
                "metric": n.metric, "by_kills": n.by_kills, "kept": n.kept, "best": n.best, "multishot": n.multishot,
            })
        })
        .collect();
    let mut out = json!({
        "ok": true,
        "phase": phase,
        "elapsed_s": elapsed_s,
        "round": state.round.load(Ordering::Relaxed),
        "rounds": state.rounds.load(Ordering::Relaxed),
        "round_jobs": state.round_jobs.load(Ordering::Relaxed),
        "round_runs": state.round_runs.load(Ordering::Relaxed),
        "sims_done": state.sims_done.load(Ordering::Relaxed),
        "sims_planned": state.sims_planned.load(Ordering::Relaxed),
        "enumerated": state.enumerated.load(Ordering::Relaxed),
        "notes": notes,
    });
    if let Some((cands, jobs)) = counts {
        out["candidates"] = json!(cands);
        out["jobs"] = json!(jobs);
    }
    out
}

#[cfg(test)]
mod quick_descent_tests {
    use super::*;

    /// THE QUICK DESCENT, GRADED: the planned optimizer, through the request
    /// path the page uses, against an exhausted scope. Boar Prime, nine cards,
    /// two arcanes and eight evolution sets — a start fills under the first
    /// set and arcane, so only the SWEEP can reach the answer; with it
    /// disabled this fails, where a mods-only scope passes on the fill alone.
    /// The list has ten distinct builds and omits none measurably better than
    /// its weakest row; statistically tied boundary rows may differ by seed.
    #[test]
    fn the_quick_descent_lands_in_the_answer_set() {
        let ids = ["primed_point_blank", "hells_chamber", "primed_ravage", "blunderbuss",
            "chilling_grasp", "incendiary_coat", "contagious_spread", "frigid_blast", "charged_shell"];
        let req = json!({
            "weapon": "boar_prime",
            "mods": ids.iter().map(|id| (id.to_string(), json!("search"))).collect::<serde_json::Map<_, _>>(),
            "arcanes": { "primary_merciless": "search", "primary_dexterity": "search" },
            "evolutions": {
                "1": ["boar_prime_evo1_incarnon_form"],
                "2": ["boar_prime_fortress_salvo", "boar_prime_reified_bane"],
                "3": ["boar_prime_mercenary_chamber", "boar_prime_practiced_grip"],
                "4": ["boar_prime_critical_parallel", "boar_prime_elemental_balance"],
            },
            "build_size": 8, "build_min": 8,
            "enemy": "thrax_centurion", "level": 9999, "steel_path": true,
            "duration": 30.0, "runs": 40, "finalists": 10,
            "strategy": "quick",
        });
        let out = grade_optimize(&req, 40, 20_000, 0);
        assert_eq!(out["ok"], json!(true), "{out}");
        let s = &out["search"];
        assert_eq!(s["strategy"], json!("descent"), "{s}");
        assert_eq!(s["unmatched"], json!(0), "a quick answer the exhaustive walk does not contain: {s}");
        assert_eq!(
            s["within_noise"],
            json!(true),
            "rank {} (regret {}) — outside the reference's answer set of {}",
            s["rank"],
            s["regret"],
            out["reference"]["answer_set"]
        );
        assert_eq!(s["top_within_noise"], json!(true), "the top ten omit a measurably better build or contain twins: {s}");
    }
}

#[cfg(test)]
mod exilus_slot_tests {
    use super::*;

    /// A WEAPON WITH NO EXILUS SLOT IS NEVER SEARCHED ONE: the quick calc's
    /// whole scope leaves it empty, and a scope naming an exilus card is refused.
    #[test]
    fn an_arch_gun_or_a_companion_weapon_is_searched_without_an_exilus() {
        let scope = |weapon: &str| quick::whole_scope(&json!({ "weapon": weapon, "strategy": "quick" })).unwrap();
        assert!(scope("braton_prime")["exilus"].as_object().unwrap().len() > 1, "a rifle's exilus is searched");
        for (weapon, a_mod) in [("artax", "serration"), ("fluctus", "rubedo_lined_barrel")] {
            assert_eq!(scope(weapon)["exilus"], json!({ "none": "fixed" }), "{weapon}");
            let err = parse_optimize(&json!({
                "weapon": weapon, "build_size": 1,
                "mods": { a_mod: "search" }, "exilus": { "aerial_ace": "search" },
            }))
            .err()
            .expect("an exilus card is refused");
            assert!(err.to_string().contains("no exilus slot"), "{weapon}: {err}");
        }
    }
}

#[cfg(test)]
mod descent_start_tests {
    use super::*;

    fn plan(starts: Value) -> Result<OptimizePlan, Value> {
        parse_optimize(&json!({
            "weapon": "larkspur_prime",
            "build_size": 2,
            "mods": { "rubedo_lined_barrel": "search", "critical_focus": "search" },
            "arcanes": { "primary_merciless": "search", "primary_deadhead": "search" },
            "strategy": "descent",
            "starts": starts,
        }))
    }

    /// Both spellings resolve: a bare list is a start with no pins; an object
    /// names its locks and its arcane, matched to the scope's arcane set.
    #[test]
    fn a_start_resolves_its_cards_and_its_arcane() {
        let p = plan(json!([
            ["rubedo_lined_barrel"],
            { "mods": ["critical_focus"], "locked": ["critical_focus"],
              "arcane": "primary_deadhead", "lock_arcane": true },
        ]))
        .expect("a plan");
        let ix = |id: &str| p.pool.iter().position(|m| m.id == id).expect("in scope");
        assert_eq!(p.starts[0].mods, vec![ix("rubedo_lined_barrel")]);
        assert!(p.starts[0].locked.is_empty() && p.starts[0].arcane.is_none());
        let s = &p.starts[1];
        assert_eq!(s.locked, vec![ix("critical_focus")]);
        let arcane = s.arcane.expect("an arcane");
        assert!(p.arcane_sets[arcane].iter().any(|a| a == "primary_deadhead"));
        assert!(s.lock_arcane);
    }

    /// A pin the scope cannot honour is refused, not dropped.
    #[test]
    fn a_start_naming_something_outside_the_scope_is_refused() {
        for starts in [json!([{ "mods": ["serration"] }]), json!([{ "arcane": "primary_crux" }])] {
            let err = plan(starts).err().expect("refused");
            let msg = err["error"].as_str().unwrap_or("");
            assert!(msg.starts_with("start:"), "refused for another reason: {msg}");
        }
    }
}

#[cfg(test)]
mod optimizer_arcane_tests {
    use super::*;

    fn sets(arcanes: Value) -> Vec<Vec<String>> {
        let plan = parse_optimize(&json!({
            "weapon": "larkspur_prime",
            "size": 1,
            "mods": { "rubedo_lined_barrel": "search" },
            "arcanes": arcanes,
        }))
        .expect("a plan");
        plan.arcane_sets
    }

    /// A slot with candidates is never left EMPTY.
    ///
    /// An arcane slot costs nothing — no capacity, no Forma — so empty can
    /// never beat filled, and marking a candidate IS the statement that the
    /// slot should be filled. An implicit "none" on every slot turns 3 marked
    /// primaries and 4 marked secondaries into 4 x 5 = 20 sets, eight of them
    /// with a hole that can only ever tie the same build with the arcane in
    /// it.
    #[test]
    fn a_slot_with_candidates_is_never_left_empty() {
        let s = sets(json!({
            "primary_deadhead": "search",
            "primary_merciless": "search",
            "primary_crux": "search",
            "secondary_deadhead": "search",
            "secondary_merciless": "search",
            "secondary_fortifier": "search",
            "secondary_shiver": "search",
        }));
        assert_eq!(s.len(), 12, "3 primaries x 4 secondaries, and nothing else");
        assert!(
            !s.iter().any(|set| set.iter().any(|id| id == "none")),
            "no set may leave a marked slot empty: {s:?}"
        );

        // A slot with NOTHING marked is still empty — that is what an empty
        // slot IS, and it is the only way "none" survives.
        let s = sets(json!({ "primary_deadhead": "search" }));
        assert_eq!(s, vec![vec!["primary_deadhead".to_string(), "none".to_string()]]);
        let s = sets(json!({}));
        assert_eq!(s, vec![vec!["none".to_string(), "none".to_string()]]);
    }
}

#[cfg(test)]
mod optimizer_evolution_tests {
    use super::*;

    fn sets(evolutions: Value) -> Vec<Vec<String>> {
        parse_optimize(&json!({
            "weapon": "torid",
            "size": 1,
            "mods": { "serration": "search" },
            "evolutions": evolutions,
        }))
        .expect("a plan")
        .evo_sets
    }

    /// EVERY SEARCHED SET INSTALLS EVERY TIER: a tier with no marks holds its
    /// default, the same set `chosen_evolutions` gives the replay.
    #[test]
    fn every_searched_set_installs_every_tier() {
        let defaults = wfsim_engine::data::evolutions::complete::<&str>("torid", &[]);
        assert_eq!(sets(json!({})), vec![defaults]);
        // Every option of a tier excluded is refused, never filled behind the
        // reader's back with the option they excluded.
        for gone in [json!({ "2": [] }), json!({ "2": ["none"] })] {
            let r = parse_optimize(&json!({
                "weapon": "torid", "size": 1, "mods": { "serration": "search" }, "evolutions": gone,
            }));
            let err = r.err().map(|e| e.to_string()).unwrap_or_default();
            assert!(err.contains("tier 2") && err.contains("excluded"), "{gone}: {err}");
        }

        let two = sets(json!({ "2": ["torid_final_fusillade", "torid_survivors_edge"] }));
        assert_eq!(two.len(), 2, "{two:?}");
        assert!(two.iter().all(|s| s.len() == 4 && s[0] == "torid_evo1_incarnon_form"), "{two:?}");
    }

    /// An equipped stance is fixed in its own slot; an empty one stays empty.
    #[test]
    fn a_melee_search_is_handed_the_stance_and_it_costs_no_main_slot() {
        let base = json!({
            "weapon": "praedos",
            "mods": { "primed_pressure_point": "fixed" },
            "modes": { "heavy": "fixed" },
            "build_size": 8,
        });
        // The bare combo has its own package timeline and needs no stance.
        let mut combo = base.clone();
        combo["modes"] = json!({ "base": "fixed" });
        let p = super::parse_optimize(&combo).expect("a package-timed bare combo runs");
        assert!(!p.constraints.require.iter().any(|m| m == "sovereign_outcast"));
        let bare = super::parse_optimize(&base).expect("a heavy attack needs no stance");
        assert!(!bare.constraints.require.iter().any(|m| m == "sovereign_outcast"));
        assert_eq!(bare.build_size, 8);
        assert_eq!(bare.cap, 60);

        let mut with = base.clone();
        with["stance"] = json!("sovereign_outcast");
        let p = super::parse_optimize(&with).expect("with a stance");
        assert_eq!(p.stances.len(), 1);
        assert_eq!(p.pool[p.stances[0].unwrap()].id, "sovereign_outcast");
        assert_eq!(p.build_size, 8, "the stance's slot is its own");
        // …AND IT HANDS CAPACITY BACK rather than taking it. Naramon on a slot
        // of another colour is 80% of the listed drain, rounded down: 4.
        assert_eq!(p.cap, 64);

        // A CARD THAT IS NOT A STANCE IS NOT ONE, said rather than accepted:
        // pinning an ordinary mod here would give it a ninth slot for free.
        let mut wrong = base.clone();
        wrong["stance"] = json!("primed_fury");
        assert!(super::parse_optimize(&wrong).is_err());
    }
}

/// INSTALLING THE INCARNON FORM TAKES THE CANNONADE OFF THE WEAPON.
///
/// "Weapons with an Incarnon mode must have Semi-Auto trigger type for both
/// firing modes in order to equip this mod" (wiki, Semi-Pistol_Cannonade), and
/// Dual Toxocyst transforms into a full-auto one. So the pool is a question
/// about the BUILD: with tier 1 unpicked the weapon is still pure semi-auto and
/// the mod fits; with it picked the weapon has two firing modes and it does not.
///
/// Both modules are pinned here, and that is the point — the optimizer obeys
/// the simulator's rule by CALLING it (`pool_for_build`), so the two cannot
/// answer differently about the same build.
#[cfg(test)]
mod equip_rule_tests {
    use super::*;
    use crate::meta::meta_json;
    
    use crate::simulate::simulate_json;

    const EVO1: &str = "dual_toxocyst_evo1_incarnon_form";
    const CANNON: &str = "semi_pistol_cannonade";

    fn sim(form: &str, evos: Value) -> Value {
        simulate_json(&json!({
            "weapon": "dual_toxocyst", "form": form, "mods": [CANNON], "arcane": "none",
            "evolutions": evos,
            "enemy": "thrax_centurion", "duration": 10.0, "runs": 2,
            "headshot_pct": 100.0, "seed": 7,
        }))
    }

    #[test]
    fn the_simulator_refuses_a_cannonade_beside_an_unlocked_incarnon_form() {
        // Every tier is installed, so the weapon has its full-auto firing mode
        // whichever form is fired — the mod is refused in all of them.
        for form in ["base", "incarnon", "incarnon_cycle"] {
            let bad = sim(form, json!([]));
            assert_eq!(bad["ok"], json!(false), "form {form}: {bad}");
            let msg = bad["error"].as_str().unwrap_or_default();
            assert!(msg.contains("firing mode"), "the error says WHY: {msg}");
        }
        // The rule is the pool's, asked of the evolutions: without tier 1
        // (only the Shapley analysis can ask for that) it is an ordinary build.
        let ok = simulate_json(&json!({
            "weapon": "dual_toxocyst", "form": "base", "mods": [CANNON], "arcane": "none",
            "evolutions": [], "evolutions_as_given": true,
            "enemy": "thrax_centurion", "duration": 10.0, "runs": 2,
            "headshot_pct": 100.0, "seed": 7,
        }));
        assert_eq!(ok["ok"], json!(true), "{ok}");
        assert_eq!(sim("base", json!([EVO1]))["ok"], json!(false));
    }

    /// Evolutions are a search DIMENSION, so what a set can wear is decided per
    /// candidate: narrowing the pool to what every set can wear would throw
    /// away the builds a mod is FOR, and leaving it alone would crown one the
    /// game refuses.
    #[test]
    fn the_optimizer_forbids_the_pair_and_not_the_mod() {
        let plan = |evolutions: Value| {
            parse_optimize(&json!({
                "weapon": "dual_toxocyst",
                "build_size": 1,
                "mods": { CANNON: "search", "hornet_strike": "search" },
                "evolutions": evolutions,
            }))
            .expect("a plan")
        };
        let forbids = |p: &OptimizePlan, m: &str| -> Vec<bool> {
            let i = p.pool.iter().position(|x| x.id == m).expect("in scope");
            p.variant_forbids.iter().map(|f| f[i]).collect()
        };

        // Every set installs the form, so the Cannonade is out of all of them —
        // and `hornet_strike` is out of none, because this rule excludes one
        // mod and does not narrow the pool.
        let inc = plan(json!({ "2": ["dual_toxocyst_fevered_frenzy", "dual_toxocyst_carnage_reign"] }));
        assert_eq!(inc.evo_sets.len(), 2);
        assert!(inc.evo_sets.iter().all(|s| s.iter().any(|e| e == EVO1)));
        assert!(forbids(&inc, CANNON).iter().all(|&f| f), "the pair is illegal");
        assert!(forbids(&inc, "hornet_strike").iter().all(|&f| !f), "the pool is not");
    }

    /// EVERY SLOT AXIS SAYS HOW MANY OF ITS SLOTS TO FILL, and the empty
    /// choice is an option marked like any other.
    ///
    /// A single-slot axis has three answers and every one of them is now
    /// reachable — 0–0 (search it unfilled, candidates kept for later), 0–1
    /// (both), 1–1 (always filled, the derived answer and the old one). An
    /// evolution tier is not one of them: it is never empty.
    ///
    /// THE DERIVED ANSWER IS UNTOUCHED, which is the half that must not
    /// regress: marking candidates and saying nothing else still means 1–1, so
    /// no existing scope grows. `an_arcane_seat_marked_none_is_not_a_default`
    /// is that assertion, and it is the 2026-08-01 decision restated.
    #[test]
    fn a_slot_axis_can_be_asked_to_search_itself_empty() {
        // The Laetum: one arcane seat, five evolution tiers.
        let plan = |arcanes: Value, evolutions: Value| {
            parse_optimize(&json!({
                "weapon": "laetum",
                "build_size": 1,
                "mods": { "hornet_strike": "search" },
                "arcanes": arcanes,
                "evolutions": evolutions,
            }))
            .expect("a plan")
        };
        let seat = |p: &OptimizePlan| -> Vec<String> {
            p.arcane_sets.iter().map(|s| s[0].clone()).collect()
        };

        // 1–1, the derived answer: a marked seat is a filled seat.
        let filled = plan(json!({ "secondary_deadhead": "search" }), json!({}));
        assert_eq!(seat(&filled), vec!["secondary_deadhead"]);

        // 0–1: the empty choice asked for by name, beside the candidate.
        let both = plan(
            json!({ "secondary_deadhead": "search", "none:secondary": "search" }),
            json!({}),
        );
        let mut got = seat(&both);
        got.sort();
        assert_eq!(got, vec!["none", "secondary_deadhead"]);

        // 0–0: pinned empty. The candidate stays marked and is not searched —
        // widening the range back must not cost the reader their marks.
        let unworn = plan(
            json!({ "secondary_deadhead": "search", "none:secondary": "fixed" }),
            json!({}),
        );
        assert_eq!(seat(&unworn), vec!["none"]);

    }

    /// THE EMPTY MARK NAMES ITS SEAT, and this is the case that forces it.
    ///
    /// An Arch-Gun holds TWO arcanes — "Archguns possess two Arcane Enhancement
    /// slots to equip one Primary Arcane and one Secondary Arcane" — and the
    /// marks are ONE FLAT MAP, so a bare `none` could not say which seat a
    /// range was about. `none:<pool>` can, and widening one seat must leave the
    /// other exactly where it was.
    #[test]
    fn an_empty_arcane_mark_widens_only_the_seat_it_names() {
        let pools = wfsim_engine::data::weapons::arcane_pools("mausolon");
        assert_eq!(pools, vec!["primary", "secondary"], "an Arch-Gun seats two");
        let plan = parse_optimize(&json!({
            "weapon": "mausolon",
            "build_size": 1,
            "mods": {},
            "build_min": 0,
            "arcanes": {
                "primary_merciless": "search",
                "secondary_merciless": "search",
                "none:primary": "search",
            },
        }))
        .expect("a plan");
        // `arcane_sets[i]` is one entry per seat, in pool order.
        let primary: Vec<&str> = plan.arcane_sets.iter().map(|s| s[0].as_str()).collect();
        let secondary: Vec<&str> = plan.arcane_sets.iter().map(|s| s[1].as_str()).collect();
        assert!(primary.contains(&"none"), "the seat that was widened: {primary:?}");
        assert!(
            !secondary.contains(&"none"),
            "…and the one that was not: {secondary:?}"
        );
        // Two options on one seat and one on the other is two pairs, which is
        // also what the page's candidate count has to come to.
        assert_eq!(plan.arcane_sets.len(), 2);
    }

    /// …AND IT IS NEVER ADDED BY ITSELF. The 2026-08-01 decision, restated as
    /// an assertion: an arcane seat costs no capacity and no Forma, so an empty
    /// one can only ever tie the same build with the arcane in it. Marking a
    /// candidate is the statement that the seat should be filled, and widening
    /// to 0–1 has to be asked for.
    #[test]
    fn an_arcane_seat_marked_none_is_not_a_default() {
        let plan = parse_optimize(&json!({
            "weapon": "laetum",
            "build_size": 1,
            "mods": { "hornet_strike": "search" },
            "arcanes": { "secondary_deadhead": "search", "secondary_merciless": "search" },
        }))
        .expect("a plan");
        let seats: Vec<String> = plan.arcane_sets.iter().map(|s| s[0].clone()).collect();
        assert!(!seats.iter().any(|s| s == "none"), "{seats:?}");
        assert_eq!(seats.len(), 2, "two candidates, no hole beside them");
    }

    /// AN EMPTY SCOPE IS THE BARE WEAPON, and it is a legal search.
    ///
    /// Every other axis reads "nothing marked" as the EMPTY option — an
    /// unmarked exilus slot stays empty, an unmarked arcane seat searches no
    /// arcane — and the mods axis alone answered it with "no legal builds in
    /// this scope", because `build_min` was clamped to 1.
    ///
    /// The other half is the one that must not regress: 0 is now the DEFAULT,
    /// so this also asserts that the derived floor still wins the moment
    /// anything is marked. Without that, pooling would stop meaning "use these"
    /// and every search would gain a candidate nobody asked for.
    #[test]
    fn an_empty_scope_searches_the_bare_weapon() {
        let plan = |mods: Value, min: Value| {
            let mut req = json!({ "weapon": "braton_prime", "build_size": 8, "mods": mods });
            if !min.is_null() {
                req["build_min"] = min;
            }
            parse_optimize(&req)
        };
        // Nothing marked, no `build_min` at all: the request an untouched
        // optimizer tab sends, and it is a legal scope.
        let bare = plan(json!({}), Value::Null).expect("an empty scope is a scope");
        assert_eq!(bare.min_slots, 0, "no floor of anyone's");
        // …and it is genuinely ONE candidate rather than none.
        let space = wfsim_optimizer::space::SubsetSpace::new(&[], &[], &[], bare.min_slots, 8);
        assert_eq!(space.len(), 1, "the bare weapon");

        // THE DERIVED FLOOR STILL WINS. One required and one pooled means every
        // candidate carries both, so the floor is 2 however low the box is set.
        let marked = plan(
            json!({ "serration": "fixed", "split_chamber": "search" }),
            json!(0),
        )
        .expect("a plan");
        assert_eq!(marked.min_slots, 2, "1 required + at least 1 pooled");

        // …and a floor ABOVE the derived one is still the reader's to raise.
        let full = plan(json!({ "serration": "search" }), json!(8)).expect("a plan");
        assert_eq!(full.min_slots, 8, "exactly 8 mods");
    }

    /// A CEILING OF 0 IS "SEARCH IT EMPTY, AND KEEP THE MARKS" — the same thing
    /// 0–0 means on every other axis.
    ///
    /// It has to outrank the DERIVED floor, which is the sharp part: the marks
    /// say "use these" and a 0 ceiling says "not this time", and without a rule
    /// the two contradict — `SubsetSpace::new(1, 0)` enumerates nothing, so a
    /// legal request would come back as "no legal builds in this scope".
    #[test]
    fn a_ceiling_of_zero_searches_the_bare_weapon_with_the_marks_kept() {
        let plan = parse_optimize(&json!({
            "weapon": "braton_prime",
            "build_size": 0,
            "mods": { "serration": "search", "split_chamber": "search" },
        }))
        .expect("0 mods per build is a legal scope");
        assert_eq!(plan.min_slots, 0, "the ceiling outranks the derived floor");
        assert_eq!(plan.build_size, 0);
        // THE MARKS ARE KEPT — raising the ceiling back must cost nothing, so
        // they are still in the pool the search would draw from.
        let ids: Vec<&str> = plan.pool.iter().map(|m| m.id).collect();
        assert!(ids.contains(&"serration") && ids.contains(&"split_chamber"), "{ids:?}");
        // …and it really is one candidate rather than none.
        let space =
            wfsim_optimizer::space::SubsetSpace::new(&[], &[], &[], plan.min_slots, plan.build_size);
        assert_eq!(space.len(), 1, "the bare weapon");
    }

    /// A mod the scope REQUIRES and no variant can equip is a contradiction: the
    /// search cannot answer it by choosing differently, so it is refused up
    /// front rather than answered with an empty leaderboard.
    #[test]
    fn a_required_mod_no_variant_can_wear_is_refused() {
        let r = parse_optimize(&json!({
            "weapon": "dual_toxocyst",
            "build_size": 2,
            "mods": { CANNON: "fixed", "hornet_strike": "search" },
            "evolutions": { "1": [EVO1] },
        }));
        let e = match r {
            Err(e) => e,
            Ok(_) => panic!("a required mod no variant can wear is a contradiction"),
        };
        let msg = e["error"].as_str().unwrap_or_default();
        assert!(msg.contains("firing mode"), "{msg}");
    }

    /// The client is told the CONSEQUENCE, not the rule — the last time it
    /// re-derived a pool rule in JS the copy went stale within the week.
    #[test]
    fn meta_states_what_each_evolution_costs() {
        let meta = meta_json();
        let w = meta["weapons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == json!("dual_toxocyst"))
            .expect("dual toxocyst");
        assert_eq!(w["evo_forbids"][EVO1], json!([CANNON]));
        // A stat evolution costs nothing, and says so by being absent.
        assert!(w["evo_forbids"]["dual_toxocyst_carnage_reign"].is_null());
        // The form the cost belongs to is flagged, so the Form control can grey
        // it out instead of letting the run be refused after the fact.
        let forms = w["forms"].as_array().unwrap();
        assert_eq!(forms.iter().filter(|f| f["gauge_switched"] == json!(true)).count(), 1);
    }

    /// A TRAIT THAT BELONGS TO A FORM renders on that form's panel section.
    ///
    /// Phenmor's Incarnon fire rate spools down to 60% and is declared on
    /// `phenmor_incarnon`; `/api/panel` surfaces it in `Incarnon Form.traits`
    /// while leaving `Base Form.traits` clear of it.
    #[test]
    fn a_forms_trait_reaches_its_panel_section() {
        let panel = crate::panel::panel_json(&json!({
            "weapon": "phenmor",
            "mods": [],
            "evolutions": ["phenmor_evo1_incarnon_form"],
            "evolutions_as_given": true,
        }));
        let forms = panel["forms"].as_array().expect("forms");
        let base_form = forms.iter().find(|f| f["label"] == json!("Base Form")).expect("base");
        assert!(
            !base_form["traits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["key"] == json!("fire_rate_decay")),
            "{base_form:?}"
        );
        let inc_form = forms.iter().find(|f| f["label"] == json!("Incarnon Form")).expect("incarnon");
        assert!(
            inc_form["traits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["key"] == json!("fire_rate_decay") && t["final"].as_str().unwrap_or("").contains("100% → 60%")),
            "{inc_form:?}"
        );
    }
}

/// A CANDIDATE'S LOCK IS NOT A FACT ABOUT THE OTHER CANDIDATES.
///
/// `fetchAllBuffs` asks "what buffs could this weapon ever produce" by marking
/// the whole pool `search`. Under the old rule the enumeration then applied
/// every marked mod's `disables:` at once — a build of eighty mods, which
/// nobody assembles — so Primary Acuity's `disables: [multishot]` deleted
/// Galvanized Chamber's on-kill multishot from the list of every rifle whose
/// pool contains Acuity. The simulator showed that buff and the optimizer's
/// read-only copy of the same fight did not; `check_preset_independence` had
/// been failing on it.
///
/// Only a REQUIRED mod is in every build, so only a required mod may lock.
#[cfg(test)]
mod scope_lock_tests {
    use super::*;

    fn buff_ids(mods: Value) -> Vec<String> {
        let out = opt_buffs_json(&json!({ "weapon": "torid", "mods": mods }));
        out["buffs"]
            .as_array()
            .expect("buffs")
            .iter()
            .map(|b| b["id"].as_str().unwrap_or("").to_string())
            .collect()
    }

    #[test]
    fn a_searched_mod_does_not_lock_another_mods_buff() {
        let alone = buff_ids(json!({ "galvanized_chamber": "search" }));
        assert!(alone.iter().any(|i| i == "on_kill_multishot"), "{alone:?}");
        // Acuity disables multishot, but as a CANDIDATE it is only in the
        // builds that take it — and those are not the builds this card is for.
        let with = buff_ids(json!({ "galvanized_chamber": "search", "primary_acuity": "search" }));
        assert!(
            with.iter().any(|i| i == "on_kill_multishot"),
            "a candidate's lock deleted another candidate's buff: {with:?}"
        );
    }

    #[test]
    fn a_required_mod_still_locks() {
        // Required means every searched build carries it, so the buff genuinely
        // cannot arm and the card would be a lie.
        let with = buff_ids(json!({ "galvanized_chamber": "search", "primary_acuity": "fixed" }));
        assert!(
            !with.iter().any(|i| i == "on_kill_multishot"),
            "a required lock must still suppress: {with:?}"
        );
    }
}

#[cfg(test)]
mod lower_ranks {
    use super::*;
    use crate::panel::panel_json;

    /// Every source value a panel states for `key`, wherever the panel puts it.
    fn finals(v: &Value, key: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                if o.get("key").and_then(Value::as_str) == Some(key) {
                    let sources = o.get("sources").and_then(Value::as_array).into_iter().flatten();
                    out.extend(sources.filter_map(|x| x["value"].as_str().map(String::from)));
                }
                o.values().for_each(|x| finals(x, key, out));
            }
            Value::Array(a) => a.iter().for_each(|x| finals(x, key, out)),
            _ => {}
        }
    }

    /// A BUILD NAMING A LOWER RANK IS FOUGHT AT IT: Hunter Track is +15% at
    /// rank 0 and +90% at rank 5.
    #[test]
    fn a_ranked_id_reaches_the_resolved_stats() {
        let duration = |id: &str| {
            let mut out = Vec::new();
            let panel = panel_json(&json!({ "weapon": "grakata", "mods": [id] }));
            finals(&panel, "status_duration", &mut out);
            out
        };
        assert_eq!(duration("hunter_track"), vec!["+90%"]);
        assert_eq!(duration("hunter_track@0"), vec!["+15%"]);
        let refused = panel_json(&json!({ "weapon": "grakata", "mods": ["hunter_track@9"] }));
        assert!(refused["error"].as_str().is_some_and(|e| e.contains("rank 9")), "{refused}");
    }

    /// A SCOPE NAMING THREE RANKS OF ONE CARD searches each, and never two of
    /// them in one build: the variants share the card's family.
    #[test]
    fn a_scope_searches_each_rank_and_never_two_at_once() {
        let plan = parse_optimize(&json!({
            "weapon": "burston_prime",
            "build_size": 2,
            "mods": { "hunter_track": "search", "hunter_track@0": "search", "hunter_track@2": "search" },
        }))
        .expect("a plan");
        let fams: Vec<Option<&str>> = plan.pool.iter().map(|m| m.family).collect();
        assert_eq!(plan.pool.len(), 3);
        assert!(fams.iter().all(|f| *f == Some("hunter_track")), "{fams:?}");
    }

    /// AN ARCANE MARK MAY NAME A RANK; max rank is the bare id.
    #[test]
    fn an_arcane_mark_names_its_rank() {
        let id = wfsim_engine::data::arcanes::slot_pool("primary")
            .iter()
            .find(|a| a.max_rank > 1)
            .map(|a| a.id.clone())
            .expect("a ranked primary arcane");
        let max = arcane_at_rank("primary", &id).map(|x| x.1).expect("the bare id");
        assert_eq!(arcane_at_rank("primary", &format!("{id}@1")).map(|x| x.1), Some(1));
        assert!(arcane_at_rank("primary", &format!("{id}@{max}")).is_none());
    }
}

#[cfg(test)]
mod whole_scope_tests {
    use super::*;

    /// A QUICK REQUEST WITH NO SCOPE searches every card and answers with the
    /// N rows it asked for, from ONE start: either fill order's answer names
    /// that start, and every other row names the answer it is nearest to.
    #[test]
    fn a_quick_request_answers_with_the_n_it_asked_for() {
        let blank = json!({ "slots": [], "evolutions": [], "arcane": [], "fixed": [] });
        let req = json!({
            "weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 5.0, "runs": 4, "final_runs": 4, "finalists": 4,
            "candidate_runs": 1, "strategy": "quick", "starts": [blank],
        });
        let plan = parse_optimize(&req).expect("plan");
        let t = std::time::Instant::now();
        let out = run_optimize(plan, &FunnelState::default(), |_, _| {}, None);
        eprintln!("{:?} {}", t.elapsed(), out["results"][0]);
        assert_eq!(out["ok"], json!(true), "{out}");
        let rows = out["results"].as_array().unwrap();
        assert_eq!(rows.len(), 4, "{out}");
        let answers: Vec<&Value> = rows.iter().filter(|r| r.get("from_starts").is_some()).collect();
        assert!((1..=2).contains(&answers.len()), "one start has at most two fill orders: {out}");
        assert_eq!(out["starts"], json!(1), "fill orders are not additional starts: {out}");
        for answer in answers {
            let starts = answer["from_starts"].as_array().unwrap();
            assert_eq!(starts.len(), 1, "each answer names the single input start: {answer}");
            assert_eq!(starts[0]["start"], json!(0), "{answer}");
        }
        for r in rows.iter().filter(|r| r.get("from_starts").is_none()) {
            assert_eq!(r["near"]["starts"], json!([0]), "a runner-up names the answer it is near: {r}");
            assert!(!r["near"]["changes"].as_array().unwrap().is_empty(), "{r}");
        }
        assert!(rows.iter().all(|r| r["mods"].as_array().map(Vec::len) == Some(8)), "every row is a whole build: {out}");
    }
    /// THE FLEET IS ONE SEARCH. A leader that pauses its starts and hands each
    /// batch to three workers lands on exactly the answers one process reaches
    /// alone: the same builds, from the same starts, in the same number of
    /// changes — every build is scored on the same paired stream wherever it runs.
    #[test]
    fn a_descent_split_across_workers_lands_where_one_worker_does() {
        descent_split_across_workers(1, false);
    }

    #[test]
    fn a_descent_split_across_workers_lands_where_one_worker_does_with_step_screen() {
        descent_split_across_workers(10, false);
    }

    #[test]
    #[ignore = "full catalog coverage: scheduled or explicit deep CI"]
    fn full_catalog_descent_matches_workers() {
        descent_split_across_workers(1, true);
    }

    #[test]
    #[ignore = "full catalog coverage: scheduled or explicit deep CI"]
    fn full_catalog_screened_descent_matches_workers() {
        descent_split_across_workers(10, true);
    }

    fn bounded_fleet_scope(req: &mut Value) {
        let ids = ["serration", "split_chamber", "point_strike", "vital_sense",
            "hellfire", "infected_clip", "stormbringer", "cryo_rounds",
            "speed_trigger", "fast_hands", "rifle_aptitude", "piercing_hit"];
        req["mods"] = ids.into_iter().map(|id| (id.to_string(), json!("search"))).collect();
        req["arcanes"] = json!({ "none": "fixed" });
    }

    fn descent_split_across_workers(candidate_runs: u32, full_catalog: bool) {
        let start = |slots: Value, fixed: Value| json!({ "slots": slots, "evolutions": [], "arcane": [], "fixed": fixed });
        // Three elements pinned: several element orders, so a worker's choice
        // of order is part of what has to reach the leader intact.
        let three = json!([{ "kind": "mods", "idx": 0 }, { "kind": "mods", "idx": 1 }, { "kind": "mods", "idx": 2 }]);
        // At ten runs a candidate the step screen is on, and its short
        // measurements travel the fleet as `{build, runs}` items too.
        let mut req = json!({
            "weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 5.0, "runs": 4, "finalists": 2,
            "candidate_runs": candidate_runs, "strategy": "quick",
            "starts": [start(json!([]), json!([])), start(json!(["hellfire", "infected_clip", "stormbringer"]), three.clone())],
        });
        if !full_catalog { bounded_fleet_scope(&mut req); }
        let alone = run_optimize(parse_optimize(&req).unwrap(), &FunnelState::default(), |_, _| {}, None);
        let with = |fleet: Value| {
            let mut r = req.clone();
            r["quick_fleet"] = fleet;
            run_optimize(parse_optimize(&r).unwrap(), &FunnelState::default(), |_, _| {}, None)
        };
        let mut scores: Vec<Value> = Vec::new();
        let mut steps = 0;
        let mut saw_short = false;
        let mut saw_full = false;
        let mut saw_orders = false;
        let led = loop {
            let out = with(json!({ "lead": true, "fresh": steps == 0, "scores": scores }));
            let Some(pending) = out.get("pending").and_then(Value::as_array).cloned() else { break out };
            steps += 1;
            assert!(steps < 500, "the leader never settles");
            for item in &pending {
                let runs = item["runs"].as_u64().unwrap_or(u64::from(candidate_runs));
                saw_short |= runs < u64::from(candidate_runs);
                saw_full |= runs == u64::from(candidate_runs);
            }
            scores = pending
                .chunks(pending.len().div_ceil(3))
                .flat_map(|part| with(json!({ "score": part }))["scores"].as_array().cloned().unwrap_or_default())
                .collect();
            saw_orders |= scores.iter().any(|r| r["shards"].as_array().is_some_and(|a| a.len() > 1));
        };
        let rows = |v: &Value| -> Vec<Value> {
            v["results"].as_array().unwrap().iter().map(|r| json!([r["mods"], r["arcane"], r["evolutions"], r["from_starts"], r["near"]])).collect()
        };
        assert!(steps > 1, "the leader paused {steps} times");
        assert!(saw_full, "workers must score full candidates");
        assert_eq!(saw_short, candidate_runs >= 10, "the fixture must exercise the step screen");
        if candidate_runs >= 10 { assert!(saw_orders, "screen promotion must retain multiple element orders"); }
        assert_eq!(rows(&led), rows(&alone), "candidate_runs {candidate_runs}, after {steps} steps");
        assert_eq!(led["start_results"], alone["start_results"], "every retained start follows the same worker split");
    }

    /// THE WORK OF A SEARCH IS THE SEARCH'S, not the fleet's: however the
    /// scoring is split, the scorers' `work` plus the final round's sums to one
    /// number — what two volunteer computers must agree on to be credited
    /// (worker/appraise.js §"Volunteer work").
    #[test]
    fn a_search_costs_the_same_work_however_the_fleet_splits_it() {
        split_work(false);
    }

    #[test]
    #[ignore = "full catalog coverage: scheduled or explicit deep CI"]
    fn full_catalog_work_is_conserved() {
        split_work(true);
    }

    fn split_work(full_catalog: bool) {
        // Two starts, each seeded with an element, with the step screen on: the
        // descents meet the same cards in other slot orders, so one batch can
        // ask for one build twice, and only an item a key keeps slicing out of it.
        let start = |m: &str| json!({ "slots": [m], "evolutions": [], "arcane": [], "fixed": [{ "kind": "mods", "idx": 0 }] });
        let mut req = json!({
            "weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 2.0, "runs": 10, "finalists": 2,
            "candidate_runs": 10, "strategy": "quick", "starts": [start("hellfire"), start("infected_clip")],
        });
        if !full_catalog { bounded_fleet_scope(&mut req); }
        let with = |fleet: Value| {
            let mut r = req.clone();
            r["quick_fleet"] = fleet;
            run_optimize(parse_optimize(&r).unwrap(), &FunnelState::default(), |_, _| {}, None)
        };
        let total = |parts: usize| -> u64 {
            let (mut scores, mut work, mut steps): (Vec<Value>, u64, u32) = (Vec::new(), 0, 0);
            loop {
                let out = with(json!({ "lead": true, "fresh": steps == 0, "scores": scores }));
                let Some(pending) = out.get("pending").and_then(Value::as_array).cloned() else {
                    return work + out["final_work"].as_u64().unwrap();
                };
                steps += 1;
                assert!(steps < 500, "the leader never settles");
                let outs: Vec<Value> = pending.chunks(pending.len().div_ceil(parts)).map(|part| with(json!({ "score": part }))).collect();
                work += outs.iter().map(|o| o["work"].as_u64().unwrap()).sum::<u64>();
                scores = outs.iter().flat_map(|o| o["scores"].as_array().cloned().unwrap_or_default()).collect();
            }
        };
        let one = total(1);
        assert!(one > 0, "a search that fought costs work");
        for parts in [2, 3, 5] {
            assert_eq!(total(parts), one, "split {parts} ways");
        }
    }

    /// THE ROW IS THE SIMULATOR'S NUMBER: a row's `replay`, simulated, answers
    /// its kill progress to the last digit, at the fight's own runs, and the
    /// rows are ranked by it — with the step screen on.
    #[test]
    fn a_quick_row_is_the_simulators_own_number() {
        let blank = json!({ "slots": [], "evolutions": [], "arcane": [], "fixed": [] });
        let req = json!({
            "weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 5.0, "runs": 6, "final_runs": 40, "finalists": 3,
            "candidate_runs": 10, "strategy": "quick", "starts": [blank],
        });
        let out = run_optimize(parse_optimize(&req).unwrap(), &FunnelState::default(), |_, _| {}, None);
        assert_eq!(out["ok"], json!(true), "{out}");
        assert_eq!(out["final_runs"], json!(6), "a final_runs of its own is not obeyed: {out}");
        let rows = out["results"].as_array().unwrap();
        assert!(!rows.is_empty(), "{out}");
        for r in rows {
            assert_eq!(r["replay"]["runs"], json!(6), "{r}");
            let sim = crate::simulate::simulate_json(&r["replay"]);
            assert_eq!(sim["score"], r["kill_progress"], "rank {}: the simulator answers otherwise", r["rank"]);
            assert_eq!(sim["dps"], r["dps"], "rank {}", r["rank"]);
        }
        let kp: Vec<f64> = rows.iter().map(|r| r["kill_progress"].as_f64().unwrap()).collect();
        assert!(kp.windows(2).all(|w| w[0] >= w[1]), "ranked by the simulator's number: {kp:?}");
    }

    /// A LIMIT IS NEVER CROSSED: an excluded card, arcane or evolution is in no
    /// answer, an excluded RANK leaves the card's other ranks, a cap of seven
    /// fills seven slots, and an exilus left empty stays empty.
    #[test]
    fn a_limit_is_in_no_answer() {
        let blank = json!({ "slots": [], "evolutions": [], "arcane": [], "fixed": [] });
        let req = |limits: Value| json!({
            "weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
            "duration": 5.0, "runs": 4, "final_runs": 4, "finalists": 1,
            "candidate_runs": 1, "strategy": "quick", "starts": [blank.clone()], "limits": limits,
        });
        let run = |limits: Value| run_optimize(parse_optimize(&req(limits)).unwrap(), &FunnelState::default(), |_, _| {}, None);
        let free = run(json!({}));
        let row = |o: &Value| o["results"][0].clone();
        let (card, arcane, evo) = (
            row(&free)["mods"][0].as_str().unwrap().to_string(),
            row(&free)["arcane"][0].as_str().unwrap().to_string(),
            row(&free)["evolutions"][1].as_str().unwrap().to_string(),
        );
        let out = run(json!({
            "exclude": { "mods": [card], "arcanes": [arcane], "evolutions": [evo] },
            "mods": 7, "exilus": false,
        }));
        let r = row(&out);
        let mods: Vec<&str> = r["mods"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(!mods.contains(&card.as_str()), "{card} was excluded: {mods:?}");
        assert!(r["arcane"].as_array().unwrap().iter().all(|a| a != arcane.as_str()), "{arcane} was excluded: {r}");
        assert!(r["evolutions"].as_array().unwrap().iter().all(|e| e != evo.as_str()), "{evo} was excluded: {r}");
        assert_eq!(mods.len(), 7, "a cap of seven: {mods:?}");
        assert!(r["exilus"].is_null() || r["exilus"] == json!("none"), "the exilus was left empty: {}", r["exilus"]);
        let plan = parse_optimize(&req(json!({ "exclude": { "mods": ["hunter_track@2"] } }))).unwrap();
        let ids: Vec<&str> = plan.pool.iter().map(|m| m.id).collect();
        assert!(!ids.contains(&"hunter_track@2"), "the excluded rank is still in the pool");
        assert!(ids.contains(&"hunter_track@1") && ids.contains(&"hunter_track"), "the other ranks left with it");
    }
}
