// SPDX-License-Identifier: AGPL-3.0-or-later
//! Timed target displacement in the posed combat scene.
use super::*;
use crate::rules::geometry::Vec3;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    from: Vec3,
    to: Vec3,
    start: f64,
    end: f64,
    arc_height: f64,
}

#[wfsim_gas_macro::metered]
impl Motion {
    pub(super) fn offset(self, at: f64) -> Vec3 {
        let progress = ((at - self.start) / (self.end - self.start).max(1e-9)).clamp(0., 1.);
        let mut offset = self.from.along(self.to.minus(self.from), progress);
        offset.0[1] += 4. * self.arc_height * progress * (1. - progress);
        offset
    }
}

#[derive(Clone)]
pub(super) struct MovedScene {
    base: Arc<crate::scene::Scene>,
    offsets: Vec<Vec3>,
    moved: Arc<crate::scene::Scene>,
}

#[wfsim_gas_macro::metered]
pub(super) fn posed(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    cache: &mut Option<MovedScene>,
) -> Arc<crate::scene::Scene> {
    if !bodies.iter().any(|b| b.debuffs.displacement.is_some()) {
        return base;
    }
    let offsets: Vec<_> = bodies
        .iter()
        .map(|b| {
            b.debuffs
                .displacement
                .map_or(Vec3([0.; 3]), |m| m.offset(at))
        })
        .collect();
    if let Some(saved) = cache
        .as_ref()
        .filter(|s| Arc::ptr_eq(&s.base, &base) && s.offsets == offsets)
    {
        return saved.moved.clone();
    }
    let Some(scene) = base.with_offsets(&offsets) else {
        return base;
    };
    let moved = Arc::new(scene);
    *cache = Some(MovedScene {
        base,
        offsets,
        moved: moved.clone(),
    });
    moved
}

#[wfsim_gas_macro::metered]
pub(super) fn reel(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    hook: crate::model::Harpoon,
    at: f64,
) -> bool {
    if body.state.overguard > 0.
        || body.debuffs.stunned_until > at
        || !scene.can_apply_knockdown(index)
    {
        return false;
    }
    let root = scene.root(index);
    let offset = body
        .debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(at));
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
    });
    body.debuffs.last_interrupt = Some(at);
    body.debuffs.stunned_until = at + travel.max(hook.hold_seconds);
    body.debuffs.knockdown = Some(body.debuffs.stunned_until);
    true
}

#[wfsim_gas_macro::metered]
pub(super) fn distance(
    body: &Body,
    scene: &crate::scene::Scene,
    index: usize,
    point: Vec3,
    at: f64,
) -> f64 {
    let local = body
        .debuffs
        .displacement
        .map_or(point, |m| point.minus(m.offset(at)));
    scene.distance_to_body(local, index)
}

#[wfsim_gas_macro::metered]
pub(super) fn attract(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    point: Vec3,
    speed: f64,
    at: f64,
) {
    if body.state.overguard > 0. || !scene.can_apply_knockdown(index) {
        return;
    }
    let root = scene.root(index);
    let from = body
        .debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(at));
    let to = Vec3([point.0[0] - root.0[0], 0., point.0[2] - root.0[2]]);
    body.debuffs.displacement = Some(Motion {
        from,
        to,
        start: at,
        arc_height: 0.,
        end: at + to.minus(from).length() / speed,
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
        origin.along(
            self.direction,
            ((at - self.at) * self.speed).clamp(0., self.reach),
        )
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
    let mut eligible: Vec<_> = bodies
        .iter()
        .map(|b| b.state.phase == Phase::Physical)
        .collect();
    eligible[impact.body] = false;
    let mut from = impact.point;
    let mut travel = 0.;
    while let Some(hit) =
        scene.contact_impact(from, direction, (reach - travel).max(0.), 0.35, &eligible)
    {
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
        turn.params.overguard_multiplier(),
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
        turn.arc.body_kill(
            hit.owner,
            turn.params,
            turn.active,
            hit.at,
            hit.body,
            actor.state.at,
        );
        actor
            .debuffs
            .on_death(hit.owner, turn.params.acid_shells, spec.params);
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
    if body.state.overguard > 0. || !scene.can_apply_knockdown(index) {
        return;
    }
    let root = scene.root(index);
    let from = body
        .debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(at));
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
    });
    body.debuffs.knockdown = Some(at + time);
    body.debuffs.last_interrupt = Some(at);
}

#[wfsim_gas_macro::metered]
pub(super) fn impale(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    hit: crate::scene::Impact,
    at: f64,
) {
    if body.state.overguard > 0. || !scene.can_apply_knockdown(index) {
        return;
    }
    let direction = hit
        .exit
        .minus(hit.point)
        .normalized()
        .or_else(|| hit.point.minus(scene.player_origin()).normalized());
    if let Some(direction) = direction {
        let from = body
            .debuffs
            .displacement
            .map_or(Vec3([0.; 3]), |m| m.offset(at));
        let wall = scene.projectile_surface(hit.point, direction).0;
        if wall.is_finite() {
            body.debuffs.displacement = Some(Motion {
                from,
                to: from.along(direction, wall),
                start: at,
                end: at + wall / 90.,
                arc_height: 0.,
            });
        }
    }
    body.debuffs.impaled_until = at + 20.;
    body.debuffs.last_interrupt = Some(at);
}
