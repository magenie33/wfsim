// SPDX-License-Identifier: AGPL-3.0-or-later
//! Modular weapon arcane attacks share the entity clock and damage ledger.
use super::*;
use crate::build::loadout::ResolvedLingering;
use crate::rules::geometry::Vec3;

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
    Oversphere { source: usize, beams: u32 },
    Seeker {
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
impl ArcRuntime {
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
            ..Default::default()
        };
        self.pending_fields.push(field(
            owner,
            position(params, index, point),
            at,
            part,
            Attack::Residual,
        ));
    }

    /// OnResidualKillCondition restricts fields to the gun. Companion,
    /// ability and scripted field kills never enter this path.
    pub(super) fn weapon_kill(
        &mut self,
        owner: Seat,
        params: &FightParams,
        at: f64,
        source: usize,
        point: crate::rules::space::Vec2,
        head: bool,
    ) {
        // BryskoRevolverAbility.OnRevolverKill and https://wiki.warframe.com/w/Corecracker
        // Both firing modes and weapon statuses qualify. Orb kills do not recurse.
        if let Some(card) = params.summoned_by
            .filter(|_| params.bespoke.as_deref().is_some_and(|b| b.kill_oversphere))
            .and_then(crate::data::warframes::ability)
        {
            let stat = |id: &str| card.stats.iter().find(|s| s.id == id).map_or(0., |s| s.value);
            let damage = stat("beam_damage") * params.tenno.summon_strength.unwrap_or(params.tenno.ability_strength);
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
            self.pending_fields.push(field(owner, position(params, source, point), at, part, attack));
        }
        self.residual_kill(owner, params, at, source, point);
        // HeadshotKillClusterProj and https://wiki.warframe.com/w/Pax_Seeker
        if !head || params.arcane.seeker_count == 0 {
            return;
        }
        let Some(&(rule, part)) = params.seeker.as_deref() else {
            return;
        };
        for _ in 0..params.arcane.seeker_count {
            self.pending_fields.push(field(
                owner,
                position(params, source, point),
                at,
                part,
                Attack::Seeker {
                    source,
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

/// SeekDistance on HeadshotKillClusterProj. Reacquire after each lethal hit.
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
