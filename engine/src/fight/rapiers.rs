// SPDX-License-Identifier: AGPL-3.0-or-later
//! DestrezaIncarnon.OnHeavyAttack fires five parallel projectiles from the HeavyLiftHit marker.
//! Source: https://wiki.warframe.com/w/Destreza_Incarnon_Genesis

use super::*;
use crate::rules::geometry::Vec3;

#[derive(Debug, Clone, Copy)]
pub(super) struct RapierImpact {
    pub(super) owner: Seat,
    pub(super) at: f64,
    body: usize,
    head: bool,
    part: crate::build::loadout::ResolvedLingering,
}

#[wfsim_gas_macro::metered]
pub(super) fn schedule(
    owner: Seat,
    active: &FightParams,
    melee: &MeleeState,
    release: f64,
    bodies: &[Body],
    entities: &mut Vec<Entity>,
    puncture_bonus: f64,
) {
    let Some((speed, life, width, stage_delay)) = active.melee_perks.rapiers else {
        return;
    };
    let player = melee.planar_position.unwrap_or(active.player_at);
    let planar = Vec3([player.x, 0.0, player.y]);
    let position = melee.locomotion_3d.as_ref().map_or_else(
        || {
            active
                .scene_3d
                .as_ref()
                .map_or(planar, |s| s.input().player.world.point(Vec3([0.0; 3])))
        },
        |l| l.pos,
    );
    let target = active
        .scene_3d
        .as_ref()
        .map_or(Vec3([active.target_at.x, 0.0, active.target_at.y]), |s| {
            s.root(0)
        });
    let forward = Vec3([
        target.0[0] - position.0[0],
        0.0,
        target.0[2] - position.0[2],
    ])
    .normalized()
    .unwrap_or(Vec3([0.0, 0.0, 1.0]));
    let right = Vec3([forward.0[2], 0.0, -forward.0[0]]);
    let mut vector = active.damage;
    vector.add(
        DamageType::Puncture,
        active.unmodded_puncture * puncture_bonus,
    );
    let multiplier = active.heavy.map_or(4.5, |h| h.multiplier);
    let base = active.dot_modified_base.unwrap_or_else(|| vector.total()) * multiplier;
    let status = active.status_chance;
    let cd = active.crit_multiplier + active.arcane.puncture_crit_damage(&vector, status);
    let part = crate::build::loadout::ResolvedLingering {
        damage: vector.scale(multiplier),
        modified_base: base,
        crit_chance: active.base_crit_chance,
        base_crit_chance: active.unmodded_crit_chance,
        crit_damage: cd,
        base_crit_damage: active.unmodded_crit_damage,
        status_chance: status,
        base_status_chance: active.base_status_chance,
        ..Default::default()
    };
    for (lateral, longitudinal, stage) in [
        (0.0, 2.25, 0),
        (0.5, 1.75, 1),
        (-0.5, 1.75, 1),
        (1.0, 1.25, 2),
        (-1.0, 1.25, 2),
    ] {
        let root = position
            .along(right, lateral)
            .along(forward, longitudinal)
            .along(Vec3([0.0, 1.0, 0.0]), 1.0);
        let emit = release + f64::from(stage) * stage_delay;
        if let Some(scene) = &active.scene_3d {
            let mut eligible: Vec<_> = bodies
                .iter()
                .map(|b| b.state.phase == Phase::Physical)
                .collect();
            while let Some(hit) =
                scene.contact_impact(root, forward, speed * life, width, &eligible)
            {
                eligible[hit.body] = false;
                entities.push(Entity::Rapier(RapierImpact {
                    owner,
                    at: emit + hit.travel / speed,
                    body: hit.body,
                    head: hit.part == 1,
                    part,
                }));
            }
        } else {
            for (i, body) in bodies.iter().enumerate() {
                let delta = Vec3([
                    body.state.at.x - root.0[0],
                    0.0,
                    body.state.at.y - root.0[2],
                ]);
                let travel = delta.dot(forward);
                if travel >= 0.0
                    && travel <= speed * life
                    && delta.dot(right).abs() <= width + crate::rules::space::BODY_RADIUS_M
                {
                    entities.push(Entity::Rapier(RapierImpact {
                        owner,
                        at: emit + travel / speed,
                        body: i,
                        head: false,
                        part,
                    }));
                }
            }
        }
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn land(
    hit: RapierImpact,
    turn: &mut Turn,
    bodies: &mut [Body],
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) {
    let Some(spec) = turn.params.body(hit.body) else {
        return;
    };
    let body = &mut bodies[hit.body];
    if body.state.phase != Phase::Physical {
        return;
    }
    let killed = field_tick(
        turn.w,
        hit.owner,
        &hit.part,
        1.0,
        hit.at,
        turn.ctx,
        body,
        hit.body,
        turn.gal,
        turn.arc,
        turn.params,
        turn.active,
        r,
        rec,
        turn.d,
        spec.params,
        crate::record::Origin::ExtraHit,
        Some(f64::from(hit.head)),
        false,
    );
    if killed {
        turn.arc.heavy_kill(turn.active, hit.at);
        body.debuffs
            .on_death(hit.at, hit.owner, turn.params.acid_shells, spec.params);
    }
}
