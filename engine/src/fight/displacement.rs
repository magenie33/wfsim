// SPDX-License-Identifier: AGPL-3.0-or-later
//! Timed target displacement in the posed combat scene.
use super::*;
use crate::rules::geometry::Vec3;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MotionCurve {
    Linear,
    /// Smooth quadratic ease-out (`1 - (1 - u)^2`) used by spring tether pulls.
    TetherSpring,
    /// Constant inward acceleration capped at `max_mps` up to `total_m`.
    KinematicAccel {
        accel_mps2: f64,
        max_mps: f64,
        total_m: f64,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    from: Vec3,
    to: Vec3,
    start: f64,
    end: f64,
    arc_height: f64,
    curve: MotionCurve,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum PullKind {
    /// Composite Tau-Impact death tether (`5 + stacks` m, up to 8 targets, `0.75 s`, `0.5 m` shell).
    TauImpactTether { stacks: u8 },
    /// Spherical kinematic pull trigger (`100 m/s^2`, `10 m/s` cap, `0.5 m` shell).
    KinematicSphere { radius_m: f64, duration_seconds: f64 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PendingPull {
    pub(super) origin_offset: Vec3,
    pub(super) kind: PullKind,
}

#[wfsim_gas_macro::metered]
impl Motion {
    pub(super) fn stationary(held: Vec3, at: f64) -> Self {
        Self {
            from: held,
            to: held,
            start: at,
            end: at,
            arc_height: 0.,
            curve: MotionCurve::Linear,
        }
    }

    pub(super) fn offset(self, at: f64) -> Vec3 {
        let span = (self.end - self.start).max(1e-9);
        let dt = (at - self.start).clamp(0., span);
        let progress = match self.curve {
            MotionCurve::Linear => dt / span,
            MotionCurve::TetherSpring => {
                let u = dt / span;
                1. - (1. - u) * (1. - u)
            }
            MotionCurve::KinematicAccel {
                accel_mps2,
                max_mps,
                total_m,
            } => {
                if total_m <= 1e-9 {
                    1.
                } else {
                    let t_ramp = (max_mps / accel_mps2.max(1e-9)).min(dt);
                    let d_ramp = 0.5 * accel_mps2 * t_ramp * t_ramp;
                    let d_cruise = max_mps * (dt - t_ramp).max(0.);
                    ((d_ramp + d_cruise) / total_m).clamp(0., 1.)
                }
            }
        };
        let mut offset = self.from.along(self.to.minus(self.from), progress);
        offset.0[1] += 4. * self.arc_height * progress * (1. - progress);
        offset
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn effective_clock(debuffs: &DebuffState, at: f64) -> f64 {
    if debuffs.frozen_until.is_some_and(|end| end > at) || debuffs.petrified_until > at {
        debuffs.frozen_at.unwrap_or(at).min(at)
    } else {
        at
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn live_offset(body: &Body, at: f64) -> Vec3 {
    let clock = effective_clock(&body.debuffs, at);
    body.debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(clock))
}

#[wfsim_gas_macro::metered]
pub(super) fn active_pose(body: &Body, at: f64) -> u8 {
    if body.state.overguard > 0. {
        0
    } else if body.debuffs.ragdoll_until > at && body.debuffs.petrified_until <= at {
        // DefaultRagdollEvaluator::CanBeInjuredWhileFrozenSolid = 1: ragdoll overrides FrozenSolid pose.
        let anim_t = body.debuffs.anim_time(at);
        crate::data::unified_3d::ragdoll_phase_code(anim_t - body.debuffs.ragdoll_start_anim)
    } else if body.debuffs.frozen_until.is_some_and(|end| end > at) || body.debuffs.petrified_until > at {
        body.debuffs.frozen_pose
    } else {
        body.debuffs.live_unfrozen_pose(at)
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn any_active(bodies: &[Body], at: f64) -> bool {
    bodies
        .iter()
        .any(|b| b.debuffs.displacement.is_some() || active_pose(b, at) != 0)
}

#[derive(Clone)]
pub(super) struct MovedScene {
    base: Arc<crate::scene::Scene>,
    offsets: Vec<Vec3>,
    poses: Vec<u8>,
    moved: Arc<crate::scene::Scene>,
    generation: u64,
}

#[derive(Clone)]
pub(super) struct AimedSceneCache {
    target_idx: usize,
    base_ptr: usize,
    pose_gen: u64,
    aimed: Arc<crate::scene::Scene>,
}

/// Cardinal impact direction quadrant relative to enemy `index`'s XZ facing:
/// `0 = front` (hit from in front -> pitch back), `1 = right`, `2 = rear`, `3 = left`.
#[wfsim_gas_macro::metered]
pub(super) fn blast_dir_quadrant(
    scene: &crate::scene::Scene,
    index: usize,
    origin: Vec3,
    offset: Vec3,
) -> u8 {
    let live = scene.root(index).along(offset, 1.0);
    let dx = live.0[0] - origin.0[0];
    let dz = live.0[2] - origin.0[2];
    let len = libm::hypot(dx, dz);
    if len <= 1e-6 {
        return 0;
    }
    let (ux, uz) = (dx / len, dz / len);
    let (fx, fz) = scene.body_forward_xz(index);
    // Right vector in right-handed Y-up: fwd x up = (-fz, fx).
    let (rx, rz) = (-fz, fx);
    let dot_f = ux * fx + uz * fz;
    let dot_r = ux * rx + uz * rz;
    if dot_f.abs() >= dot_r.abs() {
        if dot_f <= 0.0 { 0 } else { 2 }
    } else if dot_r >= 0.0 {
        3
    } else {
        1
    }
}

#[wfsim_gas_macro::metered]
fn posed_inner(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    cache: &mut Option<MovedScene>,
    aimed_cache: Option<&mut Option<AimedSceneCache>>,
) -> (Arc<crate::scene::Scene>, u64) {
    if !any_active(bodies, at) {
        return (base, 0);
    }
    if let Some(saved) = cache.as_ref().filter(|s| {
        Arc::ptr_eq(&s.base, &base)
            && s.offsets.len() == bodies.len()
            && s.poses.len() == bodies.len()
            && bodies.iter().enumerate().all(|(i, b)| {
                live_offset(b, at) == s.offsets[i] && active_pose(b, at) == s.poses[i]
            })
    }) {
        return (saved.moved.clone(), saved.generation);
    }
    // Drop any cached yaw-rotated view BEFORE unwrapping `s.moved` so both `s.moved`
    // and its shared `Arc<Scene3d>` have strong count 1 and `recycle_pose` runs in place.
    if let Some(ac) = aimed_cache {
        *ac = None;
    }
    let offsets: Vec<_> = bodies.iter().map(|b| live_offset(b, at)).collect();
    let poses: Vec<_> = bodies.iter().map(|b| active_pose(b, at)).collect();
    let saved = cache.take().filter(|s| Arc::ptr_eq(&s.base, &base));
    let next_gen = saved.as_ref().map_or(1, |s| s.generation.wrapping_add(1).max(1));
    let updated = if let Some(s) = saved {
        match Arc::try_unwrap(s.moved) {
            Ok(mut prior) => base.recycle_pose(&offsets, &poses, &mut prior, &s.offsets, &s.poses),
            Err(prior) => base.update_pose(&offsets, &poses, Some((&prior, &s.offsets, &s.poses))),
        }
    } else {
        base.update_pose(&offsets, &poses, None)
    };
    let Some(scene) = updated else {
        return (base, 0);
    };
    let moved = Arc::new(scene);
    *cache = Some(MovedScene {
        base,
        offsets,
        poses,
        moved: moved.clone(),
        generation: next_gen,
    });
    (moved, next_gen)
}

#[wfsim_gas_macro::metered]
pub(super) fn posed(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    cache: &mut Option<MovedScene>,
) -> Arc<crate::scene::Scene> {
    posed_inner(base, bodies, at, cache, None).0
}

#[wfsim_gas_macro::metered]
pub(super) fn posed_reusing(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    cache: &mut Option<MovedScene>,
    aimed_cache: &mut Option<AimedSceneCache>,
) -> Arc<crate::scene::Scene> {
    posed_inner(base, bodies, at, cache, Some(aimed_cache)).0
}

/// Poses the scene and (when `target_idx` is `Some`) returns the yaw-rotated view aimed at
/// `target_idx` without holding a strong `Arc` to `MovedScene::moved`.
/// Returns `(scene, aimed_rebuilt)`.
#[wfsim_gas_macro::metered]
pub(super) fn posed_aimed(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    target_idx: Option<usize>,
    cache: &mut Option<MovedScene>,
    aimed_cache: &mut Option<AimedSceneCache>,
) -> (Arc<crate::scene::Scene>, bool) {
    let base_ptr = Arc::as_ptr(&base) as usize;
    let (posed_scene, pose_gen) = posed_inner(base, bodies, at, cache, Some(aimed_cache));
    let Some(tidx) = target_idx else {
        return (posed_scene, false);
    };
    if let Some(cached) = aimed_cache.as_ref() {
        if cached.target_idx == tidx
            && cached.base_ptr == base_ptr
            && cached.pose_gen == pose_gen
        {
            return (cached.aimed.clone(), false);
        }
    }
    let aimed = Arc::new(posed_scene.with_aimed_body(tidx));
    *aimed_cache = Some(AimedSceneCache {
        target_idx: tidx,
        base_ptr,
        pose_gen,
        aimed: aimed.clone(),
    });
    (aimed, true)
}

#[wfsim_gas_macro::metered]
pub(super) fn reel(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    hook: crate::model::Harpoon,
    at: f64,
) -> bool {
    if body.state.overguard > 0. || body.debuffs.stunned_until > at || !scene.can_apply_knockdown(index) {
        return false;
    }
    let root = scene.root(index);
    let offset = live_offset(body, at);
    let from = root.along(offset, 1.);
    let player = scene.player_origin();
    let horizontal = Vec3([from.0[0] - player.0[0], 0., from.0[2] - player.0[2]]);
    let near = player.along(horizontal.normalized().unwrap_or(Vec3([0.; 3])), 0.8);
    let delta = near.minus(from);
    let distance = delta.length().min(hook.pull_limit_m);
    let travel = distance / hook.reel_mps;
    let to = offset.along(delta.normalized().unwrap_or(Vec3([0.; 3])), distance);
    body.debuffs.displacement = Some(Motion {
        from: offset,
        to,
        start: at,
        arc_height: 0.,
        end: at + travel,
        curve: MotionCurve::Linear,
    });
    body.debuffs.last_interrupt = Some(at);
    body.debuffs.stunned_until = at + travel.max(hook.hold_seconds);
    body.debuffs.knockdown = Some(body.debuffs.stunned_until);
    true
}

#[wfsim_gas_macro::metered]
pub(super) fn distance(body: &Body, scene: &crate::scene::Scene, index: usize, point: Vec3, at: f64) -> f64 {
    let local = point.minus(live_offset(body, at));
    scene.distance_to_body(local, index)
}

#[wfsim_gas_macro::metered]
pub(super) fn radial_distance(body: &Body, scene: &crate::scene::Scene, index: usize, point: Vec3, at: f64) -> f64 {
    let local = point.minus(live_offset(body, at));
    scene.distance_to_radial_body(local, index)
}

#[wfsim_gas_macro::metered]
pub(super) fn live_aabb_center(body: &Body, scene: &crate::scene::Scene, index: usize, at: f64) -> Vec3 {
    scene.body_aabb_center(index).along(live_offset(body, at), 1.)
}

#[wfsim_gas_macro::metered]
pub(super) fn live_floor_at(
    body: &Body,
    base_at: crate::rules::space::Vec2,
    at: f64,
) -> crate::rules::space::Vec2 {
    let off = live_offset(body, at);
    crate::rules::space::Vec2::new(base_at.x + off.0[0], base_at.y + off.0[2])
}

#[wfsim_gas_macro::metered]
pub(super) fn attract(body: &mut Body, scene: &crate::scene::Scene, index: usize, point: Vec3, speed: f64, at: f64) {
    if body.state.overguard > 0. || body.debuffs.frozen_until.is_some_and(|e| e > at) || !scene.can_apply_knockdown(index) {
        return;
    }
    let root = scene.root(index);
    let from = live_offset(body, at);
    let live = root.along(from, 1.);
    let gap = Vec3([point.0[0] - live.0[0], 0., point.0[2] - live.0[2]]);
    let dist = gap.length();
    let travel = (dist - 0.5).max(0.);
    if travel <= 1e-6 {
        return;
    }
    let dir = gap.normalized().unwrap_or(Vec3([0.; 3]));
    let wall = scene.projectile_surface(live, dir).0;
    let actual = travel.min(wall);
    let to = from.along(dir, actual);
    body.debuffs.displacement = Some(Motion {
        from,
        to,
        start: at,
        arc_height: 0.,
        end: at + actual / speed.max(1e-6),
        curve: MotionCurve::Linear,
    });
}

#[derive(Debug, Clone, Copy)]
pub(super) struct CorpseMotion {
    direction: Vec3,
    speed: f64,
    at: f64,
    reach: f64,
}

#[wfsim_gas_macro::metered]
impl CorpseMotion {
    pub(super) fn center(self, origin: Vec3, at: f64) -> Vec3 {
        origin.along(self.direction, ((at - self.at) * self.speed).clamp(0., self.reach))
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct CorpseHit {
    pub(super) owner: Seat,
    pub(super) at: f64,
    body: usize,
    damage: f64,
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn launch_corpse(
    owner: Seat,
    scene: &crate::scene::Scene,
    impact: crate::scene::Impact,
    generation: u32,
    at: f64,
    speed: f64,
    damage: f64,
    bodies: &[Body],
    entities: &mut Vec<Entity>,
) -> Option<CorpseMotion> {
    let direction = impact
        .exit
        .minus(impact.point)
        .normalized()
        .or_else(|| impact.point.minus(scene.player_origin()).normalized())?;
    let reach = scene
        .projectile_surface(impact.point, direction)
        .0
        .min(speed * scene.input().maximum_flight_seconds);
    let mut eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
    eligible[impact.body] = false;
    let mut from = impact.point;
    let mut travel = 0.;
    while let Some(hit) = scene.contact_impact(from, direction, (reach - travel).max(0.), 0.35, &eligible) {
        travel += hit.travel;
        eligible[hit.body] = false;
        entities.push(Entity::Corpse(CorpseHit {
            owner,
            at: at + travel / speed,
            body: hit.body,
            damage,
        }));
        from = hit.point;
    }
    let motion = CorpseMotion {
        at,
        speed,
        direction,
        reach,
    };
    for entity in entities {
        if let Entity::Cloud(field) = entity {
            if field.carrier == Some((impact.body, generation)) {
                field.corpse_motion = Some(motion);
            }
        }
    }
    Some(motion)
}

#[wfsim_gas_macro::metered]
pub(super) fn corpse_hit(
    hit: CorpseHit,
    turn: &mut Turn,
    bodies: &mut [Body],
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) {
    let Some(spec) = turn.params.body(hit.body) else {
        return;
    };
    let actor = &mut bodies[hit.body];
    if actor.state.phase != Phase::Physical {
        return;
    }
    let mit = actor.debuffs.mitigation(
        hit.at,
        turn.params.status_duration_multiplier,
        turn.active.armor_strip_per_puncture,
        turn.params.squad.enemy_armor_multiplier,
    );
    let shares = TypeShares::of(&DamageVector::new().with(DamageType::Impact, 1.));
    let mut breakdown = watching(rec);
    let hit_result = actor.state.apply(
        hit.damage,
        shares,
        false,
        hit.at,
        spec.params,
        false,
        &mit,
        WeaponDamageRules { owner: hit.owner, strip_armor: 0., ..turn.params.weapon_damage_rules() },
        breakdown.as_mut(),
    );
    ledger::settle(
        r,
        rec,
        hit.at,
        hit.owner,
        hit.body,
        || DamageType::Impact,
        PopKind::Direct,
        breakdown.as_ref(),
        hit_result,
        Some(&actor.debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin: crate::record::Origin::CorpseCollision,
            base: hit.damage,
            ..Default::default()
        },
    );
    r.sources.direct += hit_result.effective;
    r.sources.direct_by_type[DamageType::Impact as usize] += hit_result.effective;
    if hit_result.killed {
        r.note_kills(1, hit.at, turn.params.drop_is_in_reach(actor.state.at));
        turn.gal.bump_on_kill(turn.params, hit.at);
        turn.arc
            .body_kill(hit.owner, turn.params, turn.active, hit.at, hit.body, actor.state.at, &actor.debuffs);
        actor.debuffs.on_death(hit.at, hit.owner, turn.params.acid_shells, spec.params);
    } else if actor.state.overguard <= 0. {
        actor.debuffs.last_interrupt = Some(hit.at);
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn blast_push(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    center: Vec3,
    velocity: (f64, f64),
    at: f64,
) {
    if body.state.overguard > 0. || body.debuffs.frozen_until.is_some_and(|e| e > at) || !scene.can_apply_knockdown(index) {
        return;
    }
    let root = scene.root(index);
    let from = live_offset(body, at);
    let gap = root.along(from, 1.).minus(center);
    let direction = Vec3([gap.0[0], 0., gap.0[2]])
        .normalized()
        .unwrap_or(Vec3([0., 0., 1.]));
    let time = 2. * velocity.1 / 9.8;
    let wall = scene.projectile_surface(root.along(from, 1.), direction).0;
    let to = from.along(direction, (velocity.0 * time).min(wall));
    body.debuffs.displacement = Some(Motion {
        from,
        to,
        start: at,
        end: at + time,
        arc_height: velocity.1 * velocity.1 / 19.6,
        curve: MotionCurve::Linear,
    });
    body.debuffs.knockdown = Some(at + time);
    body.debuffs.last_interrupt = Some(at);
}

#[wfsim_gas_macro::metered]
pub(super) fn impale(body: &mut Body, scene: &crate::scene::Scene, index: usize, hit: crate::scene::Impact, at: f64) {
    if body.state.overguard > 0. || body.debuffs.frozen_until.is_some_and(|e| e > at) || !scene.can_apply_knockdown(index) {
        return;
    }
    let direction = hit
        .exit
        .minus(hit.point)
        .normalized()
        .or_else(|| hit.point.minus(scene.player_origin()).normalized());
    if let Some(direction) = direction {
        let from = live_offset(body, at);
        let wall = scene.projectile_surface(hit.point, direction).0;
        if wall.is_finite() {
            body.debuffs.displacement = Some(Motion {
                from,
                to: from.along(direction, wall),
                start: at,
                end: at + wall / 90.,
                arc_height: 0.,
                curve: MotionCurve::Linear,
            });
        }
    }
    body.debuffs.impaled_until = at + 20.;
    body.debuffs.last_interrupt = Some(at);
}

/// Composite Tau-Impact on-death black hole tether (`5 + stacks` m, up to 8 targets, `0.75 s`, `0.5 m` equilibrium).
#[wfsim_gas_macro::metered]
pub(super) fn apply_tau_impact_tether(
    bodies: &mut [Body],
    scene: Option<&crate::scene::Scene>,
    params: &FightParams,
    source_body: usize,
    origin_offset: Vec3,
    stacks: u8,
    at: f64,
) {
    let radius_m = 5.0 + f64::from(stacks);
    if let Some(scene) = scene {
        let center = scene.root(source_body).along(origin_offset, 1.);
        let tether_eye = Vec3([center.0[0], center.0[1] + 0.5, center.0[2]]);
        let mut candidates: Vec<(usize, f64)> = Vec::new();
        for (j, foe) in bodies.iter().enumerate() {
            if j == source_body
                || foe.fallen
                || foe.state.health <= 0.
                || foe.state.phase != Phase::Physical
                || foe.state.overguard > 0.
                || foe.debuffs.frozen_until.is_some_and(|e| e > at)
                || !scene.can_apply_knockdown(j)
                || scene.resists_push_pull(j)
            {
                continue;
            }
            let target_center = live_aabb_center(foe, scene, j, at);
            let dist_3d = target_center.minus(tether_eye).length();
            let surf_dist = distance(foe, scene, j, tether_eye, at);
            if surf_dist > radius_m + 1e-9 || scene.obstructed(tether_eye, target_center) {
                continue;
            }
            candidates.push((j, dist_3d));
        }
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (j, _) in candidates.into_iter().take(8) {
            let root = scene.root(j);
            let from = live_offset(&bodies[j], at);
            let live = root.along(from, 1.);
            let gap = Vec3([center.0[0] - live.0[0], 0., center.0[2] - live.0[2]]);
            let dist = gap.length();
            let travel = (dist - 0.5).max(0.);
            if travel > 1e-6 {
                let dir = gap.normalized().unwrap_or(Vec3([0.; 3]));
                let wall = scene.projectile_surface(live, dir).0;
                let to = from.along(dir, travel.min(wall));
                bodies[j].debuffs.displacement = Some(Motion {
                    from,
                    to,
                    start: at,
                    end: at + 0.75,
                    arc_height: 0.,
                    curve: MotionCurve::TetherSpring,
                });
            }
            bodies[j].debuffs.last_interrupt = Some(at);
            bodies[j].debuffs.stagger_until = bodies[j].debuffs.stagger_until.max(at + 0.75);
        }
    } else if bodies.len() > 1 {
        let Some(src_spec) = params.body(source_body) else { return };
        let center_2d = crate::rules::space::Vec2::new(
            src_spec.at.x + origin_offset.0[0],
            src_spec.at.y + origin_offset.0[2],
        );
        let mut candidates: Vec<(usize, f64)> = Vec::new();
        for (j, foe) in bodies.iter().enumerate() {
            let Some(spec) = params.body(j) else { continue };
            if j == source_body
                || foe.fallen
                || foe.state.health <= 0.
                || foe.state.phase != Phase::Physical
                || foe.state.overguard > 0.
                || foe.debuffs.frozen_until.is_some_and(|e| e > at)
                || spec.params.tether_immune
            {
                continue;
            }
            let pos = live_floor_at(foe, spec.at, at);
            let d = pos.distance(center_2d);
            if crate::rules::space::caught_by_blast(d, radius_m) {
                candidates.push((j, d));
            }
        }
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (j, d) in candidates.into_iter().take(8) {
            let Some(spec) = params.body(j) else { continue };
            let from = live_offset(&bodies[j], at);
            let pos = crate::rules::space::Vec2::new(spec.at.x + from.0[0], spec.at.y + from.0[2]);
            let travel = (d - 0.5).max(0.);
            if travel > 1e-6 && d > 1e-9 {
                let ux = (center_2d.x - pos.x) / d;
                let uz = (center_2d.y - pos.y) / d;
                let to = Vec3([from.0[0] + ux * travel, 0., from.0[2] + uz * travel]);
                bodies[j].debuffs.displacement = Some(Motion {
                    from,
                    to,
                    start: at,
                    end: at + 0.75,
                    arc_height: 0.,
                    curve: MotionCurve::TetherSpring,
                });
            }
            bodies[j].debuffs.last_interrupt = Some(at);
            bodies[j].debuffs.stagger_until = bodies[j].debuffs.stagger_until.max(at + 0.75);
        }
    }
}

/// Spherical kinematic pull trigger (`PullTrigger`: `100 m/s^2`, `10 m/s` max velocity, `0.5 m` equilibrium).
#[wfsim_gas_macro::metered]
pub(super) fn apply_pull_trigger(
    bodies: &mut [Body],
    scene: Option<&crate::scene::Scene>,
    center_3d: Vec3,
    radius_m: f64,
    duration_seconds: f64,
    skip_body: Option<usize>,
    at: f64,
) {
    if let Some(scene) = scene {
        for (j, foe) in bodies.iter_mut().enumerate() {
            if skip_body == Some(j)
                || foe.fallen
                || foe.state.health <= 0.
                || foe.state.phase != Phase::Physical
                || foe.state.overguard > 0.
                || foe.debuffs.frozen_until.is_some_and(|e| e > at)
                || !scene.can_apply_knockdown(j)
            {
                continue;
            }
            let surf_dist = distance(foe, scene, j, center_3d, at);
            if surf_dist > radius_m + 1e-9 {
                continue;
            }
            let root = scene.root(j);
            let from = live_offset(foe, at);
            let live = root.along(from, 1.);
            let gap = Vec3([center_3d.0[0] - live.0[0], 0., center_3d.0[2] - live.0[2]]);
            let dist = gap.length();
            let desired = (dist - 0.5).max(0.);
            if desired <= 1e-6 {
                continue;
            }
            let accel = 100.0_f64;
            let max_v = if scene.resists_push_pull(j) { 5.0_f64 } else { 10.0_f64 };
            let t_ramp = (max_v / accel).min(duration_seconds);
            let max_reach = 0.5 * accel * t_ramp * t_ramp + max_v * (duration_seconds - t_ramp).max(0.);
            let dir = gap.normalized().unwrap_or(Vec3([0.; 3]));
            let wall = scene.projectile_surface(live, dir).0;
            let total_m = desired.min(max_reach).min(wall);
            if total_m <= 1e-6 {
                continue;
            }
            let reach_time = if total_m <= 0.5 * accel * t_ramp * t_ramp {
                (2.0 * total_m / accel).sqrt()
            } else {
                t_ramp + (total_m - 0.5 * accel * t_ramp * t_ramp) / max_v
            };
            let to = from.along(dir, total_m);
            foe.debuffs.displacement = Some(Motion {
                from,
                to,
                start: at,
                end: at + reach_time.min(duration_seconds),
                arc_height: 0.,
                curve: MotionCurve::KinematicAccel {
                    accel_mps2: accel,
                    max_mps: max_v,
                    total_m,
                },
            });
            foe.debuffs.last_interrupt = Some(at);
        }
    }
}

/// Per-hit horizontal drift on an already-Lifted target (`0.7 m/s`, clamped `<= 1.5 m/s`, up to 9 bounce steps).
#[wfsim_gas_macro::metered]
pub(super) fn nudge_lifted_on_hit(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    at: f64,
    status_duration_multiplier: f64,
) {
    if body.state.overguard > 0.
        || body.debuffs.frozen_until.is_some_and(|e| e > at)
        || body.debuffs.petrified_until > at
        || !body.debuffs.lifted.is_some_and(|e| e > at)
        || body.debuffs.lift_bounces >= 9
    {
        return;
    }
    body.debuffs.lift_bounces += 1;
    let bounce_dur = super::debuffs::proc_duration(1.5, status_duration_multiplier);
    body.debuffs.apply_lifted(at, bounce_dur, true);
    let root = scene.root(index);
    let from = live_offset(body, at);
    let live = root.along(from, 1.);
    let player = scene.player_origin();
    let away = Vec3([live.0[0] - player.0[0], 0., live.0[2] - player.0[2]])
        .normalized()
        .unwrap_or(Vec3([0., 0., 1.]));
    let cur_speed = match body.debuffs.displacement {
        Some(m) if m.end > at && m.end > m.start => {
            m.to.minus(m.from).length() / (m.end - m.start)
        }
        _ => 0.0,
    };
    let speed = (cur_speed + 0.7).min(1.5);
    let window = 0.5;
    let wall = scene.projectile_surface(live, away).0;
    let travel = (speed * window).min(wall);
    if travel > 1e-6 {
        body.debuffs.displacement = Some(Motion {
            from,
            to: from.along(away, travel),
            start: at,
            end: at + travel / speed,
            arc_height: 0.60,
            curve: MotionCurve::Linear,
        });
    }
}

/// Telos Boltace Stormpath Slide 1 pull (`0.6 s` active field, `a(d) = 12 / max(1, 1 + 0.05 * d)`, `0.5 m` stop).
#[wfsim_gas_macro::metered]
pub(super) fn apply_stormpath_pull(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    anchor: Vec3,
    at: f64,
) {
    if body.state.overguard > 0.
        || body.debuffs.frozen_until.is_some_and(|e| e > at)
        || !scene.can_apply_knockdown(index)
    {
        return;
    }
    let root = scene.root(index);
    let from = live_offset(body, at);
    let live = root.along(from, 1.);
    let gap = Vec3([anchor.0[0] - live.0[0], 0., anchor.0[2] - live.0[2]]);
    let d = gap.length();
    let avail = (d - 0.5).max(0.);
    if avail <= 1e-6 {
        return;
    }
    let accel = (12.0 / (1.0 + 0.05 * d).max(1.0)) * if scene.resists_push_pull(index) { 0.5 } else { 1.0 };
    let total_m = (0.5 * accel * 0.6 * 0.6).min(avail);
    let dir = gap.normalized().unwrap_or(Vec3([0.; 3]));
    let wall = scene.projectile_surface(live, dir).0;
    let actual = total_m.min(wall);
    if actual > 1e-6 {
        body.debuffs.displacement = Some(Motion {
            from,
            to: from.along(dir, actual),
            start: at,
            end: at + 0.6,
            arc_height: 0.,
            curve: MotionCurve::KinematicAccel {
                accel_mps2: accel,
                max_mps: accel * 0.6,
                total_m: actual,
            },
        });
    }
    body.debuffs.last_interrupt = Some(at);
    body.debuffs.stagger_until = body.debuffs.stagger_until.max(at + 0.6);
}

/// Short backward flinch (`0.12..0.35 m`) on stagger or radial blast detonation.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn flinch_debuffs_from(
    debuffs: &mut DebuffState,
    overguard: f64,
    scene: &crate::scene::Scene,
    index: usize,
    origin: Vec3,
    distance_m: f64,
    duration_seconds: f64,
    at: f64,
) {
    if overguard > 0.
        || debuffs.frozen_until.is_some_and(|e| e > at)
        || debuffs.knockdown.is_some_and(|e| e > at)
        || !scene.can_apply_knockdown(index)
    {
        return;
    }
    let clock = effective_clock(debuffs, at);
    let from = debuffs.displacement.map_or(Vec3([0.; 3]), |m| m.offset(clock));
    if debuffs.displacement.is_some_and(|m| m.end > at && m.to.minus(m.from).length() >= distance_m - 1e-6) {
        return;
    }
    let root = scene.root(index);
    let live = root.along(from, 1.);
    let away = Vec3([live.0[0] - origin.0[0], 0., live.0[2] - origin.0[2]])
        .normalized()
        .unwrap_or(Vec3([0., 0., 1.]));
    let wall = scene.projectile_surface(live, away).0;
    let actual = distance_m.min(wall);
    if actual > 1e-6 {
        debuffs.displacement = Some(Motion {
            from,
            to: from.along(away, actual),
            start: at,
            end: at + duration_seconds.max(0.05),
            arc_height: 0.,
            curve: MotionCurve::TetherSpring,
        });
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn flinch_from(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    origin: Vec3,
    distance_m: f64,
    duration_seconds: f64,
    at: f64,
) {
    flinch_debuffs_from(
        &mut body.debuffs,
        body.state.overguard,
        scene,
        index,
        origin,
        distance_m,
        duration_seconds,
        at,
    );
}

/// Applies outward radial explosion impulse & forced crowd-control to a surviving enemy.
///
/// Explosions exceeding the ragdoll impulse threshold (`60`) push or knock down unshielded-by-Overguard
/// targets away from the blast epicenter, scaled by radial falloff (`1 - d / R`) and resist-push-pull.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn apply_radial_explosion_impulse(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    center: Vec3,
    radial_distance: f64,
    radius_m: f64,
    impulse: &crate::data::unified_3d::RadialImpulse3d,
    status_duration_multiplier: f64,
    at: f64,
) -> bool {
    if body.state.overguard > 0.
        || body.debuffs.frozen_until.is_some_and(|e| e > at)
        || body.debuffs.petrified_until > at
        || !scene.can_apply_knockdown(index)
    {
        return false;
    }
    let closeness = if radius_m > 1e-6 {
        (1.0 - radial_distance / radius_m).clamp(0.15, 1.0)
    } else {
        1.0
    };
    let h_eff = f64::from(impulse.horiz_impulse) * closeness;
    let v_eff = f64::from(impulse.vert_impulse) * closeness;
    let ragdoll_impulse = h_eff >= 60.0 || v_eff >= 60.0;
    let resist_scale = if scene.resists_push_pull(index) { 0.5 } else { 1.0 };
    let from = live_offset(body, at);
    let dir_q = blast_dir_quadrant(scene, index, center, from);

    if impulse.enemy_reaction >= 3 || (ragdoll_impulse && h_eff >= 140.0) {
        let push_m = ((h_eff / 220.0).clamp(0.45, 2.6)) * resist_scale;
        let arc_h = ((v_eff / 500.0).clamp(0.0, 0.9)) * resist_scale;
        let travel_seconds = (0.35 + push_m * 0.20).clamp(0.35, 0.95);
        let root = scene.root(index);
        let live = root.along(from, 1.);
        let away = Vec3([live.0[0] - center.0[0], 0., live.0[2] - center.0[2]])
            .normalized()
            .unwrap_or(Vec3([0., 0., 1.]));
        let wall = scene.projectile_surface(live, away).0;
        let actual = push_m.min(wall);
        if actual > 1e-6 {
            body.debuffs.displacement = Some(Motion {
                from,
                to: from.along(away, actual),
                start: at,
                end: at + travel_seconds,
                arc_height: arc_h,
                curve: MotionCurve::TetherSpring,
            });
        }
        let flight = if arc_h > 0.08 || actual > 0.45 { travel_seconds } else { 0.0 };
        body.debuffs.apply_ragdoll(at, flight, scene.pose_idx(index), status_duration_multiplier);
        true
    } else if impulse.enemy_reaction == 2 || ragdoll_impulse {
        if body.debuffs.apply_stagger(at, true, dir_q) {
            flinch_from(body, scene, index, center, 0.40 * resist_scale, 0.35, at);
        }
        false
    } else if impulse.enemy_reaction == 1 {
        if body.debuffs.apply_stagger(at, false, dir_q) {
            flinch_from(body, scene, index, center, 0.20 * resist_scale, 0.25, at);
        }
        false
    } else {
        false
    }
}

/// A stagger before the next round releases the trigger. Advance only the
/// burst cursor, leaving the cancelled rounds in the magazine.
#[wfsim_gas_macro::metered]
pub(super) fn settle_self_stagger(actor: &mut Combatant) {
    actor.bespoke.stagger_events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut interrupted = false;
    actor.bespoke.stagger_events.retain(|&(at, recovery)| {
        if at > actor.next_t { return true; }
        interrupted = true;
        actor.next_t = actor.next_t.max(at + recovery);
        false
    });
    if interrupted {
        if let Some(burst) = actor.current_form().burst.filter(|b| b.count > 1) {
            actor.ammo.rounds_this_mag = actor.ammo.rounds_this_mag.next_multiple_of(burst.count);
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn eval_player_self_stagger_parts(
    arc: &mut ArcRuntime,
    bespoke: &mut BespokeState,
    d: &mut crate::rules::rng::Draws,
    active: &FightParams,
    player_pos: Vec3,
    det_point: Vec3,
    radius_m: f64,
    tiers: &[u8],
    det_at: f64,
) {
    if tiers.is_empty() || radius_m <= 0.0 {
        return;
    }
    let distance = det_point.minus(player_pos).length();
    if distance >= radius_m {
        return;
    }
    if arc.wielder_at(&active.tenno, det_at).overguard() > 0.0 {
        return;
    }
    if matches!(active.tenno.id.as_str(), "atlas" | "atlas_prime")
        && !active.tenno.state.airborne
        && !active.tenno.state.aim_gliding
    {
        return;
    }
    if bespoke.poise_until > det_at {
        return;
    }
    let motus = if active.tenno.state.airborne { active.motus_airborne_block } else { 0.0 };
    let carnis = if det_at < bespoke.carnis_defense_until { 1.0 } else { 0.0 };
    let res = (active.tenno.knockdown_resistance + motus + carnis).clamp(0.0, 1.0);
    if res >= 0.9999 || (res > 0.0 && d.extra.chance(res)) {
        return;
    }
    let k = tiers.len();
    let closeness = (1.0 - distance / radius_m).clamp(0.0, 0.999_999);
    let idx = ((closeness * k as f64) as usize).min(k - 1);
    let mut severity = tiers[idx];
    let red = active.self_stagger_reduction.clamp(0.0, 1.0);
    if red >= 0.999 || (red > 0.0 && d.extra.chance(red)) {
        severity = match severity {
            3 | 2 => 1,
            _ => 0,
        };
    }
    let delay = match severity {
        3 => 2.3 / (1.0 + active.tenno.knockdown_recovery_bonus).max(0.1),
        2 => 1.1 / (1.0 + active.tenno.stagger_recovery_bonus).max(0.1),
        1 => 0.65 / (1.0 + active.tenno.stagger_recovery_bonus).max(0.1),
        _ => 0.0,
    };
    if delay > 0.0 {
        bespoke.stagger_events.push((det_at, delay));
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn eval_player_self_stagger_with_tiers(
    me: &mut Combatant,
    active: &FightParams,
    player_pos: Vec3,
    det_point: Vec3,
    radius_m: f64,
    tiers: &[u8],
    det_at: f64,
) {
    eval_player_self_stagger_parts(
        &mut me.arc,
        &mut me.bespoke,
        &mut me.d,
        active,
        player_pos,
        det_point,
        radius_m,
        tiers,
        det_at,
    );
}

#[wfsim_gas_macro::metered]
pub(super) fn eval_player_self_stagger(
    me: &mut Combatant,
    active: &FightParams,
    player_pos: Vec3,
    det_point: Vec3,
    radius_m: f64,
    det_at: f64,
) {
    let Some(tiers) = active.radial_impulse.map(|c| c.self_tiers.as_ref()).filter(|t| !t.is_empty()) else {
        return;
    };
    eval_player_self_stagger_with_tiers(me, active, player_pos, det_point, radius_m, tiers, det_at);
}

// Q95 WebEmbedTarget: host remains in place. Pull and pause share one end time.
#[wfsim_gas_macro::metered]
pub(super) fn bind(body: &mut Body, delta: Vec3, rule: crate::model::SnareSpec, at: f64) {
    if body.state.overguard > 0. { return; }
    let offset = live_offset(body, at);
    let travel = delta.length().min(rule.pull_seconds * rule.speed_mps);
    body.debuffs.displacement = Some(Motion {
        from: offset, to: offset.along(delta.normalized().unwrap_or(Vec3([0.; 3])), travel),
        start: at, end: at + rule.pull_seconds, arc_height: 0., curve: MotionCurve::Linear,
    });
    body.debuffs.apply_stagger(at, false, 0);
    body.debuffs.last_interrupt = Some(at);
    body.debuffs.stunned_until = body.debuffs.stunned_until.max(at + rule.bind_seconds);
}
