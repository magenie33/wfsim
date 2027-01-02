use std::sync::Arc;

use crate::rules::{geometry::Vec3, math::Portable, space::Neighbours};
use crate::scene::Scene;
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Transfer {
    Cold { at: f64, duration: f64, radius: f64, count: u32 },
    Spores { at: f64, spec: crate::model::SporeOnKillSpec, count: u32 },
}

#[wfsim_gas_macro::metered]
pub(super) fn drain_transfers(bodies: &mut [Body], params: &FightParams, r: &mut RunResult) {
    let mut callbacks = Vec::new();
    for from in 0..bodies.len() {
        let origin = bodies[from].state.at;
        while let Some(event) = bodies[from].debuffs.transfers.pop() {
            match event {
                Transfer::Cold { at, duration, radius, count } => {
                    for (i, body) in bodies.iter_mut().enumerate() {
                        if i == from || body.fallen || body.state.phase != Phase::Physical
                            || body.state.at.distance(origin) > radius { continue; }
                        let Some(spec) = params.body(i) else { continue };
                        if spec.params.status_immunities.contains(&DamageType::Cold) { continue; }
                        for _ in 0..count {
                            r.procs += u32::from(body.debuffs.apply_cold_to_target(&mut body.state, spec.params, at, duration));
                        }
                    }
                }
                Transfer::Spores { at, spec, count } => callbacks.push((from, at, spec, count)),
            }
        }
    }
    // Each callback transfers one spore before yielding to the next callback.
    while !callbacks.is_empty() {
        callbacks.retain_mut(|&mut (from, at, spec, ref mut remaining)| {
            let origin = bodies[from].state.at;
            let mut nearest = None;
            let mut best = spec.range_m;
            for (i, body) in bodies.iter().enumerate() {
                if i == from || body.fallen || body.state.phase != Phase::Physical
                    || body.debuffs.spore_until.is_some_and(|e| e > at) { continue; }
                let distance = origin.distance(body.state.at);
                if distance < best || (nearest.is_none() && distance == best) {
                    nearest = Some(i);
                    best = distance;
                }
            }
            let Some(i) = nearest else { return false };
            let body = &mut bodies[i];
            body.debuffs.spore_until = Some(at + spec.duration_seconds);
            if let Some(target) = params.body(i).filter(|s| !s.params.status_immunities.contains(&DamageType::Cold)) {
                body.debuffs.apply_cold_to_target(&mut body.state, target.params, at, params.status_duration_multiplier);
            }
            *remaining = remaining.saturating_sub(1);
            *remaining > 0
        });
    }
}


#[wfsim_gas_macro::metered]
pub(super) fn apply_independent_forced(
    forced: crate::rules::damage::ForcedProcs,
    body: &mut Body,
    body_index: usize,
    scene_3d: Option<&crate::scene::Scene>,
    t: f64,
    duration: f64,
) {
    let og_blocks = scene_3d.is_some() && body.state.overguard > 0.0;
    let interrupted = scene_3d.is_some()
        && (body.debuffs.knockdown.is_some_and(|e| e > t) || body.debuffs.stunned_until > t);
    if forced.independent("lifted") && !og_blocks && !interrupted && scene_3d.is_none_or(|s| s.can_apply_lifted(body_index)) {
        let dur = super::debuffs::proc_duration(LIFTED_SECONDS, duration);
        body.debuffs.apply_lifted(t, dur, false);
    }
    if (forced.independent("knockdown") || forced.independent("ragdoll"))
        && !og_blocks
        && scene_3d.is_none_or(|s| s.can_apply_knockdown(body_index))
    {
        let pose_idx = scene_3d.and_then(|s| s.pose_idx(body_index));
        if forced.independent("ragdoll") {
            body.debuffs.apply_ragdoll(t, 0.45, pose_idx, duration);
        } else {
            body.debuffs.apply_knockdown(t, pose_idx, duration);
        }
    }
    if forced.independent("big_stagger")
        && !og_blocks
        && !body.debuffs.knockdown.is_some_and(|e| e > t)
        && scene_3d.is_some_and(|s| s.can_apply_knockdown(body_index))
    {
        body.debuffs.apply_stagger(t, true, 0);
    }
    if forced.independent("stagger")
        && !og_blocks
        && !body.debuffs.knockdown.is_some_and(|e| e > t)
        && scene_3d.is_some_and(|s| s.can_apply_knockdown(body_index))
    {
        body.debuffs.apply_stagger(t, false, 0);
    }
}

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn radial_group_key(
    owner: Seat,
    active: &FightParams,
) -> crate::rules::status::radial::GroupKey {
    crate::rules::status::radial::GroupKey {
        refCellAt28: (owner.0 as u64) + 1,
        refCellAt30: (owner.0 as u64) + 1,
        byteAt18: active.form as u8,
        opaqueIdentityAt38: 1,
    }
}

/// Settle ONE damage instance's status procs onto the target — MECHANICS §6.
///
/// Every instance kind applies status by identical rules — a direct pellet, a
/// radial stage and a lingering-FIELD tick all land here. `at` is the
/// INSTANCE's own time rather than the shot clock, because a cloud ticks
/// between shots and its procs' durations run from the tick; `scale` carries
/// the DoT payloads' scaling (ModifiedBase × crit × body part) and `active` the
/// ACTIVE form, whose element brackets differ.
#[allow(clippy::too_many_arguments)]
/// How many times a FACTION bonus has been applied by the time a payload lands.
///
/// Faction damage is re-applied at every DERIVATION step, so this is a count of
/// how far a number is from the hit that started it: a direct hit is depth 1
/// (×f), a status the hit applied is 2 (×f²), a status a DERIVED instance
/// applied is 3 (×f³). Depth 3 is arithmetic rather than a quirk to hardcode —
/// a DoT at ×f³ PROVES an intermediate damage instance exists, which is how
/// Primary Debilitate's extra status is known to deal one rather than add a
/// stack. A depth rather than `fm2` and a future `fm3` keeps the next spreading
/// mechanic from inventing its own multiplier.
pub(super) const DEPTH_HIT: u32 = 1;
pub(super) const DEPTH_PROC: u32 = 2;
/// A status applied by a damage instance that was itself derived from a hit.
pub(super) const DEPTH_DERIVED_PROC: u32 = 3;

/// The faction multiplier a payload at `depth` carries.
#[wfsim_gas_macro::metered]
pub(super) fn faction_at(faction_multiplier: f64, depth: u32) -> f64 {
    if faction_multiplier == 1.0 { 1.0 } else { faction_multiplier.powi_portable(depth as i32) }
}

/// THE SAME NUMBER, SAID AS THE TWO THINGS A READER CAN CHECK — the shooter's
/// bracket and the target's own multiplier, each raised to the payload's depth.
///
/// Their product is exactly `faction_at(params.faction_at_time(t), depth)`, so
/// this changes no damage; it exists because `x1.24 faction` with a +55% Bane
/// equipped is a number nobody can trace back to a card. `mul_layers` drops a
/// x1.00, so on every target that declares no multiplier this is one layer and
/// reads exactly as it did before.
#[wfsim_gas_macro::metered]
pub(super) fn faction_layers(params: &FightParams, t: f64, depth: u32) -> [(crate::record::Factor, f64); 2] {
    faction_layers_for(params, &params.foe, t, depth)
}

#[wfsim_gas_macro::metered]
pub(super) fn faction_layers_for(
    params: &FightParams,
    foe: &Foe,
    t: f64,
    depth: u32,
) -> [(crate::record::Factor, f64); 2] {
    [
        (
            crate::record::Factor::Faction,
            faction_at(params.faction_bracket_at_for(t, foe.faction), depth),
        ),
        (
            crate::record::Factor::TargetMultiplier,
            faction_at(foe.faction_bracket_multiplier, depth),
        ),
    ]
}

/// How many stacks of a COMBINED status the target currently holds.
///
/// Only the six combinations answer — a primary or a physical proc has no
/// components, so nothing else can be split and nothing else is counted.
#[wfsim_gas_macro::metered]
pub(super) fn combined_stacks(debuffs: &DebuffState, t: DamageType) -> usize {
    match t {
        DamageType::Viral => debuffs.virus.len(),
        DamageType::Corrosive => debuffs.corrosion.len(),
        DamageType::Magnetic => debuffs.disrupt.len(),
        DamageType::Radiation => debuffs.confusion.len(),
        DamageType::Blast => debuffs.blast.len() + debuffs.external_stacks(t),
        // Gas lives in the DoT list rather than a stack vector.
        DamageType::Gas => debuffs.live_dot_count(t).max(debuffs.vip_status_count(t)) + debuffs.external_stacks(t),
        _ => 0,
    }
}

/// IS THIS STATUS ON THE TARGET RIGHT NOW?
///
/// A status lives in one of two places depending on what it is: the combined
/// ones keep their own stack vectors, while the damaging primaries are DoT
/// entries. `combined_stacks` answers the first group; this answers both, which
/// is what a target-conditional buff needs (Stormburst asks about Electricity,
/// a DoT).
#[wfsim_gas_macro::metered]
pub(super) fn has_status(debuffs: &DebuffState, t: DamageType) -> bool {
    if combined_stacks(debuffs, t) > 0 || debuffs.external_stacks(t) > 0 {
        return true;
    }
    // …AND THE PILES THAT ARE NOT COMBINED ELEMENTS. `combined_stacks` answers
    // for the six combined ones, which is all Primary Debilitate ever needed to
    // ask; every physical and primary status lives in a list of its own and
    // fell through its `_ => 0` arm. So `has_status(Puncture)` was FALSE on a
    // target covered in Puncture, and a perk keyed on one — the Latron family's
    // Riddled Target — could never fire. Nothing was keyed on one
    // before, which is why it went unnoticed and not why it was right.
    let own = match t {
        DamageType::Impact => !debuffs.stagger.is_empty(),
        DamageType::Puncture => !debuffs.weakened.is_empty(),
        DamageType::Cold => !debuffs.freeze.is_empty() || debuffs.frozen_until.is_some(),
        DamageType::Heat => debuffs.heat.is_some() || debuffs.subtick_heat_until.is_some(),
        DamageType::Void => !debuffs.attractor.is_empty(),
        DamageType::Tau => !debuffs.tau.is_empty(),
        DamageType::TauImpact => !debuffs.tau_impact.is_empty(),
        DamageType::TauPuncture => !debuffs.tau_puncture.is_empty(),
        DamageType::TauSlash => !debuffs.tau_slash.is_empty(),
        // Slash, Toxin, Electricity and Gas are DoTs and are answered below.
        _ => false,
    };
    let subtick = super::debuffs::dot_family_slot(t)
        .is_some_and(|f| debuffs.subtick_dot_until[f].is_some());
    own || subtick || debuffs.live_dot_count(t) > 0 || debuffs.vip_status_count(t) > 0
}

/// Stacks of a combined status the target must be AT, counting the one this
/// instance is applying, before Primary Debilitate can split it. The wiki states
/// 10 and states no scaling.
pub const DEBILITATE_STACKS: usize = 10;

/// EXTRA HIT — the second damage instance an ability grants, fired off the one
/// that triggered it. Returns whether it killed the target.
///
/// The factor-by-factor account is docs/EXTRA_HIT.md §"How the multipliers
/// stack"; the shape here is that it MULTIPLIES the triggering instance's
/// finished `trigger_raw` rather than rebuilding anything, so faction is
/// applied a second time and crit is inherited rather than rolled. `part_again`
/// is the caller's, because only the caller knows whether what triggered this
/// struck a body part at all; only a member with `body_part_again` takes it.
#[wfsim_gas_macro::metered]
pub(super) fn extra_hit_status_base(extra_hit_damage: f64, level_above: f64) -> f64 {
    if extra_hit_damage > 0.0 {
        extra_hit_damage
    } else {
        level_above
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum ExtraHitTrigger { Direct, Corpse, Blast, Irradiate }

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn fire_extra_hits(
    // WHOSE EXTRA HIT. An ability grants it, and the ability is the seat's.
    owner: Seat,
    trigger_raw: f64,
    bracket: f64,
    hidden_bracket: f64,
    part_again: f64,
    trigger: ExtraHitTrigger,
    perfect_reload_heat: bool,
    head_direct: bool,
    status_chance: f64,
    at: f64,
    body_index: usize,
    foe: &Foe,
    allow_acid_shells: bool,
    debuffs: &mut DebuffState,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    target: &mut TargetState,
    params: &FightParams,
    active: &FightParams,
    mit: &Mitigation,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
) -> bool {
    let low_fallback = if perfect_reload_heat && matches!(trigger, ExtraHitTrigger::Direct | ExtraHitTrigger::Corpse) {
        active.bespoke.as_deref().and_then(|b| b.perfect_reload).map(|pr| {
            crate::data::abilities::ExtraHitLive {
                element: DamageType::Heat,
                fraction: pr.heat_damage_bonus,
                forced_status: pr.forces_heat_proc,
                body_part_again: false,
                triggered_by_blast_detonation: false,
                irradiate_multiplier: None,
                copies_the_hit: true,
                reads_hidden_split: false,
                melee_doubled: false,
            }
        })
    } else {
        None
    };
    if (!params.has_any_abilities() && low_fallback.is_none()) || trigger_raw <= 0.0 {
        return false;
    }
    let hits = if params.has_any_abilities() {
        crate::data::abilities::extra_hits_for_weapon(
            &params.abilities_now(),
            at,
            active.form == crate::model::FormKind::Incarnon,
            active.is_battery_or_tome,
            low_fallback,
        )
    } else {
        let mut v = Vec::with_capacity(1);
        if let Some(low) = low_fallback {
            v.push(low);
        }
        v
    };
    if hits.is_empty() {
        return false;
    }
    let f = params.faction_at_time_for(at, foe);
    for crate::data::abilities::ExtraHitLive {
        element: ty,
        fraction,
        forced_status,
        body_part_again,
        triggered_by_blast_detonation,
        irradiate_multiplier,
        copies_the_hit,
        reads_hidden_split,
        melee_doubled,
    } in hits
    {
        let bracket = if copies_the_hit {
            1.0
        } else if reads_hidden_split {
            hidden_bracket
        } else {
            bracket
        };
        if trigger == ExtraHitTrigger::Irradiate && irradiate_multiplier.is_none() {
            continue;
        }
        if trigger == ExtraHitTrigger::Blast && !triggered_by_blast_detonation {
            continue;
        }
        // Airborne thrown glaive flights and mid-air detonations count as ranged
        // hits for Toxic Lash (1x rather than the 2x melee strike bonus).
        let fraction = if melee_doubled && active.thrown_bounce.is_some() {
            fraction * 0.5
        } else {
            fraction
        };
        // Every other member's instance is a forced 1x weak point; the part it
        // carries is the one already inside `trigger_raw`.
        let part_again = if body_part_again { part_again } else { 1.0 };
        let extra_head = body_part_again && head_direct;
        let raw = trigger_raw * fraction * bracket * part_again * f;
        let mut breakdown = watching(rec);
        // BrokenRot rolls once on the weapon's base chance before OnDamaged checks a gate.
        let void_roll = (ty == DamageType::Void && foe.sentient_adaptation.is_some())
            .then(|| forced_status || rng.chance(active.base_status_chance));
        let resets_sentient_adaptation = void_roll == Some(true) && !foe.status_immunities.contains(&ty);
        let settled = target.apply(
            raw,
            TypeShares::single(ty),
            extra_head,
            at,
            foe,
            false,
            mit,
            WeaponDamageRules {
                owner,
                resets_sentient_adaptation,
                // Lua AddDamage leaves mHitSubEntityID = -1 (NULL HitProxy -> 0%
                // non-Toxin gate) unless Xata's Whisper carries the triggering headshot.
                hit_proxy: extra_head,
                ..params.weapon_damage_rules()
            },
            breakdown.as_mut(),
        );
        let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
        r.sources.extra_hit += eff;
        r.sources.extra_hit_by_type[ty as usize] += eff;
        ledger::settle(
            r, rec, at, owner, body_index, || ty, PopKind::Extra, breakdown.as_ref(), settled, Some(debuffs),
            ledger::Clock::Hit,
            || Instance {
                origin: crate::record::Origin::ExtraHit,
                // THE TRIGGERING HIT'S OWN DAMAGE is the base, and the four
                // factors below are the whole of docs/EXTRA_HIT.md: an
                // Extra Hit is a percentage of something else, in one
                // element, on the body part that thing struck.
                base: trigger_raw,
                layers: mul_layers(trigger_raw, &[
                    (crate::record::Factor::ExtraHitShare, fraction),
                    (crate::record::Factor::ElementBracket, bracket),
                    (crate::record::Factor::BodyPart, part_again),
                ].into_iter().chain(faction_layers_for(params, foe, at, DEPTH_HIT)).collect::<Vec<_>>()),
                head: extra_head,
                ..Instance::default()
            },
        );
        r.note_kills(u32::from(killed), at, params.drop_is_in_reach(target.at));
        if let Some(pool) = broke.filter(|_| !killed) {
            if push_break_proc(debuffs, owner, params, at, pool, active, foe,
                target, gal, arc, r, rec, rng, 0.0, body_index) {
                return true;
            }
        }
        if killed {
            gal.bump_on_kill(params, at);
            arc.body_kill(owner, params, active, at, body_index, target.at, debuffs);
            // Script Extra Hits carry no weakpoint hit proxy, so weakpoint-kill
            // arcanes and mods (Deadhead, Galvanized Scope/Crosshairs) do not
            // trigger when the Extra Hit deals the killing blow.
            debuffs.on_death(at, owner, if allow_acid_shells { params.acid_shells } else { None }, foe);
            // A fresh individual, so the remaining extra hits of this trigger
            // are gone with the one that earned them — the same rule the wiki
            // states for the trigger itself ("If a hit that would trigger an
            // Extra Hit kills the enemy, the Extra Hit will not be triggered").
            return true;
        }
        // ITS OWN STATUS ROLL, from its own one-type vector. Through
        // `settle_procs` like everything else, so if an extra hit ever grants a
        // DAMAGING element the payload rules are already right: the wiki's
        // "Damage over Time status effects created by an Extra Hit will use the
        // Extra Hit Damage as Modded Base Damage" is exactly `mb_live: raw`.
        // ITS OWN STATUS, and whether that is a ROLL or a CERTAINTY is the
        // member's business: Xata's rolls once (capped at 1 proc), Toxic Lash is
        // "100% (Toxin status chance)" and Resupply grants "the selected
        // Elemental Damage and Status Effect". A forced one goes through the
        // same `forced` channel a weapon's guaranteed proc uses, so the caps,
        // the immunities and Condition Overload all see it the same way.
        let procs = match void_roll {
            Some(true) => status::HitProcs::from_slice(&[ty]),
            Some(false) => status::HitProcs::default(),
            None => status::procs_for_hit(
                if forced_status { std::slice::from_ref(&ty) } else { &[] },
                if forced_status { 0.0 } else { debuffs.received_proc_chance(status_chance, at).min(1.0) },
                &DamageVector::new().with(ty, raw),
                target.proc_handlers,
                rng,
            ),
        };
        let prev_corpse_xh = debuffs.in_corpse_explosion_extra_hit;
        if trigger == ExtraHitTrigger::Corpse {
            debuffs.in_corpse_explosion_extra_hit = true;
        }
        settle_procs(
            &procs,
            owner,
            at,
            body_index,
            InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None,
                // THE CATEGORY'S RULE, not this function's: an extra hit that
                // deals damage replaces the base its status burns off, and one
                // that deals none leaves the level above standing. `raw` is
                // always positive here (the caller returns early at 0), so this
                // reads as `raw` — it is written through the rule so the two
                // members of the category cannot drift apart.
                mb_live: extra_hit_status_base(raw, trigger_raw),
                // Both already inside `raw`. Passing them again would square
                // what the trigger's own procs took once.
                crit_multiplier: 1.0,
                part_factor: 1.0,
                landing: if ty == DamageType::Void {
                    ProcLanding { factor: 1.0, head: head_direct, weak_point: head_direct }
                } else {
                    ProcLanding::default()
                },
                // **AND DEVOURING ATTRITION IS NOT ROLLED AGAIN** — measured. An extra hit is a percentage of a hit
                // that has ALREADY taken its x21, so it inherits that and
                // stops there: Xata's Whisper cannot re-trigger the roll and
                // reach x441.
                //
                // It was a reasonable place to be wrong. The perk's own rule is
                // "per damage instance that did not crit" and an extra hit IS a
                // second instance, so a second roll was the reading a careful
                // person would have argued for; this line carried the other one
                // on the strength of the sentence above it, which is about crit
                // and the body part. It is now the measured answer rather than
                // an inherited assumption.
                //
                // THE ONE THING THAT DOES REACH x441 is Primary Debilitate's
                // DoT, and for a different reason entirely: its zero-damage
                // instance leaks its multipliers into the burn it leaves, which
                // is a LIVE BUG in the game and is declared as one (M37).
                attrition: 1.0,
                xh_bracket: bracket,
                status_damage_live: 0.0,
            },
            debuffs,
            gal,
            arc,
            target,
            params,
            active,
            mit,
            r,
            rec,
            rng,
            // The extra hit is one derivation past the hit, so a status IT
            // applies is one past that. Void applies none that pay damage, so
            // this is a claim nothing collects on yet — written as the ladder
            // rather than as a number so the first one that does is right.
            foe,
            DEPTH_DERIVED_PROC,
        );
        debuffs.in_corpse_explosion_extra_hit = prev_corpse_xh;
    }
    false
}

/// Gas has a ten-stack FIFO cap. Slash and Toxin use ten timer buckets
/// independently of the stack count (U45-FLOOR-ROUNDING-DOT-BATCH-01).
#[wfsim_gas_macro::metered]
pub(super) fn dot_family_cap(dtype: DamageType) -> Option<usize> {
    match dtype {
        DamageType::Gas => Some(TEN_STACK_CAP),
        _ => None,
    }
}

/// Per-fight area query state. The neighbour slots stay fixed for the cache's lifetime.
pub(super) struct AreaProcs {
    near: Neighbours,
    radial_geometry: Vec<SceneRadialGeometry>,
    pub(super) saxum_cooldown_until: f64,
}

struct SceneRadialGeometry {
    scene: Arc<Scene>,
    origins: Vec<Vec<RadialOrigin>>,
}

struct RadialOrigin {
    part: u8,
    point: Vec3,
    neighbours: Vec<Option<RadialNeighbour>>,
}

struct RadialNeighbour {
    distance: f64,
    head: Option<bool>,
}

#[wfsim_gas_macro::metered]
impl AreaProcs {
    pub(super) fn new(near: Neighbours) -> Self {
        Self { near, radial_geometry: Vec::new(), saxum_cooldown_until: f64::NEG_INFINITY }
    }
}

#[wfsim_gas_macro::metered]
impl SceneRadialGeometry {
    fn origin<'a>(cache: &'a mut Vec<Self>, scene: &Arc<Scene>, host: usize, part: u8) -> &'a mut RadialOrigin {
        // Each prepared pose owns its rows, even when its actor slots match another pose.
        let index = cache.iter().position(|entry| Arc::ptr_eq(&entry.scene, scene));
        let entry = match index {
            Some(index) => &mut cache[index],
            None => {
                cache.push(Self {
                    scene: Arc::clone(scene),
                    origins: (0..scene.body_count()).map(|_| Vec::new()).collect(),
                });
                cache.last_mut().unwrap()
            }
        };
        let origins = &mut entry.origins[host];
        let part = part.min(6);
        let index = origins.iter().position(|entry| entry.part == part);
        match index {
            Some(index) => &mut origins[index],
            None => {
                origins.push(RadialOrigin {
                    part,
                    point: scene.body_part_origin(host, part),
                    neighbours: Vec::new(),
                });
                origins.last_mut().unwrap()
            }
        }
    }
}

#[wfsim_gas_macro::metered]
impl RadialOrigin {
    fn neighbour(&mut self, scene: &Scene, slot: usize, recipient: usize) -> &mut RadialNeighbour {
        if slot >= self.neighbours.len() {
            self.neighbours.resize_with(slot + 1, || None);
        }
        self.neighbours[slot].get_or_insert_with(|| RadialNeighbour {
            distance: scene.distance_to_radial_body(self.point, recipient),
            head: None,
        })
    }
}

#[cfg(test)]
#[path = "tests/radial_tick_geometry.rs"]
mod radial_tick_geometry;

/// Deliver every host-emitted radial status pulse (`DebuffState::radial_ticks`)
/// and delayed area explosion (`DebuffState::area_hit`) to neighbours in range.
///
/// The host itself is skipped: it already settled its own DoT tick (for
/// Electricity/Gas) or direct explosion trigger. Neighbours receive radial
/// status ticks directly as damage without copying the DoT into their own
/// debuff lists, so Electricity stops immediately when its host dies while
/// lingering Gas clouds keep pulsing from the host's position, and neighbours
/// never gain phantom Condition Overload status bits or cross-cloud cap
/// eviction.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn drain_area_procs(
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    area: &mut AreaProcs,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    at_now: f64,
    status_rng: &mut Rng,
) {
    drain_area_for(w, bodies, params, active, area, gal, arc, r, rec, at_now, status_rng, None);
}

/// Simultaneous pulses can belong to different seats. A scheduled pass
/// consumes only its own payloads so the next seat keeps its live bonuses.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn drain_area_for(
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    area: &mut AreaProcs,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    at_now: f64,
    status_rng: &mut Rng,
    owner: Option<Seat>,
) {
    if !PendingEvents::take_area(bodies) { return; }
    let due = |at: f64, seat: Seat| at <= at_now && owner.is_none_or(|s| seat == s);
    if bodies.len() < 2 {
        for f in bodies.iter_mut() {
            f.debuffs.corpse_clouds.clear();
            f.debuffs.pending_proliferations.clear();
            f.debuffs.pending_saxum.clear();
            f.debuffs.pending_mecha.clear();
            f.debuffs.transfers.clear();
            f.debuffs.pending_cold_spreads.clear();
            f.debuffs.pending_pulls.clear();
            f.debuffs.magnetic_wielder_kill_offset = None;
            if !f.debuffs.radial_ticks.is_empty() {
                f.debuffs.radial_ticks.clear();
            }
            if !f.debuffs.area_hit.is_empty() {
                f.debuffs.area_hit.clear();
            }
        }
        return;
    }
    drain_transfers(bodies, params, r);
    let mut tick_count = 0usize;
    let mut hit_count = 0usize;
    let mut prolif_count = 0usize;
    let mut saxum_count = 0usize;
    let mut mecha_count = 0usize;
    let mut cold_spread_count = 0usize;
    let mut pull_count = 0usize;
    for f in bodies.iter_mut() {
        let debuffs = &mut f.debuffs;
        debuffs.corpse_clouds.retain_mut(|(pulse, expiry)| {
            while pulse.at <= at_now && pulse.at < *expiry {
                debuffs.radial_ticks.push(*pulse);
                pulse.at += 1.;
            }
            pulse.at < *expiry
        });
        if !debuffs.corpse_clouds.is_empty() { debuffs.mark_area_pending(); }
        tick_count += f.debuffs.radial_ticks.len();
        hit_count += f.debuffs.area_hit.len();
        prolif_count += f.debuffs.pending_proliferations.len();
        saxum_count += f.debuffs.pending_saxum.len();
        mecha_count += f.debuffs.pending_mecha.len();
        cold_spread_count += f.debuffs.pending_cold_spreads.len();
        if params.arcane.melee_vortex_chance > 0.0 {
            if let Some(off) = f.debuffs.magnetic_wielder_kill_offset.take() {
                if status_rng.chance(params.arcane.melee_vortex_chance) {
                    f.debuffs.pending_pulls.push(super::displacement::PendingPull {
                        origin_offset: off,
                        kind: super::displacement::PullKind::KinematicSphere {
                            radius_m: params.arcane.melee_vortex_radius_m,
                            duration_seconds: params.arcane.melee_vortex_duration_seconds,
                        },
                    });
                }
            }
        } else {
            f.debuffs.magnetic_wielder_kill_offset = None;
        }
        pull_count += f.debuffs.pending_pulls.len();
    }
    if tick_count == 0
        && hit_count == 0
        && prolif_count == 0
        && saxum_count == 0
        && mecha_count == 0
        && cold_spread_count == 0
        && pull_count == 0
    {
        return;
    }
    let mut exploded = vec![false; bodies.len()];
    let status_damage = params.status_duration_multiplier;
    let scene_3d = params.scene_3d.as_ref();
    let mut blows: Vec<(usize, AreaHit)> = Vec::with_capacity(hit_count);
    let mut proliferations: Vec<(usize, ProliferationPending)> = Vec::with_capacity(prolif_count);

    loop {
        let mut did_any = false;
        let mut pulls: Vec<(usize, super::displacement::PendingPull)> = Vec::new();
        for (b, f) in bodies.iter_mut().enumerate() {
            if params.arcane.melee_vortex_chance > 0.0 {
                if let Some(off) = f.debuffs.magnetic_wielder_kill_offset.take() {
                    if status_rng.chance(params.arcane.melee_vortex_chance) {
                        f.debuffs.pending_pulls.push(super::displacement::PendingPull {
                            origin_offset: off,
                            kind: super::displacement::PullKind::KinematicSphere {
                                radius_m: params.arcane.melee_vortex_radius_m,
                                duration_seconds: params.arcane.melee_vortex_duration_seconds,
                            },
                        });
                    }
                }
            } else {
                f.debuffs.magnetic_wielder_kill_offset = None;
            }
            for p in f.debuffs.pending_pulls.drain(..) {
                pulls.push((b, p));
            }
        }
        if !pulls.is_empty() {
            did_any = true;
            for (from, pull) in pulls {
                match pull.kind {
                    super::displacement::PullKind::TauImpactTether { stacks } => {
                        super::displacement::apply_tau_impact_tether(
                            bodies,
                            scene_3d.map(|s| &**s),
                            params,
                            from,
                            pull.origin_offset,
                            stacks,
                            at_now,
                        );
                    }
                    super::displacement::PullKind::KinematicSphere { radius_m, duration_seconds } => {
                        if let Some(scene) = scene_3d {
                            let center = scene.root(from).along(pull.origin_offset, 1.);
                            super::displacement::apply_pull_trigger(
                                bodies,
                                Some(&**scene),
                                center,
                                radius_m,
                                duration_seconds,
                                Some(from),
                                at_now,
                            );
                        }
                    }
                }
            }
        }
        tick_count = bodies.iter().map(|f| f.debuffs.radial_ticks.len()).sum();

    // 1. Host-emitted Electricity & Gas radial tick pulses, delivered in
    // chronological order to neighbours within radius.
    if tick_count > 0 {
        let mut pulses: Vec<(usize, RadialTick)> = Vec::with_capacity(tick_count);
        for (b, f) in bodies.iter_mut().enumerate() {
            for rt in f.debuffs.radial_ticks.extract_if(.., |p| due(p.at, p.owner)) {
                pulses.push((b, rt));
            }
            // A later pulse or another seat's pulse stays queued for its own pass.
            if !f.debuffs.radial_ticks.is_empty() { f.debuffs.mark_area_pending(); }
        }
        if pulses.len() > 1 {
            pulses.sort_by(|a, b| a.1.at.total_cmp(&b.1.at).then(a.0.cmp(&b.0)));
        }
        let any_displaced = bodies.iter().any(|b| b.debuffs.displacement.is_some());
        for (from, pulse) in pulses {
            let mut max_disp_sq = pulse.origin_offset.map_or(0.0_f64, |v| v.dot(v));
            if any_displaced {
                for b in bodies.iter() {
                    if b.debuffs.displacement.is_some() {
                        let off = super::displacement::live_offset(b, pulse.at);
                        let sq = off.dot(off);
                        if sq > max_disp_sq {
                            max_disp_sq = sq;
                        }
                    }
                }
            }
            let has_disp = max_disp_sq > 0.0;
            let max_disp_m = if has_disp { libm::sqrt(max_disp_sq) } else { 0.0 };
            let host_off = pulse
                .origin_offset
                .unwrap_or_else(|| super::displacement::live_offset(&bodies[from], pulse.at));
            let host_pose = if pulse.origin_offset.is_some() {
                0
            } else {
                super::displacement::active_pose(&bodies[from], pulse.at)
            };
            let host_static = host_off.0 == [0.0; 3] && host_pose == 0;
            let reach_max = pulse.radius_m
                + crate::rules::space::BODY_RADIUS_M
                + if scene_3d.is_some() { 4.5 } else { 1e-9 }
                + 2.0 * max_disp_m;
            let mut origin = host_static.then(|| {
                scene_3d.map(|scene| {
                    SceneRadialGeometry::origin(&mut area.radial_geometry, scene, from, pulse.origin_part)
                })
            }).flatten();
            let point = scene_3d.map(|scene| {
                if let Some(o) = origin.as_deref() {
                    o.point
                } else {
                    scene.body_part_origin_posed(from, pulse.origin_part, host_off, host_pose)
                }
            });
            // Pre-filter via `area.near` whenever body displacements are bounded (triangle inequality).
            let neighbours = (max_disp_m <= 2.0 && pulse.host_generation.is_some())
                .then(|| area.near.list_from(from));
            for index in 0..neighbours.map_or(bodies.len(), |row| row.len()) {
                let (slot_opt, j) = if let Some(row) = neighbours {
                    let (centre_gap, j) = row[index];
                    if centre_gap > reach_max {
                        break;
                    }
                    (Some(index), j as usize)
                } else {
                    (None, index)
                };
                let (Some(spec), Some(here)) = (params.body(j), bodies.get_mut(j)) else { continue };
                if j == from && pulse.host_generation == Some(here.state.generation) {
                    continue;
                }
                if here.state.phase != crate::fight::target_state::Phase::Physical {
                    continue;
                }
                let j_off = if any_displaced && here.debuffs.displacement.is_some() {
                    super::displacement::live_offset(here, pulse.at)
                } else {
                    crate::rules::geometry::Vec3([0.; 3])
                };
                let j_pose = if scene_3d.is_some() {
                    super::displacement::active_pose(here, pulse.at)
                } else {
                    0
                };
                let pair_static = host_static && j_off.0 == [0.0; 3] && j_pose == 0;
                if !pair_static && scene_3d.is_none() {
                    let Some(from_spec) = params.body(from) else { continue };
                    let p_from = crate::rules::space::Vec2::new(
                        from_spec.at.x + host_off.0[0],
                        from_spec.at.y + host_off.0[2],
                    );
                    let p_j = super::displacement::live_floor_at(here, spec.at, pulse.at);
                    if !crate::rules::space::caught_by_blast(p_from.distance(p_j), pulse.radius_m) {
                        continue;
                    }
                }
                let (state, dbf, fp, parts) = (&mut here.state, &mut here.debuffs, spec.params, spec.body_parts);
                let landing = if let (Some(scene), Some(slot), Some(origin)) =
                    (scene_3d, slot_opt.filter(|_| pair_static), origin.as_deref_mut())
                {
                    let point = origin.point;
                    let geometry = origin.neighbour(scene, slot, j);
                    if geometry.distance > pulse.radius_m + 1e-9 {
                        continue;
                    }
                    let head_part = parts.iter().find(|part| part.is_head);
                    if let Some(hp) = head_part.filter(|_| {
                        *geometry.head.get_or_insert_with(|| scene.nearest_part_to(point, j) == 1)
                    }) {
                        ProcLanding::at(pulse.head_landing, hp)
                    } else {
                        ProcLanding::default()
                    }
                } else if let (Some(scene), Some(point)) = (scene_3d, point) {
                    let reach = pulse.radius_m + 1e-9;
                    if scene.distance_if_near_radial_body_posed(point, j, j_off, j_pose, reach) > reach {
                        continue;
                    }
                    let head_part = parts.iter().find(|part| part.is_head);
                    if let Some(hp) = head_part.filter(|_| {
                        scene.nearest_part_to_posed(point, j, j_off, j_pose) == 1
                    }) {
                        ProcLanding::at(pulse.head_landing, hp)
                    } else {
                        ProcLanding::default()
                    }
                } else {
                    ProcLanding::default()
                };
                let f_recip = if pulse.non_weapon { 1.0 } else { params.faction_at_time_for(pulse.at, fp) };
                let dmg = pulse.base_damage * f_recip * landing.factor;
                let mit = dbf.mitigation(
                    pulse.at,
                    status_damage,
                    params.armor_strip_per_puncture,
                    params.squad.enemy_armor_multiplier,
                );
                let mut breakdown = watching(rec);
                let settled = state.apply(
                    dmg,
                    TypeShares::single(pulse.dtype),
                    false,
                    pulse.at,
                    fp,
                    false,
                    &mit,
                    WeaponDamageRules { owner: pulse.owner, ..params.weapon_damage_rules() },
                    breakdown.as_mut(),
                );
                let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
                r.sources.add_status(pulse.dtype, eff);
                let was = rec.attribute_to((pulse.cause != u32::MAX).then_some(pulse.cause));
                ledger::settle(
                    r, rec, pulse.at, pulse.owner, j, || pulse.dtype, PopKind::Status,
                    breakdown.as_ref(), settled, Some(dbf),
                    ledger::Clock::Dot,
                    || Instance {
                        origin: crate::record::Origin::Status,
                        head: landing.head,
                        base: pulse.base_damage,
                        layers: mul_layers(
                            pulse.base_damage,
                            &[
                                (crate::record::Factor::Faction, f_recip),
                                (crate::record::Factor::TickLanding, landing.factor),
                            ],
                        ),
                        ..Instance::default()
                    },
                );
                r.dot_ticks += 1;
                if killed {
                    r.note_kills(1, pulse.at, params.drop_is_in_reach(spec.at));
                }
                if let Some(pool) = broke.filter(|_| !killed) {
                    let _ = push_break_proc(
                        dbf, pulse.owner, params, pulse.at, pool, active, fp,
                        state, gal, arc, r, rec, status_rng, 0.0, j,
                    );
                }
                rec.attribute_to(was);
                if killed {
                    gal.bump_on_kill(params, pulse.at);
                    arc.body_kill(pulse.owner, params, active, pulse.at, j, state.at, dbf);
                    if !pulse.non_weapon {
                        let head = landing.head && pulse.origin_part == 1 && pulse.origin_offset.is_none()
                            && matches!(pulse.dtype, DamageType::Gas | DamageType::Electricity);
                        arc.weapon_kill(pulse.owner, active, pulse.at, j, state.at,
                            displacement::live_offset_debuffs(dbf, pulse.at), head);
                    }
                    if landing.weak_point {
                        weakpoint_kill(params, arc, w, pulse.at);
                    }
                    // Each lethal pulse starts an independent chain. Only propagation within a chain is bounded by slot.
                    let acid = params.acid_shells.filter(|_| !pulse.no_corpse_explosion);
                    if acid.is_some() {
                        exploded[j] = true;
                    }
                    dbf.on_death(pulse.at, pulse.owner, acid, fp);
                }
            }
        }
    }

        if tick_count > 0 {
            did_any = true;
        }

    // 2. Instant Blast detonations and Acid Shells corpse explosions (including
    // any triggered by radial status kills above or chained across neighbours).
    loop {
        blows.clear();
        for (b, f) in bodies.iter_mut().enumerate() {
            for h in f.debuffs.area_hit.extract_if(.., |h| due(h.at, h.owner)) {
                if h.corpse_explosion {
                    exploded[b] = true;
                }
                blows.push((b, h));
            }
            if !f.debuffs.area_hit.is_empty() { f.debuffs.mark_area_pending(); }
        }
        if blows.is_empty() {
            break;
        }
        did_any = true;
        let any_displaced = bodies.iter().any(|b| b.debuffs.displacement.is_some());
        for (from, hit) in &blows {
            let from = *from;
            let hit = *hit;
            let at_now = hit.at;
            let dtype = hit.shares.dominant();
            let reach_max = hit.radius_m + crate::rules::space::BODY_RADIUS_M + 1e-9;
            let mut max_disp_sq = hit.origin_offset.dot(hit.origin_offset);
            if any_displaced {
                for b in bodies.iter() {
                    if b.debuffs.displacement.is_some() {
                        let off = super::displacement::live_offset(b, at_now);
                        let sq = off.dot(off);
                        if sq > max_disp_sq {
                            max_disp_sq = sq;
                        }
                    }
                }
            }
            let has_disp = max_disp_sq > 0.0;
            let max_disp_m = if has_disp { libm::sqrt(max_disp_sq) } else { 0.0 };
            let host_pose = if hit.origin_offset != crate::rules::geometry::Vec3([0.; 3]) {
                0
            } else if scene_3d.is_some() {
                super::displacement::active_pose(&bodies[from], at_now)
            } else {
                0
            };
            let dynamic = has_disp || host_pose != 0;
            let origin_3d = scene_3d.map(|s| {
                s.body_aabb_center_posed(from, hit.origin_offset, host_pose)
            });
            let recipients: Vec<(usize, f64)> = if let (Some(scene), Some(origin)) = (scene_3d, origin_3d) {
                let reach = hit.radius_m + 1e-9;
                let mut v = Vec::new();
                if max_disp_m <= 2.0 {
                    let broad = reach_max + 4.5 + 2.0 * max_disp_m;
                    for &(centre_gap, j_u32) in area.near.list_from(from) {
                        if centre_gap > broad {
                            break;
                        }
                        let j = j_u32 as usize;
                        if j == from {
                            continue;
                        }
                        let j_off = if any_displaced && bodies[j].debuffs.displacement.is_some() {
                            super::displacement::live_offset(&bodies[j], at_now)
                        } else {
                            crate::rules::geometry::Vec3([0.; 3])
                        };
                        let j_pose = super::displacement::active_pose(&bodies[j], at_now);
                        let surf_d = scene.distance_if_near_posed(origin, j, j_off, j_pose, reach);
                        if surf_d <= reach {
                            v.push((j, surf_d + crate::rules::space::BODY_RADIUS_M));
                        }
                    }
                } else {
                    for (j, foe) in bodies.iter().enumerate() {
                        if j == from {
                            continue;
                        }
                        let j_off = super::displacement::live_offset(foe, at_now);
                        let j_pose = super::displacement::active_pose(foe, at_now);
                        let surf_d = scene.distance_if_near_posed(origin, j, j_off, j_pose, reach);
                        if surf_d <= reach {
                            v.push((j, surf_d + crate::rules::space::BODY_RADIUS_M));
                        }
                    }
                }
                v
            } else if !dynamic {
                let mut v = Vec::new();
                for &(centre_gap, j_u32) in area.near.list_from(from) {
                    if centre_gap > reach_max {
                        break;
                    }
                    let j = j_u32 as usize;
                    if j != from {
                        v.push((j, centre_gap));
                    }
                }
                v
            } else if let Some(from_spec) = params.body(from) {
                let origin = crate::rules::space::Vec2::new(
                    from_spec.at.x + hit.origin_offset.0[0],
                    from_spec.at.y + hit.origin_offset.0[2],
                );
                let mut v = Vec::new();
                for (j, foe) in bodies.iter().enumerate() {
                    if j == from {
                        continue;
                    }
                    if let Some(j_spec) = params.body(j) {
                        let gap = origin.distance(super::displacement::live_floor_at(foe, j_spec.at, at_now));
                        if gap <= reach_max {
                            v.push((j, gap));
                        }
                    }
                }
                v
            } else {
                Vec::new()
            };
            for (j, centre_gap) in recipients {
                if hit.corpse_explosion {
                    if let (Some(scene), Some(p_from)) = (scene_3d, origin_3d) {
                        let j_off = super::displacement::live_offset(&bodies[j], at_now);
                        let j_pose = super::displacement::active_pose(&bodies[j], at_now);
                        let p_j = scene.body_aabb_center_posed(j, j_off, j_pose);
                        if scene.obstructed(p_from, p_j) {
                            continue;
                        }
                    }
                }
                let (Some(spec), Some(here)) = (params.body(j), bodies.get_mut(j)) else { continue };
                if here.state.phase != crate::fight::target_state::Phase::Physical {
                    continue;
                }
                let (state, dbf, fp) = (&mut here.state, &mut here.debuffs, spec.params);
                // LINEAR TO NOTHING AT THE RIM where the mechanic says so, and
                // flat where it does not — a Blast detonation reaches everyone
                // inside its sphere for the same number.
                let share = if hit.linear_falloff {
                    let reach = crate::rules::space::blast_reach(centre_gap);
                    (1.0 - reach / hit.radius_m).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if share <= 0.0 {
                    continue;
                }
                let f1 = if hit.corpse_explosion {
                    params.faction_at_time_for(at_now, fp)
                } else {
                    1.0
                };
                let dmg = hit.damage * share * f1;
                let mit = dbf.mitigation(at_now, status_damage, params.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
                if hit.blast_and_stagger {
                    if state.overguard <= 0.0 {
                        dbf.last_interrupt = Some(at_now);
                    }
                    let proc_types = [DamageType::Blast];
                    settle_procs(&proc_types, hit.owner, at_now, j, InstanceScale { extra_proc_seconds: 0.0,
                        native_source: None, native_part: None, mb_live: 0.0, crit_multiplier: 1.0,
                        part_factor: 1.0, landing: ProcLanding::default(), attrition: 1.0,
                        xh_bracket: 1.0, status_damage_live: 0.0,
                    }, dbf, gal, arc, state, params, active, &mit, r, rec, status_rng, fp, DEPTH_PROC);
                    continue;
                }
                let mut breakdown = watching(rec);
                let settled = state.apply(
                    dmg,
                    hit.shares,
                    false,
                    at_now,
                    fp,
                    false,
                    &mit,
                    WeaponDamageRules { owner: hit.owner, ..params.weapon_damage_rules() },
                    breakdown.as_mut(),
                );
                let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
                if !killed
                    && eff > 0.
                    && state.overguard <= 0.
                    && !dbf.disarmed
                    && dtype == DamageType::Blast
                    && active
                        .bespoke
                        .as_ref()
                        .is_some_and(|b| b.disarm_on_hit > 0. && status_rng.chance(b.disarm_on_hit))
                {
                    dbf.disarmed = true;
                    dbf.last_interrupt = Some(at_now);
                }
                r.sources.add_status(dtype, eff);
                ledger::settle(
                    r, rec, at_now, hit.owner, j, || dtype, PopKind::BlastArea,
                    breakdown.as_ref(), settled, Some(dbf),
                    ledger::Clock::Dot,
                    || {
                        let mut factors = vec![(crate::record::Factor::RadialFalloff, share)];
                        if hit.corpse_explosion {
                            factors.extend(faction_layers_for(params, fp, at_now, DEPTH_HIT));
                        }
                        Instance {
                            origin: crate::record::Origin::Splash,
                            // THE DETONATION'S OWN NUMBER, and how much of it
                            // reached this far. `share` is the falloff over the
                            // radius, which is the only thing that separates a
                            // neighbour's number from the body that carried the
                            // stack.
                            base: hit.damage,
                            layers: mul_layers(hit.damage, &factors),
                            ..Instance::default()
                        }
                    },
                );
                // WHERE THE CORPSE FELL, which is the body that DIED and not the
                // one being aimed at: a kill across the room drops its ammo across
                // the room. Only a formation reaches here, and the single-target
                // fight returns above.
                r.note_kills(u32::from(killed), at_now, params.drop_is_in_reach(spec.at));
                if let Some(pool) = broke.filter(|_| !killed) {
                    if push_break_proc(dbf, hit.owner, params, at_now, pool, active, fp,
                        state, gal, arc, r, rec, status_rng, 0.0, j) {
                        continue;
                    }
                }
                if killed {
                    // A CHAIN, and it needs no arranging: this body's own corpse
                    // explosion is queued here and drained on the next pass, which
                    // is the wiki's "chain reaction that can lead to very large
                    // areas being cleared from a single shot".
                    let acid = params.acid_shells.filter(|a| !exploded[j] && !(hit.corpse_explosion && a.single_pulse));
                    if acid.is_some() {
                        exploded[j] = true;
                    }
                    dbf.on_death(at_now, hit.owner, acid, fp);
                } else if settled.contacted_damage() > 0. && hit.corpse_explosion && (params.has_any_abilities() || w.perfect_reload_heat) {
                    // Acid Shells counts as Sobek weapon damage for Extra Hit buffs;
                    // direct Extra Hit kills can chain Acid Shells, while status kills
                    // caused by that Extra Hit are suppressed from retriggering it.
                    let xh_bracket = if params.has_any_abilities() {
                        active.extra_hit_bracket(at_now, w)
                    } else {
                        1.0
                    };
                    let xh_hidden = xh_bracket + active.extra_hit_reads_shift;
                    let can_chain = !exploded[j] && !params.acid_shells.is_some_and(|a| a.single_pulse);
                    if fire_extra_hits(
                        hit.owner,
                        dmg,
                        xh_bracket,
                        xh_hidden,
                        1.0,
                        ExtraHitTrigger::Corpse,
                        w.perfect_reload_heat,
                        false,
                        active.status_chance,
                        at_now,
                        j,
                        fp,
                        can_chain,
                        dbf,
                        gal,
                        arc,
                        state,
                        params,
                        active,
                        &mit,
                        r,
                        rec,
                        status_rng,
                    ) && can_chain
                        && params.acid_shells.is_some()
                    {
                        exploded[j] = true;
                    }
                } else if settled.contacted_damage() > 0. && hit.blast_xh_bracket > 0.0 && params.has_any_abilities() {
                    // Each surviving neighbor struck by a 5 m Blast radial
                    // detonation triggers Xata's Whisper at f^3 with the weapon's
                    // elemental bracket.
                    fire_extra_hits(
                        hit.owner,
                        dmg,
                        hit.blast_xh_bracket,
                        hit.blast_xh_bracket,
                        1.0,
                        ExtraHitTrigger::Blast,
                        false,
                        false,
                        active.status_chance,
                        at_now,
                        j,
                        fp,
                        false,
                        dbf,
                        gal,
                        arc,
                        state,
                        params,
                        active,
                        &mit,
                        r,
                        rec,
                        status_rng,
                    );
                }
                if !killed
                    && eff > 0.
                    && !hit.corpse_explosion
                    && dtype == DamageType::Blast
                    && bodies[j].state.overguard <= 0.
                    && scene_3d.is_none_or(|s| s.can_apply_knockdown(j))
                {
                    let dir_quad = scene_3d.map_or(0, |scene| {
                        let p_from = scene.body_aabb_center(from).along(hit.origin_offset, 1.);
                        let j_off = super::displacement::live_offset(&bodies[j], at_now);
                        super::displacement::blast_dir_quadrant(scene, j, p_from, j_off)
                    });
                    if bodies[j].debuffs.apply_stagger(at_now, false, dir_quad) {
                        if let Some(scene) = scene_3d {
                            let p_from = scene.body_aabb_center(from).along(hit.origin_offset, 1.);
                            super::displacement::flinch_from(&mut bodies[j], scene, j, p_from, 0.35, 0.35, at_now);
                        }
                    }
                }
            }
        }
    }

        // 3. Contagious Bond status proliferation on companion kills (`Proliferation`).
        proliferations.clear();
        for (b, f) in bodies.iter_mut().enumerate() {
            for p in f.debuffs.pending_proliferations.drain(..) {
                proliferations.push((b, p));
            }
        }
        if !proliferations.is_empty() {
            did_any = true;
            if proliferations.len() > 1 {
                proliferations.sort_by(|a, b| a.1.at.total_cmp(&b.1.at).then(a.0.cmp(&b.0)));
            }
            for &(from, burst) in &proliferations {
                if let Some(cb) = params.seat_contagious_bond(burst.owner) {
                    deliver_proliferation(
                        from, burst, cb, w, bodies, params, active, &area.near,
                        gal, arc, r, rec, status_rng,
                    );
                }
            }
        }

        // 3b. Saxum Mod Set Lifted-enemy on-death explosions (6.0 s CanReproc=0 cooldown).
        let mut saxum_events: Vec<(usize, PendingSaxumExplosion)> = Vec::new();
        for (b, f) in bodies.iter_mut().enumerate() {
            for ev in f.debuffs.pending_saxum.drain(..) {
                saxum_events.push((b, ev));
            }
        }
        if !saxum_events.is_empty() {
            did_any = true;
            if saxum_events.len() > 1 {
                saxum_events.sort_by(|a, b| a.1.at.total_cmp(&b.1.at).then(a.0.cmp(&b.0)));
            }
            if let Some(saxum) = params.saxum_set {
                for (from, ev) in saxum_events {
                    // Strict `remaining < 0.0f` re-arm (`0xf67a80`): exact 6.000 s stays locked.
                    if ev.at > area.saxum_cooldown_until {
                        area.saxum_cooldown_until = ev.at + saxum.cooldown_seconds;
                        deliver_saxum_explosion(
                            from, ev, saxum, bodies, params, active, &area.near,
                            gal, arc, r, rec, status_rng,
                        );
                    }
                }
            }
        }

        // 3c. Mecha Mod Set marked-enemy on-death status proliferation.
        let mut mecha_events: Vec<(usize, MechaSpreadPending)> = Vec::new();
        for (b, f) in bodies.iter_mut().enumerate() {
            for ev in f.debuffs.pending_mecha.drain(..) {
                mecha_events.push((b, ev));
            }
        }
        if !mecha_events.is_empty() {
            did_any = true;
            if mecha_events.len() > 1 {
                mecha_events.sort_by(|a, b| a.1.at.total_cmp(&b.1.at).then(a.0.cmp(&b.0)));
            }
            for (from, ev) in mecha_events {
                deliver_mecha_spread(from, ev, bodies, params, &area.near);
            }
        }

        // 4. Shivering Contagion 6 m Cold status spread (non-recursive).
        let mut cold_spreads: Vec<(usize, (f64, f64, f64, usize))> = Vec::new();
        for (b, f) in bodies.iter_mut().enumerate() {
            for cs in f.debuffs.pending_cold_spreads.drain(..) {
                cold_spreads.push((b, cs));
            }
        }
        if !cold_spreads.is_empty() {
            did_any = true;
            let reach_max = 6.0 + crate::rules::space::BODY_RADIUS_M + 1e-9;
            let dynamic = bodies.iter().any(|b| b.debuffs.displacement.is_some());
            for (from, (at, dur_mult, extra_secs, target_stacks)) in cold_spreads {
                let nbs: Vec<usize> = if !dynamic {
                    let mut v = Vec::new();
                    for &(centre_gap, nb_u32) in area.near.list_from(from) {
                        if centre_gap > reach_max {
                            break;
                        }
                        let nb = nb_u32 as usize;
                        if nb != from {
                            v.push(nb);
                        }
                    }
                    v
                } else if let Some(scene) = scene_3d {
                    let origin = super::displacement::live_aabb_center(&bodies[from], scene, from, at);
                    (0..bodies.len())
                        .filter(|&nb| nb != from && {
                            let local = origin.minus(super::displacement::live_offset(&bodies[nb], at));
                            scene.distance_if_near(local, nb, 6.0 + 1e-9) <= 6.0 + 1e-9
                        })
                        .collect()
                } else if let Some(from_spec) = params.body(from) {
                    let origin = super::displacement::live_floor_at(&bodies[from], from_spec.at, at);
                    (0..bodies.len())
                        .filter(|&nb| {
                            nb != from
                                && params
                                    .body(nb)
                                    .is_some_and(|s| origin.distance(super::displacement::live_floor_at(&bodies[nb], s.at, at)) <= reach_max)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                for nb in nbs {
                    let Some(spec) = params.body(nb) else { continue; };
                    if bodies[nb].state.phase != super::target_state::Phase::Physical
                        || spec.params.status_immunities.contains(&DamageType::Cold)
                    {
                        continue;
                    }
                    let nb_stacks = bodies[nb].debuffs.freeze.iter().filter(|&&e| e > at).count();
                    for _ in nb_stacks..target_stacks {
                        let b = &mut bodies[nb];
                        if b.debuffs.apply_cold_to_target_extra(&mut b.state, spec.params, at, dur_mult, extra_secs) {
                            r.procs += 1;
                        }
                    }
                }
            }
        }

        if !did_any
            || !bodies.iter().any(|f| {
                f.debuffs.radial_ticks.iter().any(|p| due(p.at, p.owner))
                    || f.debuffs.area_hit.iter().any(|h| due(h.at, h.owner))
                    || !f.debuffs.pending_proliferations.is_empty()
                    || !f.debuffs.pending_cold_spreads.is_empty()
                    || !f.debuffs.pending_pulls.is_empty()
                    || (params.arcane.melee_vortex_chance > 0.0 && f.debuffs.magnetic_wielder_kill_offset.is_some())
            })
        {
            break;
        }
    }
}

/// Gas radius grows from the base by one step per live stack in the emitting group.
pub(super) const GAS_RADIUS_M: f64 = 3.0;
pub(super) const GAS_RADIUS_STEP_M: f64 = 0.3;
pub(super) const GAS_RADIUS_MAX_M: f64 = 6.0;
/// THE TESLA CHAIN's, and it does not grow: "all enemies in a 3-meter radius".
pub(super) const TESLA_RADIUS_M: f64 = 3.0;

struct ProcDotCtx<'a> {
    source_faction: f64,
    slash_duration_factor: f64,
    params: &'a FightParams,
    owner: Seat,
    at: f64,
    body_index: usize,
    seeded_by: u32,
    mb_live: f64,
    crit_multiplier: f64,
    part_factor: f64,
    landing: ProcLanding,
    attrition: f64,
    sdm: f64,
    ecl: f64,
    depth: u32,
    native_source: Option<crate::rules::upgrades::NativeScalar>,
    native_part: Option<crate::model::HitPart>,
    general_cap: Option<usize>,
    status_damage_live: f64,
    duration: f64,
    group_key: crate::rules::status::radial::GroupKey,
}

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn make_proc_seed(
    mb_live: f64,
    coefficient: f64,
    sdm: f64,
    crit_multiplier: f64,
    body_part: f64,
    attrition: f64,
    ecl: f64,
) -> crate::record::Seed {
    crate::record::Seed {
        base: mb_live,
        coefficient,
        status_damage: sdm,
        critical: crit_multiplier,
        body_part,
        attrition,
        ability_final: ecl,
        faction: 1.0,
    }
}

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn dot_cap_with_unit(dtype: DamageType, general_cap: Option<usize>) -> Option<usize> {
    match (dot_family_cap(dtype), general_cap) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, u) => u,
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
#[wfsim_gas_macro::metered]
fn push_proc_dot(
    ctx: &ProcDotCtx<'_>,
    debuffs: &mut DebuffState,
    rec: &mut crate::record::Record,
    dtype: DamageType,
    coeff: f64,
    bracket: f64,
    delay: f64,
    ticks: u32,
    ignores_armor: bool,
) -> Dot {
    let part = if dot_takes_weakpoint(dtype) { ctx.part_factor } else { 1.0 };
    let vulnerability = 1.0 + debuffs.status_damage_vulnerability;
    let sdm = ctx.sdm + ctx.params.status_damage_of(dtype) * vulnerability;
    let base_seed = make_proc_seed(ctx.mb_live, coeff, sdm, ctx.crit_multiplier, part, ctx.attrition, ctx.ecl);
    let retained = match ctx.native_source {
        Some(source) if matches!(dtype, DamageType::Electricity | DamageType::Gas) => {
            let packet = crate::model::DamageData::new(source);
            let kind = crate::model::ProcType::from_damage_type(dtype).expect("ordinary status id");
            let stored = packet.retained_proc_seed(kind, proc_damage_entries(ctx.params, ctx.status_damage_live)) * vulnerability as f32;
            if rec.native_trace_is_on() {
                let at = ctx.at;
                let body_index = ctx.body_index;
                let native_part = ctx.native_part;
                let params = ctx.params;
                let status_damage_live = ctx.status_damage_live;
                rec.trace_native(at, || crate::record::NativeStep {
                    phase: "status_application", proc_type: Some(kind.id()),
                    part: native_part.map(|part| part.0),
                    entries: proc_damage_entries(params, status_damage_live).filter_map(|entry| entry.for_proc(kind)).collect(),
                    materialized: Some(false),
                    ..crate::record::NativeStep::new(at, body_index, "ALN-MAG-03.child.WEAPON_PROC_DAMAGE",
                        &[source.base()], stored)
                });
            }
            crate::model::StoredStatusSeed::Radial { retained_seed: stored, coefficient: coeff as f32 }
        }
        _ if matches!(dtype, DamageType::Electricity | DamageType::Gas) =>
            crate::model::StoredStatusSeed::radial(base_seed),
        _ => crate::model::StoredStatusSeed::from_unbound_source(base_seed),
    };
    let duration = if dtype == DamageType::Slash { ctx.duration * ctx.slash_duration_factor } else { ctx.duration };
    let expiry = ctx.at + if ctx.general_cap.is_some() { debuffs.vip_lifetime(duration, ctx.params) } else { duration };
    let radial = matches!(dtype, DamageType::Electricity | DamageType::Gas);
    let (first_tick, ticks) = if ctx.general_cap.is_some() {
        let first = if radial {
            debuffs.active_radial_clock(dtype, ctx.at).unwrap_or_else(|| {
                ctx.at + ctx.params.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds)
            })
        } else { ctx.at + vip_dot_delay(ctx.params) };
        let span = expiry - first;
        let count = if radial {
            if ctx.duration <= super::debuffs::MIN_PROC_DURATION || span <= 1e-12 {
                0.0
            } else {
                (span - 1e-12).ceil()
            }
        } else { span.floor() + 1. };
        if radial && ctx.duration > super::debuffs::MIN_PROC_DURATION {
            debuffs.note_radial_application(dtype, ctx.at, first, expiry);
        }
        (first, count.max(0.) as u32)
    } else if radial {
        if ticks == 0 || ctx.duration <= super::debuffs::MIN_PROC_DURATION {
            (ctx.at + delay, 0)
        } else {
            let first = debuffs.active_radial_clock(dtype, ctx.at).unwrap_or(ctx.at + delay);
            let span = expiry - first;
            let count = if first > ctx.at + 1e-12 {
                if span < -1e-12 { 0 } else { (span + 1e-12).floor() as u32 + 1 }
            } else if span <= 1e-12 {
                0
            } else {
                (span - 1e-12).ceil().max(0.0) as u32
            };
            debuffs.note_radial_application(dtype, ctx.at, first, expiry);
            (first, count)
        }
    } else { (ctx.at + delay, ticks) };
    let group_key = debuffs.pending_break_group.unwrap_or(ctx.group_key);
    let native_group = if matches!(dtype, DamageType::Electricity | DamageType::Gas) && ticks > 0 {
        debuffs.resolve_radial_group(group_key)
    } else {
        None
    };
    if let Some(f) = super::debuffs::dot_family_slot(dtype) {
        if ctx.general_cap.is_none()
            && (ticks == 0
                || (radial && expiry > first_tick + f64::from(ticks.saturating_sub(1)) + 1e-9))
        {
            let until = ctx.at + ctx.duration;
            debuffs.subtick_dot_until[f] = Some(debuffs.subtick_dot_until[f].map_or(until, |e| e.max(until)));
        }
    }
    let mut dot = Dot {
        vip_slot: 0, expiry, native_group,
        native_part: ctx.native_part,
        owner: ctx.owner,
        next_tick: first_tick,
        ticks_left: ticks,
        cause: ctx.seeded_by,
        retained,
        proc_base: retained.snapshot_damage() / coeff * ctx.source_faction,
        landing: if lands_on_a_part(dtype) { ctx.landing } else { ProcLanding::default() },
        unit: coeff * sdm * ctx.ecl,
        bracket,
        depth: ctx.depth,
        dtype,
        ignores_armor,
        seed: rec.seed(match ctx.native_source {
            Some(_) if retained.radial_values().is_some() => crate::model::StatusSeed {
                coefficient: coeff,
                ..crate::model::StatusSeed::supplied(retained.radial_values().expect("native radial seed").0 as f64)
            },
            _ => base_seed,
        }),
    };
    if !radial { debuffs.delayed_group(&mut dot, ctx.at, group_key); }
    if let Some(cap) = ctx.general_cap {
        let had_live = debuffs.vip_status_count(dtype) > 0;
        debuffs.note_status_corpse_origin(dtype, had_live);
        return debuffs.push_vip_dot(dot, cap.min(dot_family_cap(dtype).unwrap_or(cap)), ctx.at);
    }
    if dot.ticks_left > 0 {
        let had_live = debuffs.live_dot_count(dtype) > 0;
        debuffs.note_status_corpse_origin(dtype, had_live);
        debuffs.push_dot_capped(dot, dot_cap_with_unit(dtype, ctx.general_cap));
    }
    dot
}

// Consolidated VIP buckets fire on the first frame whose countdown is negative (S1).
#[wfsim_gas_macro::metered]
pub(super) fn vip_dot_delay(params: &FightParams) -> f64 {
    let dt = params.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds);
    let mut remaining = 1.0f32;
    let mut frames = 0;
    while remaining >= 0.0 {
        remaining -= dt as f32;
        frames += 1;
    }
    f64::from(frames) * dt
}

/// ForcedDeathProcs on the killing projectile retains the hit for the corpse cloud.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn gas_on_direct_kill(
    owner: Seat, params: &FightParams, active: &FightParams, body_index: usize, at: f64,
    raw: f64, status_damage_live: f64, duration_multiplier: f64,
    debuffs: &mut DebuffState, rec: &mut crate::record::Record,
) {
    let foe = params.body(body_index).map_or(&params.foe, |s| s.params);
    if duration_multiplier <= 0.0 || foe.status_immunities.contains(&DamageType::Gas) {
        return;
    }
    let duration = super::debuffs::proc_duration(STATUS_DURATION, duration_multiplier);
    let ctx = ProcDotCtx {
        source_faction: 1.0, slash_duration_factor: 1., params, owner, at, body_index, seeded_by: rec.shot().unwrap_or(u32::MAX),
        mb_live: raw, crit_multiplier: 1.0, part_factor: 1.0, landing: ProcLanding::default(),
        attrition: 1.0, sdm: (params.status_damage_multiplier + status_damage_live)
            * (1.0 + debuffs.status_damage_vulnerability), ecl: 1.0, depth: DEPTH_HIT,
        native_source: None, native_part: None,
        general_cap: foe.stack_caps.map(|caps| caps.general), status_damage_live,
        duration, group_key: radial_group_key(owner, active),
    };
    push_proc_dot(&ctx, debuffs, rec, DamageType::Gas, DOT_COEFFICIENT, 1.0, 0.0,
        (duration.floor() as u32).max(1), false);
}

#[allow(clippy::too_many_arguments, clippy::manual_map)]
#[wfsim_gas_macro::metered]
pub(super) fn settle_procs(
    procs: &[DamageType],
    // WHOSE PROCS THESE ARE. Every DoT they leave carries it, so the tick that
    // pays out four seconds later is still credited to whoever applied it.
    owner: Seat,
    at: f64,
    body_index: usize,
    scale: InstanceScale,
    debuffs: &mut DebuffState,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    target: &mut TargetState,
    params: &FightParams,
    active: &FightParams,
    mit: &Mitigation,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    // WHICH BODY THIS LANDS ON — `params.foe` until a formation could hold
    // more than one. Its stack caps and its status immunities are
    // its own; the weapon-side half stays on `params`, shared by every body in
    // the fight because the weapon is.
    foe: &Foe,
    // How far this batch of procs is from the hit that started it — see
    // `faction_at`. A hit's own procs are DEPTH_PROC; a proc that Primary
    // Debilitate split out of one is DEPTH_DERIVED_PROC, because it came
    // through an extra damage instance.
    depth: u32,
) {
    // OnDamaged clears Frailty before applying the target's full stack limit.
    let extra = active.bespoke.as_ref().map_or(0, |b| b.replace_puncture_stacks);
    let weakened_cap = foe.stack_caps.map_or(WEAKENED_CAP, |c| c.puncture.min(WEAKENED_CAP))
        + if target.overguard > 0. { 0 } else { extra + active.puncture_max_stacks_bonus };
    let mut replaced;
    let procs = if extra > 0 && depth == DEPTH_PROC && !foe.status_immunities.contains(&DamageType::Puncture) {
        debuffs.weakened.clear();
        replaced = crate::rules::status::HitProcs::from_slice(procs);
        for _ in 0..weakened_cap {
            replaced.push(DamageType::Puncture);
        }
        &replaced[..]
    } else { procs };
    if procs.is_empty() { return; }
    let InstanceScale { extra_proc_seconds, native_source, native_part, mb_live, crit_multiplier, part_factor, landing, attrition, xh_bracket, status_damage_live } =
        scale;
    let status_damage = arc.status_duration(params, at);
    let duration = |base| super::debuffs::proc_duration(base + extra_proc_seconds, status_damage);
    let vulnerability = 1.0 + debuffs.status_damage_vulnerability;
    let sdm = (params.status_damage_multiplier + status_damage_live) * vulnerability;
    let caps = foe.stack_caps;
    let general_cap = match caps {
        Some(c) => Some(c.general),
        None => None,
    };
    let ten_cap = match general_cap {
        Some(g) => TEN_STACK_CAP.min(g),
        None => TEN_STACK_CAP,
    };
    let mut corrosion_cap = None;
    let stagger_cap = match caps {
        Some(c) => STAGGER_CAP.min(c.impact),
        None => STAGGER_CAP,
    };
    let heat_cap: Option<usize> = general_cap;
    // Elemental DoT tick (data/debuffs): 0.5 × ModifiedBase ×
    // (1 + element bonuses) × (1 + status damage) × crit/part
    // snapshot. Delay-1 DoTs tick at +1..+6 s; delay-0 (Electricity/
    // Gas) at 0..+5 s (the +6 s event is a dud).
    // Signed until the end: a duration under the delay is floor(<0) + 1 = 0
    // ticks, and casting the floor first wrapped it to 0 + 1.
    let delayed_ticks = || (((BLEED_TICKS as f64 + extra_proc_seconds) * status_damage - BLEED_DELAY).floor() + 1.0).max(0.0) as u32;
    let slash_duration_factor = || active.bespoke.as_ref().map_or(1.0, |b| {
            if b.slash_duration_multiplier > 0.0 { b.slash_duration_multiplier } else { 1.0 }
        });
    let slash_delayed_ticks = || {
        (((BLEED_TICKS as f64 + extra_proc_seconds) * status_damage * slash_duration_factor() - BLEED_DELAY).floor() + 1.0).max(0.0) as u32
    };
    // ONE TICK AT LEAST, until the duration is gone: past -100% status duration
    // "all duration/DoT procs are nullified" (MECHANICS §6), Tesla and Gas included.
    let immediate_ticks = || if status_damage <= 0.0 {
        0
    } else {
        (((BLEED_TICKS as f64 + extra_proc_seconds) * status_damage).floor() as u32).max(1)
    };
    let mut blast_faction = None;
    let ability_final = std::cell::OnceCell::new();
    let ecl = || *ability_final.get_or_init(|| params.weapon_final_at(active, at));
    let seeded_by = rec.shot().unwrap_or(u32::MAX);
    let group_key = || radial_group_key(owner, active);
    let dot_ctx = std::cell::OnceCell::new();
    let dot_context = || dot_ctx.get_or_init(|| ProcDotCtx {
        params,
        owner,
        at,
        body_index,
        seeded_by,
        source_faction: params.faction_at_time_for(at, foe),
        slash_duration_factor: slash_duration_factor(),
        mb_live,
        crit_multiplier,
        part_factor,
        landing,
        attrition,
        sdm,
        ecl: ecl(),
        depth,
        native_source,
        native_part,
        general_cap,
        status_damage_live,
        duration: duration(STATUS_DURATION),
        group_key: group_key(),
    });
    let incoming = if params.arcane.debilitate_chance > 0.0 {
        let mut packet = crate::model::DamageData::new(scale);
        packet.source = Some(crate::model::SourceId(owner.0 as u32));
        packet.source_weapon = Some(crate::model::WeaponId(owner.0 as u32));
        packet.part = if landing.head { crate::model::HitPart::HEAD } else { crate::model::HitPart::BODY };
        packet.position = [target.at.x as f32, 0.0, target.at.y as f32, 1.0];
        packet.procs = crate::model::ProcCounters::from_types(procs.iter().copied());
        Some(packet)
    } else { None };
    let generation = target.generation;
    let mut qualified = 0_u32;
    for &proc in procs {
        // Read before the match applies it — see the Debilitate hook below.
        let accepted = !foe.status_immunities.contains(&proc);
        if incoming.is_some() && combined_stacks(debuffs, proc) + usize::from(accepted) >= DEBILITATE_STACKS {
            if let Some(kind) = crate::model::ProcType::from_damage_type(proc) {
                // M34 observes the tenth application even when Blast drains inline.
                qualified |= 1 << kind.id();
            }
        }
        if !accepted { continue; }
        r.procs += 1;
        match proc {
            DamageType::Impact => {
                debuffs.push_proc_stack(
                    super::debuffs::ProcStackKind::Stagger,
                    at + duration(STAGGER_DURATION),
                    stagger_cap,
                    at,
                );
                if target.overguard <= 0.0 && params.scene_3d.is_some() {
                    if let Some(scene) = params.scene_3d.as_deref() {
                        let vip = scene.impact_vip_escalation(body_index);
                        let stacks = debuffs.stagger.len();
                        let heavy = if vip {
                            // VipImpactDamageProc alternates {Stagger, BigStagger, Stagger, BigStagger}.
                            matches!(stacks, 2 | 4..)
                        } else {
                            // BaseImpactDamageProc escalates {Stagger, Stagger, Stagger, BigStagger}.
                            stacks >= 4
                        };
                        let cd = scene.stagger_cd_s(body_index);
                        let u01 = if cd[1] > cd[0] {
                            let mut z = at.to_bits()
                                ^ ((body_index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                                ^ ((r.procs as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9));
                            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                            z ^= z >> 31;
                            (z >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
                        } else {
                            0.0
                        };
                        let entered = debuffs.apply_stagger_checked(
                            at,
                            heavy,
                            0,
                            scene.pose_idx(body_index),
                            cd,
                            u01,
                        );
                        if entered && scene.can_apply_knockdown(body_index) {
                            let origin = scene.player_origin();
                            super::displacement::flinch_debuffs_from(
                                debuffs,
                                target.overguard,
                                scene,
                                body_index,
                                origin,
                                if heavy { 0.35 } else { 0.12 },
                                if heavy { 0.35 } else { 0.18 },
                                at,
                            );
                        }
                    }
                }
            }
            DamageType::Puncture => {
                debuffs.push_proc_stack(
                    super::debuffs::ProcStackKind::Weakened,
                    at + duration(WEAKENED_DURATION),
                    weakened_cap,
                    at,
                );
                // FLENSING SPIKES counts the BULLET, once per body. The pellet
                // counter has already ticked for the hit that carries these
                // procs, so its explosion and any second proc read the same
                // number and are not a second bullet.
                if debuffs.flensed_by != Some(r.pellets) {
                    debuffs.flensed_by = Some(r.pellets);
                    debuffs.flensed += 1;
                }
                let count = params.arcane.cold_bursts_on_puncture;
                if count > 0 {
                    if !foe.status_immunities.contains(&DamageType::Cold) {
                        for _ in 0..count {
                            r.procs += u32::from(debuffs.apply_cold_to_target(target, foe, at, status_damage));
                        }
                    }
                    if !params.others.is_empty() {
                        debuffs.transfers.push(Transfer::Cold {
                            at, duration: status_damage, radius: params.arcane.cold_burst_radius_m, count,
                        });
                        debuffs.mark_area_pending();
                    }
                }
            }
            DamageType::Slash => {
                arc.bleed_combo_point(owner, at, rng);
                push_proc_dot(
                dot_context(),
                debuffs,
                rec,
                DamageType::Slash,
                BLEED_COEFFICIENT,
                1.0, // Bleed: elemental mods never scale the ticks
                BLEED_DELAY,
                slash_delayed_ticks(),
                true, // Cinematic: ignores armor
            ); }
            DamageType::Toxin => {
                // Primary Blight: each Toxin status THIS WEAPON
                // applies grants one stack to both of its buffs
                // (crit damage + multishot). The weapon-only rule is
                // the arcane's own (wiki), not a sim limitation.
                arc.bump_trigger(&params.arcane.buffs, ArcTrigger::ToxinStatus, at);
                let _ = push_proc_dot(
                    dot_context(),
                    debuffs,
                    rec,
                    DamageType::Toxin,
                    DOT_COEFFICIENT,
                    active.elem_bracket(DamageType::Toxin),
                    1.0,
                    delayed_ticks(),
                    false,
                );
            }
            DamageType::Electricity => {
                // MagneticDamageProc writes DHT_DOT (0x1416c9d08..0x1416c9d1b),
                // excluded by OnElectricityProcCondition.IgnoreHitTypes.
                if debuffs.pending_break_group.is_none() {
                    arc.bump_trigger(&params.arcane.buffs, ArcTrigger::ElectricityStatus, at);
                }
                // Tesla chain arcs are emitted live from the host on each
                // consolidated tick in `process_ticks` -> `drain_area_procs`,
                // so host death immediately stops neighbour arcs without
                // polluting neighbour status slots.
                let _ = push_proc_dot(
                    dot_context(),
                    debuffs,
                    rec,
                    DamageType::Electricity,
                    DOT_COEFFICIENT,
                    active.elem_bracket(DamageType::Electricity),
                    0.0,
                    immediate_ticks(),
                    false,
                );
                if target.overguard <= 0.0 && params.scene_3d.is_some() {
                    if let Some(scene) = params.scene_3d.as_deref() {
                        debuffs.reaction_pose_idx = scene.pose_idx(body_index);
                    }
                    let stun_dur = duration(STATUS_DURATION).min(3.0);
                    debuffs.apply_elec_stun(at, stun_dur);
                }
            }
            DamageType::Gas => {
                // Gas cloud ticks are emitted live from the host (or lingering
                // corpse cloud retained by `on_death`) on each consolidated
                // tick in `process_ticks` -> `drain_area_procs`.
                let _ = push_proc_dot(
                    dot_context(),
                    debuffs,
                    rec,
                    DamageType::Gas,
                    DOT_COEFFICIENT,
                    // LITERAL GAS SOURCES ONLY — a Heat or Toxin mod adds
                    // nothing to a Gas tick, which is the wiki's own rule and
                    // the reason Leaded Gas is worth carrying: a bonus for GAS
                    // is one of the only things that ever reaches one, and it
                    // arrives through `element_at` at every tick.
                    1.0,
                    0.0,
                    immediate_ticks(),
                    false,
                );
            }
            DamageType::Heat => {
                // Singleton accumulator: add the contribution and
                // refresh the shared clock; ticks stay anchored to
                // the first proc (ignite.yaml).
                // Cascadia Flare: each applied Heat status grants
                // one stack and refreshes the shared timer (own
                // procs only — the "any source" clause waits on a
                // multi-actor world).
                arc.bump_trigger(&params.arcane.buffs, ArcTrigger::HeatStatus, at);
                if status_damage <= 0.0 && heat_cap.is_none() {
                    let until = at + super::debuffs::MIN_PROC_DURATION;
                    debuffs.subtick_heat_until =
                        Some(debuffs.subtick_heat_until.map_or(until, |e| e.max(until)));
                } else {
                    // Heat snapshots Eclipse and the hit's part factor (M90).
                    // The tick re-reads the element bracket and faction bonus.
                    let ecl = ecl();
                    let contrib = DOT_COEFFICIENT * mb_live * sdm * crit_multiplier * part_factor * ecl;
                    let had_live = debuffs.heat.as_ref().is_some_and(|h| h.expiry > at);
                    if !had_live {
                        debuffs.heat_owner = Some(owner);
                        debuffs.heat_form = Some(active.form);
                        debuffs.heat_proliferated = 0.0;
                    }
                    debuffs.note_status_corpse_origin(DamageType::Heat, had_live);
                    let lifetime = duration(STATUS_DURATION);
                    let expiry = at + if heat_cap.is_some() { debuffs.vip_lifetime(lifetime, params) } else { lifetime };
                    debuffs.apply_heat(
                        at,
                        contrib,
                        expiry,
                        heat_cap,
                        HeatOrigin {
                            source: heat_cap.map(|_| super::dot::HeatSource {
                                group: group_key(), owner, panel: params as *const FightParams as usize,
                                faction: params.faction_at_time_for(at, foe),
                                first_delay: vip_dot_delay(params),
                            }),
                            proc_base: contrib / DOT_COEFFICIENT * params.faction_at_time_for(at, foe),
                            bracket: active.elem_bracket(DamageType::Heat),
                            depth,
                            // The seed taken out of `contrib`, exactly as a Dot's.
                            unit: if heat_cap.is_some() { DOT_COEFFICIENT } else { DOT_COEFFICIENT * sdm * ecl },
                        },
                    );
                    if target.overguard <= 0.0 && params.scene_3d.is_some() {
                        if let Some(scene) = params.scene_3d.as_deref() {
                            debuffs.reaction_pose_idx = scene.pose_idx(body_index);
                        }
                        let panic_start = at + 0.5;
                        let panic_end = (at + 4.0).min(expiry);
                        debuffs.apply_heat_panic(at, panic_start, panic_end);
                    }
                }
            }
            DamageType::Cold => {
                // Primary Frostbite: each Cold status THIS WEAPON APPLIES
                // grants one stack to both of its buffs (crit damage +
                // multishot). "Applies" is the whole of it: the bump runs AFTER
                // the proc and only when one exists, so a Cold proc landing on
                // a FROZEN target grants nothing — `frozen.yaml` says such a
                // proc is inert. Frozen lasts 3 s against a 12 s buff, so
                // getting this wrong never shows as the arcane going dark, only
                // as it never quite decaying.
                if let Some(scene) = params.scene_3d.as_deref() {
                    debuffs.cold_slow_base = scene.cold_slow_base(body_index);
                }
                if debuffs.apply_cold_to_target_extra(target, foe, at, status_damage, extra_proc_seconds) {
                    arc.bump_trigger(&params.arcane.buffs, ArcTrigger::ColdStatus, at);
                    if active.status_spread_chance > 0.0
                        && (active.status_spread_chance >= 1.0 || rng.chance(active.status_spread_chance))
                    {
                        debuffs.queue_cold_spread((at, status_damage, extra_proc_seconds, debuffs.freeze.len()));
                    }
                }
            }
            DamageType::Magnetic => {
                debuffs.push_proc_stack(
                    super::debuffs::ProcStackKind::Disrupt,
                    at + duration(STATUS_DURATION),
                    ten_cap,
                    at,
                );
                target.sync_shield_block(foe, at, debuffs);
                debuffs.last_disrupt_source = Some((group_key(), owner));
            }
            DamageType::Viral => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::Virus,
                at + duration(STATUS_DURATION),
                ten_cap,
                at,
            ),
            DamageType::Corrosive => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::Corrosion,
                at + duration(CORROSION_DURATION),
                *corrosion_cap.get_or_insert_with(|| params.corrosion_cap(general_cap)),
                at,
            ),
            DamageType::Radiation => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::Confusion,
                at + duration(STATUS_DURATION),
                ten_cap,
                at,
            ),
            DamageType::Void => {
                if foe.sentient_adaptation.is_some() {
                    target.sentient.clear_adapted_resistances();
                }
                if foe.suppress_void_attractor { continue; }
                let expiry = at + duration(ATTRACTOR_DURATION);
                debuffs.push_proc_stack(
                    super::debuffs::ProcStackKind::Attractor,
                    expiry,
                    1,
                    at,
                );
                let part = if landing.head {
                    crate::scene::AttractorPart::Head
                } else {
                    crate::scene::AttractorPart::Torso
                };
                debuffs.apply_radiant_attractor(at, expiry, part);
            }
            DamageType::Tau => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::Tau,
                at + duration(TAU_DURATION),
                ten_cap,
                at,
            ),
            DamageType::TauImpact => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::TauImpact,
                at + duration(TAU_DURATION),
                ten_cap,
                at,
            ),
            DamageType::TauPuncture => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::TauPuncture,
                at + duration(TAU_DURATION),
                general_cap.map_or(8, |g| g.min(8)),
                at,
            ),
            DamageType::TauSlash => debuffs.push_proc_stack(
                super::debuffs::ProcStackKind::TauSlash,
                at + duration(TAU_DURATION),
                ten_cap,
                at,
            ),
            // THE REST OF A SHOT THAT FILLED THE PILE ADDS NO STACK — see
            // `DebuffState::blast_spent_by`. Only the stack: the proc is still a
            // proc, and Cascadia Empowered below pays for it (M108).
            DamageType::Blast if debuffs.blast_spent_by == Some((r.shots, at)) => {}
            DamageType::Blast => {
                if let Some(c) = caps {
                    if debuffs.blast.len() >= c.general {
                        debuffs.blast.remove(0); // FIFO replace-oldest
                    }
                }
                let charges_gauge = match &params.cycle {
                    Some(c) => active.form == c.base_form.form && matches!(c.arms,
                        Arms::Gauge { charge_on: crate::model::ChargeOn::HitsAndWeakpoints, .. }),
                    None => false,
                };
                let had_live = debuffs.blast.iter().any(|b| b.fuse > at);
                debuffs.note_status_corpse_origin(DamageType::Blast, had_live);
                let fm2 = *blast_faction.get_or_insert_with(|| faction_at(params.faction_at_time_for(at, foe), depth));
                let blast_proc_base = mb_live * sdm * crit_multiplier * part_factor * ecl() * params.faction_at_time_for(at, foe);
                debuffs.blast.push(BlastStack {
                    form: active.form,
                    owner,
                    proc_base: blast_proc_base,
                    charges_gauge,
                    fuse: at + duration(BLAST_FUSE),
                    value: BLAST_COEFFICIENT
                        * mb_live
                        * sdm
                        * crit_multiplier
                        * part_factor
                        * fm2,
                    xh_bracket,
                    // A BLAST STACK FREEZES ITS FACTION and takes neither
                    // attrition nor the ability's final multiplier.
                    seed: if rec.is_on() {
                        rec.seed(crate::record::Seed {
                            attrition: 1.0,
                            ability_final: 1.0,
                            faction: fm2,
                            ..make_proc_seed(mb_live, BLAST_COEFFICIENT, sdm, crit_multiplier, part_factor, attrition, ecl())
                        })
                    } else {
                        u32::MAX
                    },
                });
                if debuffs.blast.len() >= TEN_STACK_CAP {
                    // Early detonation: every stack's single-target
                    // hit at once, all stacks consumed (radial
                    // excluded — it never hits the host).
                    let mut fired = std::mem::take(&mut debuffs.blast);
                    debuffs.blast_spent_by = Some((r.shots, at));
                    let mut total = 0.0_f64;
                    let mut xh_total = 0.0_f64;
                    for b in &fired {
                        total += b.value;
                        xh_total += b.value * b.xh_bracket;
                    }
                    // …AND THE OTHER HALF, which is the bigger one: a
                    // SIMULTANEOUS detonation reaches 5 m at ten times the
                    // per-stack value the host takes. The host is excluded by
                    // the page's own words — "the initial target of the blast
                    // procs is not dealt this AoE damage" — and by the drain,
                    // which never hands a body its own.
                    debuffs.queue_area_hit(AreaHit {
                        at,
                        owner,
                        damage: total / BLAST_COEFFICIENT * BLAST_AOE_COEFFICIENT,
                        radius_m: BLAST_AOE_RADIUS_M,
                        shares: TypeShares::single(DamageType::Blast),
                        linear_falloff: false,
                        blast_and_stagger: false, corpse_explosion: false,
                        blast_xh_bracket: if total > 0.0 { xh_total / total } else { 0.0 },
                        origin_offset: debuffs.displacement.map_or(
                            crate::rules::geometry::Vec3([0.; 3]),
                            |m| m.offset(super::displacement::effective_clock(debuffs, at)),
                        ),
                    });
                    let mit = debuffs.mitigation(
                        at,
                        status_damage,
                        params.armor_strip_per_puncture,
                        params.squad.enemy_armor_multiplier,
                    );
                    // TEN NUMBERS, NOT ONE, and the total is the same either
                    // way — what differs is the INSTANCE, which is the unit
                    // attenuation clamps, a shield gate multiplies and overkill
                    // is measured against. Measured: the host pops ten numbers
                    // and the bodies around it pop one (MEASUREMENTS M91).
                    //
                    // IT STOPS AT THE KILL. This arena replaces a dead body at
                    // once, so paying the eleventh stack into a target that has
                    // already fallen would land it on a FRESH one — a number the
                    // game never dealt, to a body that was not there.
                    let mut killed = false;
                    let mut contacted = false;
                    let mut broke_any = None;
                    for b in &fired {
                        r.blast_gauge_hits += u32::from(b.charges_gauge);
                        let mut breakdown = watching(rec);
                        let settled = target.apply(
                            b.value,
                            TypeShares::single(DamageType::Blast),
                            false,
                            at,
                            foe,
                            false,
                            &mit,
                            WeaponDamageRules { owner, ..params.weapon_damage_rules() },
                            breakdown.as_mut(),
                        );
                        contacted |= settled.contacted_damage() > 0.;
                        let (eff, k, broke) = (settled.effective, settled.killed, settled.broken);
                        r.sources.add_status(DamageType::Blast, eff);
                        let stack = b.value;
                        let part = rec.is_on().then(|| b.seed_part(rec));
                        ledger::settle(
                            r, rec, at, owner, body_index, || DamageType::Blast, PopKind::Blast,
                            breakdown.as_ref(), settled, Some(debuffs),
                            ledger::Clock::Dot,
                            || Instance {
                                origin: crate::record::Origin::Status,
                                // ONE STACK'S OWN NUMBER. The pile is ten of
                                // these at one instant, which is what the game
                                // draws and what an attenuated target feels.
                                base: stack,
                                layers: part.map_or_else(Vec::new, |x| vec![crate::record::Layer::Sum {
                                    factor: crate::record::Factor::StatusSeeds,
                                    out: x.amount,
                                    parts: vec![x],
                                }]),
                                ..Instance::default()
                            },
                        );
                        if broke.is_some() {
                            broke_any = broke;
                        }
                        if k {
                            killed = true;
                            break;
                        }
                    }
                    fired.clear();
                    if debuffs.blast.is_empty() {
                        debuffs.blast = fired;
                    }
                    // ONE MOMENT, ONE KILL, ONE BREAK — however many numbers
                    // shared it. The same rule M76 states for what an arcane
                    // counting hits sees.
                    r.note_kills(killed as u32, at, params.drop_is_in_reach(target.at));
                    if let Some(pool) = broke_any.filter(|_| !killed) {
                        if push_break_proc(debuffs, owner, params, at, pool, active, foe,
                            target, gal, arc, r, rec, rng, status_damage_live, body_index) {
                            return;
                        }
                    }
                    if killed {
                        gal.bump_on_kill(params, at);
                        arc.body_kill(owner, params, active, at, body_index, target.at, debuffs);
                        let allow_acid = debuffs.allows_corpse_explosion_from_status(DamageType::Blast);
                        debuffs.on_death(at, owner, params.acid_shells.filter(|_| allow_acid), foe);
                        return;
                    } else if contacted {
                        // THE ONE STATUS PAYLOAD THAT TRIGGERS AN EXTRA HIT, and
                        // only Xata's Whisper's.
                        // The bracket is already folded into `xh_total`, and no
                        // body part is re-applied — a detonation struck none.
                        fire_extra_hits(
                            owner,
                            xh_total,
                            1.0,
                            1.0,
                            1.0,
                            ExtraHitTrigger::Blast,
                            false,
                            false,
                            active.status_chance,
                            at,
                            body_index,
                            foe,
                            true,
                            debuffs,
                            gal,
                            arc,
                            target,
                            params,
                            active,
                            &mit,
                            r,
                            rec,
                            rng,
                        );
                    }
                }
            }
            _ => {}
        }
        // Cascadia Empowered: each applied status adds an EXTRA
        // FLAT damage instance of the proc's type — unaffected by
        // damage/element/crit mods, Galvanized stacks, parts, or
        // falloff; faction bonuses apply ONCE; enemy mitigation
        // still applies (wiki notes) — which now includes the
        // vulnerability column, since the instance IS of that type:
        // Toxin instances keep Toxin's shield bypass and Toxin's
        // column factor alike.
        if params.arcane.flat_damage_on_status > 0.0 {
            let amt = params.arcane.flat_damage_on_status * params.faction_at_time(at);
            let mut breakdown = watching(rec);
            let settled = target.apply(
                amt,
                TypeShares::single(proc),
                false,
                at,
                foe,
                false,
                mit,
                WeaponDamageRules { owner, ..params.weapon_damage_rules() },
                breakdown.as_mut(),
            );
            let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
            r.sources.arcane_on_status += eff;
            r.sources.arcane_by_type[proc as usize] += eff;
            ledger::settle(
                r, rec, at, owner, body_index, || proc, PopKind::Arcane, breakdown.as_ref(), settled,
                Some(debuffs),
                ledger::Clock::Hit,
                || Instance {
                    origin: crate::record::Origin::Arcane,
                    // A FLAT NUMBER AND ONE MULTIPLIER, which is the whole
                    // of this arcane: "unaffected by damage/element/crit
                    // mods … faction bonuses apply ONCE".
                    base: params.arcane.flat_damage_on_status,
                    layers: mul_layers(params.arcane.flat_damage_on_status, &faction_layers(params, at, DEPTH_HIT)),
                    ..Instance::default()
                },
            );
            r.note_kills(killed as u32, at, params.drop_is_in_reach(target.at));
            if let Some(pool) = broke.filter(|_| !killed) {
                if push_break_proc(debuffs, owner, params, at, pool, active, foe,
                    target, gal, arc, r, rec, rng, status_damage_live, body_index) {
                    return;
                }
            }
            if killed {
                gal.bump_on_kill(params, at);
                arc.body_kill(owner, params, active, at, body_index, target.at, debuffs);
                let allow_acid = !debuffs.in_corpse_explosion_extra_hit;
                debuffs.on_death(at, owner, params.acid_shells.filter(|_| allow_acid), foe);
                return;
            }
        }
    }
    if target.generation == generation && matches!(target.phase, Phase::Physical) {
        if let Some(incoming) = incoming.filter(|_| qualified & (0x3f << 7) != 0) {
            // Condition chance is one gate for this submitted packet. The simulator
            // maps a settle_procs submission to one callback notification.
            if rng.chance(params.arcane.debilitate_chance) {
                let mut child = incoming.derived_packet();
                child.procs = arc.split_packet(&incoming.procs, qualified);
                let mut scalar = child.scalar;
                scalar.mb_live = extra_hit_status_base(0.0, scalar.mb_live);
                // M37: upstream scalar factors survive; geometry starts at BODY.
                scalar.landing = ProcLanding::default();
                scalar.attrition *= noncrit_mult(active.noncrit_bonus, 0, rng);
                let derived: status::HitProcs = status::HitProcs::from_slice(&child.procs.types().collect::<Vec<_>>());
                settle_procs(&derived, owner, at, body_index, scalar,
                    debuffs, gal, arc, target, params, active, mit, r, rec, rng, foe,
                    DEPTH_DERIVED_PROC);
            }
        }
    }
}

/// EVERY PROC THIS INSTANCE FORCES, in one buffer: the weapon's, the radial's,
/// the swing's (a stance marks them per attack) and any a Warframe ability
/// adds. Returns how many of `buf` are filled; a type is never forced twice,
/// because `procs_for_hit` copies the list through and the game applies one.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn forced_procs(
    active: &FightParams,
    rad: &Option<crate::build::loadout::ResolvedRadial>,
    direct: bool,
    swing: &Option<crate::model::ComboHit>,
    swing_forced_types: &[DamageType],
    ability_forced: &[DamageType],
    pellet_idx: u32,
    buf: &mut [DamageType; DamageType::ALL.len()],
) -> usize {
        let mut n = match (&rad, direct) {
            (None, true) => {
                for (i, ty) in active.forced_procs.iter().enumerate() {
                    buf[i] = *ty;
                }
                active.forced_procs.len()
            }
            (Some(r), _) => r.forced_procs.fill(buf),
            _ => 0,
        };
        // …AND THE SWING'S OWN, on a DIRECT melee hit. A stance
        // marks them per attack — Crushing Ruin's first swing
        // forces Impact and its last forces Knockdown — so they
        // belong to the swing rather than to the weapon, which is
        // why `active.forced_procs` above cannot carry them. `forced_hits`
        // is how many of the row's hits carry them, when not all do.
        let swing_forces = direct
            && swing.as_ref().and_then(|h| h.forced_hits).is_none_or(|k| pellet_idx < k);
        for ty in swing_forced_types.iter().filter(|_| swing_forces) {
            if !buf[..n].contains(ty) && n < buf.len() {
                buf[n] = *ty;
                n += 1;
            }
        }
        for ty in ability_forced {
            // A weapon that already forces this element does not
            // force it twice: `procs_for_hit` copies the list
            // through, and a duplicate would be a second proc the
            // game does not apply.
            if !buf[..n].contains(ty) && n < buf.len() {
                buf[n] = *ty;
                n += 1;
            }
        }
        n
}

// ReceiveDamage (0x01756456, 0x01757ce8). Each incoming packet owns its draws.
#[wfsim_gas_macro::metered]
pub(super) fn packet_extras(
    active: &FightParams, tier: u32, immune: &[DamageType], d: &mut crate::rules::rng::Draws,
    procs: &mut crate::rules::status::HitProcs, live_status_bonus: f64,
) {
    // Prototype Shock Coils rolls independently of the damage vector, even
    // when all Electricity has combined or the ordinary roll already supplied it.
    if let Some((ty, base, modded)) = active.independent_status_proc {
        if !immune.contains(&ty) && d.extra.chance(modded + base * live_status_bonus) {
            procs.push(ty);
        }
    }
    if tier > 0 && active.slash_on_crit > 0. && !immune.contains(&DamageType::Slash)
        && d.extra.chance(active.slash_on_crit) {
        procs.push(DamageType::Slash);
    }
    if active.bespoke.as_ref().is_some_and(|b| b.discharge_random_status) {
        let pool = &crate::rules::status::ORDINARY_DAMAGE_TYPES;
        procs.push(pool[d.extra.index(pool.len())]);
    }
}

/// HEMORRHAGE'S ROLL: a proc the instance already applied can bring another
/// with it, at a chance the card doubles below a fire-rate threshold. The
/// converted type is never added twice.
#[wfsim_gas_macro::metered]
pub(super) fn roll_proc_conversion(
    active: &FightParams,
    d: &mut crate::rules::rng::Draws,
    live_rate: f64,
    immune: &[DamageType],
    procs: &mut impl crate::rules::status::ProcSink,
) {
    if let Some(pc) = active.proc_conversion {
        if !immune.contains(&pc.from) && !immune.contains(&pc.to)
            && procs.contains(&pc.from) && !procs.contains(&pc.to) {
            let chance = pc.chance
                * if live_rate < pc.low_rate_threshold {
                    pc.low_rate_multiplier
                } else {
                    1.0
                };
            if d.status.chance(chance) {
                procs.push_proc(pc.to);
            }
        }
    }
}
