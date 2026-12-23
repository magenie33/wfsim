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
    Residual,
    Oversphere { source: usize, beams: u32 },
    Seeker {
        source: usize,
        head: bool,
    },
}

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

fn position(params: &FightParams, index: usize, at: crate::rules::space::Vec2) -> Vec3 {
    params
        .scene_3d
        .as_ref()
        .map_or(Vec3([at.x, 0., at.y]), |s| s.root(index))
}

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

pub(super) fn seeker_damage(rule: crate::model::SeekerBase, bonus: f64, ms: f64, rng: &mut Rng) -> f64 {
    let count = ms.floor() + f64::from(rng.chance(ms.fract()));
    (rule.scaled * (1. + bonus) * count + rule.grip).max(0.)
}

/// SeekDistance on HeadshotKillClusterProj. Reacquire after each lethal hit.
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
