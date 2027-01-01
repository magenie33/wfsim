// SPDX-License-Identifier: AGPL-3.0-or-later
//! `/api/simulate` — whole, in shards, and merged — and the request a board
//! row makes.

use serde_json::{json, Map, Value};
use std::sync::{Arc, RwLock};
use wfsim_engine::fight::{FightParams, RunSeries, Shard, Summary};
use wfsim_engine::build::loadout::{resolve_for, ResolvedPanel};
use wfsim_engine::model::{ModDef, WeaponBase};
use wfsim_engine::rules::capacity::PlannedMod;
use crate::buffs::{arcane_base, arcane_choices, arcane_fx_for_denied, filter_mod_pool_denied};
use crate::fight::{Fight, parse_fight};
use crate::registry::{WeaponInfo, base_for_denied, incarnon_id, innate_slots_for, mod_not_here, wspec};
use crate::request::{err_json, get_bool, r1, r3};
use crate::rivens::{named_pool_with_rivens, riven_stat_ids_ok};

#[cfg(test)]
mod prepared_tests;
#[cfg(test)]
mod melee_motion_tests;

// The replay follows a single run. Displacement is the straight line from
// the starting point, independent of the number of frames on the wire.
fn melee_motion(rep: &wfsim_engine::fight::Replay) -> Value {
    use wfsim_engine::rules::math::Portable;
    let poses = &rep.melee_poses;
    let (Some(start), Some(end)) = (poses.first(), poses.last()) else { return Value::Null; };
    let distance = |p: &[f64; 6]| (p[0] - p[4]).hypot_portable(p[1] - p[5]);
    json!({
        "initial_distance_m": r3(distance(start)),
        "final_distance_m": r3(distance(end)),
        "displacement_m": r3((end[0]-start[0]).hypot_portable(end[1]-start[1])),
        "first_hit_s": rep.first_primary_hit.map(r3),
        "poses": poses.iter().map(|pose| pose.map(r3)).collect::<Vec<_>>(),
    })
}

/// A rostered buff whose ceiling is a NUMBER, as the chart reads it: what one
/// stack is worth, where it stops, and the unit both are in. `null` for the
/// ordinary kind, where the stack count is the published fact and the chart is
/// a chart of stacks — see [`wfsim_engine::fight::StackValue`].
fn value_json(v: Option<wfsim_engine::fight::StackValue>) -> Value {
    match v {
        Some(v) => json!({ "per": v.per_stack, "max": v.max, "unit": v.unit }),
        None => Value::Null,
    }
}

// ---- THE REQUEST A BOARD ROW MAKES ----------------------------------------
//
// Here rather than in the scorer because there are two callers now: the one
// that MEASURES a build and the one that resolves a riven's numbers before the
// build is stored. A request built twice is two answers to what a fight IS, and
// the pair would drift a field at a time — the assembly went missing from one
// of them once already, and the number published was for a weapon nobody built.

/// The mod id a RIVEN takes in a simulate request. A record spells it `riven`
/// (the endpoint's ids are `[a-z0-9_]`); the request names an ITEM.
pub const RIVEN_ITEM: &str = "riven:board";

/// One riven, as the `rivens` array of a simulate request.
pub fn riven_request(spec: &wfsim_engine::build::rivens::RivenSpec) -> Value {
    let stat = |s: &wfsim_engine::build::rivens::RolledStat| json!({ "id": s.id, "roll": s.roll });
    json!([{
        "name": RIVEN_ITEM.trim_start_matches("riven:"),
        "spec": {
            "bonuses": spec.bonuses.iter().map(stat).collect::<Vec<_>>(),
            "malus": spec.malus.as_ref().map(stat),
            "rank": spec.rank,
            "polarity": "madurai",
        }
    }])
}

/// THE RULER'S TERMS PLUS THE ENTRANT, as the request the simulator answers.
///
/// **IT NAMES THE MODE, NEVER THE FORM THE MODE RESOLVES TO.** `form()` maps
/// every cycle onto the one policy word `gauge_cycle`, which does not say in
/// which half the gauge is filled — so a weapon with two cycles sent one
/// request for both and `parse_fight` fell back to the arsenal's own form.
///
/// Extracted so the assertion can be made on the REQUEST: a decision taken
/// inline in a scoring loop is one no test can reach.
pub fn simulate_request(
    scenario: &Value,
    v: &wfsim_engine::board::builds::ValidBuild,
    played: wfsim_engine::data::weapons::WeaponPlayMode,
) -> Value {
    let mut req = wfsim_engine::board::benchmarks::scenario_for(scenario, &v.weapon);
    let Some(o) = req.as_object_mut() else {
        return req;
    };
    o.insert("weapon".into(), json!(v.weapon));
    // THE RIVEN'S SLOT IS SPELLED DIFFERENTLY ON THE WIRE. A record carries the
    // bare `riven` because the endpoint's ids are `[a-z0-9_]`; a simulate
    // request names the riven ITEM, which is `riven:<name>`. The translation is
    // one line and lives here so neither protocol has to bend for the other.
    o.insert(
        "mods".into(),
        json!(v
            .mods
            .iter()
            .map(|m| if m == wfsim_engine::board::builds::RIVEN_SLOT {
                RIVEN_ITEM.to_string()
            } else {
                m.clone()
            })
            .chain(v.exilus.iter().cloned())
            .collect::<Vec<_>>()),
    );
    o.insert("evolutions".into(), json!(v.evolutions));
    o.insert("arcane".into(), json!(v.arcanes));
    // THE VALENCE, at the ruler's own terms: the element the entrant named, and
    // the roll's MAXIMUM whatever they said it was. Every player can fuse to
    // 60%, so ranking a lower roll would be ranking how many duplicates someone
    // farmed — the same reason every row here is scored at full Forma.
    if !v.valence.is_empty() {
        o.insert("valence_element".into(), json!(v.valence));
        let max = wfsim_engine::data::weapons::valence_of(&v.weapon).map_or(0.0, |s| s.max);
        o.insert("valence_bonus".into(), json!(max));
    }
    // THE PARTS. Without them the fight is fought with the chamber's DEFAULT
    // assembly, so a submitted grip is stored, validated and then silently not
    // used — the number published would be for a weapon nobody built.
    if let Some(a) = &v.assembly {
        o.insert("assembly".into(), a.parts());
    }
    o.insert("mode".into(), json!(played.id));
    // ONE SPELLING OF ONE FACT. `form` is what a request carries when it names
    // no mode, and a ruler that carried both would be two answers to one
    // question with the loser silent.
    o.remove("form");
    req
}

pub fn simulate_json(v: &Value) -> Value {
    simulate_json_reporting(v, &mut |_, _| {})
}

/// …TELLING A CALLER HOW FAR IT HAS GOT — `(done, total)` after every run.
///
/// A single-target fight is about a millisecond a run and nobody needs this. A
/// 361-body one is tens of milliseconds, so the rulers' 1000 runs is a minute
/// in the browser — and a button that says "Simulating…" for a minute reads as
/// a hang, which is what it was reported as.
///
/// THE ANSWER IS UNCHANGED. The callback observes and never steers.
pub fn simulate_json_reporting(v: &Value, on_run: &mut impl FnMut(u32, u32)) -> Value {
    simulate_from(v, Work::All, on_run)
}

/// ONE SHARD OF A SIMULATION — what a WORKER runs.
///
/// `from` is the index of the first run and `count` how many. Every run's dice
/// are a pure function of `(seed, index)`, so the shards of a range merge into
/// exactly what one call over the whole range produces
/// (`fight::tests::formation_and_spread::eight_shards_are_one_run`).
///
/// Returns the shard itself as JSON — small, because it carries sums rather
/// than runs — for `simulate_merged_json` to add up.
pub fn simulate_shard_json(
    v: &Value,
    from: u32,
    count: u32,
    on_run: &mut impl FnMut(u32, u32),
) -> Value {
    match PreparedSimulation::cached(v) {
        Ok(p) => p.progress_shard_json(from, count, on_run),
        Err(e) => e,
    }
}

/// …AND THE MERGE, which produces the ordinary simulate response.
///
/// The page fans the shards out and collects them; every field of the answer is
/// computed HERE, so there is one implementation of the arithmetic rather than
/// a Rust one and a JavaScript one that drift.
pub fn simulate_merged_json(v: &Value, shards: &[Value]) -> Value {
    match merge_shards(shards) {
        Ok(merged) => simulate_from(v, Work::Merged(Box::new(merged)), &mut |_, _| {}),
        Err(e) => e,
    }
}

fn merge_shards(shards: &[Value]) -> Result<wfsim_engine::fight::Shard, Value> {
    let mut merged = wfsim_engine::fight::Shard::default();
    for s in shards {
        match serde_json::from_value::<wfsim_engine::fight::Shard>(s.clone()) {
            Ok(part) => merged.merge(&part),
            Err(e) => return Err(err_json(format!("shard: {e}"))),
        }
    }
    Ok(merged)
}

/// Where the complete report gets its runs.
enum Work {
    /// The ordinary call: run every run here.
    All,
    /// Already run by a fleet; this call only finishes it.
    Merged(Box<wfsim_engine::fight::Shard>),
}

/// THE PART OF A FIGHT A BUILD'S MODS DO NOT MOVE — the parsed fight, the
/// weapon's mod pool, its arcane, the bases it fires and the rest of the
/// roster — prepared ONCE per request shape. `ready` is this and one
/// `params`; the optimizer keeps one per variant and arcane and asks `params`
/// of every candidate, so a search fights exactly the simulator's fight
/// without parsing it again per build.
pub(crate) struct Entrant {
    pub(crate) fight: Fight,
    terms: wfsim_engine::fight::EntrantTerms,
    pool: wfsim_engine::data::mods::NamedPool,
    arcane_fx: wfsim_engine::data::arcanes::ArcaneFx,
    /// The base fired; the one a cycle returns to; a melee Incarnon's
    /// un-armed self (the tiers that state the window left out).
    fire: WeaponBase,
    from: Option<WeaponBase>,
    unarmed: Option<WeaponBase>,
    /// The other mode a list that switches inside the fight goes to
    /// (`switch_mode,form=…`), resolved from the same build.
    toggle: Option<WeaponBase>,
    paired: Option<Box<FightParams>>,
    roster: Vec<FightParams>,
    pub(crate) seat_weapons: Vec<String>,
}

impl Entrant {
    /// `seat`: one seat of someone else's roster — no roster of its own, and
    /// its arcanes are not the report's to refuse.
    pub(crate) fn new(v: &Value, seat: bool) -> Result<Self, Value> {
        let mut actor = Self::actor(v, seat)?;
        if !seat {
            (actor.roster, actor.seat_weapons) = seats_beside(v, &actor.fight.arena, actor.fight.info)?;
        }
        Ok(*actor)
    }

    // Only the owner prepares a roster. A seat can carry a paired blade,
    // whose preparation needs neither the owner's nor the seat's scratch space.
    #[inline(never)]
    fn actor(v: &Value, seat: bool) -> Result<Box<Self>, Value> {
        let mut actor = Self::single(v, seat)?;
        actor.paired = Self::paired_melee(v, &actor.fight)?;
        Ok(actor)
    }

    #[inline(never)]
    fn single(v: &Value, seat: bool) -> Result<Box<Self>, Value> {
        // THE FIGHT, parsed by the ONE function that parses it.
        let fight = parse_fight(v)?;
        let info = fight.info;
        let evo_refs: Vec<&str> = fight.evos.iter().map(String::as_str).collect();
        riven_stat_ids_ok(v, info).map_err(err_json)?;
        // An arcane the weapon cannot seat is an ERROR, not a silent drop: the
        // sim is the one place a visitor is owed a reason.
        if !seat {
            for (pool, aid, _) in arcane_choices(v, info) {
                if wfsim_engine::data::arcanes::for_slot(&pool, &aid).is_none() {
                    return Err(err_json(match wfsim_engine::data::arcanes::slot_of(&aid) {
                        Some(s) => format!("{aid} is a {s} arcane — {} seats {}", info.name, info.arcane_pools.join(" + ")),
                        None => format!("unknown arcane id: {aid}"),
                    }));
                }
            }
        }
        // THE ARCANE IS RESOLVED BEFORE THE PARAMS, because params are built
        // with it rather than assigned it afterwards (`FightParams::for_entrant`).
        let denied = &fight.denied_buff_triggers;
        let arcane_fx = arcane_fx_for_denied(v, info, &arcane_base(info), fight.policy, denied);
        // A CYCLE fires the Incarnon form and returns to `cycle_from`; a single
        // form may state a melee Incarnon window, whose other half is this
        // weapon without the tiers that say so (`states_incarnon_window`).
        let (fire, from, unarmed) = match fight.cycle_from {
            Some(cf) => (
                base_for_denied(v, incarnon_id(info).unwrap_or(&info.id), &evo_refs, denied),
                Some(base_for_denied(v, cf, &evo_refs, denied)),
                None,
            ),
            None => (
                base_for_denied(v, fight.single_form, &evo_refs, denied),
                None,
                evo_refs
                    .iter()
                    .any(|e| wfsim_engine::data::evolutions::states_incarnon_window(e))
                    .then(|| base_for_denied(v, fight.single_form, &without_window(&evo_refs), denied)),
            ),
        };
        // A LIST THAT SWITCHES MODES names the form it goes to; that form is
        // built here from the same build, as a cycle's other half is.
        let toggle = fight.cycle_from.is_none().then(|| {
            fight.arena.apl.0.iter().find_map(|r| match &r.action {
                wfsim_engine::data::apl::Action::SwitchMode { form } => Some(form.clone()),
                _ => None,
            })
        }).flatten().and_then(|form| {
            wfsim_engine::data::weapons::forms_of(&info.id)
                .iter()
                .find(|f| f.kind.id() == form && f.weapon_id != fight.single_form)
                .map(|f| base_for_denied(v, f.weapon_id, &evo_refs, denied))
        });
        let mut pool = named_pool_with_rivens(v, info, &evo_refs);
        filter_mod_pool_denied(&mut pool, &fight.denied_buff_triggers);
        Ok(Box::new(Self {
            terms: fight.entrant_terms(),
            pool,
            fight,
            arcane_fx,
            fire,
            from,
            unarmed,
            toggle,
            paired: None,
            roster: Vec::new(),
            seat_weapons: if seat { vec![info.id.to_string()] } else { Vec::new() },
        }))
    }

    // Keep the blade's entrant, panel and fight parameters off the WASM stack
    // while the main entrant prepares other members of the roster.
    #[inline(never)]
    fn paired_melee(v: &Value, fight: &Fight) -> Result<Option<Box<FightParams>>, Value> {
        let info = fight.info;
        if let Some(id) = wfsim_engine::data::weapons::spec(&info.id).and_then(|s| s.paired_melee.as_deref()) {
            let forms = wfsim_engine::data::weapons::forms_of(id);
            let selected = fight.arena.apl.0.iter().find_map(|r| match &r.action {
                wfsim_engine::data::apl::Action::SwitchMode { form } => forms.iter().find(|f| f.kind.id() == form),
                _ => None,
            });
            if let Some(form) = selected {
                let mut blade = v
                    .get("carried_melee")
                    .filter(|c| c.get("weapon").and_then(Value::as_str) == Some(id))
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!({"weapon":id}));
                blade["form"] = serde_json::json!(form.kind.id());
                blade["apl"] = serde_json::json!([]);
                for key in ["wielder", "wf_health", "wf_energy", "wf_shield", "wf_armor", "buff_triggers_off"] {
                    if let Some(value) = v.get(key) {
                        blade[key] = value.clone();
                    }
                }
                let blade = Self::single(&blade, true)?;
                let ids = v
                    .get("carried_melee")
                    .filter(|b| b.get("weapon").and_then(Value::as_str) == Some(id))
                    .map_or_else(Vec::new, mod_ids);
                let seated = blade.seat(&ids)?;
                let (_, mut blade_params) = blade.bare(&seated, &fight.arena)?;
                blade_params.deny_weapon_passives(&blade.fight.info.id, &blade.fight.denied_buff_triggers);
                blade_params.apl_inserted = fight.arena.apl.clone();
                return Ok(Some(Box::new(blade_params)));
            }
        }
        Ok(None)
    }

    /// The mods, by id, from this weapon's pool — refused when one is not on
    /// it, or two share a family (wiki Incompatible mods). No count is checked:
    /// slot legality is the UI's job and the engine resolves any list honestly.
    pub(crate) fn seat<'a>(&'a self, ids: &[&str]) -> Result<Vec<&'a ModDef>, Value> {
        let mut refs: Vec<&ModDef> = Vec::with_capacity(ids.len());
        for id in ids {
            let Some(card) = self.pool.get(id) else {
                let evos: Vec<_> = self.fight.evos.iter().map(String::as_str).collect();
                return Err(err_json(mod_not_here(id, self.fight.info, &evos)));
            };
            refs.push(card);
        }
        for i in 0..refs.len() {
            for j in (i + 1)..refs.len() {
                if let (Some(fi), Some(fj)) = (refs[i].family, refs[j].family) {
                    if fi == fj {
                        return Err(err_json(format!(
                            "{} and {} are incompatible (both in the {fi} family)",
                            refs[i].id, refs[j].id
                        )));
                    }
                }
            }
        }
        Ok(refs)
    }

    /// THE BUILD'S OWN FIGHT in `arena`: the panel a report shows and the
    /// params, with no roster and no buff terms — what a seat is.
    fn bare(&self, refs: &[&ModDef], arena: &wfsim_engine::arena::Arena) -> Result<(ResolvedPanel, FightParams), Value> {
        let (policy, tenno, info) = (self.fight.policy, &self.fight.tenno, self.fight.info);
        let panel_of = |b: &WeaponBase| resolve_for(b, refs, policy, tenno);
        // A CYCLE: the report shows the form whose damage the fight is about —
        // the Incarnon form, or a Tome's primary fire.
        if let Some(from) = &self.from {
            let (fire, from) = (panel_of(&self.fire), panel_of(from));
            let params = FightParams::for_entrant(&fire, Some(&from), || unreachable!(), arena, &self.arcane_fx, &self.terms);
            return Ok((if fire.meter.is_some() { from } else { fire }, params));
        }
        let panel = if self
            .fight
            .arena
            .apl
            .0
            .iter()
            .any(|r| r.action == wfsim_engine::data::apl::Action::MagazineBurst)
            && refs
                .iter()
                .flat_map(|m| &m.effects)
                .any(|e| matches!(e, wfsim_engine::model::ModEffect::MagazineBurst(..)))
        {
            let mut hip = self.fire.clone();
            hip.cannot_zoom = true;
            panel_of(&hip)
        } else {
            panel_of(&self.fire)
        };
        let seated = refs.iter().find_map(|m| m.stance);
        if let Some(reason) = wfsim_engine::data::weapons::combo_error(&info.id, panel.form, seated) {
            return Err(err_json(reason));
        }
        let params = FightParams::for_entrant(&panel, None, || {
            panel_of(self.unarmed.as_ref().expect("a stated window prepared its un-armed base"))
        }, arena, &self.arcane_fx, &self.terms);
        // …HOLDING THE OTHER MODE when the list switches, which only a weapon
        // stating its switch time may do.
        if let Some(blade) = &self.paired {
            return Ok((panel, params.with_toggle((**blade).clone(), 0., 0.)));
        }
        let params = match &self.toggle {
            Some(tb) => {
                let secs = wfsim_engine::data::weapons::spec(&info.id).and_then(|s| {
                    let signature = s.bespoke.as_ref().and_then(|b| b.signature.as_ref())
                        .filter(|bonus| bonus.matches(&tenno.id)).and_then(|bonus| bonus.mode_switch_seconds);
                    signature.or(s.mode_switch_seconds)
                }).ok_or_else(|| {
                    err_json(format!("{} states no time to switch modes, so its list cannot switch inside the fight", info.name))
                })?;
                let other = FightParams::for_entrant(&panel_of(tb), None, || unreachable!("a toggled mode states no window"), arena, &self.arcane_fx, &self.terms);
                params.with_toggle(other, secs, panel.reload_bonus)
            }
            None => params,
        };
        Ok((panel, params))
    }

    /// WHAT A SIMULATE RUNS for these mods: the build's fight, then the rest of
    /// the roster, the fight's buff policy and the triggers it refuses.
    pub(crate) fn params(&self, refs: &[&ModDef]) -> Result<(ResolvedPanel, FightParams), Value> {
        let (panel, mut params) = self.bare(refs, &self.fight.arena)?;
        params.sample_by = self.fight.metric.run;
        params.also_acting.extend(self.roster.iter().cloned());
        // Mod, arcane, evolution, and wielder-arcane clauses are filtered per
        // effect before resolution; drop weapon/Warframe triggered passives
        // here before applying per-buff card overrides.
        params.deny_weapon_passives(&self.fight.info.id, &self.fight.denied_buff_triggers);
        if let Some(cfg) = &self.fight.buff_cfg {
            params.apply_buff_config(cfg);
        }
        if let Some(error)=params.scene_3d_error(){return Err(err_json(error));}
        Ok((panel, params))
    }
}

#[cfg(test)]
#[path = "simulate/entrant_pool_tests.rs"]
mod entrant_pool_tests;

/// The mod ids a request names, in order.
pub(crate) fn mod_ids(v: &Value) -> Vec<&str> {
    v.get("mods").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// An evolution set without the tiers that state a melee Incarnon window — the
/// un-armed half, for `simulate` and the optimizer alike.
pub(crate) fn without_window<'a>(evos: &[&'a str]) -> Vec<&'a str> {
    evos.iter().copied().filter(|id| !wfsim_engine::data::evolutions::states_incarnon_window(id)).collect()
}

/// THE REST OF THE ROSTER — every seat beside the one being reported on, and
/// the weapon each of them brought.
///
/// EVERY READER OF A FIGHT RESOLVES IT HERE. `simulate` reports a number,
/// `log` replays the same engagement event by event and `optimize` ranks
/// builds inside it; a roster wired into one of the three and not the others
/// is a second fight that reads as the first — every row of that record true,
/// every rank in that search honest, and neither about the engagement the
/// reader asked for.
///
/// The weapon ids come back in seat order so a report can name what fired
/// without the reader looking it up in a roster that has moved on since.
pub(crate) fn seats_beside(
    v: &Value,
    arena: &wfsim_engine::arena::Arena,
    info: &'static WeaponInfo,
) -> Result<(Vec<FightParams>, Vec<String>), Value> {
    let mut seats = Vec::new();
    let mut weapons = vec![info.id.to_string()];
    for extra in v.get("also_acting").and_then(|x| x.as_array()).into_iter().flatten() {
        seats.push(seat_from(extra, arena)?);
        weapons.push(extra.get("weapon").and_then(|x| x.as_str()).unwrap_or_default().to_string());
    }
    Ok((seats, weapons))
}

/// ANOTHER THING ACTING IN THIS FIGHT, resolved through the SAME path as the
/// build the answer is about.
///
/// A seat is described by a whole request of its own — its weapon, its mods,
/// its evolutions, its arcanes — and what it does NOT get to describe is the
/// FIGHT: the arena is handed in, so a second seat cannot be fighting a
/// different enemy at a different level than the first. That is the one thing
/// a caller could otherwise get wrong and nothing would say so.
///
/// It resolves through `Entrant` — the construction the reported build uses. A
/// second resolution path would be a second answer, and the point of the fight
/// holding n builds is that they are the same kind of thing.
pub(crate) fn seat_from(v: &Value, arena: &wfsim_engine::arena::Arena) -> Result<FightParams, Value> {
    let e = Entrant::actor(v, true)?;
    let refs = e.seat(&mod_ids(v))?;
    let mut seat_arena = arena.clone();
    seat_arena.tenno = e.fight.tenno.clone();
    if let Some(scene) = arena.scene_3d.as_ref() {
        seat_arena.scene_3d = Some(if e.fight.info.sentinel {
            crate::scene_profiles::companion_seat_scene(scene, &e.fight.info.id, arena.player_at).map_err(err_json)?
        } else {
            std::sync::Arc::new(scene.reference_wielder())
        });
    }
    let mut seat_params = e.bare(&refs, &seat_arena)?.1;
    seat_params.deny_weapon_passives(&e.fight.info.id, &e.fight.denied_buff_triggers);
    Ok(seat_params)
}

/// WHAT THE BUILD COSTS IN CAPACITY AND FORMA — a report about the build, and
/// nothing the fight reads. Separated from the resolution above so a seat the
/// answer is not about does not compute it.
struct FormaPlan {
    info: &'static WeaponInfo,
    planned: Vec<PlannedMod>,
    stance: Option<wfsim_engine::rules::capacity::StanceSlot>,
}

fn plan_forma(info: &'static WeaponInfo, refs: &[&ModDef]) -> FormaPlan {
    // ---- forma legality (order-independent; needs only the mod multiset) ----
    // THE STANCE IS NOT ONE OF THE NINE. It has a slot of its own — that is the
    // whole reason it hands capacity back rather than taking it — so counting
    // it here billed it twice: once for a slot it does not occupy and once as
    // the grant below. A full melee build is eight mains, an exilus and a
    // stance, which is ten against nine innate slots, and the planner refused
    // it. The refusal was an `assert!`, so in the browser it was a worker that
    // died mid-fight without a word.
    let planned: Vec<PlannedMod> = refs
        .iter()
        .filter(|m| m.stance.is_none())
        .map(|m| PlannedMod {
            base_drain: m.base_drain,
            polarity: m.polarity,
        })
        .collect();
    // …AND THE STANCE HANDS CAPACITY BACK rather than taking it, which is why
    // the panel's own bill has to ask for it too: a melee build reads five to
    // ten points of headroom the weapon's rank did not buy.
    let stance = refs.iter().find(|m| m.stance.is_some()).map(|m| {
        wfsim_engine::rules::capacity::StanceSlot {
            mod_polarity: m.polarity,
            slot_polarity: wfsim_engine::data::weapons::stance_polarity(&info.id),
        }
    });
    FormaPlan { info, planned, stance }
}

fn forma_of(FormaPlan { info, planned, stance }: FormaPlan) -> Value {
    // `fit` owns the capacity, rank and Forma bill (docs/INVESTMENT.md).
    let inv = wfsim_engine::rules::capacity::Investment::default();
    match wfsim_engine::rules::capacity::fit(
        wspec(&info.id).max_rank,
        &innate_slots_for(&info.id),
        &planned,
        inv,
        stance,
    ) {
        Ok(f) => json!({
            "legal": true,
            "used": f.cost.total(),
            "regular": f.cost.regular,
            "omni": f.cost.omni,
            "umbra": f.cost.umbra,
            "total_drain": f.drain,
            "rank": f.rank,
            "cap": f.capacity,
        }),
        Err(e) => json!({ "legal": false, "error": e }),
    }

}

/// A FIGHT READY TO RUN: the parsed fight, the entrant's params with the
/// whole roster and every term applied, and what the report reads beside them.
pub(crate) struct Ready {
    pub(crate) fight: Fight,
    pub(crate) panel: ResolvedPanel,
    pub(crate) params: FightParams,
    pub(crate) seat_weapons: Vec<String>,
    forma: Option<FormaPlan>,
}

const MAX_CACHED_OTHERS: usize = 512;
const MAX_CACHED_ROSTER: usize = 4;
const MAX_CACHED_KEY_WEIGHT: usize = 32 * 1024;
const PREPARED_CACHE_SLOTS: usize = if cfg!(target_arch = "wasm32") { 1 } else { 2 };

struct PreparedEntry {
    request: Value,
    simulation: Arc<PreparedSimulation>,
}

struct PreparedCache(RwLock<[Option<PreparedEntry>; PREPARED_CACHE_SLOTS]>);

static PREPARED_CACHE: PreparedCache = PreparedCache::new();

impl PreparedCache {
    const fn new() -> Self {
        Self(RwLock::new([const { None }; PREPARED_CACHE_SLOTS]))
    }

    fn find(entries: &[Option<PreparedEntry>], request: &Value) -> Option<Arc<PreparedSimulation>> {
        entries.iter().flatten()
            .find(|entry| same_request(&entry.request, request))
            .map(|entry| Arc::clone(&entry.simulation))
    }

    fn get(&self, request: &Value) -> Result<Arc<PreparedSimulation>, Value> {
        if let Some(sim) = Self::find(&*self.0.read().expect("prepared cache"), request) {
            return Ok(sim);
        }
        // Preparing can call the host's heartbeat. Hold the lock only for
        // lookup and publication. The first catalog read seals the data pack.
        let sim = Arc::new(PreparedSimulation::new(request)?);
        let mut remaining = MAX_CACHED_KEY_WEIGHT;
        if sim.params.others.len() > MAX_CACHED_OTHERS
            || sim.params.also_acting.len() > MAX_CACHED_ROSTER
            || !fits_cache_key(request, &mut remaining)
        {
            return Ok(sim);
        }
        let entry = PreparedEntry { request: request.clone(), simulation: Arc::clone(&sim) };
        let mut entries = self.0.write().expect("prepared cache");
        if let Some(existing) = Self::find(&*entries, request) {
            return Ok(existing);
        }
        entries.rotate_right(1);
        let evicted = entries[0].replace(entry);
        drop(entries);
        drop(evicted);
        Ok(sim)
    }
}

fn same_request(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) if a.is_f64() && b.is_f64() => {
            a.as_f64().map(f64::to_bits) == b.as_f64().map(f64::to_bits)
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_request(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same_request(a, b)))
        }
        _ => a == b,
    }
}

fn fits_cache_key(request: &Value, remaining: &mut usize) -> bool {
    fn charge(remaining: &mut usize, amount: usize) -> bool {
        let Some(left) = remaining.checked_sub(amount) else { return false };
        *remaining = left;
        true
    }
    // Charge both the tree and its strings, including fields the fight ignores.
    charge(remaining, std::mem::size_of::<Value>()) && match request {
        Value::String(s) => charge(remaining, s.len()),
        Value::Array(a) => a.iter().all(|v| fits_cache_key(v, remaining)),
        Value::Object(o) => o.iter().all(|(k, v)| {
            charge(remaining, std::mem::size_of::<String>() + k.len()) && fits_cache_key(v, remaining)
        }),
        _ => true,
    }
}

/// One immutable request, prepared for independent indexed runs. Each run owns
/// its RNG and mutable combat state; retaining this object retains no results.
pub struct PreparedSimulation {
    params: FightParams,
    seed: u64,
    keeps_series: bool,
}

impl PreparedSimulation {
    pub fn new(request: &Value) -> Result<Self, Value> {
        let Ready { fight, params, .. } = ready(request, false)?;
        Ok(Self { params, seed: fight.seed, keeps_series: get_bool(request, "run_series", false) })
    }

    pub(crate) fn cached(request: &Value) -> Result<Arc<Self>, Value> {
        PREPARED_CACHE.get(request)
    }

    pub(crate) fn effective_dps(&self, mean_damage: f64) -> f64 {
        effective_dps(mean_damage, self.params.duration_seconds)
    }

    /// The same shard as the simulator's, with progress local to this range.
    /// Ranges must fit in `u32`; separate callers may run them in any order.
    pub fn shard(
        &self,
        from: u32,
        count: u32,
        on_run: &mut impl FnMut(u32, u32),
    ) -> Result<wfsim_engine::fight::Shard, Value> {
        if from.checked_add(count).is_none() {
            return Err(err_json("run range overflows u32"));
        }
        crate::fight::simulation_budget(self.params.duration_seconds, self.params.others.len() + 1, count)?;
        Ok(wfsim_engine::fight::shard(
            &self.params, from, count, self.seed, self.keeps_series,
            &mut |done| on_run(done, count),
        ))
    }

    pub(crate) fn progress_shard_json(
        &self,
        from: u32,
        count: u32,
        on_run: &mut impl FnMut(u32, u32),
    ) -> Value {
        match self.shard(from, count, on_run) {
            Ok(s) => serde_json::to_value(&s).unwrap_or_else(|e| err_json(format!("shard: {e}"))),
            Err(e) => e,
        }
    }

    #[cfg(test)]
    pub(crate) fn shard_json(&self, from: u32, count: u32) -> Value {
        match self.shard(from, count, &mut |_, _| {}) {
            Ok(s) => serde_json::to_value(&s).unwrap_or_else(|e| err_json(format!("shard: {e}"))),
            Err(e) => e,
        }
    }
}

fn effective_dps(mean_damage: f64, duration: f64) -> f64 {
    mean_damage / duration.max(1e-9)
}

/// One candidate's complete input, shared by its indexed shards and report.
/// The transport owns its lifetime; no runs or reports are retained here.
pub struct PreparedSimulationReport {
    request: Value,
    ready: Ready,
}

impl PreparedSimulationReport {
    pub fn new(request: Value) -> Result<Self, Value> {
        let ready = ready(&request, !metrics_only(&request))?;
        Ok(Self { request, ready })
    }

    pub fn shard_json(&self, from: u32, count: u32, on_run: &mut impl FnMut(u32, u32)) -> Value {
        shard_json(&self.request, &self.ready, from, count, on_run)
    }

    pub fn merged_json(self, shards: &[Value]) -> Value {
        match merge_shards(shards) {
            Ok(merged) => simulate_ready(&self.request, self.ready, Work::Merged(Box::new(merged)), &mut |_, _| {}),
            Err(e) => e,
        }
    }
}

/// THE ONE CONSTRUCTION OF A FIGHT FROM A REQUEST. `simulate` runs what it
/// returns, and the optimizer scores every candidate through it — a candidate
/// IS a request (`replay`) — so the search and the replay cannot fight two
/// different fights. `report` adds what only a report reads.
pub(crate) fn ready(v: &Value, report: bool) -> Result<Ready, Value> {
    let e = Entrant::new(v, false)?;
    let refs = e.seat(&mod_ids(v))?;
    // WHAT THE BUILD COSTS — a REPORT, not a resolution. Nothing the fight does
    // depends on it, which is why it is a function of its own.
    let forma = report.then(|| plan_forma(e.fight.info, &refs));
    let (panel, params) = e.params(&refs)?;
    drop(refs);
    Ok(Ready { fight: e.fight, panel, params, seat_weapons: e.seat_weapons, forma })
}

fn simulate_from(v: &Value, work: Work, on_run: &mut impl FnMut(u32, u32)) -> Value {
    match ready(v, !metrics_only(v)) {
        Ok(r) => simulate_ready(v, r, work, on_run),
        Err(e) => e,
    }
}

fn shard_json(v: &Value, r: &Ready, from: u32, count: u32, on_run: &mut impl FnMut(u32, u32)) -> Value {
    if from.checked_add(count).is_none() {
        return err_json("run range overflows u32");
    }
    if let Err(e) = crate::fight::simulation_budget(r.params.duration_seconds, r.params.others.len() + 1, count) {
        return e;
    }
    let s = wfsim_engine::fight::shard(
        &r.params, from, count, r.fight.seed, get_bool(v, "run_series", false),
        &mut |done| on_run(done, count),
    );
    serde_json::to_value(&s).unwrap_or_else(|e| err_json(format!("shard: {e}")))
}

fn metrics_only(v: &Value) -> bool {
    get_bool(v, "metrics_only", false) && !get_bool(v, "replay", false)
}

fn measure(r: &Ready, work: Work, keep_series: bool, on_run: &mut impl FnMut(u32, u32)) -> Shard {
    match work {
        Work::Merged(shard) => *shard,
        Work::All => {
            let Fight { runs, seed, .. } = &r.fight;
            wfsim_engine::fight::shard(
                &r.params, 0, *runs, *seed, keep_series, &mut |done| on_run(done, *runs),
            )
        }
    }
}

pub(crate) fn metric_fields(s: &Summary, series: Option<RunSeries>) -> Map<String, Value> {
    let sqrt_n = f64::from(s.runs.max(1)).sqrt();
    let mut fields: Map<String, Value> = [
        ("ttk_mean", json!(s.ttk_mean)),
        ("ttk_p90", json!(s.ttk_p90)),
        ("ttk_mean_se", json!(s.ttk_std / f64::from(s.ttk_runs.max(1)).sqrt())),
        ("first_shot", json!(s.first_shot_mean)),
        ("first_shot_se", json!(s.first_shot_std / sqrt_n)),
        ("clear_time_mean", json!(s.clear_time_mean)),
        ("clear_time_mean_se", json!(s.clear_time_std / f64::from(s.clear_time_runs.max(1)).sqrt())),
        ("ttk_rate", json!(f64::from(s.ttk_runs) / f64::from(s.runs.max(1)))),
        ("clear_time_rate", json!(f64::from(s.clear_time_runs) / f64::from(s.runs.max(1)))),
        ("ttk_p90_se", json!(s.ttk_p90_se)),
        ("score", json!(s.mean_kill_progress)),
        ("score_se", json!(s.std_kill_progress / sqrt_n)),
        ("kills", json!(s.mean_kills)),
        ("kills_min", json!(s.min_kills)),
        ("kills_max", json!(s.max_kills)),
        ("dps", json!(effective_dps(s.mean_effective_damage, s.duration_seconds))),
        ("dps_se", json!(s.std_effective_damage / sqrt_n / s.duration_seconds.max(1e-9))),
        ("work", json!(s.work)),
    ].into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
    if let Some(series) = series {
        fields.insert("ttk_runs".into(), json!(series.ttk));
        fields.insert("first_shot_runs".into(), json!(series.first_shot));
        fields.insert("clear_time_runs".into(), json!(series.clear_time));
        fields.insert("score_runs".into(), json!(series.kill_progress));
        let dps_runs: Vec<f64> = series.effective.iter().map(|e| effective_dps(*e, s.duration_seconds)).collect();
        fields.insert("dps_runs".into(), json!(dps_runs));
    }
    fields
}

pub(crate) fn simulate_score_json_reporting(
    v: &Value,
    on_run: &mut impl FnMut(u32, u32),
) -> Result<Map<String, Value>, Value> {
    let r = ready(v, false)?;
    let shard = measure(&r, Work::All, false, on_run);
    let (s, _) = shard.finish_without_median(&r.params);
    Ok(metric_fields(&s, None))
}

fn simulate_ready(v: &Value, r: Ready, work: Work, on_run: &mut impl FnMut(u32, u32)) -> Value {
    // The gain scan pairs these samples in run order. Both reports use the
    // same shard and floating-point merge.
    let shard = measure(&r, work, get_bool(v, "run_series", false), on_run);
    let requested_runs = r.fight.runs;
    if metrics_only(v) {
        let (s, series) = shard.finish_without_median(&r.params);
        let mut fields = metric_fields(&s, Some(series));
        fields.insert("ok".into(), json!(true));
        fields.insert("runs".into(), json!(s.runs));
        return Value::Object(fields);
    }
    let (s, series) = shard.finish(&r.params, requested_runs);
    simulate_report(v, r, s, series)
}

fn simulate_report(v: &Value, ready: Ready, s: Summary, series: RunSeries) -> Value {
    let Ready { fight, panel: report_panel, params, seat_weapons, forma } = ready;
    let Fight {
        arena, enemy_name, level, steel_path, eximus, tenno, info, ..
    } = fight;
    let is_melee = info.slot == "melee";
    let r2 = |x: f64| (x * 100.0).round() / 100.0;
    // Report the resolved fight's pools, including the squad's Shield auras.
    let (og, sh, hp, ar) = (
        params.foe.overguard(),
        params.foe.max_shield(),
        params.foe.max_health(),
        params.foe.armor(),
    );
    // …AND THE MISSION'S EMPOWERMENT beside Steel Path, the one a reader saw.
    let empowered = arena.target.empowered.map(|(e, squad)| json!({ "id": e.id(), "squad_size": squad }));
    let report_panel = &report_panel;

    let damage: Vec<Value> = report_panel
        .damage
        .iter_nonzero()
        .map(|(t, val)| json!({ "type": format!("{t:?}"), "value": val }))
        .collect();

    // TWO KINDS OF NUMBER, kept apart. Every top-level figure is a MEAN over the
    // runs: it is what ranks and what the headline shows. `m` is the BENCHMARK
    // FIGHT (`Summary::median_run`), and the damage meter, the DPS curve, the
    // replay and `sample` are that one run — they agree with each other, not
    // with the means.
    let m = &s.median_run;
    // THE NAMES ARE DERIVED, not listed. This was a hand-written table of
    // fifteen that had to stay in `DamageType`'s declaration order, and the
    // enum has seventeen variants — so the day a weapon first dealt TAU
    // (the Haalvu) every per-type array in the engine went out of
    // range and this table would have named the wrong types if it had not.
    let type_name = |i: usize| -> String {
        let n = wfsim_engine::rules::damage::DamageType::ALL[i].name();
        let mut c = n.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    };
    let status_damage = &m.sources;
    // A WEAPON-damage row expands into the vector that dealt it — a status
    // row is already one type, which is what a proc is. Parts are ordered
    // biggest-first, the same rule the rows themselves follow.
    let by_type = |split: &[f64; wfsim_engine::rules::damage::DamageType::ALL.len()]| -> Option<Value> {
        let mut parts: Vec<(String, f64)> = split
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.0)
            .map(|(i, &v)| (type_name(i), v))
            .collect();
        if parts.is_empty() {
            return None;
        }
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        Some(json!(parts
            .iter()
            .map(|(t, v)| json!({ "type": t, "dmg": v }))
            .collect::<Vec<Value>>()))
    };
    let mut sources: Vec<(String, f64, Option<Value>)> = vec![
        ("magnetic break".to_string(), status_damage.magnetic_break,
            Some(json!([{ "type": "Electricity", "dmg": status_damage.magnetic_break }]))),
        ("Takedown".to_string(), status_damage.takedown, None),
        ("External status".to_string(), status_damage.external, None),
        ("direct".to_string(), status_damage.direct, by_type(&status_damage.direct_by_type)),
        ("radial".to_string(), status_damage.radial, by_type(&status_damage.radial_by_type)),
        // The lingering FIELD is its own bucket — on the Torid it is most of the
        // output, and leaving it out silently lost it from the damage meter.
        ("field".to_string(), status_damage.field, by_type(&status_damage.field_by_type)),
        // Cascadia Empowered's instance matches the PROC's type, so this row
        // expands like the weapon-damage ones (user's rule for the direct row,
        // 2026-08-01: the damage has elements, so the meter should say which).
        ("arcane".to_string(), status_damage.arcane_on_status, by_type(&status_damage.arcane_by_type)),
        // A SYNDICATE RADIAL is its own row for the same reason the field is:
        // it is neither the weapon's hit nor a status tick, it lands on its own
        // clock, and folding it into "direct" would credit the build for damage
        // no mod on it scaled.
        ("syndicate".to_string(), status_damage.syndicate, by_type(&status_damage.syndicate_by_type)),
        // AN EXTRA HIT is its own row too, and it is the one row the build
        // cannot move directly: Xata's Whisper takes a percentage of everything
        // else on this list, so a player tuning mods watches it follow. Folding
        // it into "direct" would hide that a fifth of the output is an ability's
        // and vanishes when the buff does.
        ("extra hit".to_string(), status_damage.extra_hit, by_type(&status_damage.extra_hit_by_type)),
    ];
    sources.extend(
        status_damage.status
            .iter()
            .enumerate()
            .map(|(i, &v)| (type_name(i), v, None)),
    );
    sources.retain(|(_, v, _)| *v > 0.0);
    sources.sort_by(|a, b| b.1.total_cmp(&a.1));
    let damage_sources: Vec<Value> = sources
        .iter()
        .map(|(k, v, parts)| match parts {
            Some(p) => json!({ "source": k, "dmg": v, "by_type": p }),
            None => json!({ "source": k, "dmg": v }),
        })
        .collect();
    // One-second buckets, sliced to the engagement's actual duration.
    let nb = (s.duration_seconds.ceil() as usize).clamp(1, m.curve.buckets().len());

    // THE REPLAY: the median engagement, re-run from the RNG state it started
    // from and sampled into frames. Buff series ride the same frames as the
    // pools, because "what were my stacks when its overguard broke" is one
    // question.
    //
    // OPT-IN, and that is not a micro-optimisation: the marginal-gain scan
    // calls this endpoint once per CANDIDATE — seventy mods on an axis — and
    // shows none of it. Only the Simulator's own Run asks for it, and pays one
    // extra engagement plus the frames on the wire.
    let replay = if get_bool(v, "replay", false) {
        // WHO THE READER ASKED FOR, by `formation::FoeSpec::id`. Absent, the
        // replay picks the aimed body and the hardest-hit few, which is what a
        // first Run wants; present, it follows exactly these — the same fight,
        // re-run from the same `rng_state`, so a body followed on the second
        // asking gets the series it would have had on the first.
        //
        // AN UNKNOWN ID IS NOT AN ERROR: it drops out of the list, and a list
        // that empties falls back to the default. A reader clicking a body that
        // took nothing gets the ordinary report rather than a failure.
        let want: Vec<usize> = v
            .get("replay_follow")
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str())
            .filter_map(|id| {
                params.others.iter().position(|f| f.id == id).map(|i| i + 1)
            })
            .collect();
        // THE FIGHT TO REPLAY, and by default it is this call's own median run.
        // A caller that already HAS a run — the `run` key this endpoint answers
        // with — hands it back, and gets that fight's frames rather than a new
        // fight's: which is what makes following one more body a question about
        // the report on screen instead of a second report that merely agrees.
        // With `runs: 1` beside it the whole call is one engagement.
        let pinned = v.get("run").and_then(|x| x.as_array()).map(|a| {
            let half = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0);
            (half(0) << 32) | (half(1) & 0xffff_ffff)
        });
        let state = pinned.unwrap_or(m.rng_state);
        let rep = if want.is_empty() && !params.others.is_empty() {
            wfsim_engine::fight::replay(&params, state, wfsim_engine::fight::REPLAY_FRAMES)
        } else {
            wfsim_engine::fight::replay_following(
                &params,
                state,
                wfsim_engine::fight::REPLAY_FRAMES,
                &want,
            )
        };
        // The panel's OWN shapes, one array per series instead of one number.
        // A frame is not a separate format: `kpi` mirrors the KPI row and
        // `sources` mirrors `damage_sources` key for key, so the client draws
        // an instant of the fight with the same code that draws the end of it.
        // ONE SEAT'S COUNTERS AT A FRAME. A rate is a seat's or it is
        // nobody's — a crit rate over two different weapons divides one
        // build's crits by another build's pellets — so every KPI series below
        // is per seat, in `combatants`' order, and the page picks whose.
        let seat_n = rep.seats.len().max(1);
        let cn = |f: &wfsim_engine::fight::Frame, si: usize| {
            f.per_seat.get(si).copied().unwrap_or_default()
        };
        let pel = |c: &wfsim_engine::fight::SeatCounters| c.pellets.max(1) as f64;
        // Per seat, then per frame — the shape `stacks` and `dstacks` have.
        let by_seat = |g: fn(&wfsim_engine::fight::SeatCounters) -> f64| {
            (0..seat_n)
                .map(|si| rep.frames.iter().map(|f| g(&cn(f, si))).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        let rate_by_seat = |g: fn(&wfsim_engine::fight::SeatCounters) -> f64| {
            (0..seat_n)
                .map(|si| rep.frames.iter()
                    .map(|f| { let c = cn(f, si); r3(g(&c) / pel(&c)) })
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        let series = |g: fn(&wfsim_engine::fight::Frame) -> f64| {
            rep.frames.iter().map(&g).map(r1).collect::<Vec<_>>()
        };
        // THE SAME, ONE BAR AT A TIME, FOR EACH FOLLOWED BODY. A pool belongs
        // to a body, so it is shaped like `dstacks` rather than like the
        // fight-wide series above: `og[body][frame]`, `tracked` saying whose.
        let pools = |g: fn(&wfsim_engine::fight::Pools) -> f64| {
            (0..rep.tracked.len())
                .map(|b| rep.frames.iter()
                    .map(|f| f.pools.get(b).map_or(0.0, &g))
                    .map(r1)
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        // Every (source, type) pair that carries damage BY THE END — the set
        // only ever grows, so the last frame names all of them and an earlier
        // frame simply reads zero there.
        let last = rep.frames.last().cloned().unwrap_or_default();
        let pick = |f: &wfsim_engine::fight::Frame, k: &str| -> (f64, [f64; wfsim_engine::rules::damage::DamageType::ALL.len()]) {
            match k {
                "Takedown" => (f.sources.takedown, [0.; wfsim_engine::rules::damage::DamageType::ALL.len()]),
                "External status" => (f.sources.external, [0.; wfsim_engine::rules::damage::DamageType::ALL.len()]),
                "direct" => (f.sources.direct, f.sources.direct_by_type),
                "radial" => (f.sources.radial, f.sources.radial_by_type),
                "field" => (f.sources.field, f.sources.field_by_type),
                "arcane" => (f.sources.arcane_on_status, f.sources.arcane_by_type),
                "syndicate" => (f.sources.syndicate, f.sources.syndicate_by_type),
                "extra hit" => (f.sources.extra_hit, f.sources.extra_hit_by_type),
                "magnetic break" => {
                    let mut split = [0.0; wfsim_engine::rules::damage::DamageType::ALL.len()];
                    split[wfsim_engine::rules::damage::DamageType::Electricity as usize] = f.sources.magnetic_break;
                    (f.sources.magnetic_break, split)
                }
                other => {
                    let i = (0..wfsim_engine::rules::damage::DamageType::ALL.len())
                        .position(|i| type_name(i) == other)
                        .unwrap_or(0);
                    (f.sources.status[i], [0.0; wfsim_engine::rules::damage::DamageType::ALL.len()])
                }
            }
        };
        let rp_sources: Vec<Value> = sources
            .iter()
            .map(|(name, _, by)| {
                let dmg: Vec<f64> =
                    rep.frames.iter().map(|f| pick(f, name).0.round()).collect();
                let types: Vec<Value> = if by.is_some() {
                    // SIZED FROM THE ENUM, never a literal. This read `0..15`
                    // while `DamageType::ALL` has seventeen, so the last two —
                    // Tau and Cinematic — could never appear in a replay's
                    // per-type breakdown however much of them a weapon dealt.
                    // Same fault class as the `[f64; 15]` arrays in `dummy`,
                    // found the same way: by counting.
                    (0..wfsim_engine::rules::damage::DamageType::ALL.len())
                        .filter(|&i| pick(&last, name).1[i] > 0.0)
                        .map(|i| {
                            json!({
                                "type": type_name(i),
                                "dmg": rep.frames.iter()
                                    .map(|f| pick(f, name).1[i].round())
                                    .collect::<Vec<_>>(),
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                json!({ "source": name, "dmg": dmg, "by_type": types })
            })
            .collect();
        json!({
            "frame_seconds": rep.frame_seconds,
            "melee_motion": melee_motion(&rep),
            // ONE ROSTER PER SEAT, in `combatants`' order — a buff is a seat's
            // and two seats are two builds, so the second one's rows are its
            // own rather than the wielder's names over its numbers.
            //
            // Ids are the buff cards' own — the client joins on them for names.
            // (id, stack ceiling, how the stacks read as a NUMBER where the
            // ceiling is one). `value` is null on every ordinary buff, which is
            // most of them — see `fight::StackValue`. It is a key on BOTH
            // rosters rather than on this one, because the debuff table is
            // drawn by the same component and `check_debuff_coverage` asserts
            // the two shapes match.
            "buffs": rep.buffs.iter()
                .map(|seat| seat.iter()
                    .map(|b| json!({ "id": b.id, "max": b.max_stacks, "value": value_json(b.value) }))
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            "t": rep.frames.iter().map(|f| (f.t * 100.0).round() / 100.0).collect::<Vec<_>>(),
            // PER FOLLOWED BODY then per frame, the shape `dstacks` has —
            // `tracked` says whose, and `[0]` is the aimed one.
            "og": pools(|p| p.overguard),
            "sh": pools(|p| p.shield),
            "hp": pools(|p| p.health),
            "dmg": series(|f| f.damage),
            "kills": rep.frames.iter().map(|f| f.kills).collect::<Vec<_>>(),
            "kpi": {
                "dps": rep.frames.iter()
                    .map(|f| if f.t > 0.0 { (f.damage / f.t).round() } else { 0.0 })
                    .collect::<Vec<_>>(),
                "procs": by_seat(|c| f64::from(c.procs)),
                "shots": by_seat(|c| f64::from(c.shots)),
                "reloads": by_seat(|c| f64::from(c.reloads)),
                "ammo_spent": by_seat(|c| r1(c.ammo_spent_milli as f64 / 1000.0)),
                "transforms": by_seat(|c| f64::from(c.transforms)),
                "crit_tier": (0..seat_n)
                    .map(|si| rep.frames.iter()
                        .map(|f| { let c = cn(f, si); r1(f64::from(c.crit_tier_sum) / pel(&c)) })
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>(),
                "crit_rate": rate_by_seat(|c| f64::from(c.crits)),
                "big_crit_rate": rate_by_seat(|c| f64::from(c.big_crits)),
                "headshot_rate": rate_by_seat(|c| f64::from(c.headshots)),
            },
            "sources": rp_sources,
            // Per SEAT then per BUFF, the exact shape `dstacks` has on the
            // other side of the fight. A flat array per series is what a chart
            // wants, and it compresses far better than 600 tiny objects.
            "stacks": (0..rep.buffs.len())
                .map(|si| (0..rep.buffs[si].len())
                    .map(|i| rep.frames.iter()
                        .map(|f| f.stacks.get(si).and_then(|s| s.get(i)).copied().unwrap_or(0))
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            // THE SAME TWO FIELDS FOR THE TARGET. The roster is a constant of
            // the engine rather than a property of the build — a debuff is the
            // target's, and a status the run never applied draws a flat zero,
            // which is the answer to "was Corrosive ever up".
            "debuffs": wfsim_engine::fight::DEBUFF_ROSTER
                .iter()
                // ZERO IS "NO CEILING", which is the convention `buff_roster`
                // already uses in as many words — so the two rosters stay the
                // SAME SHAPE, which is the property `check_debuff_coverage`
                // asserts and the whole reason one component draws both.
                // Adding an `uncapped` field here instead broke that symmetry
                // on the first run.
                .map(|(id, cap)| json!({ "id": id, "max": cap.unwrap_or(0), "value": Value::Null }))
                .collect::<Vec<_>>(),
            // ONE TABLE PER BODY THE REPLAY FOLLOWED, and the first is the
            // aimed one. `dstacks` was a single body's until 2026-08-17, which
            // was the whole truth while a fight had one body.
            //
            // THE CAP IS ON SCREEN, never silent: `tracked` says who was
            // followed and `bodies` says who took damage, so a reader can see
            // that five more were hit and not followed. A cap nobody is told
            // about reads as "that is everyone".
            // WHICH FIGHT THESE FRAMES ARE FROM. Ordinarily this call's own
            // median run and the same as the top-level `run`; when a caller
            // PINNED one it is that, and the two differ — so the frames say
            // which they came from rather than leaving a reader to assume they
            // match the numbers beside them.
            "run": [(state >> 32) as u32, (state & 0xffff_ffff) as u32],
            // …AND WHO DEALT IT, frame by frame. The meter's series says what
            // KIND each instance was; this says WHOSE it was, and a replay
            // that carried only the first cannot follow one combatant's
            // contribution through a fight that has more than one.
            "dealt": params.combatant_ids().iter().enumerate()
                .map(|(i, _)| rep.frames.iter()
                    .map(|f| r1(f.dealt.0.get(i).copied().unwrap_or(0.0)))
                    .collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            "combatants": params.combatant_ids(),
            "tracked": rep.tracked,
            "dstacks": (0..rep.tracked.len())
                .map(|b| {
                    (0..wfsim_engine::fight::DEBUFF_ROSTER.len())
                        .map(|i| {
                            rep.frames
                                .iter()
                                .map(|f| f.debuffs.get(b).and_then(|s| s.get(i)).copied().unwrap_or(0))
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>(),
        })
    } else {
        Value::Null
    };

    // WHAT THE KILLS ACTUALLY COST — everything that landed, less the two
    // kinds of waste. It is the denominator the rate is read against, so a
    // rate of 1.0 means the fight spent as much on corpses and broken pools as
    // it did on killing.
    let needed = s.mean_effective_damage - s.mean_overkill - s.mean_spilled;
    let overkill_rate = if needed > 0.0 { s.mean_overkill / needed } else { 0.0 };

    let mut report = json!({
        "ok": true,
        // **THE LIST THIS FIGHT RAN**, as SimC writes one, off the params the
        // loop was handed — not composed again here. The page prints what comes
        // back, so what it shows is what ran.
        "apl": params.apl().0.iter().map(wfsim_engine::data::apl::Rule::to_simc).collect::<Vec<_>>(),
        // …AND WHAT WAS DONE BEFORE IT, read off the piles the fight opened on.
        "precombat": params.precombat().iter().map(wfsim_engine::data::apl::Precombat::to_simc).collect::<Vec<_>>(),
        // …AND WHAT THE FRAME DID: the strength it fought at, and the strength
        // an Exalted weapon was summoned at (`data::casting`).
        "frame": {
            "ability_strength": tenno.ability_strength,
            "summon_strength": tenno.summon_strength,
        },
        // WHICH ENGAGEMENT THE BENCHMARK FIGHT IS — its own RNG state, as TWO
        // u32 halves.
        //
        // It is the handle `/api/log` needs: the combat record re-runs the same
        // fight from this state and gets the same numbers bit for bit, which is
        // what makes the log the report's OWN fight rather than a similar one.
        // Two halves because a JSON number in JavaScript is a double and a
        // 64-bit state comes back ROUNDED — the same lesson `fight::RunKey`
        // records, learnt the same way.
        "run": [(m.rng_state >> 32) as u32, (m.rng_state & 0xffff_ffff) as u32],
        // THE BENCHMARK FIGHT'S OWN FIGURES, under the same field names as the
        // means, so a metric's `field` reads either and the page can say how
        // far this one run sits from the average beside it.
        "sample": {
            "ttk_mean": m.first_kill_at,
            "ttk_p90": m.first_kill_at,
            "clear_time_mean": m.clear_time_at,
            "first_shot": m.first_shot_damage,
            "score": m.kill_progress,
            "kills": m.kills,
            "dps": m.effective_damage() / s.duration_seconds.max(1e-9),
        },
        // WHAT THE FIGHT SPENT ON NOTHING, per run. `overkill` is damage that took a bar past zero —
        // a unit dies once however far past it goes — and `spilled` is what a
        // broken overguard or shield threw away rather than passing down. The
        // RATE's denominator is what the kills actually cost, so it reads as
        // "for every point that was needed, this many were wasted" and is not
        // capped at 1.
        "overkill": s.mean_overkill,
        "spilled": s.mean_spilled,
        "overkill_rate": overkill_rate,
        // THE AVERAGE VIRAL PILE THE DAMAGE WAS DEALT THROUGH — over every
        // body and every run. The debuff chart follows eight bodies of a formation that
        // may be nineteen, so it can show a pile rising and cannot say what
        // the fight as a whole was multiplied by.
        //
        // ABSENT RATHER THAN ZERO on a build that never applies Viral, the
        // same way `self_damage` is: a reader is not shown a Viral line for a
        // fight that had none.
        "virus_stacks": (s.mean_virus_stacks > 0.0).then_some(s.mean_virus_stacks),
        // …AND WHAT WAS LEFT OF ITS ARMOUR when that damage arrived. Absent on
        // an unarmoured target, where 1.0 would read as "nothing was stripped"
        // rather than as "there was nothing to strip".
        "armor_left": (ar > 0.0).then_some(s.mean_armor_left),
        "kills_std": s.std_kills,
        "shots": s.mean_shots,
        "pellets": s.mean_pellets,
        "crit_rate": s.mean_crit_rate,
        "big_crit_rate": s.mean_big_crit_rate,
        // WHAT THE BUILD CHARGED ITS OWNER, by type and never applied — see
        // `SelfDamage`. Absent rather than zero when nothing charged anything,
        // so a reader is not shown a cost line for a build that has none.
        "incoming_damage": s.incoming,
        "dismembered_corpses": s.mean_dismembered_corpses,
        "self_damage": (s.mean_self_damage.total() > 0.0).then(|| json!({
            "total": s.mean_self_damage.total(),
            "by_type": s.mean_self_damage.parts().into_iter()
                .map(|(t, v)| json!({ "type": t.name(), "amount": v }))
                .collect::<Vec<_>>(),
        })),
        // The tier, because the RATE stops saying anything past 100% crit
        // chance: every pellet crits, so it reads 1.0 whether the build is
        // at 110% or 410%. Uncapped — red is not the top.
        "crit_tier": s.mean_crit_tier,
        "headshot_rate": s.mean_headshot_rate,
        "procs": s.mean_procs,
        // THE SPEEDRUN SET. `dps` is the whole engagement; `burst_dps` is the
        // same damage over the time the weapon was actually firing, which is
        // what a room-clear is paced by. TTK carries its spread because a mean
        // alone reads as a promise.
        "burst_dps": s.burst_dps,
        "downtime": s.mean_downtime_seconds,
        "ttk": { "mean": s.ttk_mean, "median": s.ttk_median, "p90": s.ttk_p90, "runs": s.ttk_runs },
        "first_magazine": s.mean_first_magazine,
        "max_hit": s.max_hit,
        "mean_max_hit": s.mean_max_hit,
        "damage_per_shot": s.damage_per_shot,
        "damage_per_pellet": s.damage_per_pellet,
        // EVERY HIT SORTED BY WHAT IT WAS — [head][tier], tier capped at 2.
        "field_ticks": s.mean_field_ticks,
        "damage_sources": damage_sources,
        "timeline": m.curve.buckets()[..nb].to_vec(),
        "kill_timeline": m.kill_timeline.0[..nb].to_vec(),
        "replay": replay,
        "transforms": s.mean_transforms,
        // COUNTED, NOT FOUGHT — `data::weapons::SpawnOnKillSpec`. Absent on
        // every weapon that leaves nothing, so the page draws no row for them.
        "ghosts": (s.mean_ghosts > 0.0).then_some(s.mean_ghosts),
        "ghosts_peak": (s.mean_ghosts > 0.0).then_some(s.ghosts_peak),
        "reloads": s.mean_reloads,
        "ammo_spent": (!is_melee).then_some(r1(s.mean_ammo_spent)),
        "ammo_economy": (!is_melee).then(|| {
            let ammo_form = params.cycle.as_ref().map_or(&params, |c| &*c.base_form);
            json!({
                "pickup": r1(ammo_form.ammo_pickup),
                "reserve": r1(ammo_form.reserve_ammo),
                "magazine": r1(ammo_form.magazine_size),
                "conversion": r3(ammo_form.ammo_conversion),
                "battery": ammo_form.battery.is_some(),
                "has_reserve": ammo_form.has_reserve,
            })
        }),
        "recoil": (!is_melee).then(|| json!({
            "deg_per_s": r1(s.mean_recoil_deg_per_second),
            "yaw_deg": r2(s.mean_recoil_yaw_deg),
        })),
        "attack_range": ({
            let comp_active = params.compression_multiplier > 1.0 + 1e-9;
            let mut geom = crate::panel::attack_coverage_geometry(report_panel, is_melee, comp_active);
            geom["summary"] = json!(crate::panel::format_attack_coverage(report_panel, is_melee, comp_active));
            geom
        }),
        // WHAT THE BODIES RESUPPLIED, in rounds. Absent where nothing was
        // picked up — an infinite reserve takes none — so the page draws the
        // row only for a fight the ammo economy decides something in.
        "picked_up_ammo": (s.mean_picked_up_ammo > 0.0).then_some(r3(s.mean_picked_up_ammo)),
        "duration": s.duration_seconds,
        "runs": s.runs,
        "panel": {
            "damage": damage,
            "total": report_panel.damage.total(),
            "crit_chance": report_panel.crit_chance,
            "crit_damage": report_panel.crit_damage,
            "status_chance": report_panel.status_chance,
            "fire_rate": report_panel.fire_rate,
            "multishot": report_panel.multishot,
            "modified_base": report_panel.modified_base,
            "co_per_type": report_panel.co_per_type,
        },
        "forma": forma.map(forma_of),
        // WHO TOOK WHAT, by NAME. `damage_by_body` has been per body since the
        // formation landed and had no way to say WHOSE — the index into a list
        // is not a name, and a reader deleting the body in front would renumber
        // everything behind it.
        //
        // ONLY THE ONES THAT TOOK SOMETHING. A 19x19 ruler is 361 bodies and a
        // chaining beam reaches thirteen; listing 348 zeroes would bury the
        // thirteen, which is the same reason the debuff table drops the rows a
        // run never touched.
        //
        // MEAN OVER THE RUNS, like every other figure here.
        // WHO FIRED, AND WHAT EACH OF THEM DEALT — the mirror of `bodies`,
        // which cuts the same total by who TOOK it. Both are booked through
        // `ledger::settle`, so the two come to one number.
        //
        // A SEAT NOBODY FIRED FROM IS STILL LISTED, the opposite rule to
        // `bodies`: a roster that shrank to whoever dealt damage would read
        // "the companion fired nothing" and "there is no companion" the same
        // way, and those are different fights.
        "combatants": params.combatant_ids().iter().enumerate()
            .map(|(i, id)| {
                let c = s.by_seat.get(i).copied().unwrap_or_default();
                let runs = f64::from(s.runs.max(1));
                let pellets = f64::from(c.pellets.max(1));
                json!({
                    "id": id,
                    // WHAT IT BROUGHT. The engine knows no weapon names, so the
                    // seat's own id stays a slug and this is what a reader is
                    // shown beside it.
                    "weapon": seat_weapons.get(i).cloned().unwrap_or_default(),
                    "damage": s.mean_damage_by_combatant.0.get(i).copied().unwrap_or(0.0),
                    // WHAT THIS SEAT DID, and every rate here is ITS OWN — a
                    // crit rate is a seat's or it is nobody's. Means over the
                    // runs, like every other figure in this report.
                    "shots": f64::from(c.shots) / runs,
                    "pellets": f64::from(c.pellets) / runs,
                    "crit_rate": f64::from(c.crits) / pellets,
                    "big_crit_rate": f64::from(c.big_crits) / pellets,
                    "crit_tier": f64::from(c.crit_tier_sum) / f64::from(c.crits.max(1)),
                    "procs": f64::from(c.procs) / runs,
                    "reloads": f64::from(c.reloads) / runs,
                    "ammo_spent": r1(c.ammo_spent_milli as f64 / 1000.0 / runs),
                    "transforms": f64::from(c.transforms) / runs,
                    // THE FIGHT'S KILLS ARE THE FIGHT'S; this is what this seat
                    // finished. Without the split every seat claims them all.
                    "finishes": f64::from(c.finishes) / runs,
                })
            })
            .collect::<Vec<_>>(),
        "bodies": std::iter::once((
            arena.target_id.clone(),
            arena.target_at,
            true,
        ))
        .chain(
            arena
                .others
                .iter()
                .map(|f| (f.id.clone(), f.at, false)),
        )
        .enumerate()
        .filter_map(|(i, (id, at, aimed))| {
            let d = s.mean_damage_by_body.0[i];
            (d > 0.0).then(|| json!({
                "id": id,
                "aimed": aimed,
                "at": [at.x, at.y],
                "damage": d,
            }))
        })
        .collect::<Vec<_>>(),
        "target": {
            "name": enemy_name,
            "level": level,
            "steel_path": steel_path,
            "empowered": empowered,
            // What was actually fought, not what was asked for — the default
            // is the unit's own answer, so a caller that said nothing still
            // needs telling which variant it got.
            "eximus": eximus,
            "overguard": og,
            "shield": sh,
            "health": hp,
            "armor": ar,
        },
    });
    report.as_object_mut().expect("simulation report").extend(metric_fields(&s, Some(series)));
    report
}

#[cfg(test)]
mod asset_tests {
    use super::*;
    use crate::panel::panel_json;
    use crate::registry::{assets, weapons};
    use crate::rivens::riven_class;

    fn metrics_match_full_report(metrics: &Value, report: &Value, sample_count: usize) {
        for key in ["score", "score_se", "kills", "dps", "dps_se", "ttk_mean", "ttk_p90", "ttk_mean_se", "first_shot", "first_shot_se", "clear_time_mean", "clear_time_mean_se", "ttk_rate", "clear_time_rate", "ttk_p90_se"] {
            assert_eq!(metrics[key].as_f64().unwrap().to_bits(), report[key].as_f64().unwrap().to_bits(), "{key}");
        }
        for key in ["score_runs", "dps_runs", "ttk_runs", "first_shot_runs", "clear_time_runs"] {
            let bits = |v: &Value| -> Vec<Option<u64>> {
                v[key].as_array().unwrap().iter().map(|n| n.as_f64().map(f64::to_bits)).collect()
            };
            assert_eq!(bits(metrics).len(), sample_count, "{key}");
            assert_eq!(bits(metrics), bits(report), "{key}");
        }
        for key in ["ok", "kills_min", "kills_max", "runs", "work"] {
            assert_eq!(metrics[key], report[key], "{key}");
        }
        assert_eq!(metrics.as_object().unwrap().len(), 25);
        assert!(report["run"].is_array());
    }

    #[test]
    fn gain_metrics_keep_every_sample_and_the_gas_of_the_indexed_runs() {
        let base = json!({
            "weapon": "braton", "mods": ["serration"], "enemy": "thrax_centurion",
            "level": 100, "duration": 4.5, "seed": 0x5EED, "runs": 5,
            "headshot_pct": 50, "run_series": true,
        });
        let mut candidate = base.clone();
        candidate["mods"] = json!(["serration", "split_chamber"]);
        let mut single = base.clone();
        single["runs"] = json!(1);

        for request in [&base, &candidate, &single] {
            let runs = request["runs"].as_u64().unwrap() as u32;
            let mut compact = request.clone();
            compact["metrics_only"] = json!(true);
            let expected_run_gas = simulate_shard_json(request, 0, runs, &mut |_, _| {})["gas"].as_u64().unwrap();

            let mut full_ticks = Vec::new();
            let full = simulate_json_reporting(request, &mut |done, total| full_ticks.push((done, total)));
            let input = ready(&compact, false).unwrap();
            let mut compact_ticks = Vec::new();
            let metrics = simulate_ready(&compact, input, Work::All, &mut |done, total| compact_ticks.push((done, total)));
            assert_eq!(metrics["work"].as_u64(), Some(wfsim_engine::fight::gas::work_of(expected_run_gas, runs)));
            assert_eq!(compact_ticks, (1..=runs).map(|i| (i, runs)).collect::<Vec<_>>());
            assert_eq!(compact_ticks, full_ticks);
            metrics_match_full_report(&metrics, &full, runs as usize);
        }
    }

    #[test]
    fn gain_metrics_keep_prepared_and_fresh_merge_order_and_refusals() {
        let body = json!({
            "weapon": "braton", "mods": ["serration", "split_chamber"], "enemy": "thrax_centurion",
            "level": 100, "duration": 4.5, "seed": 0x5EED, "runs": 6,
            "headshot_pct": 50, "run_series": true,
        });
        let mut compact = body.clone();
        compact["metrics_only"] = json!(true);
        let prepared = PreparedSimulationReport::new(compact.clone()).unwrap();
        // Uneven pieces, delivered out of order. Use the same piece sequence
        // in both reports so a floating-point regrouping cannot pass as parity.
        let pieces: Vec<_> = [(3, 2), (0, 1), (1, 2)].into_iter().map(|(from, count)| {
            let expected = simulate_shard_json(&body, from, count, &mut |_, _| {});
            assert!(expected["gas"].is_u64());
            let measured = prepared.shard_json(from, count, &mut |_, _| {});
            assert_eq!(measured.to_string(), expected.to_string());
            measured
        }).collect();
        let combined = merge_shards(&pieces).unwrap();
        let gas = pieces.iter().map(|p| p["gas"].as_u64().unwrap()).sum::<u64>();
        assert_eq!(combined.gas, gas);
        let full = simulate_merged_json(&body, &pieces);
        let metrics = prepared.merged_json(&pieces);
        assert_eq!(metrics["work"].as_u64(), Some(combined.work()));
        metrics_match_full_report(&metrics, &full, 5);
        let mut complete_request = body.clone();
        complete_request["runs"] = json!(combined.runs);
        let complete = simulate_merged_json(&complete_request, &pieces);
        for key in ["score_se", "dps_se"] {
            assert!(complete[key].as_f64().unwrap() > 0.0);
            assert_eq!(full[key], complete[key], "{key} for the same five runs");
            assert_eq!(metrics[key], complete[key]);
        }
        assert_eq!(simulate_merged_json(&compact, &pieces).to_string(), metrics.to_string());

        let mut bad = body.clone();
        bad["mods"] = json!(["not_a_mod"]);
        let refusal = simulate_json(&bad);
        assert_eq!(refusal["ok"], false);
        bad["metrics_only"] = json!(true);
        assert_eq!(simulate_json(&bad), refusal);
        assert_eq!(PreparedSimulationReport::new(bad.clone()).err(), Some(refusal));
        assert_eq!(simulate_merged_json(&bad, &[json!(null)]), simulate_merged_json(&body, &[json!(null)]));
    }

    #[test]
    fn takedown_reaches_the_report_replay_and_combat_record() {
        let req = json!({
            "weapon": "braton", "mods": [], "enemy": "corrupted_heavy_gunner",
            "level": 200, "eximus": false, "duration": 3.0, "runs": 1, "seed": 17, "replay": true,
            "abilities": [{"id":"takedown","secs":null,"strength":2.6}]
        });
        let mut guarded = req.clone();
        guarded["eximus"] = json!(true);
        let og = simulate_json(&guarded);
        assert!(!og["damage_sources"].as_array().unwrap().iter().any(|s| s["source"] == "Takedown"));
        let report = simulate_json(&req);
        assert!(report.get("error").is_none(), "{report}");
        let packet = report["damage_sources"].as_array().unwrap().iter()
            .find(|s| s["source"] == "Takedown").expect("a beam reached the original contributor");
        let damage = packet["dmg"].as_f64().unwrap();
        assert!(damage > 0.);
        let series = report["replay"]["sources"].as_array().unwrap().iter()
            .find(|s| s["source"] == "Takedown").unwrap();
        assert_eq!(series["dmg"].as_array().unwrap().last().unwrap().as_f64(), Some(damage.round()));
        let log = crate::log::log_json(&req);
        assert!(log["events"].as_array().unwrap().iter()
            .any(|e| e["origin"] == "takedown" && e["type"] == "health_drain"));
    }

    #[test]
    fn magnetic_break_has_its_own_electric_source_in_report_and_replay() {
        let report = simulate_json(&json!({
            "weapon": "kuva_nukor", "mods": ["convulsion", "deep_freeze"],
            "enemy": "crewman", "level": 100, "steel_path": true, "eximus": false,
            "duration": 30.5, "runs": 1, "seed": 17, "replay": true,
        }));
        assert!(report.get("error").is_none(), "{report}");
        let sources = report["damage_sources"].as_array().unwrap();
        let packet = sources.iter().find(|s| s["source"] == "magnetic break").expect("a pool breaks under Magnetic");
        let dot = sources.iter().find(|s| s["source"] == "Electricity").expect("the forced Electricity ticks");
        assert!(packet["dmg"].as_f64().unwrap() > 0.0);
        assert!(dot["dmg"].as_f64().unwrap() > 0.0);
        assert_eq!(packet["by_type"][0]["type"], "Electricity");
        assert_eq!(packet["by_type"][0]["dmg"], packet["dmg"]);
        let replay = report["replay"]["sources"].as_array().unwrap();
        for source in [packet, dot] {
            let series = replay.iter().find(|s| s["source"] == source["source"]).unwrap();
            let last = series["dmg"].as_array().unwrap().last().unwrap().as_f64().unwrap();
            assert_eq!(last, source["dmg"].as_f64().unwrap().round());
        }
        let total: f64 = sources.iter().map(|s| s["dmg"].as_f64().unwrap()).sum();
        let expected = report["sample"]["dps"].as_f64().unwrap() * 30.5;
        assert!((total - expected).abs() < expected * 1e-9);
        assert_eq!(report["kill_timeline"].as_array().unwrap().len(), 31);
        let kills: u64 = report["kill_timeline"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum();
        assert_eq!(kills, report["sample"]["kills"].as_u64().unwrap());
    }

    #[test]
    fn reported_shield_includes_the_resolved_player_aura() {
        let mut request = serde_json::json!({
            "weapon": "braton", "enemy": "crewman", "level": 1,
            "steel_path": false, "eximus": false, "runs": 1, "duration": 1,
        });
        let plain = simulate_json(&request);
        assert!(plain.get("error").is_none(), "{plain}");
        assert_eq!(plain["target"]["shield"], 120.0);
        request["auras"] = serde_json::json!([{ "id": "shield_disruption", "count": 1 }]);
        let reduced = simulate_json(&request);
        assert!(reduced.get("error").is_none(), "{reduced}");
        assert_eq!(reduced["target"]["shield"], 98.0);
    }

    /// Every weapon, mod and arcane in `data/` must have an image entry.
    ///
    /// A missing one does not fail anything at runtime — it renders as
    /// nothing, and the card just looks empty (Verglas Prime and ten mods
    /// shipped that way,). The map is filled by
    /// `scripts/gen_assets.py` from DE's Public Export, so a failure
    /// here is one command away from fixed, and this is what makes anyone
    /// run it.
    /// Every weapon can be given a riven, so every weapon must reach a stat
    /// A FORMATION REACHES THE SIM, and each body in it is wholly its own. The request path for the multi-enemy arena, end to
    /// end: nine bodies at 3 m, the chain spreading into them, and a Primed
    /// Firestorm radius worth four times as much there as it is worth nothing
    /// against one.
    #[test]
    fn a_formation_in_the_request_reaches_the_fight() {
        let grid = |n: usize| -> Vec<serde_json::Value> {
            // Eight neighbours of a body standing at [0, 0.4] — the arena's
            // own opening position — laid out 3 m apart.
            (0..n)
                .map(|i| {
                    let (c, r) = ((i % 3) as f64 - 1.0, (i / 3) as f64);
                    serde_json::json!({ "at": [c * 3.0, 0.4 + r * 3.0] })
                })
                .collect()
        };
        let req = |bodies: Vec<serde_json::Value>| {
            serde_json::json!({
                "weapon": "torid", "mode": "transformed",
                "mods": [], "evolutions": ["torid_evo1_incarnon_form"],
                "enemy": "corrupted_heavy_gunner", "level": 100,
                "runs": 4, "seed": 7, "duration": 6,
                "formation": bodies,
            })
        };
        // DAMAGE, not kills: the claim is that a chain spreads, and a lone
        // unmodded beam does not finish a level-100 body inside six seconds.
        let kpm = |v: &serde_json::Value| -> f64 {
            simulate_json(v).get("dps").and_then(Value::as_f64).unwrap_or(-1.0)
        };
        let raw = simulate_json(&req(Vec::new()));
        assert!(raw.get("error").is_none(), "{raw}");
        let alone = kpm(&req(Vec::new()));
        let crowd = kpm(&req(grid(8)));
        assert!(alone > 0.0, "the lone fight must run: {alone}");
        assert!(
            crowd > alone,
            "a formation must out-kill one body: {crowd} against {alone}"
        );

        // …AND EACH BODY IS ITS OWN. A level-1 neighbour beside a level-9999
        // one is two different fights in one arena, which is the claim that
        // makes this a formation rather than a multiplier.
        let mixed = simulate_json(&serde_json::json!({
            "weapon": "torid", "mode": "transformed", "mods": [],
            "evolutions": ["torid_evo1_incarnon_form"],
            "enemy": "corrupted_heavy_gunner", "level": 100,
            "runs": 2, "seed": 7, "duration": 4,
            "formation": [
                { "at": [3.0, 0.4], "level": 1 },
                { "at": [-3.0, 0.4], "level": 9999, "enemy": "thrax_centurion" },
            ],
        }));
        assert!(mixed.get("error").is_none(), "{mixed}");
        assert!(mixed.get("dps").and_then(Value::as_f64).unwrap_or(-1.0) > 0.0);

        // …AND THE CAP IS REFUSED RATHER THAN TRUNCATED. Derived from the
        // constant, not written out: this test said "at most 50" and broke the
        // day the cap moved, which is the same two-declarations bug the error
        // message itself is now careful to avoid.
        let cap = wfsim_engine::formation::MAX_BODIES;
        let too_many = simulate_json(&req((0..=cap)
            .map(|i| serde_json::json!({ "at": [i as f64 * 3.0, 5.0] }))
            .collect()));
        assert!(
            too_many
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("")
                .contains(&format!("at most {cap}")),
            "{too_many}"
        );
    }

    /// EVERY ENEMY HAS A NAME, AND THE RESULT SAYS WHOSE.
    ///
    /// A formation body was identified only by its index in the request until
    /// 2026-08-17 — enough for the ENGINE, which reads bodies by index and
    /// always will, and not enough for anything that has to talk ABOUT one
    /// ("我们场景的敌人应该要每个都有id，才对"). Every debuff, pool and
    /// DoT was already per body; what was missing was a way to say WHOSE.
    ///
    /// Asserts the three halves that make it useful: a name given is a name
    /// kept, a name omitted is filled in BY POSITION so every scenario written
    /// before ids existed still reads, and the ones that took NOTHING are not
    /// listed — a 19x19 ruler is 361 bodies and a chaining beam reaches
    /// thirteen.
    #[test]
    fn every_enemy_is_named_and_the_result_says_who_took_what() {
        let req = |formation: Vec<serde_json::Value>| {
            serde_json::json!({
                "weapon": "torid", "mode": "transformed",
                "mods": [], "evolutions": ["torid_evo1_incarnon_form"],
                "enemy": "corrupted_heavy_gunner", "level": 40,
                "runs": 3, "seed": 7, "duration": 6,
                "formation": formation,
            })
        };
        // A NAMED ONE beside the target, and two unnamed further out.
        let out = simulate_json(&req(vec![
            serde_json::json!({ "at": [1.5, 0.4], "id": "the-one-i-care-about" }),
            serde_json::json!({ "at": [3.0, 0.4] }),
            serde_json::json!({ "at": [90.0, 90.0] }),
        ]));
        assert!(out.get("error").is_none(), "{out}");
        let bodies = out.get("bodies").and_then(Value::as_array).expect("a roll call");
        let named: Vec<&str> =
            bodies.iter().filter_map(|b| b.get("id").and_then(Value::as_str)).collect();

        // THE AIMED BODY IS `e1` and says so.
        assert_eq!(named.first(), Some(&"e1"), "{named:?}");
        assert_eq!(
            bodies[0].get("aimed").and_then(Value::as_bool),
            Some(true),
            "the first entry is the body the weapon is on"
        );
        // A NAME GIVEN IS A NAME KEPT.
        assert!(named.contains(&"the-one-i-care-about"), "{named:?}");
        // …AND ONE OMITTED IS FILLED IN BY POSITION, from `e2`.
        assert!(named.contains(&"e3"), "the second unnamed body is e3: {named:?}");
        // THE FAR ONE TOOK NOTHING and is therefore not on the roll call: 90 m
        // is outside every radius, chain and sphere this weapon has.
        assert!(!named.contains(&"e4"), "a body that took nothing is not listed: {named:?}");
        // …and every entry that IS listed took something.
        assert!(
            bodies.iter().all(|b| b.get("damage").and_then(Value::as_f64).unwrap_or(0.0) > 0.0),
            "{bodies:?}"
        );
    }

    /// EVERY TOP-LEVEL FIGURE IS A MEAN, and `sample` is the upper-middle run by
    /// the scenario's metric — asserted on the wire, which is what the page and
    /// the board read.
    #[test]
    fn the_response_is_means_and_the_sample_is_the_middle_run_by_the_metric() {
        for (metric, field, series) in [("kpm", "score", "score_runs"), ("dps", "dps", "dps_runs"),
            ("first_shot", "first_shot", "first_shot_runs"), ("ttk", "ttk_mean", "ttk_runs"),
            ("ttk_p90", "ttk_p90", "ttk_runs"), ("clear_time", "clear_time_mean", "clear_time_runs")] {
            let req = serde_json::json!({
                "weapon": "torid", "mode": "transformed",
                "mods": ["serration", "split_chamber"],
                "evolutions": ["torid_evo1_incarnon_form"],
                "enemy": "corrupted_heavy_gunner", "level": 40,
                "runs": 8, "seed": 7, "duration": 10,
                "metric": metric, "run_series": true,
            });
            let r = simulate_json(&req);
            assert!(r.get("error").is_none(), "{r}");
            let mut runs: Vec<f64> =
                r[series].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            assert_eq!(runs.len(), 8, "{metric}: {series}");
            runs.sort_by(f64::total_cmp);
            let mean = if metric == "ttk_p90" { runs[6] } else { runs.iter().sum::<f64>() / 8.0 };
            let top = r[field].as_f64().unwrap_or(f64::NAN);
            assert!((top - mean).abs() <= mean.abs() * 1e-12 + 1e-12, "{metric}: {field} {top} vs mean {mean}");
            runs.sort_by(f64::total_cmp);
            let sample = r["sample"][field].as_f64().unwrap_or(f64::NAN);
            assert!(
                (sample - runs[4]).abs() <= runs[4].abs() * 1e-9 + 1e-9,
                "{metric}: sample {sample} is not the upper middle of {runs:?}"
            );
        }
    }

    /// A NUMBER THAT CROSSES A WORKER BOUNDARY AS TEXT COMES BACK BIT FOR BIT.
    ///
    /// The browser fleet hands every shard over as a string and the scorer
    /// keeps its own in memory, so a parse that is not correctly rounding puts
    /// a different last bit on the page than on the board (`float_roundtrip`
    /// in `Cargo.toml`; docs/WASM.md). Swept over doubles of every magnitude
    /// rather than one fight, which may happen to round-trip.
    #[test]
    fn a_number_read_back_from_text_is_the_same_bits() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..200_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let v = f64::from_bits(x);
            if !v.is_finite() {
                continue;
            }
            let text = serde_json::json!(v).to_string();
            let back: f64 = serde_json::from_str(&text).expect("number text");
            assert_eq!(back.to_bits(), v.to_bits(), "{text} read back as {back:?}");
        }
    }

    /// A FLEET PRODUCES THE SAME REPORT AS ONE WORKER.
    ///
    /// `eight_shards_are_one_run` asserts it of the SUMMARY; this asserts it of
    /// the whole response, which is what a reader sees — every KPI, the damage
    /// meter, the histogram, the roll call, the replay's own frames. A merge
    /// that lost one field would pass the engine's test and still put a
    /// different number on the page.
    ///
    /// It compares the JSON with the replay taken out, because a replay is one
    /// engagement sampled at 600 instants and is not what sharding is about —
    /// the benchmark fight it replays is asserted in the engine.
    ///
    /// NUMBERS ARE COMPARED TO A PART IN 10^12, not bit for bit. Adding a
    /// thousand runs in eight groups and then combining differs from adding
    /// them in one sequence in the last bit or two, because floating-point
    /// addition is not associative. That is arithmetic ORDER and not a
    /// different answer; anything the merge actually lost would be off by far
    /// more than a part in a trillion.
    #[test]
    fn a_fleet_of_shards_reports_what_one_worker_reports() {
        let req = serde_json::json!({
            "weapon": "torid", "mode": "transformed",
            "mods": ["serration", "split_chamber"],
            "evolutions": ["torid_evo1_incarnon_form"],
            "enemy": "corrupted_heavy_gunner", "level": 40,
            "runs": 42, "seed": 7, "duration": 10,
            "formation": [
                { "at": [1.5, 0.4] }, { "at": [-1.5, 0.4] }, { "at": [0.0, 2.0] },
            ],
        });
        let whole = simulate_json(&req);
        assert!(whole.get("error").is_none(), "{whole}");

        // EIGHT SLICES of 42, so the last ones are short — the fleet that
        // actually runs.
        let mut shards = Vec::new();
        let mut at = 0u32;
        for k in 0..8u32 {
            let count = 42 / 8 + u32::from(k < 42 % 8);
            shards.push(simulate_shard_json(&req, at, count, &mut |_, _| {}));
            at += count;
        }
        assert_eq!(at, 42);
        assert!(
            shards.iter().all(|s| s.get("error").is_none()),
            "a shard failed: {shards:?}"
        );
        let merged = simulate_merged_json(&req, &shards);
        assert!(merged.get("error").is_none(), "{merged}");

        let strip = |mut v: Value| -> Value {
            if let Some(o) = v.as_object_mut() {
                o.remove("replay");
            }
            v
        };
        fn same(a: &Value, b: &Value, path: &str) {
            match (a, b) {
                (Value::Number(x), Value::Number(y)) => {
                    let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                    assert!(
                        (x - y).abs() <= y.abs() * 1e-12 + 1e-12,
                        "{path}: {x} vs {y}"
                    );
                }
                (Value::Array(x), Value::Array(y)) => {
                    assert_eq!(x.len(), y.len(), "{path}: length");
                    for (i, (u, v)) in x.iter().zip(y).enumerate() {
                        same(u, v, &format!("{path}[{i}]"));
                    }
                }
                (Value::Object(x), Value::Object(y)) => {
                    let (mut kx, mut ky): (Vec<_>, Vec<_>) =
                        (x.keys().collect(), y.keys().collect());
                    kx.sort();
                    ky.sort();
                    assert_eq!(kx, ky, "{path}: keys");
                    for k in kx {
                        same(&x[k], &y[k], &format!("{path}.{k}"));
                    }
                }
                _ => assert_eq!(a, b, "{path}"),
            }
        }
        same(&strip(merged), &strip(whole), "");
    }

    /// MELEE INFLUENCE IS ON THE BUFF BAR, and locking it open changes the
    /// answer.
    ///
    /// It is a WINDOW rather than a grant, so neither the arcane loop nor the
    /// perk case above saw it and the one arcane a melee build is built around
    /// had no control at all. A fight's average is not what the card is worth
    /// while the window is open, and the reader has to be able to ask for
    /// either.
    #[test]
    fn melee_influence_is_a_buff_a_reader_can_hold_open() {
        // THE RULER'S OWN CROWD, at a level things die at: the window is worth
        // what it spreads, so a fight too small or too short to spread in
        // cannot tell the two apart.
        let req = |buffs: serde_json::Value| {
            let b = wfsim_engine::board::benchmarks::get("standard_multi_target").expect("the ruler");
            let mut m = serde_json::to_value(&b.scenario).expect("a scenario is json");
            let o = m.as_object_mut().expect("a mapping");
            o.insert("weapon".into(), serde_json::json!("praedos"));
            o.insert("mods".into(), serde_json::json!([
                "primed_pressure_point", "sacrificial_steel", "organ_shatter",
                "voltaic_strike", "shocking_touch", "condition_overload", "sovereign_outcast"]));
            o.insert("arcane".into(), serde_json::json!(["melee_influence"]));
            o.insert("arcane_rank".into(), serde_json::json!([5]));
            o.insert("level".into(), serde_json::json!(60));
            o.insert("steel_path".into(), serde_json::json!(false));
            o.insert("runs".into(), serde_json::json!(12));
            if !buffs.is_null() { o.insert("buffs".into(), buffs); }
            m
        };
        let listed: Vec<String> = panel_json(&req(Value::Null))
            .get("buffs")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|b| b.get("id").and_then(Value::as_str))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            listed.iter().any(|id| id == "arcane:melee_influence"),
            "the window has no card: {listed:?}"
        );

        let score = |v: &Value| v.get("score").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let earned = simulate_json(&req(Value::Null));
        let held = simulate_json(&req(serde_json::json!({
            "arcane:melee_influence": { "stacks": 1, "locked": true }
        })));
        assert!(earned.get("error").is_none(), "{earned}");
        assert!(held.get("error").is_none(), "{held}");
        assert!(
            score(&held) > score(&earned),
            "holding the window open bought nothing: {} against {}",
            score(&held),
            score(&earned),
        );

        // …AND ITS COVERAGE IS READ FROM THE FIGHT, not left at zero. The card
        // is a CLOCK, so how much of the engagement it was up for is the whole
        // question a reader brings to it — and a series nothing samples reads
        // as an arcane that never fired.
        let coverage = |v: &Value| {
            // SEAT 0 IS THE WIELDER, on both keys — `buffs` and `stacks` are
            // per seat, and this fight has only the one.
            let rp = v.get("replay")?;
            let roster = rp.get("buffs")?.as_array()?.first()?.as_array()?;
            let i = roster.iter().position(|b| {
                b.get("id").and_then(Value::as_str) == Some("arcane:melee_influence")
            })?;
            let frames = rp.get("stacks")?.as_array()?.first()?.as_array()?.get(i)?.as_array()?;
            let live = frames.iter().filter(|f| f.as_u64().unwrap_or(0) > 0).count();
            Some(100.0 * live as f64 / frames.len().max(1) as f64)
        };
        let mut with_replay = req(Value::Null);
        with_replay
            .as_object_mut()
            .expect("map")
            .insert("replay".into(), serde_json::json!(true));
        let replayed = simulate_json(&with_replay);
        let up = coverage(&replayed).expect("the window has a series");
        assert!(up > 1.0, "the window's coverage read {up:.1}%");
    }

    /// A MELEE WITH EVERY SLOT FILLED SIMULATES — eight mains, an exilus and a
    /// stance, which is TEN mods against the nine innate slots a weapon has.
    ///
    /// The stance is not one of the nine; it has a slot of its own and hands
    /// capacity back rather than taking it. Counted among them, the Forma
    /// planner refused the build — and refused it with an `assert!`, so in the
    /// browser this was a worker that died mid-fight without a word and a quick
    /// calc that sat on "measuring the baseline" for ever. It needed the LAST
    /// main slot and an exilus to reach ten, which is why a build one mod short
    /// of full never found it.
    #[test]
    fn a_melee_with_every_slot_filled_simulates() {
        let out = simulate_json(&serde_json::json!({
            "weapon": "praedos",
            "mods": [
                "primed_pressure_point", "sacrificial_steel", "organ_shatter",
                "voltaic_strike", "shocking_touch", "condition_overload",
                "primed_fury", "molten_impact",   // eight mains
                "conditions_perfection",          // the exilus
                "sovereign_outcast",              // and the stance
            ],
            "enemy": "thrax_centurion",
            "level": 150,
            "duration": 8,
            "runs": 1,
        }));
        assert!(out.get("error").is_none(), "a legal melee build must simulate: {out}");
        assert!(
            out.get("shots").and_then(serde_json::Value::as_f64).unwrap_or(0.0) > 0.0,
            "…and swing: {out}"
        );
    }

    #[test]
    fn incoming_attack_source_must_name_a_body_in_the_formation() {
        let mut v = json!({"weapon":"braton", "enemy":"crewman", "duration":1, "runs":1,
            "incoming_hits":[{"at":0,"damage":10,"blocking":false,"source_body":1}]});
        let rejected = simulate_json(&v);
        assert!(rejected["error"].as_str().is_some_and(|msg| msg.contains("source_body")), "{rejected}");
        v["formation"] = json!([{"at":[2,5]}]);
        assert_eq!(simulate_json(&v)["incoming_damage"]["wielder"], 10.0);
    }

    #[test]
    fn incoming_hits_account_for_the_ally_and_only_fund_a_blocked_heavy() {
        let run = |blocking: bool, ally_distance: Option<f64>, weapon: &str, card: &str| {
            simulate_json(&json!({"weapon":weapon,"mode":"heavy","mods":[card],"duration":10,"runs":1,
                "level":100,"enemy":"crewman","incoming_hits":[{"at":0,"damage":6000,
                    "blocking":blocking,"ally_distance_m":ally_distance}]}))
        };
        let block = run(true, None, "silva_and_aegis", "avenging_truth");
        let unblocked = run(false, None, "silva_and_aegis", "avenging_truth");
        assert_eq!(block["incoming_damage"]["blocked"], 6000.0);
        assert!(block["dps"].as_f64().unwrap() > unblocked["dps"].as_f64().unwrap());
        let near = run(true, Some(12.0), "ack_and_brunt", "electromagnetic_shielding");
        let far = run(true, Some(12.1), "ack_and_brunt", "electromagnetic_shielding");
        assert_eq!(near["incoming_damage"]["wielder"], 3000.0);
        assert_eq!(near["incoming_damage"]["ally"], 3000.0);
        assert_eq!(far["incoming_damage"]["ally"], 6000.0);
    }

    #[test]
    fn the_airborne_shield_throws_damage_without_an_incarnon_cycle() {
        for weapon in ["cobra_and_crane", "cobra_and_crane_prime", "sigma_and_octantis"] {
            let result = simulate_json(&json!({
                "weapon": weapon, "airborne": true, "duration": 8.0, "runs": 1,
                "enemy": "crewman", "level": 100
            }));
            assert!(result["dps"].as_f64().unwrap() > 0.0, "{weapon}");
        }
    }

    #[test]
    fn carried_ripkas_applies_to_pinning_bolts_on_a_susceptible_corpse() {
        let run = |enemy| simulate_json(&json!({
            "weapon": "boltor_prime", "mods": ["serration"], "enemy": enemy, "level": 1,
            "duration": 12, "runs": 1,
            "carried_melee": {"weapon": "ripkas", "mods": ["amalgam_ripkas_true_steel"]}
        }));
        let crew = run("crewman");
        assert!(crew["dismembered_corpses"].as_f64().unwrap() > 0.0);
        let vip = run("demolisher_devourer");
        assert_eq!(vip["dismembered_corpses"], 0.0);
    }

    #[test]
    fn a_gliding_slam_shatters_its_own_glass() {
        let run = |gliding| simulate_json(&json!({"weapon":"vitrica","mode":"heavy_slam",
            "eximus":false,"aim_gliding":gliding,"duration":16,"runs":1,"enemy":"crewman","level":150}));
        let plain = run(false);
        let glass = run(true);
        assert!(plain["dps"].as_f64().unwrap() > 0.0);
        assert_eq!(plain["field_ticks"], 0.0);
        assert!(glass["field_ticks"].as_f64().unwrap_or_default() > 0.0, "{glass}");
    }

    #[test]
    fn ripkas_reports_the_severed_crewman_independently_of_kills() {
        let run = |mods: &[&str]| simulate_json(&json!({
            "weapon": "ripkas", "mods": mods, "enemy": "crewman",
            "level": 1, "duration": 6, "runs": 1
        }));
        let plain = run(&[]);
        let geared = run(&["amalgam_ripkas_true_steel"]);
        assert_eq!(plain["kills"], 1.0);
        assert_eq!(plain["dismembered_corpses"], 0.0);
        assert_eq!(geared["kills"], 1.0);
        assert_eq!(geared["dismembered_corpses"], 1.0);
    }

    /// THE MULTI-TARGET RULER RUNS, AND IT MEASURES THE CROWD.
    ///
    /// A benchmark is a yaml the engine never type-checks — its `scenario` is a
    /// free-form map on purpose, so a field added to scenarios needs no second
    /// definition — which means the only thing that can say a ruler is WELL
    /// FORMED is running it. This does, through the same `simulate_json` every
    /// module goes through, and it asserts the two claims the file makes:
    ///
    ///   · the crowd is REAL — cols x rows bodies, expanded from three numbers;
    ///   · and it is what is being measured — a chaining weapon scores far
    ///     higher here than under the single-target ruler, on the same build.
    ///
    /// Cheap terms (a short fight, few runs), because the claim is about the
    /// SHAPE of the fight and not about the board's precision.
    #[test]
    fn the_standard_multi_target_ruler_runs_and_measures_the_crowd() {
        let bench = wfsim_engine::board::benchmarks::get("standard_multi_target").expect("the ruler exists");
        let single =
            wfsim_engine::board::benchmarks::get("standard_single_target").expect("its companion exists");
        // THE RULER'S OWN SCENARIO, with only the cost terms overridden.
        let req = |b: &wfsim_engine::board::benchmarks::Benchmark| {
            let raw = serde_json::to_value(&b.scenario).expect("a scenario is json");
            let mut m = wfsim_engine::board::benchmarks::scenario_for(&raw, "torid");
            let o = m.as_object_mut().expect("a mapping");
            o.insert("weapon".into(), serde_json::json!("torid"));
            o.insert("mode".into(), serde_json::json!("transformed"));
            o.insert("mods".into(), serde_json::json!([]));
            o.insert(
                "evolutions".into(),
                serde_json::json!(["torid_evo1_incarnon_form"]),
            );
            // A level the beam can actually move, so the comparison is not two
            // zeros; and a short cheap fight.
            o.insert("level".into(), serde_json::json!(60));
            o.insert("duration".into(), serde_json::json!(8));
            o.insert("runs".into(), serde_json::json!(4));
            m
        };
        let crowd = simulate_json(&req(bench));
        assert!(crowd.get("error").is_none(), "{crowd}");

        // COLS x ROWS BODIES, AND THE YAML SAYS THREE NUMBERS. The expansion
        // happens once, where the yaml becomes a scenario (`board::benchmarks`),
        // so what this ruler HOLDS by the time anything reads it is bodies —
        // which is also what lets the canvas draw the crowd it is about to
        // simulate. The size is read from the RAW yaml, so a resized grid needs
        // no edit here.
        let raw: serde_norway::Value = serde_norway::from_str(
            wfsim_engine::data::file("benchmarks/standard_multi_target.yaml").expect("the ruler's file"),
        )
        .expect("the ruler parses");
        let grid = &raw["scenario"]["formation_grid"];
        let side = |k: &str| grid[k].as_u64().expect("cols and rows") as usize;
        let n = bench
            .scenario
            .get("formation")
            .and_then(|f| f.as_sequence())
            .map_or(0, |a| a.len());
        assert_eq!(n, side("cols") * side("rows") - 1, "every cell is a body, one of them the aimed one");
        assert!(
            bench.scenario.get("formation_grid").is_none(),
            "the shorthand must not survive into the scenario"
        );

        // …AND THE CROWD IS WHAT IT MEASURES.
        let lone = simulate_json(&req(single));
        assert!(lone.get("error").is_none(), "{lone}");
        let dps = |v: &Value| v.get("dps").and_then(Value::as_f64).unwrap_or(-1.0);
        assert!(
            dps(&crowd) > dps(&lone) * 1.5,
            "a chaining weapon must score far higher on the group ruler: {} against {}",
            dps(&crowd),
            dps(&lone)
        );
    }

    /// A BODY THE PAGE BUILT IS A BODY THE FIGHT ACCEPTS — the shape the canvas
    /// actually sends, blanks and all.
    ///
    /// It failed with `unknown enemy: ` and nothing after the colon: the page stores a body's unit as `""` for "same as the
    /// target", which is what EVERY body a formation is built from carries, and
    /// the parser read the empty string as a name. Absent and blank are one
    /// state, and it means the aimed body's.
    #[test]
    fn a_body_with_blank_fields_takes_the_aimed_bodys() {
        let run = |body: serde_json::Value| {
            simulate_json(&serde_json::json!({
                "weapon": "torid", "mode": "transformed", "mods": [],
                "evolutions": ["torid_evo1_incarnon_form"],
                "enemy": "corrupted_heavy_gunner", "level": 100,
                "runs": 2, "seed": 7, "duration": 4,
                "formation": [body],
            }))
        };
        // EXACTLY WHAT THE CANVAS SENDS.
        let page = run(serde_json::json!({ "at": [3.0, 0.4], "enemy": "", "level": null }));
        assert!(page.get("error").is_none(), "{page}");
        // …and it is the same fight as naming nothing at all.
        let bare = run(serde_json::json!({ "at": [3.0, 0.4] }));
        assert_eq!(page.get("dps"), bare.get("dps"), "blank must mean absent");
        // …while a REAL id is still honoured, and a wrong one still refused.
        let named = run(serde_json::json!({ "at": [3.0, 0.4], "enemy": "thrax_centurion" }));
        assert!(named.get("error").is_none(), "{named}");
        let wrong = run(serde_json::json!({ "at": [3.0, 0.4], "enemy": "no_such_unit" }));
        assert!(
            wrong.get("error").and_then(Value::as_str).unwrap_or("").contains("no_such_unit"),
            "{wrong}"
        );
    }

    /// AIM IS A DIRECTION, and the request may name a PLACE rather than a body.
    /// Aiming at the floor short of an enemy still hits it; aiming at floor
    /// that crosses nobody is refused, in words, rather than silently fought.
    #[test]
    fn an_aim_point_decides_which_body_the_beam_is_on() {
        let run = |aim: [f64; 2]| {
            simulate_json(&serde_json::json!({
                "weapon": "torid", "mode": "transformed", "mods": [],
                "evolutions": ["torid_evo1_incarnon_form"],
                "enemy": "corrupted_heavy_gunner", "level": 100,
                "runs": 2, "seed": 7, "duration": 4,
                "player_at": [0.0, 0.0], "target_at": [0.0, 20.0],
                "formation": [{ "at": [0.0, 10.0] }],
                "aim_at": aim,
            }))
        };
        // Straight down the line: the body at 10 m is in FRONT of the one at
        // 20, so it is the one the beam is on.
        let near = run([0.0, 30.0]);
        assert!(near.get("error").is_none(), "{near}");
        // …AND AIMED AT BARE FLOOR IT IS A LEGAL SHOT THAT MISSES. It was refused for a day, which was wrong twice over: a
        // miss is an answer, and aiming BESIDE a crowd so the splash catches
        // more of it is a tactic rather than a mistake.
        let miss = run([40.0, 0.1]);
        assert!(miss.get("error").is_none(), "a shot at bare floor is legal: {miss}");
        let (hit, floor) = (
            near.get("dps").and_then(Value::as_f64).unwrap_or(-1.0),
            miss.get("dps").and_then(Value::as_f64).unwrap_or(-1.0),
        );
        assert!(
            floor >= 0.0 && floor < hit,
            "pointing at nobody must deal less than pointing at somebody: {floor} vs {hit}"
        );
    }

    /// pool. `riven_class` walks outward from the narrowest mod pool and stops
    /// at the first one that has stats — with none, it returns "" and the
    /// editor renders a riven with NOTHING to roll, which is how the Larkspur
    /// Prime shipped until `data/rivens/archgun.yaml` existed. The next class added lands here instead of in the UI.
    ///
    /// EXCEPT A WEAPON THIS APP CANNOT MOD AT ALL. The Deconstructor pair
    /// declares no mod pool, and a weapon with no mod pool reaches no riven
    /// pool either — one absence rather than two bugs. The exemption is keyed
    /// on that empty pool rather than on the two ids, so the next unmoddable
    /// weapon needs no list here.
    #[test]
    fn every_weapon_reaches_a_riven_stat_pool() {
        let mut orphans: Vec<String> = Vec::new();
        for w in weapons() {
            // The ENTRY's own `mod_pools`, not `WeaponInfo`'s — that one is
            // derived and carries the SLOT ("sentinel"), so it is never empty
            // and this skip would never fire off it.
            let unmoddable = wfsim_engine::data::weapons::spec(&w.id)
                .is_some_and(|s| s.mod_pools.is_empty());
            if unmoddable || wfsim_engine::data::weapons::spec(&w.id).is_some_and(|s| s.no_riven) {
                continue;
            }
            let class = riven_class(w);
            let n = wfsim_engine::build::rivens::pool(&class).len();
            // What is left after the weapon's own exclusions is what the
            // editor actually offers — a pool the weapon excludes down to
            // nothing is the same empty card by another route.
            let excluded = wfsim_engine::build::rivens::excluded_for(&w.id).len();
            if n == 0 || n <= excluded {
                orphans.push(format!("{} (pools {:?} -> {class:?}, {n} stats, {excluded} excluded)",
                    w.id, w.mod_pools));
            }
        }
        assert!(orphans.is_empty(), "weapons with no riven stats: {orphans:#?}");

        // …and the exemption stays SMALL and deliberate. An empty mod pool is
        // the strongest statement a weapon entry can make — nothing can be
        // built on it — so it is never the quiet default for a weapon whose
        // pool somebody forgot to fill in.
        let unmoddable: Vec<&str> = weapons()
            .iter()
            .filter(|w| wfsim_engine::data::weapons::spec(&w.id)
                .is_some_and(|s| s.mod_pools.is_empty()))
            .map(|w| w.id.as_str())
            .collect();
        assert!(
            unmoddable.is_empty(),
            "a weapon with NO mod pool is a weapon this app cannot build at all: {unmoddable:?}"
        );
    }

    #[test]
    fn every_data_entry_has_an_image() {
        let a = assets();
        let mut missing: Vec<String> = Vec::new();
        for w in weapons() {
            if !a.weapons.contains_key(&w.id) {
                missing.push(format!("weapon {}", w.id));
            }
        }
        for class in wfsim_engine::data::mods::classes() {
            for m in wfsim_engine::data::mods::class_pool(class) {
                if !a.mods.contains_key(m.id) {
                    missing.push(format!("mod {}", m.id));
                }
            }
        }
        for slot in wfsim_engine::data::arcanes::slots() {
            for arc in wfsim_engine::data::arcanes::slot_pool(slot) {
                if !a.arcanes.contains_key(arc.id.as_str()) {
                    missing.push(format!("arcane {}", arc.id));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "no image in data/assets.yaml for {} entries: {}
             run `python scripts/gen_assets.py --write`",
            missing.len(),
            missing.join(", ")
        );
    }
}

#[cfg(test)]
mod form_tests {
    use super::*;
    use crate::panel::panel_json;
    use crate::registry::weapons;

    fn sim(weapon: &str, form: &str) -> Value {
        simulate_json(&json!({
            "weapon": weapon, "form": form, "mods": [], "arcane": "none",
            "enemy": "thrax_centurion", "duration": 30.0, "runs": 8,
            "headshot_pct": 100.0, "seed": 7,
        }))
    }

    /// **A LIST THAT SWITCHES MODES IS PLAYED**, with the other mode built from
    /// the same request, and refused on a weapon that states no switch time.
    #[test]
    fn a_list_that_switches_modes_is_played_and_needs_a_switch_time() {
        let run = |weapon: &str, apl: Value| {
            let mut q = json!({
                "weapon": weapon, "form": "base", "mods": [], "arcane": "none",
                "enemy": "thrax_centurion", "duration": 30.0, "runs": 4, "seed": 7,
            });
            q["apl"] = apl;
            simulate_json(&q)
        };
        let switch = json!([{ "action": { "do": "switch_mode", "form": "alt_fire" }, "when": { "if": "always" } }]);
        let plain = run("haalvu", json!([]));
        let switched = run("haalvu", switch.clone());
        assert!(switched.get("error").is_none(), "{switched}");
        assert!(switched["apl"].to_string().contains("switch_mode,form=alt_fire"), "{}", switched["apl"]);
        assert_ne!(switched["dps"], plain["dps"], "the burst fired after the switch");
        let refused = run("zarr", switch);
        assert!(refused["error"].as_str().is_some_and(|e| e.contains("no time to switch")), "{refused}");
    }

    /// EVERY HIT A HEADSHOT WHILE CHARGING, AND ONLY THEN: a weakpoint-fed
    /// gauge at 0% headshots never fills, the same fight with the option on
    /// does, and the Incarnon form then fires at the fight's own 0% — so it
    /// deals less than a fight at 100% throughout.
    #[test]
    fn the_aim_while_charging_the_gauge_is_the_scenarios_own() {
        let run = |extra: Value| {
            let mut q = json!({
                "weapon": "braton", "form": "incarnon_cycle", "mods": [], "arcane": "none",
                "enemy": "thrax_centurion", "level": 9999, "duration": 30.0,
                "runs": 8, "headshot_pct": 0.0, "seed": 7,
            });
            for (k, x) in extra.as_object().expect("object") {
                q[k] = x.clone();
            }
            simulate_json(&q)
        };
        let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let body = run(json!({}));
        let charging = run(json!({ "gauge_charging_headshots": true }));
        let heads = run(json!({ "headshot_pct": 100.0 }));
        assert_eq!(n(&body, "transforms"), 0.0, "a gauge filled with no weak point hit");
        assert!(n(&charging, "transforms") > 0.0, "charging on the head never filled it");
        assert!(n(&charging, "dps") < n(&heads, "dps"), "the Incarnon form fired at 100% too");
    }

    /// A GAUGE FED BY KILLS IS WORTH WHAT THE FIGHT LETS YOU EARN.
    ///
    /// The Mausolon's alt-fire costs five kills with the primary (wiki), which
    /// is the first gauge in the roster that a HIT cannot fill. That makes it
    /// the one cycle whose availability is a property of the TARGET rather
    /// than of the build, and this is the assertion the machinery could not
    /// make before: same weapon, same mods, same seed, two enemy levels, and
    /// the cycle appears in one and is unreachable in the other.
    ///
    /// The negative half is the real one. A weakpoint- or hit-fed gauge fills
    /// against anything you can shoot, so every existing cycle test passes at
    /// any level; if the Mausolon's charged off hits too, the level-9999 case
    /// would transform just as happily and the run below would be identical to
    /// the base one. It is not.
    #[test]
    fn a_kill_fed_gauge_is_unreachable_against_a_target_that_does_not_die() {
        let run = |form: &str, level: u32| {
            simulate_json(&json!({
                "weapon": "mausolon", "form": form, "mods": [], "arcane": "none",
                "enemy": "thrax_centurion", "level": level, "duration": 30.0,
                "runs": 8, "headshot_pct": 0.0, "seed": 7,
            }))
        };
        let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);

        // KILLABLE: the laser arrives, repeatedly.
        let easy = run("gauge_cycle", 1);
        assert!(n(&easy, "transforms") > 0.0, "no laser at level 1: {}", n(&easy, "transforms"));
        // ...and it is worth something — the cycle is not the base fight.
        let easy_base = run("base", 1);
        assert!(
            (n(&easy, "dps") - n(&easy_base, "dps")).abs() > 1e-6,
            "the cycle changed nothing: {} vs {}",
            n(&easy, "dps"),
            n(&easy_base, "dps")
        );

        // UNKILLABLE IN PRACTICE: nothing dies inside the engagement, so the
        // gauge never fills and the cycle degenerates to the base form. Not an
        // approximation — the same number, because it is the same fight.
        let hard = run("gauge_cycle", 9999);
        let hard_base = run("base", 9999);
        assert_eq!(n(&hard, "transforms"), 0.0, "a laser nobody paid for");

        // AND THE LASER LIFTS. An independent proc leaves no trace in the
        // damage — its whole payload is that Condition Overload counts it — so
        // the replay's debuff table is the one place it can be falsified: the
        // row must move in the run that fires a laser and stay flat in the run
        // that never earns one. Same weapon, same seed; the only difference is
        // whether the gauge filled.
        let lifted_row = |v: &Value| -> u64 {
            let rep = &v["replay"];
            let i = rep["debuffs"]
                .as_array()
                .expect("the roster is always sent")
                .iter()
                .position(|d| d["id"] == "lifted")
                .expect("lifted has a row of its own");
            // `dstacks` is per BODY since 2026-08-17, and `[0]` is the AIMED
            // one — which is the body this test is about.
            rep["dstacks"][0][i]
                .as_array()
                .expect("one series per row")
                .iter()
                .filter(|x| x.as_u64().unwrap_or(0) > 0)
                .count() as u64
        };
        // EIGHT FIGHTS, each replayed as its own benchmark. At level 1 the laser
        // kills what it lifts, so one fight's frames can fall between the stacks
        // entirely; the claim is about the attack, not about one run's luck.
        let replayed = |form: &str, duration: f64| -> u64 {
            (1..=8u64)
                .map(|seed| {
                    lifted_row(&simulate_json(&json!({
                        "weapon": "mausolon", "form": form, "mods": [], "arcane": "none",
                        "enemy": "thrax_centurion", "level": 1, "duration": duration,
                        "runs": 1, "headshot_pct": 0.0, "seed": seed, "replay": true,
                    })))
                })
                .sum()
        };
        // SIXTY SECONDS, and the reason is worth writing down: at thirty this
        // unmodded weapon earns its fifth kill so late that it transmutes and
        // the engagement ends before the 0.8 s charge completes — `transforms`
        // reads 1 and no laser was ever fired. A gauge bought with kills is
        // the first mechanic here that can be REACHED and still not PAY, which
        // is exactly what a player at low build strength experiences.
        assert!(replayed("gauge_cycle", 60.0) > 0, "the laser did not lift");
        // THE NEGATIVE CONTROL IS THE AUTO FIRE, not the level: only the
        // alt-fire's explosion declares `independent_procs: [lifted]`, so a
        // weapon firing its belt all engagement must never light this row —
        // which is what proves the proc is tied to the ATTACK that declares it
        // and not to the weapon.
        assert_eq!(replayed("base", 60.0), 0, "the auto fire lifted");
        assert!(
            (n(&hard, "dps") - n(&hard_base, "dps")).abs() < 1e-9,
            "an unfilled gauge is the base fight: {} vs {}",
            n(&hard, "dps"),
            n(&hard_base, "dps")
        );
    }

    /// ASKING FOR A FORM IS ENOUGH — the evolution that IS that form is
    /// implied, not demanded.
    ///
    /// This is the state the page STARTS in: no evolutions chosen. Falling back
    /// to the base form for every request gives all three options one number
    /// while the control says otherwise.
    ///
    /// Implying it is exact rather than generous: tier 1 is `selection: fixed`
    /// on every Incarnon ladder — not a choice but what installing the Genesis
    /// grants — and it applies no stat, so the numbers below are IDENTICAL to
    /// the same request with the evolution named explicitly. That equality is
    /// the real assertion; three different numbers alone would not prove the
    /// implication is free.
    #[test]
    fn a_form_request_implies_its_own_unlock() {
        let dps = |v: &Value| v.get("dps").and_then(Value::as_f64).unwrap_or(0.0);
        let with_evo = |form: &str| {
            simulate_json(&json!({
                "weapon": "boar_prime", "form": form, "mods": [], "arcane": "none",
                "evolutions": ["boar_prime_evo1_incarnon_form"],
                "enemy": "thrax_centurion", "duration": 30.0, "runs": 8,
                "headshot_pct": 100.0, "seed": 7,
            }))
        };
        let (base, inc, cyc) = (sim("boar_prime", "base"), sim("boar_prime", "incarnon"),
                                sim("boar_prime", "incarnon_cycle"));
        // Three options, three fights — which is BEST depends on the build, so
        // no ordering is asserted, only that the choice does something.
        for (a, b) in [(&base, &inc), (&base, &cyc), (&inc, &cyc)] {
            assert!((dps(a) - dps(b)).abs() > 1e-6, "{} vs {}", dps(a), dps(b));
        }
        // ...and naming the evolution changes nothing, because it carries none.
        for form in ["base", "incarnon", "incarnon_cycle"] {
            assert!(
                (dps(&sim("boar_prime", form)) - dps(&with_evo(form))).abs() < 1e-9,
                "{form}: implying the unlock is not the same as naming it"
            );
        }
    }

    /// A weapon is fired in ITS OWN forms, with ITS OWN evolutions. Both used
    /// to leak across weapons from the same place — a request that named
    /// neither got Dual Toxocyst's evolutions and, for anything but `base`,
    /// an Incarnon cycle built on a borrowed gauge. A bow has neither, so it
    /// is the case that shows both.
    #[test]
    fn a_weapon_never_inherits_another_weapons_form_or_evolutions() {
        // The gauge one first: asking a bow for the two-form cycle cannot
        // produce a transformation, because it has nothing to transform into.
        for form in ["charged", "base", "incarnon_cycle", "primary", ""] {
            let r = sim("cernos_prime", form);
            assert_eq!(r["ok"], json!(true), "form {form}");
            assert_eq!(r["transforms"].as_f64(), Some(0.0), "bow transformed on form {form}");
        }
        assert_eq!(sim("verglas_prime", "incarnon_cycle")["transforms"].as_f64(), Some(0.0));

        // ...and the POSITIVE case, because "0 transforms" is also what a
        // weapon that IS supposed to cycle looks like when its base entry was
        // never wired to its Incarnon entry. Boar Prime shipped that way for
        // an afternoon: the second weapon file existed, the evolutions
        // existed, and `transforms_to` did not — so the cycle silently ran the
        // base form and reported a number that looked fine on its own.
        let cycled = simulate_json(&json!({
            "weapon": "boar_prime", "form": "incarnon_cycle", "mods": [],
            "evolutions": ["boar_prime_evo1_incarnon_form"],
            "enemy": "thrax_centurion", "duration": 120.0, "runs": 4,
            "headshot_pct": 100.0, "seed": 7,
        }));
        assert_eq!(cycled["ok"], json!(true));
        assert!(
            cycled["transforms"].as_f64().unwrap_or(0.0) > 0.0,
            "Boar Prime's Incarnon cycle never transformed — is `transforms_to` wired? got {}",
            cycled["transforms"]
        );

        // The evolution one: an unstated `evolutions` key falls back to the
        // historical Dual Toxocyst build, which must reduce to nothing here.
        // Cernos Prime's unmodded base is 184 per arrow (3 x 184 = the 552 the
        // wiki quotes); Dual Toxocyst's Commodore's Fortune would add 50.
        let bow = sim("cernos_prime", "charged");
        let base_of = |r: &Value| r["panel"]["total"].as_f64().expect("a base damage");
        assert!((base_of(&bow) - 184.0).abs() < 1e-6, "{}", base_of(&bow));
        assert_eq!(bow["panel"]["multishot"], json!(3.0));
        assert_eq!(bow["panel"]["crit_chance"], json!(f64::from(0.35_f32)));

        // Both bow forms are the same weapon: half the base damage per arrow,
        // and the tap fires more often for it (no draw, wiki Fire Rate's bow
        // formula) — the trade that makes tapping a real pattern.
        let tapped = sim("cernos_prime", "base");
        assert!((base_of(&tapped) - 92.0).abs() < 1e-6, "{}", base_of(&tapped));
        let (drawn_shots, tapped_shots) = (bow["shots"].as_f64(), tapped["shots"].as_f64());
        assert_eq!(drawn_shots, Some(26.0), "first draw at 0.5 s, then 1.15 s per arrow");
        assert_eq!(tapped_shots, Some(47.0), "30 s / 0.65 + 1");
    }

    /// Evolutions are a LADDER, not a menu: tier N needs tier N-1 installed.
    /// The UI locks the rows, but a preset saved before the rule existed can
    /// still name a tier-4 perk with nothing under it — that build is not
    /// weaker, it is unreachable, so its orphans are dropped rather than
    /// priced. Commodore's Fortune (tier 4, +20% base crit) shows it: alone it
    /// must change nothing, and only the full 1-2-3-4 chain may pay out.
    /// A MELEE BUILD IS TEN IDS, AND ALL TEN ARE LEGAL.
    ///
    /// Eight main slots, one exilus and a STANCE beside them — the stance is a
    /// slot of its own, so counting the flat list refused the full build
    /// outright. `board::builds::validate_with` has subtracted the stances before
    /// comparing since the slot landed, and the panel does the same
    /// subtraction now.
    ///
    /// …AND ONE STANCE, because there is one slot: two is a build nobody can
    /// hold, and it is refused rather than resolved with the second ignored.
    #[test]
    fn a_stance_is_not_one_of_the_nine_and_two_are_refused() {
        let ok = |mods: &[&str]| panel_json(&json!({ "weapon": "magistar", "mods": mods }))["ok"] == true;
        let eight = [
            "sacrificial_steel", "sacrificial_pressure", "killing_blow", "organ_shatter",
            "seismic_wave", "corrupt_charge", "gladiator_might", "primed_fever_strike",
        ];
        let with = |extra: &[&'static str]| -> Vec<&'static str> {
            [eight.as_slice(), extra].concat()
        };
        assert!(ok(&with(&[])), "eight is a build");
        assert!(ok(&with(&["motus_impact", "shattering_storm"])), "…and so is eight, exilus, stance");
        assert!(
            !ok(&with(&["motus_impact", "shattering_storm", "crushing_ruin"])),
            "two stances is one slot too many",
        );
    }

    /// Bare inputs run only where their own package timeline is complete.
    #[test]
    fn bare_combo_availability_follows_the_weapon_timeline() {
        let sim = |weapon: &str, mode: &str, mods: &[&str]| {
            simulate_json(&json!({ "weapon": weapon, "mode": mode, "mods": mods, "runs": 1 }))
        };
        let refused = |r: &Value| r["error"].as_str().is_some_and(|e| e.contains("no stance in the slot"));
        for mode in ["base", "forward", "block", "block_forward"] {
            for weapon in ["praedos", "magistar"] {
                let result = sim(weapon, mode, &[]);
                assert_eq!(result["ok"], true, "{weapon}/{mode}: {result}");
            }
        }
        for mode in ["block", "block_forward"] {
            assert!(refused(&sim("corufell_prime", mode, &[])), "{mode} has no bare package input");
            assert!(!refused(&sim("magistar", mode, &["crushing_ruin"])), "{mode} with a stance");
        }
        for mode in ["heavy", "slide", "heavy_slam"] {
            assert!(!refused(&sim("magistar", mode, &[])), "{mode} needs no stance");
        }
        assert!(!refused(&sim("valkyr_talons", "base", &["hysteria"])), "a fixed stance is seated");
        // …AND THE REPLAY ASKS THE SAME QUESTION, through the same resolution.
        let log = crate::log::log_json(&json!({ "weapon": "praedos", "mode": "base", "mods": [], "run": [0, 0] }));
        assert_eq!(log["ok"], true, "{log}");
    }

    /// A SET THAT ENHANCES ITS OWN MEMBERS SAYS SO ON THE CARD, and says it
    /// while the set is still SHORT.
    ///
    /// What a Sacrificial mod is worth depends on what is beside it, which is
    /// the one question this list exists to answer. Drawn dim at one card — the
    /// reader can see the 25% they are one card away from — and lit on both,
    /// on BOTH rows, because the set enhances every member and not the newcomer.
    #[test]
    fn a_self_scaling_set_states_itself_on_every_member() {
        let row = |mods: &[&str]| -> Vec<(String, bool)> {
            let p = panel_json(&json!({ "weapon": "magistar", "mods": mods }));
            p["conditionals"]
                .as_array()
                .expect("conditionals")
                .iter()
                .filter(|c| c["desc"].as_str().is_some_and(|d| d.contains("Sacrificial set")))
                .map(|c| {
                    (c["mod"].as_str().unwrap_or_default().to_string(), c["active"] == true)
                })
                .collect()
        };
        let alone = row(&["sacrificial_steel"]);
        assert_eq!(alone.len(), 1, "the one card still states the set: {alone:?}");
        assert!(!alone[0].1, "…and states that it is not paying yet");

        let pair = row(&["sacrificial_steel", "sacrificial_pressure"]);
        assert_eq!(pair.len(), 2, "both members carry the row: {pair:?}");
        assert!(pair.iter().all(|(_, on)| *on), "…and both are paying: {pair:?}");
    }

    #[test]
    fn an_unstated_tier_holds_its_first_option() {
        let with = |evos: Value| {
            let p = panel_json(&json!({ "weapon": "torid", "evolutions": evos }));
            // Crit chance rides the projectile, so it is a row of the "direct
            // hit" PART rather than of the weapon block.
            p["forms"][0]["parts"][0]["stats"]
                .as_array()
                .expect("stat rows")
                .iter()
                .find(|r| r["key"] == json!("crit_chance"))
                .expect("a crit chance row")["final"]
                .as_str()
                .expect("a formatted crit chance")
                .to_string()
        };
        let complete = |ids: &[&str]| json!(wfsim_engine::data::evolutions::complete("torid", ids));
        assert_eq!(with(json!([])), with(complete(&[])), "nothing named is every default");
        assert_eq!(
            with(json!(["torid_commodores_fortune"])),
            with(complete(&["torid_commodores_fortune"])),
            "tier 4 named, tiers 1-3 their defaults"
        );
        // Order in the array is the client's, not the tiers' — the whole
        // chain counts however it arrives.
        let full = json!([
            "torid_commodores_fortune", "torid_extended_volley",
            "torid_final_fusillade", "torid_evo1_incarnon_form",
        ]);
        assert_eq!(with(full), "35.0%", "the full chain did not pay out");
    }

    /// The registry publishes what each weapon actually has: its own forms,
    /// and separately whether any of them is transformed into.
    #[test]
    fn the_registry_publishes_each_weapons_own_forms() {
        let ids = |w: &WeaponInfo| w.forms.iter().map(|(i, _, _)| *i).collect::<Vec<_>>();
        let get = |id: &str| weapons().iter().find(|w| w.id == id).expect(id);

        let bow = get("cernos_prime");
        assert_eq!(ids(bow), ["charged", "base"], "the arsenal's form first");
        assert!(!bow.has_cycle, "two forms, but nothing to transform into");

        let torid = get("torid");
        assert_eq!(ids(torid), ["base", "incarnon"]);
        assert!(torid.has_cycle);

        let verglas = get("verglas_prime");
        assert_eq!(ids(verglas), ["base"]);
        assert!(!verglas.has_cycle);
    }
}

#[cfg(test)]
mod valence_formation_blocks_attrition {
    
    use serde_json::json;

    fn dps(evolutions: &[&str], augment: bool) -> f64 {
        let req = json!({
            "weapon": "laetum",
            "mode": "base",
            "mods": [],
            "evolutions": evolutions,
            "arcane": ["none"],
            // NO HEADSHOTS: this is about the status half of the condition, and
            // a crit or a head would be a second reason for the perk not to arm.
            "headshot_pct": 0,
            "abilities": if augment {
                json!([{ "id": "valence_formation", "element": "heat" }])
            } else {
                json!([])
            },
            "ability_strength": 1.0,
            "runs": 120,
            "seed": 3,
        });
        let out = super::simulate_json(&req);
        assert!(out.get("ok").and_then(serde_json::Value::as_bool).unwrap_or(false),
            "simulate refused: {out}");
        out.get("dps").and_then(serde_json::Value::as_f64).expect("dps")
    }

    /// Tiers 1-4, and at tier 5 a perk the fight cannot feel (Reaper's
    /// Plenty buys ammo against an infinite reserve) — an unstated tier 5
    /// would hold its default, Devouring Attrition, which pays out.
    const LADDER: [&str; 5] = [
        "laetum_evo1_incarnon_form",
        "laetum_marksmans_hand",
        "laetum_feather_of_justice",
        "laetum_caput_mortuum",
        "laetum_reapers_plenty",
    ];

    fn with_perk() -> Vec<&'static str> {
        let mut v = LADDER[..4].to_vec();
        v.push("laetum_overwhelming_attrition");
        v
    }

    #[test]
    fn the_perk_is_worth_a_lot_without_the_augment() {
        let plain = dps(&LADDER, false);
        let perked = dps(&with_perk(), false);
        assert!(perked > plain * 5.0,
            "Overwhelming Attrition should dominate a bare Laetum: {plain} -> {perked}");
    }

    #[test]
    fn and_worth_exactly_nothing_with_it() {
        let plain = dps(&LADDER, true);
        let perked = dps(&with_perk(), true);
        // EXACTLY nothing, not approximately: the buff never arms, so the two
        // runs are the same fight with the same dice.
        assert_eq!(
            plain, perked,
            "a guaranteed status leaves no plain hit for Overwhelming Attrition to \
             arm on, so the perk must change nothing at all"
        );
    }
}

#[cfg(test)]
mod wide_beam {
    use super::*;

    /// A SECOND THING ACTING, THROUGH THE WIRE.
    ///
    /// `also_acting` carries whole requests, so a seat brings its own weapon,
    /// its own mods and its own evolutions — and NOT its own fight: the arena
    /// is the reported build's, which is the one thing a caller could get
    /// wrong in a way nothing would report.
    #[test]
    fn a_second_seat_arrives_through_the_request_and_is_reported_as_one() {
        let fight = |also: Value| {
            let mut req = json!({
                "weapon": "cernos_prime", "mods": [],
                "enemy": "corrupted_heavy_gunner", "level": 100,
                "runs": 3, "seed": 7, "duration": 8,
            });
            if !also.is_null() {
                req["also_acting"] = json!([also]);
            }
            simulate_json(&req)
        };

        let solo = fight(Value::Null);
        let pair = fight(json!({
            "weapon": "braton_prime", "mods": [],
            "enemy": "corrupted_heavy_gunner", "level": 100,
            "runs": 3, "seed": 7, "duration": 8,
        }));

        let seats = |r: &Value| r["combatants"].as_array().cloned().unwrap_or_default();
        assert_eq!(seats(&solo).len(), 1, "{solo}");
        assert_eq!(seats(&pair).len(), 2, "{pair}");

        // IT FIRED. A seat that arrived and never acted would leave this equal
        // to the solo fight, which is exactly what a roster listing an idle
        // seat is there to make visible.
        let dealt = |r: &Value| -> f64 {
            seats(r).iter().map(|c| c["damage"].as_f64().unwrap_or(0.0)).sum()
        };
        assert!(
            seats(&pair)[1]["damage"].as_f64().unwrap_or(0.0) > 0.0,
            "the second seat dealt nothing: {pair}"
        );
        assert!(
            dealt(&pair) > dealt(&solo),
            "two seats dealt {} where one dealt {}",
            dealt(&pair),
            dealt(&solo)
        );

        // …AND ITS READINGS ARE ITS OWN. A crit rate is a seat's or nobody's.
        for i in 0..2 {
            assert!(
                seats(&pair)[i]["shots"].as_f64().unwrap_or(0.0) > 0.0,
                "seat {i} reported no shots: {pair}"
            );
        }
    }

    /// …AND EVERY READER OF THE FIGHT SEES IT — the rule `seats_beside` states,
    /// asserted on the other two readers.
    ///
    /// The SEARCH is asserted on its PLAN rather than on a run: what has to
    /// hold is that the scenario handed to it carries the roster, and running
    /// one to find that out costs minutes to learn the same thing.
    #[test]
    fn the_roster_reaches_the_record_and_the_search_as_well_as_the_answer() {
        let req = json!({
            "weapon": "cernos_prime", "mods": [],
            "enemy": "corrupted_heavy_gunner", "level": 100,
            "runs": 2, "seed": 7, "duration": 6,
            "also_acting": [{ "weapon": "braton_prime", "mods": [] }],
        });

        // THE RECORD names the same seats, so its rows are about this fight.
        let mut log_req = req.clone();
        log_req["from"] = json!(0.0);
        log_req["to"] = json!(2.0);
        let rec = crate::log::log_json(&log_req);
        let seats: Vec<String> = rec["combatants"].as_array().cloned().unwrap_or_default()
            .iter().map(|c| c["weapon"].as_str().unwrap_or_default().to_string()).collect();
        assert_eq!(seats, ["cernos_prime", "braton_prime"], "{rec}");

        // THE SEARCH scores a candidate in the fight its request makes, and
        // that fight has the same roster.
        let mut plan_req = req.clone();
        plan_req["mods"] = json!({ "serration": "search" });
        let plan = crate::optimize::parse_optimize(&plan_req).unwrap_or_else(|e| panic!("the plan was refused: {e}"));
        let out = crate::optimize::run_optimize(plan, &wfsim_optimizer::FunnelState::default(), |_, _| {}, None);
        let fight = ready(&out["results"][0]["replay"], false).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(fight.params.also_acting.len(), 1, "the search fought with nobody else in it: {out}");
    }

    /// A planar body's 0.25 m radius adds to the beam's 0.24 m sweep radius.
    #[test]
    fn a_wide_beam_reaches_off_the_line_only_through_punch_through() {
        // The bodies a fight reports are the ones it damaged, by position.
        let hit = |mods: Value| -> Vec<f64> {
            let r = simulate_json(&json!({
                "weapon": "furis", "mode": "transformed",
                "evolutions": ["furis_evo1_incarnon_form"],
                "mods": mods, "enemy": "corrupted_heavy_gunner", "level": 100,
                "runs": 2, "seed": 7, "duration": 3,
                "player_at": [0, 0], "target_at": [0, 5],
                "formation": [{ "at": [0.48, 7.0] }, { "at": [0.50, 9.0] }],
            }));
            r["bodies"]
                .as_array()
                .unwrap_or_else(|| panic!("{r}"))
                .iter()
                .filter(|b| b["damage"].as_f64().unwrap_or(0.0) > 0.0)
                .filter_map(|b| b["at"][0].as_f64())
                .collect()
        };
        assert_eq!(hit(json!([])), vec![0.0]);
        assert_eq!(hit(json!(["seeker"])), vec![0.0, 0.48], "0.48 m inside, 0.50 m outside");
    }
}

#[cfg(test)]
mod every_incarnon_weapon_on_its_defaults {
    use serde_json::json;

    /// EVERY INCARNON WEAPON, EVERY MODE, NOTHING NAMED: each tier holds its
    /// default and the fight runs. A refusal the weapon gives with no
    /// evolutions at all (a stanceless melee combo) is not this test's.
    #[test]
    fn every_incarnon_weapon_plays_every_mode_on_its_defaults() {
        let mut bad = Vec::new();
        for s in wfsim_engine::data::weapons::roster() {
            let Some(info) = crate::registry::weapons().iter().find(|w| w.id == s.id) else { continue };
            let tiers = wfsim_engine::data::evolutions::tier_count(crate::registry::evo_group(info)) as usize;
            if tiers == 0 {
                continue;
            }
            let evos = crate::fight::chosen_evolutions(&json!({ "evolutions": [] }), info).unwrap();
            if evos.len() != tiers {
                bad.push(format!("{}: {} of {tiers} tiers", s.id, evos.len()));
            }
            for m in wfsim_engine::data::weapons::play_modes(&s.id) {
                let run = |extra: serde_json::Value| {
                    let mut req = json!({
                        "weapon": s.id, "mode": m.id, "mods": [], "duration": 4.0, "runs": 1, "seed": 1,
                    });
                    req.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                    super::simulate_json(&req)
                };
                let r = run(json!({}));
                if r["ok"] == json!(true) {
                    if r["dps"].as_f64().is_none_or(|d| d <= 0.0) {
                        bad.push(format!("{} {}: dps {}", s.id, m.id, r["dps"]));
                    }
                } else if run(json!({ "evolutions": [], "evolutions_as_given": true }))["error"] != r["error"] {
                    bad.push(format!("{} {}: {}", s.id, m.id, r["error"]));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("
"));
    }
}
