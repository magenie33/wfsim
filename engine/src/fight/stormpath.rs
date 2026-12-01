// SPDX-License-Identifier: AGPL-3.0-or-later
//! Telos slide force field and radial pulse (DATA_SOURCES.md, Stormpath motion controls).
use super::*;
use crate::model::CoverBox;
use crate::rules::geometry::Vec3;
use std::sync::Arc;

const ACTIVE: f64 = 0.6;
const INTERVAL: f64 = 0.1;

#[derive(Debug, Clone)]
pub(super) struct Motion {
    pub start: f64,
    pub anchor: Vec3,
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f64,
    pub force_seconds: f64,
}

fn move_body(at: &mut Vec3, velocity: &mut Vec3, dt: f64, walls: &[CoverBox]) {
    let mut next = at.along(*velocity, dt);
    for wall in walls {
        for axis in 0..3 {
            let delta = next.0[axis] - at.0[axis];
            if delta == 0.0 {
                continue;
            }
            let face = if delta < 0.0 {
                wall.high.0[axis]
            } else {
                wall.low.0[axis]
            };
            let fraction = (face - at.0[axis]) / delta;
            if !(0.0..=1.0).contains(&fraction) {
                continue;
            }
            if (0..3).filter(|&i| i != axis).all(|i| {
                let crossing = at.0[i] + (next.0[i] - at.0[i]) * fraction;
                (wall.low.0[i]..=wall.high.0[i]).contains(&crossing)
            }) {
                next.0[axis] = face;
                velocity.0[axis] = 0.0;
            }
        }
    }
    *at = Vec3(next.0.map(|v| f64::from(v as f32)));
}

impl Motion {
    fn state_at(&self, now: f64, frame: f64, walls: &[CoverBox]) -> (Vec3, Vec3) {
        let elapsed = (now - self.start).max(0.0);
        let mut position = self.position;
        let mut velocity = self.velocity;
        let mut t = 0.0;
        let end = elapsed.min(self.force_seconds);
        while t < end {
            let dt = frame.min(end - t);
            let delta = self.anchor.minus(position);
            let distance = delta.length();
            if distance < 0.5 {
                velocity = Vec3([0.0; 3]);
            } else if distance <= self.radius {
                let a = 12.0 / (1.0 + 0.05 * distance);
                velocity = Vec3(
                    velocity
                        .along(delta, dt * a / distance)
                        .0
                        .map(|v| f64::from(v as f32)),
                );
            }
            move_body(&mut position, &mut velocity, dt, walls);
            t += dt;
        }
        if elapsed > end {
            move_body(&mut position, &mut velocity, elapsed - end, walls);
        }
        (position, velocity)
    }
}

pub(super) fn posed_scene(
    scene: &Arc<crate::scene::Scene>,
    bodies: &[Body],
    now: f64,
) -> Arc<crate::scene::Scene> {
    if !bodies.iter().any(|b| b.state.stormpath_motion.is_some()) {
        return Arc::clone(scene);
    }
    let input = scene.input();
    let positions = bodies.iter().map(|body| {
        body.state
            .stormpath_motion
            .as_ref()
            .map(|motion| motion.state_at(now, input.frame_seconds, &input.cluster_cover))
    });
    Arc::new(scene.with_actor_positions(now, positions))
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Pulse {
    pub owner: Seat,
    pub at: f64,
    pub body: usize,
    pub generation: u32,
    pub point: Vec3,
    pub amount: f64,
    pub element: DamageType,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn cast(
    sp: crate::model::StormpathSpec,
    params: &FightParams,
    active: &FightParams,
    melee: &MeleeState,
    bespoke: &mut BespokeState,
    bodies: &mut [Body],
    entities: &mut Vec<Entity>,
    owner: Seat,
    t: f64,
) {
    let push = bespoke.stormpath_stage == 1 && t <= bespoke.stormpath_until;
    if bespoke.stormpath_stage == 2 && t < bespoke.stormpath_until {
        return;
    }
    let scene = &params.scene_3d;
    let input = scene.input();
    let anchor = melee
        .locomotion_3d
        .as_ref()
        .map_or(scene.player_origin(), |loc| loc.pos);
    for (i, body) in bodies.iter_mut().enumerate() {
        if body.state.phase != Phase::Physical || body.state.health <= 0.0 || body.fallen {
            continue;
        }
        let supplied = input.cluster_motion.get(&i);
        if supplied.is_some_and(|m| m.removed_at.is_some_and(|end| t >= end)) {
            continue;
        }
        let (position, velocity) = body.state.stormpath_motion.as_ref().map_or_else(
            || {
                let v = supplied.map_or(Vec3([0.; 3]), |m| m.velocity);
                (scene.root(i).along(v, t), v)
            },
            |m| m.state_at(t, input.frame_seconds, &input.cluster_cover),
        );
        let delta = position.minus(anchor);
        let distance = delta.length();
        if distance > sp.radius_m {
            let speed_sq = velocity.dot(velocity);
            if push || speed_sq == 0.0 {
                continue;
            }
            let closest_time = (-delta.dot(velocity) / speed_sq).clamp(0.0, ACTIVE);
            if delta.along(velocity, closest_time).length() > sp.radius_m {
                continue;
            }
        }
        let pulse = Pulse {
            owner,
            at: t,
            body: i,
            generation: body.state.generation,
            point: position,
            amount: 0.0,
            element: DamageType::Impact,
        };
        let movable = body.state.overguard <= 0.0 && scene.can_apply_lifted(i);
        if push {
            let amount = 100.0 * (1.0 - distance / sp.radius_m);
            if amount > 0.0 {
                entities.push(Entity::Stormpath(Pulse {
                    amount,
                    element: DamageType::Blast,
                    ..pulse
                }));
            }
            if movable {
                let until = t + super::debuffs::proc_duration(
                    LIFTED_SECONDS,
                    active.status_duration_multiplier,
                );
                body.debuffs.lifted = Some(body.debuffs.lifted.map_or(until, |e| e.max(until)));
                if let Some(outward) = delta.normalized() {
                    body.state.stormpath_motion = Some(Box::new(Motion {
                        start: t,
                        anchor,
                        position,
                        velocity: velocity.along(outward, 340.0),
                        radius: sp.radius_m,
                        force_seconds: 0.0,
                    }));
                }
            }
        } else if movable {
            let motion = Motion {
                start: t,
                position,
                velocity,
                anchor,
                radius: sp.radius_m,
                force_seconds: ACTIVE,
            };
            let frame = input.frame_seconds as f32;
            let (mut clock, mut amount) = (0.0_f32, 0.0_f32);
            for frame_index in 0..(ACTIVE / f64::from(frame)).ceil() as usize {
                let offset = f64::from(frame_index as f32 * frame);
                if offset >= ACTIVE {
                    break;
                }
                let at = t + offset;
                let point = motion
                    .state_at(at, input.frame_seconds, &input.cluster_cover)
                    .0;
                if point.minus(anchor).length() > sp.radius_m {
                    continue;
                }
                amount += 200.0 * frame;
                clock += frame;
                if clock >= INTERVAL as f32 - 1e-5 {
                    entities.push(Entity::Stormpath(Pulse {
                        at,
                        amount: f64::from(amount),
                        point,
                        ..pulse
                    }));
                    clock = 0.0;
                    amount = 0.0;
                }
            }
            body.state.stormpath_motion = Some(Box::new(motion));
        }
    }
    bespoke.stormpath_stage = if push { 2 } else { 1 };
    bespoke.stormpath_until = t + if push {
        sp.cooldown_seconds
    } else {
        sp.window_seconds
    };
}

pub(super) fn settle(
    pulse: Pulse,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let i = pulse.body;
    let here = &mut bodies[i];
    if pulse.generation != here.state.generation
        || here.state.phase != Phase::Physical
        || here.state.health <= 0.0
    {
        return;
    }
    let params = turn.params;
    let spec = params.body(i).expect("stormpath recipient");
    let foe = spec.params;
    let t = pulse.at;
    if params
        .scene_3d
        .input()
        .cluster_motion
        .get(&i)
        .is_some_and(|m| m.removed_at.is_some_and(|end| t >= end))
    {
        return;
    }
    let mit = here.debuffs.mitigation(
        t,
        params.status_duration_multiplier,
        params.armor_strip_per_puncture,
        params.squad.enemy_armor_multiplier,
    );
    let mut breakdown = watching(rec);
    let shares = TypeShares::single(pulse.element);
    let settled = here.state.apply(
        pulse.amount,
        shares,
        false,
        t,
        foe,
        false,
        &mit,
        params.overguard_multiplier(),
        breakdown.as_mut(),
    );
    let vortex = pulse.element == DamageType::Impact;
    if vortex {
        r.sources.field += settled.effective;
        r.sources.field_by_type[pulse.element as usize] += settled.effective;
    } else {
        r.sources.radial += settled.effective;
        r.sources.radial_by_type[pulse.element as usize] += settled.effective;
    }
    let killed = settled.killed;
    let broke = settled.broken;
    ledger::settle(
        r,
        rec,
        t,
        pulse.owner,
        i,
        || pulse.element,
        PopKind::Field,
        breakdown.as_ref(),
        settled,
        Some(&here.debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin: if vortex {
                crate::record::Origin::Field
            } else {
                crate::record::Origin::Splash
            },
            base: pulse.amount,
            ..Instance::default()
        },
    );
    if killed {
        r.note_kills(1, t, params.drop_point_in_reach(pulse.point));
        turn.gal.bump_on_kill(params, t);
        turn.arc.on_kill(
            params,
            t,
            pulse.point.minus(params.scene_3d.player_origin()).length(),
        );
        here.debuffs.on_death(pulse.owner, params.acid_shells, foe);
    } else {
        if let Some(pool) = broke {
            if push_break_proc(
                &mut here.debuffs,
                pulse.owner,
                params,
                t,
                pool,
                turn.active,
                foe,
                &mut here.state,
                turn.gal,
                turn.arc,
                r,
                rec,
                &mut turn.d.status,
                0.0,
                i,
            ) {
                return;
            }
        }
        if vortex && !foe.status_immunities.contains(&DamageType::Impact) {
            let scale = super::reload::weapon_status_scale(turn, turn.active, t);
            settle_procs(
                &[DamageType::Impact],
                pulse.owner,
                t,
                i,
                scale,
                &mut here.debuffs,
                turn.gal,
                turn.arc,
                &mut here.state,
                params,
                turn.active,
                &mit,
                r,
                rec,
                &mut turn.d.status,
                foe,
                DEPTH_PROC,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_trajectories_include_velocity_and_blocking_walls() {
        let base = Motion {
            start: 0.,
            anchor: Vec3([0.; 3]),
            position: Vec3([0., 0., 10.]),
            velocity: Vec3([0.; 3]),
            radius: 14.,
            force_seconds: ACTIVE,
        };
        for (hz, end) in [(30., 8.466928), (60., 8.507562), (120., 8.527883)] {
            let (p, _) = base.state_at(0.6, 1. / hz, &[]);
            assert!((p.0[2] - end).abs() < 2e-5, "{hz}: {p:?}");
        }
        let moving = Motion {
            velocity: Vec3([2., 0., 0.]),
            ..base.clone()
        };
        let (p, _) = moving.state_at(2.5, 1. / 60., &[]);
        assert!(
            (p.0[0] - 4.367688).abs() < 3e-5 && (p.0[2] + 0.728678).abs() < 3e-5,
            "{p:?}"
        );
        let wall = CoverBox {
            low: Vec3([-3., -3., 8.]),
            high: Vec3([3., 3., 9.]),
        };
        let (p, v) = base.state_at(2.5, 1. / 60., &[wall]);
        assert_eq!((p.0[2], v.0[2]), (9., 0.));
    }
}
