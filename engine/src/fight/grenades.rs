// SPDX-License-Identifier: AGPL-3.0-or-later
//! THE RELOAD GRENADES — the Catabolyst family throws its magazine when it
//! reloads, and a reload from empty throws the big one (docs/MECHANICS.md §7.2).
//!
//! Each grenade leaves at its reload animation marker, flies along its kinematic
//! arc, and settles a CONTACT HIT and an EXPLOSION through `field_tick` when it
//! lands. Critical Mutation counts unique enemies in the shooter’s explosion-hit
//! list on the simulation update after a new fire group first detonates.

use crate::rules::math::Portable;
use super::*;

/// CRITICAL MUTATION'S PILE, one per seat — a GLOBAL buff: every crit bucket
/// the weapon rolls reads it, the beam's and the grenade's alike (M107). The
/// bonus is held as the fraction it grants rather than as a count, because the
/// cap is a fraction ("up to 300%") that holds at every rank.
#[derive(Debug, Clone, Default)]
pub struct Mutation {
    pub bonus: f64,
    fire_group: u8,
    scheduled_group: Option<u8>,
    pending_hits: Vec<(usize, u32)>,
}

/// Minimum remaining Critical Mutation bonus reinstalled after a reduction.
const MUTATION_FLOOR: f64 = 0.001;

/// Fewer than this many enemies struck by a throw's explosions costs Critical
/// Mutation one step — DE's card: "Reduce by 30% when fewer than 3 enemies are
/// struck by the grenade explosion."
const MUTATION_CROWD: usize = 3;

/// Default frame step when settling Critical Mutation's `Sleep(0)` check without
/// a 3D scene clock.
const DEFAULT_FRAME_SECONDS: f64 = 1.0 / 60.0;

#[wfsim_gas_macro::metered]
impl Mutation {
    /// A kill pays in AT ONCE, whatever made it — the beam or a grenade (M107) —
    /// capped on the way in.
    pub fn on_kill(&mut self, per_kill: f64, cap: f64) {
        self.bonus = (self.bonus + per_kill).min(cap);
    }

    /// Charge a throw whose explosions struck `struck` enemies: one step, the
    /// card's own 30% at max rank (M107).
    pub fn charge(&mut self, struck: usize, loss: f64) {
        if struck < MUTATION_CROWD {
            let next = (self.bonus - loss).max(0.0);
            self.bonus = if next > MUTATION_FLOOR { next } else { 0.0 };
        }
    }

    /// Weapon fire advances the byte read by the grenade-death callback.
    pub(super) fn on_fire(&mut self) {
        self.fire_group = self.fire_group.wrapping_add(1);
    }

    pub(super) fn record_radial_hit(&mut self, body: usize, generation: u32) {
        if !self.pending_hits.contains(&(body, generation)) {
            self.pending_hits.push((body, generation));
        }
    }

    pub(super) fn should_schedule_check(&mut self) -> bool {
        if self.scheduled_group == Some(self.fire_group) {
            return false;
        }
        self.scheduled_group = Some(self.fire_group);
        true
    }

    /// The resumed script consumes the shooter's distinct avatar list.
    pub(super) fn settle_check(&mut self, loss: f64) {
        let struck = self.pending_hits.len();
        self.pending_hits.clear();
        self.charge(struck, loss);
    }
}

/// A single reload-thrown grenade scheduled to land and detonate at `at`.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReloadGrenadeImpact {
    pub(super) owner: Seat,
    pub(super) at: f64,
    pub(super) from_empty: bool,
    pub(super) contact_body: Option<(usize, u32)>,
    pub(super) center_3d: Option<crate::rules::geometry::Vec3>,
    pub(super) center_2d: crate::rules::space::Vec2,
}

/// Deferred Critical Mutation hit-count check (`Sleep(0)` after first grenade death).
#[derive(Debug, Clone, Copy)]
pub(super) struct MutationCheck {
    pub(super) owner: Seat,
    pub(super) at: f64,
    pub(super) loss: f64,
}

/// LAUNCH THE MAGAZINE at `at`: release every grenade in the fan along its
/// trajectory and queue each projectile's landing clock in `entities`.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn launch_reload_grenades(
    owner: Seat,
    at: f64,
    from_empty: bool,
    aimed_body: usize,
    params: &FightParams,
    active: &FightParams,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &[Body],
    entities: &mut Vec<Entity>,
) {
    let Some(g) = &active.reload_grenade else { return };
    let body_at = params.body_positions();
    let aim = params.aim_point();
    let muzzle = crate::rules::space::muzzle(params.player_at, aim);
    let reach = muzzle.distance(aim);
    let heading = (aim.y - muzzle.y).atan2_portable(aim.x - muzzle.x);
    let posed = params.scene_3d.as_ref().map(|scene| {
        let eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
        let head: f64 = params.body_parts.iter().filter(|part| part.is_head).map(|part| part.aim_weight).sum();
        let total: f64 = params.body_parts.iter().map(|part| part.aim_weight).sum();
        let (scene, _) = displacement::posed_aimed(scene.clone(), bodies, at, Some(aimed_body), &mut None, &mut None);
        (scene, eligible, head / total.max(1e-20))
    });
    let head = posed.as_ref().is_some_and(|(_, _, fraction)| d.aim.chance(*fraction));
    for i in 0..g.count {
        let spread = if g.count > 1 {
            g.fan_deg * (f64::from(i) / f64::from(g.count - 1) - 0.5)
        } else {
            0.0
        };
        let a = heading + spread.to_radians();
        let land = crate::rules::space::Vec2::new(muzzle.x + reach * a.cos_portable(), muzzle.y + reach * a.sin_portable());
        if let Some((scene, eligible, _)) = &posed {
            let (mut flight, center, flight_seconds) = scene.reload_throw(
                head, spread, g.speed_mps, g.gravity_multiplier, eligible,
            );
            let contact_body = flight.impacts.first().map(|impact| (impact.body, bodies[impact.body].state.generation));
            flight.entity = Some("reload_grenade");
            flight.blast_center = Some(center);
            rec.trace_spatial(at, None, i, flight);
            entities.push(Entity::ReloadGrenade(ReloadGrenadeImpact {
                owner,
                at: at + flight_seconds,
                from_empty,
                contact_body,
                center_3d: Some(center),
                center_2d: land,
            }));
        } else {
            let flight_seconds = if g.speed_mps > 0.0 { reach / g.speed_mps } else { 0.0 };
            let contact_body = (0..body_at.len())
                .find(|&b| body_at[b].distance(land) <= crate::rules::space::BODY_RADIUS_M + 1e-9)
                .map(|b| (b, bodies[b].state.generation));
            entities.push(Entity::ReloadGrenade(ReloadGrenadeImpact {
                owner,
                at: at + flight_seconds,
                from_empty,
                contact_body,
                center_3d: None,
                center_2d: land,
            }));
        }
    }
}

/// SETTLE ONE LANDED GRENADE at `impact.at`: contact hit, radial explosion,
/// and Critical Mutation `OnGrenadeProjectileDeath` group scheduling.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn impact_reload_grenade(
    impact: ReloadGrenadeImpact,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
    entities: &mut Vec<Entity>,
) {
    let Some(g) = &active.reload_grenade else { return };
    process_ticks(
        w,
        &mut bodies[0], gal, arc, impact.at + 1e-9, params, active, r, rec, &mut d.status,
        &params.foe, 0,
    );

    let throw = if impact.from_empty { g.from_empty } else { g.partial };
    let factor = if impact.from_empty { g.last_round_factor } else { 1.0 };
    let grenade_part = |part: &crate::build::loadout::ResolvedRadial, co| {
        let mut part = lingering_of(part, co);
        part.damage = part.damage.scale(factor);
        part.modified_base *= factor;
        part
    };
    let contact = grenade_part(&throw.contact, g.contact_co);
    let blast = grenade_part(&throw.blast, None);

    let schedule_check = |gal: &mut GalStacks, entities: &mut Vec<Entity>| {
        if let Some((_, _, loss)) = g.crit_per_kill {
            let loss = if g.mutation_held { 0.0 } else { loss };
            if gal.mutation.should_schedule_check() {
                let frame_dt = params.scene_3d.as_ref().map_or(DEFAULT_FRAME_SECONDS, |s| s.input().frame_seconds);
                entities.push(Entity::MutationCheck(MutationCheck {
                    owner: impact.owner,
                    at: ((impact.at / frame_dt + 1e-9).floor() + 1.) * frame_dt,
                    loss,
                }));
            }
        }
    };

    let killed_on_contact = impact.contact_body.filter(|&(b, generation)| {
        bodies.get(b).is_some_and(|body| body.state.phase == Phase::Physical && body.state.generation == generation)
            && settle(w, impact.owner, &contact, 1., impact.at, ctx, b, gal, arc, params, active, r, rec, d, bodies)
    }).map(|(b, _)| b);
    if let Some(b) = killed_on_contact {
        if let Some(spec) = params.body(b) {
            bodies[b].debuffs.on_death(impact.at, impact.owner, params.acid_shells, spec.params);
        }
    }

    let distances: Vec<(usize, f64, bool, bool, bool)> = if let (Some(base_scene), Some(center)) = (params.scene_3d.as_deref(), impact.center_3d) {
        bodies
            .iter()
            .enumerate()
            .filter_map(|(b, foe)| {
                if foe.state.phase != Phase::Physical {
                    return None;
                }
                let off = super::displacement::live_offset(foe, impact.at);
                let pose = super::displacement::active_pose(foe, impact.at);
                let gap = base_scene.distance_if_near_posed(center, b, off, pose, blast.radius_m);
                if gap > blast.radius_m {
                    return None;
                }
                let (rh, rw, rnh) = radial_part_flags_posed(base_scene, params, center, b, off, pose);
                Some((b, gap, rh, rw, rnh))
            })
            .collect()
    } else {
        let body_at = params.body_positions();
        body_at.iter().enumerate().filter_map(|(b, pos)| {
            if !bodies.get(b).is_some_and(|body| body.state.phase == Phase::Physical) {
                return None;
            }
            let distance = pos.distance(impact.center_2d);
            crate::rules::space::caught_by_blast(distance, blast.radius_m)
                .then(|| (b, crate::rules::space::blast_reach(distance), false, false, false))
        }).collect()
    };

    for (b, dist, radial_head, radial_weakpoint, radial_non_head) in distances {
        if Some(b) == killed_on_contact { continue; }
        if g.crit_per_kill.is_some() {
            gal.mutation.record_radial_hit(b, bodies[b].state.generation);
        }
        let blast_ctx = FieldCtx {
            radial_head,
            radial_weakpoint,
            radial_non_head,
            ..*ctx
        };
        if settle(w, impact.owner, &blast, blast.falloff_at(dist), impact.at, &blast_ctx, b, gal, arc, params, active, r, rec, d, bodies) {
            if let Some(spec) = params.body(b) {
                bodies[b].debuffs.on_death(impact.at, impact.owner, params.acid_shells, spec.params);
            }
        } else if let (Some(scene), Some(point), Some(impulse)) =
            (&params.scene_3d, impact.center_3d, active.radial_impulse)
        {
            displacement::apply_radial_explosion_impulse(&mut bodies[b], scene, b, point,
                dist, blast.radius_m, impulse, params.status_duration_multiplier, impact.at);
        }
    }
    schedule_check(gal, entities);
}

/// One grenade part on body `b` — the orb's settlement with the body chosen.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn settle(
    w: &mut CardWindows,
    owner: Seat,
    part: &crate::build::loadout::ResolvedLingering,
    multiplier: f64,
    at: f64,
    ctx: &FieldCtx,
    b: usize,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) -> bool {
    let (Some(spec), Some(here)) = (params.body(b), bodies.get_mut(b)) else { return false };
    // AN EXPLOSION'S METER for both halves: the contact is 11 of a throw's
    // 2,000, and a reader looking for what the grenade was worth finds it in one
    // place. The record tells the two apart by their numbers.
    field_tick(
        w, owner, part, multiplier, at, ctx, here, b, gal, arc, params, active, r, rec, d,
        spec.params, crate::record::Origin::ReloadGrenade, None, true,
    )
}

/// A grenade part in the timed-part shape `field_tick` settles.
#[wfsim_gas_macro::metered]
pub(super) fn lingering_of(
    r: &crate::build::loadout::ResolvedRadial,
    co: Option<crate::model::CoBehavior>,
) -> crate::build::loadout::ResolvedLingering {
    crate::build::loadout::ResolvedLingering {
        heavy_damage_mods_apply: true,
        melee_scaling: None,
        damage: r.damage,
        modified_base: r.modified_base,
        critical_inputs: r.critical_inputs,
        crit_chance: r.crit_chance,
        crit_damage: r.crit_damage,
        status_chance: r.status_chance,
        base_crit_chance: r.base_crit_chance,
        base_crit_damage: r.base_crit_damage,
        base_status_chance: r.base_status_chance,
        tick_rate: 1.0,
        duration_seconds: 0.0,
        first_tick_delay_seconds: 0.0,
        forced_procs: r.forced_procs,
        radius_m: r.radius_m,
        falloff_start_m: r.falloff_start_m,
        falloff_reduction: r.falloff_reduction,
        stacking: crate::model::FieldStacking::Stack,
        takes_condition_overload: co.is_some(),
        co_behavior: co,
        forced_proc_count: 1,
        excludes_live_base_damage: false,
        co_base: None,
        co_status_types: None,
        takes_compression: false,
    }
}
