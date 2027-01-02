// SPDX-License-Identifier: AGPL-3.0-or-later
//! Modular weapon arcane attacks share the entity clock and damage ledger.
use super::*;
use crate::build::loadout::ResolvedLingering;
use crate::rules::geometry::Vec3;
use crate::rules::math::Portable;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Attack {
    #[default]
    Ordinary,
    Force,
    Contagion,
    Shockwave,
    Suspend(u8),
    SlideOrb,
    Residual,
    Snare,
    Discharge,
    Oversphere { source: usize, beams: u32 },
    Pod { end: f64 },
    Seeker {
        direction: Option<Vec3>,
        launched_at: f64,
        ordinal: usize,
        source: usize,
        head: bool,
    },
}

#[wfsim_gas_macro::metered]
fn field(owner: Seat, center: Vec3, at: f64, part: ResolvedLingering, attack: Attack) -> FieldState {
    FieldState {
        attack,
        owner,
        part,
        center: Some(center),
        evolution: true,
        disc: None,
        carrier: None,
        corpse_motion: None,
        attraction: None,
        attached_host: None,
        co_host: None,
        glass_recipient: None,
        expires_at: None,
        damage_multiplier: 1.,
        ticks_left: (part.duration_seconds * part.tick_rate).ceil().max(1.) as u32,
        next_tick: at,
    }
}

#[wfsim_gas_macro::metered]
fn position(params: &FightParams, index: usize, at: crate::rules::space::Vec2) -> Vec3 {
    params
        .scene_3d
        .as_ref()
        .map_or(Vec3([at.x, 0., at.y]), |s| s.root(index))
}

#[wfsim_gas_macro::metered]
fn position_offset(params: &FightParams, index: usize, at: crate::rules::space::Vec2, offset: Vec3) -> Vec3 {
    params
        .scene_3d
        .as_ref()
        .map_or(Vec3([at.x, 0., at.y]), |s| s.root(index).along(offset, 1.))
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    // Q95 AccumulateDmgForAltFire PROTO 7 and 9. The mod supplies a
    // full-bank release action, so ordinary mod search prices the cycle.
    pub(super) fn bank_damage(&mut self, active: &FightParams, amount: f64) {
        if let Some((cap, _, _)) = active.bespoke.as_ref().and_then(|b| b.discharge_bank) {
            self.banked_damage = (self.banked_damage + amount).min(cap);
        }
    }

    pub(super) fn discharge(&mut self, active: &FightParams, bodies: &[Body], target: usize, at: f64) -> Option<f64> {
        let (cap, radius, cast) = active.bespoke.as_ref()?.discharge_bank?;
        if self.banked_damage < cap || cap <= 0. || bodies[target].state.phase != Phase::Physical { return None; }
        let amount = std::mem::take(&mut self.banked_damage);
        let part = ResolvedLingering {
            damage: DamageVector::new().with(DamageType::Toxin, amount),
            modified_base: amount,
            forced_procs: crate::rules::damage::ForcedProcs::from_types([DamageType::Toxin]),
            excludes_live_base_damage: true,
            radius_m: radius,
            tick_rate: 1.,
            ..Default::default()
        };
        // Q95 InfestedPistolAltFireProjectile. Cover stops the projectile,
        // while the radial script ignores cover after impact.
        let (center, travel) = if let Some(scene) = &active.scene_3d {
            let scene = displacement::posed(scene.clone(), bodies, at, &mut None);
            let scene = scene.with_aimed_body(target);
            let eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
            let mut flight = scene.launch_flight(false, 0., 0., &eligible, None);
            let model = crate::model::ReboundBlast {
                reflections: 0, lifetime_seconds: scene.input().maximum_flight_seconds,
                restitution: 0., start_life_on_impact: false,
            };
            let profile = crate::model::BallisticsRuntime {
                initial_speed_mps: 20., max_speed_mps: 60., gravity_multiplier: 0.1,
                explode_on_impact: true, ..Default::default()
            };
            scene.trace_ballistic_bursts(&mut flight, model, &profile, 20., 0., None, None, true, &eligible, &[]);
            let Some(det) = flight.detonations.first() else { return Some(cast) };
            (det.point, det.seconds)
        } else {
            (position(active, target, bodies[target].state.at), active.player_at.distance(bodies[target].state.at) / 20.)
        };
        self.pending_fields.push(field(self.owner_seat, center, at + travel, part, Attack::Discharge));
        Some(cast)
    }

    /// RadialDamageSelfProcCondition accepts the thirteen conventional melee procs.
    /// https://wiki.warframe.com/w/Exodia_Force
    pub(super) fn force_procs(
        &mut self,
        owner: Seat,
        active: &FightParams,
        at: f64,
        swing: f64,
        procs: &[DamageType],
        rng: &mut Rng,
    ) {
        use DamageType::*;
        for ty in procs {
            if !matches!(
                ty,
                Impact
                    | Puncture
                    | Slash
                    | Heat
                    | Cold
                    | Electricity
                    | Toxin
                    | Blast
                    | Radiation
                    | Gas
                    | Magnetic
                    | Viral
                    | Corrosive
            ) || !rng.chance(0.5)
            {
                continue;
            }
            let player = active.player_at;
            let center = active
                .scene_3d
                .as_ref()
                .map_or(Vec3([player.x, 0., player.y]), |s| {
                    s.input().player.world.point(Vec3([0.; 3]))
                });
            let part = ResolvedLingering {
                damage: active.damage,
                modified_base: active.damage.total(),
                radius_m: 6.,
                falloff_reduction: 1.,
                falloff_exponent: None,
                tick_rate: 1.,
                ..Default::default()
            };
            let mut burst = field(owner, center, at, part, Attack::Force);
            burst.damage_multiplier =
                active.arcane.force * swing * (1. + (self.shot_combo_multiplier.max(1.) - 1.) / 4.);
            self.pending_fields.push(burst);
        }
    }

    /// OnResidualKillCondition accepts both modular gun slots. The trigger's
    /// keep-alive interval is distinct from cyst growth and lightning strikes.
    pub(super) fn residual_kill(
        &mut self,
        owner: Seat,
        params: &FightParams,
        at: f64,
        index: usize,
        point: crate::rules::space::Vec2,
        offset: Vec3,
    ) {
        let Some(rule) = params.arcane.residual else {
            return;
        };
        let part = ResolvedLingering {
            damage: DamageVector::new().with(rule.element, rule.damage),
            modified_base: rule.damage,
            status_chance: rule.status,
            radius_m: rule.radius,
            duration_seconds: rule.duration,
            tick_rate: 1. / rule.interval,
            excludes_live_base_damage: true,
            falloff_reduction: if rule.element == DamageType::Heat { 0.9 } else { 0. },
            falloff_exponent: None,
            ..Default::default()
        };
        self.pending_fields.push(field(
            owner,
            position_offset(params, index, point, offset),
            at,
            part,
            Attack::Residual,
        ));
    }

    /// OnResidualKillCondition restricts fields to the gun. Companion,
    /// ability and scripted field kills never enter this path.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn weapon_kill(
        &mut self,
        owner: Seat,
        params: &FightParams,
        at: f64,
        source: usize,
        point: crate::rules::space::Vec2,
        offset: Vec3,
        head: bool,
    ) {
        // BryskoRevolverAbility.OnRevolverKill and https://wiki.warframe.com/w/Corecracker
        // Both firing modes and weapon statuses qualify. Orb kills do not recurse.
        if let Some(card) = params.summoned_by
            .filter(|_| params.bespoke.as_deref().is_some_and(|b| b.kill_oversphere))
            .and_then(crate::data::warframes::ability)
        {
            let stat = |id: &str| card.stats.iter().find(|s| s.id == id).map_or(0., |s| s.value);
            let damage = stat("beam_damage") * params.tenno.exalted_strength(params.summoned_by);
            let part = ResolvedLingering {
                damage: DamageVector::new().with(DamageType::Tau, damage),
                modified_base: damage,
                radius_m: stat("beam_range") * params.tenno.ability_range,
                forced_procs: crate::rules::damage::ForcedProcs::from_types([DamageType::Tau]),
                forced_proc_count: 10,
                excludes_live_base_damage: true,
                tick_rate: 1.,
                ..Default::default()
            };
            let attack = Attack::Oversphere { source, beams: stat("beams_per_sphere") as u32 };
            self.pending_fields.push(field(owner, position_offset(params, source, point, offset), at, part, attack));
        }
        self.residual_kill(owner, params, at, source, point, offset);
        // HeadshotKillClusterProj and https://wiki.warframe.com/w/Pax_Seeker
        if !head || params.arcane.seeker_count == 0 {
            return;
        }
        let Some(&(rule, part)) = params.seeker.as_deref() else {
            return;
        };
        for ordinal in 0..params.arcane.seeker_count {
            self.pending_fields.push(field(
                owner,
                position_offset(params, source, point, offset),
                at,
                part,
                Attack::Seeker {
                    direction: None, launched_at: at, ordinal: ordinal as usize, source,
                    head: rule.head,
                },
            ));
        }
    }
}

/// The two active slots are shared by the primary and secondary weapon.
/// https://wiki.warframe.com/w/Residual_Shock
#[wfsim_gas_macro::metered]
pub(super) fn admit(slots: &mut [f64; 2], f: &FieldState, rng: &mut Rng) -> bool {
    if f.attack != Attack::Residual {
        return true;
    }
    let Some(slot) = slots.iter_mut().find(|end| **end <= f.next_tick) else {
        return false;
    };
    if !rng.chance(0.2) {
        return false;
    }
    *slot = f.next_tick + f.part.duration_seconds;
    true
}

#[wfsim_gas_macro::metered]
pub(super) fn seeker_damage(rule: crate::model::SeekerBase, bonus: f64, ms: f64, rng: &mut Rng) -> f64 {
    let count = ms.floor() + f64::from(rng.chance(ms.fract()));
    (rule.scaled * (1. + bonus) * count + rule.grip).max(0.)
}

// Q95 ResidualTrigger.lua PROTO 8 and 11. One admission owns all cysts.
#[wfsim_gas_macro::metered]
pub(super) fn enqueue(mut f: FieldState, entities: &mut Vec<Entity>, rng: &mut Rng) {
    if f.attack == Attack::Residual {
        let dt = 1. / f.part.tick_rate;
        let end = f.next_tick + f.part.duration_seconds;
        if f.part.damage.get(DamageType::Heat) > 0. {
            let origin = f.center.unwrap();
            f.attack = Attack::Pod { end };
            f.ticks_left = 1;
            while f.next_tick < end - 1e-9 {
                let theta = rng.next_f64() * std::f64::consts::TAU;
                let (sin_t, cos_t) = theta.sin_cos_portable();
                f.center = Some(origin.along(Vec3([cos_t, 0., sin_t]), 9. * rng.next_f64()));
                f.next_tick = (f.next_tick + dt).min(end);
                entities.push(Entity::Cloud(f));
            }
            return;
        }
        if f.part.damage.get(DamageType::Electricity) > 0. {
            f.next_tick += dt;
            f.ticks_left = (f.part.duration_seconds / dt).floor() as u32;
        }
    }
    entities.push(Entity::Cloud(f));
}

#[wfsim_gas_macro::metered]
pub(super) fn candidates<'a>(params: &'a FightParams, bodies: &'a [Body], center: Vec3, at: f64, range: f64)
    -> impl Iterator<Item = (usize, f64)> + 'a {
    bodies.iter().enumerate().filter_map(move |(i, body)| {
        if body.fallen || body.state.phase != Phase::Physical || body.state.last_death_at == Some(at) {
            return None;
        }
        let gap = params.scene_3d.as_ref().map_or_else(
            || position(params, i, body.state.at).minus(center).length(),
            |scene| super::displacement::distance(body, scene, i, center, at),
        );
        (gap <= range).then_some((i, gap))
    })
}

#[wfsim_gas_macro::metered]
pub(super) fn shock_target(params: &FightParams, bodies: &[Body], center: Vec3, at: f64, range: f64) -> Option<usize> {
    let mut hits = candidates(params, bodies, center, at, range);
    // PROTO 11 leaves bestDist unset on the initial assignment.
    let first = hits.next()?;
    Some(hits.min_by(|a,b| a.1.total_cmp(&b.1)).unwrap_or(first).0)
}

#[wfsim_gas_macro::metered]
fn head(params: &FightParams, bodies: &[Body], i: usize, at: f64) -> Vec3 {
    params.scene_3d.as_ref().map_or_else(|| position(params, i, bodies[i].state.at), |scene|
        scene.body_part_origin_posed(i, 1, displacement::live_offset(&bodies[i], at),
            displacement::active_pose(&bodies[i], at)))
}

// Q95 HeadshotKillGuidedProj. Each bolt advances on its own entity clock.
#[wfsim_gas_macro::metered]
pub(super) fn advance_bolt(f: &mut FieldState, params: &FightParams, bodies: &[Body], at: f64, rng: &mut Rng) -> bool {
    let Attack::Seeker { source, ordinal, direction, launched_at, .. } = f.attack else { return true };
    let dt = params.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds);
    if f.attached_host.is_none() {
        let origin = head(params, bodies, source, at).along(Vec3([0.,1.,0.]), 1.5);
        let mut targets = candidates(params, bodies, origin, at, 20.).filter(|&(i,_)| i != source);
        let count = targets.by_ref().count();
        if count == 0 { f.ticks_left = 0; return false; }
        let i = candidates(params, bodies, origin, at, 20.).filter(|&(i,_)| i != source).nth(ordinal % count).unwrap().0;
        f.attached_host = Some((i, bodies[i].state.generation));
        f.center = Some(origin);
        f.expires_at = Some(at + 1.3 + 1.4 * rng.next_f64());
        f.next_tick = at + dt;
        return false;
    }
    let (target, generation) = f.attached_host.unwrap();
    let start = f.center.unwrap();
    let elapsed = at - launched_at;
    if at > f.expires_at.unwrap() || bodies[target].state.generation != generation || bodies[target].fallen {
        f.ticks_left = 0;
        return false;
    }
    let aim = head(params, bodies, target, at);
    let forward = aim.minus(start).normalized().unwrap_or(Vec3([0., -1., 0.]));
    let mut dir = direction.unwrap_or_else(|| Vec3([forward.0[0], 0., forward.0[2]]).normalized().unwrap_or(forward));
    let angle = dir.dot(forward).clamp(-1., 1.).acos_portable();
    let turn = 320_f64.to_radians() * dt * ((elapsed - 0.2) / 0.1).clamp(0., 1.);
    if angle <= turn { dir = forward; }
    else if let Some(side) = forward.along(dir, -dir.dot(forward)).normalized() {
        let (sin_t, cos_t) = turn.sin_cos_portable();
        dir = Vec3(dir.0.map(|x| x * cos_t)).along(side, sin_t);
    }
    let stop = start.along(dir, 10. * dt);
    if let Some(scene) = &params.scene_3d {
        if scene.obstructed(start, stop) {
            f.ticks_left = 0;
            return false;
        }
        let mut closest = 10. * dt;
        let mut contact = None;
        for (i, body) in bodies.iter().enumerate() {
            if i == source || body.fallen || body.state.phase != Phase::Physical { continue; }
            let offset = displacement::live_offset(body, at);
            let pose = displacement::active_pose(body, at);
            if scene.distance_if_near_posed(start, i, offset, pose, closest) > closest { continue; }

            // Sweep the full segment through the same live proxies used for guidance.
            let actor = &scene.input().enemies[i];
            let mut visit = |slot: usize, local| {
                let proxy = &actor.proxies[slot];
                if !proxy.ray_enabled { return; }
                let Some(inv) = actor.world.compose(local).inverse() else { return };
                let origin = inv.point(start.minus(offset));
                if let Some((enter, _)) = proxy.shape.interval(origin, inv.direction(dir)) {
                    if enter < closest {
                        closest = enter;
                        contact = Some((i, proxy.part));
                    }
                }
            };
            if !crate::data::unified_3d::for_each_reaction_pose_proxy(
                scene.pose_idx(i), pose, &actor.proxies, &mut visit,
            ) {
                for (slot, proxy) in actor.proxies.iter().enumerate() {
                    visit(slot, proxy.world);
                }
            }
        }
        if let Some((i, part)) = contact {
            f.attached_host = Some((i, bodies[i].state.generation));
            if let Attack::Seeker { head, .. } = &mut f.attack { *head &= part == 1; }
            f.center = Some(start.along(dir, closest));
            f.expires_at = None;
            return true;
        }
    }
    let nearest = start.along(dir, aim.minus(start).dot(dir).clamp(0., 10. * dt));
    f.center = Some(stop);
    if elapsed >= 0.2 && nearest.minus(aim).length() <= 2. {
        f.expires_at = None;
        return true;
    }
    if let Attack::Seeker { direction, .. } = &mut f.attack { *direction = Some(dir); }
    f.next_tick = at + dt;
    false
}

/// Nearest live recipient for sphere beams.
#[wfsim_gas_macro::metered]
pub(super) fn seek(
    params: &FightParams,
    bodies: &[Body],
    source: usize,
    center: Vec3,
    at: f64,
    range: f64,
) -> Option<usize> {
    bodies
        .iter()
        .enumerate()
        .filter_map(|(i, body)| {
            if i == source || body.state.phase != Phase::Physical || body.state.last_death_at == Some(at) {
                return None;
            }
            let gap = params.scene_3d.as_ref().map_or_else(
                || position(params, i, body.state.at).minus(center).length(),
                |scene| super::displacement::distance(body, scene, i, center, at),
            );
            (gap <= range).then_some((i, gap))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    /// One release per completed melee input. See docs/ZAW.md and docs/MELEE.md.
    pub(super) fn melee_specials(
        &mut self,
        p: &FightParams,
        bodies: &[Body],
        h: &crate::model::ComboHit,
        combo: f64,
        at: f64,
    ) {
        let slam = h.slam_multiplier.is_some()
            || p.radial
                .is_some_and(|r| r.blast_kind == crate::model::BlastKind::Slam);
        let wave =
            slam && p.arcane.epidemic > 0. && (p.tenno.state.airborne || p.tenno.state.aim_gliding);
        let shot = !slam && p.arcane.contagion > 0. && p.tenno.state.aim_gliding;
        let orb = p.form == crate::model::FormKind::Slide
            && p.bespoke.as_ref().is_some_and(|b| b.slide_orb);
        if !(wave || shot || orb) {
            return;
        }
        let origin = p
            .scene_3d
            .as_ref()
            .map_or(Vec3([p.player_at.x, 0., p.player_at.y]), |scene| {
                scene.input().player.world.point(Vec3([0.; 3]))
            });
        let target = position(p, 0, bodies[0].state.at);
        let path = target.minus(origin);
        let distance = path.length();
        let owner = self.owner_seat;
        if let Some(end) = self.slide_orbs.iter_mut().find(|e| orb && **e <= at) {
            *end = at + 4.;
            let part = ResolvedLingering {
                radius_m: 5.,
                duration_seconds: 4.,
                tick_rate: 2.,
                ..Default::default()
            };
            let mut orb = field(owner, origin, at, part, Attack::SlideOrb);
            orb.ticks_left += 1;
            self.pending_fields.push(orb);
        }
        if shot && distance <= 45. * 4. {
            let impact = at + distance / 45.;
            let scale = if distance > 30. {
                1. + p.arcane.contagion
            } else {
                1.
            };
            let total = p.damage.total();
            let part = ResolvedLingering {
                critical_inputs: p.critical_inputs,
                crit_chance: p.base_crit_chance,
                crit_damage: p.crit_multiplier,
                base_crit_chance: p.unmodded_crit_chance,
                base_crit_damage: p.unmodded_crit_damage,
                status_chance: p.status_chance,
                base_status_chance: p.base_status_chance,
                modified_base: p.dot_modified_base.unwrap_or(total),
                tick_rate: 1.,
                radius_m: 1.,
                ..Default::default()
            };
            let direct = ResolvedLingering {
                damage: DamageVector::new()
                    .with(DamageType::Impact, total / 3.)
                    .with(DamageType::Puncture, total / 3.)
                    .with(DamageType::Slash, total / 3.),
                takes_condition_overload: true,
                ..part
            };
            let mut hit = field(owner, target, impact, direct, Attack::Contagion);
            hit.attached_host = Some((0, bodies[0].state.generation));
            hit.damage_multiplier = 2. * scale * h.multiplier * (1. + (combo - 1.) / 4.);
            self.pending_fields.push(hit);
            let blast = ResolvedLingering {
                damage: DamageVector::new().with(DamageType::Viral, total),
                radius_m: 8.,
                falloff_reduction: 0.8,
                falloff_exponent: None,
                ..part
            };
            let mut burst = field(owner, target, impact, blast, Attack::Contagion);
            burst.damage_multiplier = 5. * scale;
            self.pending_fields.push(burst);
        }
        if wave {
            // MeleeArcaneOnJumpShockwave.MeleeShockwave and ShockwaveWaveProjectile.
            let direction = path.normalized().unwrap_or(Vec3([0., 0., 1.]));
            for (i, body) in bodies.iter().enumerate() {
                if body.fallen || body.state.phase != Phase::Physical {
                    continue;
                }
                let pos = position(p, i, body.state.at);
                let along = pos.minus(origin).dot(direction);
                if !(0. ..=25.6).contains(&along)
                    || pos.minus(origin.along(direction, along)).length() > 1.9
                {
                    continue;
                }
                let part = ResolvedLingering {
                    damage: DamageVector::new().with(DamageType::Blast, 10.),
                    modified_base: 10.,
                    excludes_live_base_damage: true,
                    radius_m: 1.,
                    tick_rate: 1.,
                    ..Default::default()
                };
                let mut control = field(owner, pos, at + along / 40., part, Attack::Suspend(p.arcane.epidemic as u8));
                control.attached_host = Some((i, body.state.generation));
                self.pending_fields.push(control);
            }
            let part = ResolvedLingering {
                damage: DamageVector::new().with(DamageType::Viral, 72.),
                modified_base: 72.,
                radius_m: 8.,
                falloff_reduction: 1.,
                falloff_exponent: None,
                tick_rate: 1.,
                excludes_live_base_damage: true,
                ..Default::default()
            };
            self.pending_fields.push(field(
                owner,
                origin.along(direction, 25.6),
                at + 0.64,
                part,
                Attack::Shockwave,
            ));
        }
    }
}
