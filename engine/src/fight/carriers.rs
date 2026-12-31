// SPDX-License-Identifier: AGPL-3.0-or-later
//! Collision for attacks originating away from the weapon. See docs/MECHANICS.md.
use super::*;
use crate::rules::{
    geometry::Vec3,
    space::{self, Vec2},
};

#[wfsim_gas_macro::metered]
pub(super) fn planar(p: Vec2) -> Vec3 {
    Vec3([p.x, 0., p.y])
}

#[wfsim_gas_macro::metered]
pub(super) fn first(
    scene: Option<&crate::scene::Scene>,
    bodies: &[Body],
    eligible: &[bool],
    start: Vec3,
    direction: Vec3,
    range: f64,
) -> Option<(usize, f64, bool)> {
    if let Some(scene) = scene {
        return scene
            .contact_impact(start, direction, range, 0., eligible)
            .map(|hit| (hit.body, hit.travel, hit.part == 1));
    }
    let origin = Vec2::new(start.0[0], start.0[2]);
    let ray = Vec2::new(direction.0[0], direction.0[2]);
    bodies
        .iter()
        .enumerate()
        .filter(|(i, _)| eligible[*i])
        .filter_map(|(i, b)| {
            let (_, dist) = space::first_hit(origin, ray, &[b.state.at])?;
            (dist <= range).then_some((i, dist, false))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

#[wfsim_gas_macro::metered]
pub(super) fn lifetime(rule: crate::model::TurretDiscSpec, paid: f64, flight: f64) -> f64 {
    let span = paid / ((rule.start_rate + rule.end_rate) * 0.5);
    (span + rule.hover_seconds).min((rule.max_duration_seconds - flight).max(0.))
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn deploy(
    field: &mut FieldState,
    rule: crate::model::TurretDiscSpec,
    state: &mut BespokeState,
    params: &FightParams,
    mut impact: Vec3,
    at: f64,
    paid: f64,
    flight: f64,
) {
    // Q93 TraceFiringProjectile: the ammunition budget belongs to each disc.
    let duration = paid / ((rule.start_rate + rule.end_rate) * 0.5);
    let end = at + lifetime(rule, paid, flight);
    if let Some(scene) = &params.scene_3d {
        impact.0[1] = scene.player_origin().0[1] + rule.hover_height_m;
    }
    field.center = Some(impact);
    field.ticks_left = if field.next_tick < end { paid as u32 } else { 0 };
    field.expires_at = Some(end);
    field.disc = Some(DiscClock {
        start: field.next_tick,
        duration,
        rule,
        due: 0.,
    });
    state.turret_active_until = state.turret_active_until.max(end);
}

#[wfsim_gas_macro::metered]
pub(super) fn volley(
    field: &FieldState,
    clock: DiscClock,
    at: f64,
    turn: &mut Turn,
    bodies: &mut [Body],
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) -> bool {
    let Some(center) = field.center else { return false };
    let scene = turn
        .params
        .scene_3d
        .as_ref()
        .map(|s| displacement::posed(s.clone(), bodies, at, &mut None));
    let mut eligible: Vec<_> = bodies
        .iter()
        .map(|b| !b.fallen && b.state.phase == Phase::Physical && b.state.health > 0.)
        .collect();
    // Integrate RotationRate over the linear fire-rate ramp (Q93).
    let [lo, hi] = clock.rule.rotation_deg_per_second;
    let elapsed = (at - clock.start).max(0.);
    let ramp = elapsed.min(clock.duration);
    let angle = (lo * ramp + (hi - lo) * ramp * ramp / (2. * clock.duration) + hi * (elapsed - ramp)).to_radians();
    let n = clock.rule.traces_per_volley;
    let ctx = FieldCtx {
        direct_hit: true,
        ..*turn.ctx
    };
    let mut stop = false;
    for k in 0..n {
        let (x, z) = libm::sincos(angle + std::f64::consts::TAU * f64::from(k) / f64::from(n));
        let Some((i, _, head)) = first(
            scene.as_deref(),
            bodies,
            &eligible,
            center,
            Vec3([x, 0., z]),
            field.part.radius_m,
        ) else {
            continue;
        };
        let Some(spec) = turn.params.body(i) else { continue };
        let foe = &mut bodies[i];
        let killed = field_tick(
            turn.w,
            field.owner,
            &field.part,
            field.damage_multiplier,
            at,
            &ctx,
            foe,
            i,
            turn.gal,
            turn.arc,
            turn.params,
            turn.field_active,
            r,
            rec,
            turn.d,
            spec.params,
            crate::record::Origin::Field,
            Some(if head { 1. } else { 0. }),
            false,
        );
        if killed {
            eligible[i] = false;
            foe.debuffs
                .on_death(at, field.owner, turn.params.acid_shells, spec.params);
            stop |= i == 0;
        }
    }
    stop
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn bind_nearest(
    rule: crate::model::SnareSpec,
    cap: u32,
    host: usize,
    generation: u32,
    point: Vec3,
    owner: Seat,
    params: &FightParams,
    active: &FightParams,
    at: f64,
    bodies: &mut [Body],
    w: &CardWindows,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
) {
    // Q95 OnEmbed: prune by squared distance, then issue one fixed trace per victim.
    let mut targets = Vec::new();
    for (i, b) in bodies.iter().enumerate() {
        if b.fallen
            || b.state.phase != Phase::Physical
            || b.state.health <= 0.
            || (i == host && b.state.generation != generation)
        {
            continue;
        }
        let pos = params.scene_3d.as_ref().map_or_else(
            || planar(b.state.at),
            |s| s.root(i).along(displacement::live_offset(b, at), 1.),
        );
        let delta = if i == host { Vec3([0.; 3]) } else { point.minus(pos) };
        let dist = delta.dot(delta);
        if dist <= rule.radius_m * rule.radius_m {
            targets.push((dist, i, delta));
        }
    }
    targets.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (a.1 != host).cmp(&(b.1 != host))));
    let part = crate::build::loadout::ResolvedLingering {
        damage: DamageVector::new().with(DamageType::Toxin, rule.toxin),
        modified_base: rule.toxin,
        status_chance: rule.status,
        excludes_live_base_damage: true,
        ..Default::default()
    };
    let ctx = FieldCtx {
        attack: modular::Attack::Snare,
        direct_hit: true,
        ..Default::default()
    };
    for (_, i, delta) in targets.into_iter().take(cap as usize) {
        let Some(spec) = params.body(i) else { continue };
        let b = &mut bodies[i];
        displacement::bind(b, delta, rule, at);
        if field_tick(
            w,
            owner,
            &part,
            1.,
            at,
            &ctx,
            b,
            i,
            gal,
            arc,
            params,
            active,
            r,
            rec,
            d,
            spec.params,
            crate::record::Origin::Field,
            None,
            false,
        ) {
            b.debuffs.on_death(at, owner, params.acid_shells, spec.params);
        }
    }
}
