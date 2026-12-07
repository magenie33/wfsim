// SPDX-License-Identifier: AGPL-3.0-or-later
//! ElectroProdZap emits separate charge and attack packets around the wielder.
//! Source: https://wiki.warframe.com/w/Static_Discharge

use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct HeavyShock {
    pub(super) owner: Seat,
    pub(super) at: f64,
    center: crate::rules::geometry::Vec3,
    /// None is the zero-base charge packet with a forced Electricity proc.
    damage_factor: Option<f64>,
    targets: usize,
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn schedule_shocks(
    entities: &mut Vec<Entity>,
    owner: Seat,
    active: &FightParams,
    melee: &MeleeState,
    at: f64,
    rate: f64,
    second: bool,
    duration: f64,
    rng: &mut Rng,
) {
    let Some(row) = current_melee_event(active, melee) else {
        return;
    };
    let Some(timing) = row.event_timing.filter(|e| e.starts_input) else {
        return;
    };
    let p = melee.planar_position.unwrap_or(active.player_at);
    let center = melee
        .locomotion_3d
        .as_ref()
        .map(|loc| loc.pos)
        .or_else(|| {
            active.scene_3d.as_ref().map(|s| {
                s.input()
                    .player
                    .world
                    .point(crate::rules::geometry::Vec3([0.0; 3]))
            })
        })
        .unwrap_or(crate::rules::geometry::Vec3([p.x, 0.0, p.y]));
    let charge = if melee.input.as_ref().is_some_and(|i| i.tennokai) {
        0.0
    } else {
        row.windup_seconds
    };
    let release = at + charge;
    let mut pulse = at;
    while pulse < release.min(duration) {
        entities.push(Entity::HeavyShock(HeavyShock {
            owner,
            at: pulse,
            center,
            damage_factor: None,
            targets: if second { 3 } else { 1 },
        }));
        pulse += if second {
            0.25
        } else {
            0.5 + rng.next_f64() - 0.2
        };
    }
    let rows = if melee.input.as_ref().is_some_and(|i| i.converted) {
        &active.heavy_script
    } else {
        &active.combo_script
    };
    let animation: f64 = rows
        .iter()
        .filter(|h| h.event_timing.is_some_and(|e| e.input == timing.input))
        .map(|h| h.delay_seconds)
        .sum::<f64>()
        / rate.max(1e-9);
    let end = (release + animation).min(duration);
    let damage_factor =
        active.heavy_shock_fraction * row.multiplier * if second { 2.0 } else { 0.2 };
    pulse = release + if second { 0.3 } else { 0.1 };
    while pulse < end {
        entities.push(Entity::HeavyShock(HeavyShock {
            owner,
            at: pulse,
            center,
            damage_factor: Some(damage_factor),
            targets: 5,
        }));
        if second {
            break;
        }
        pulse += 0.2;
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn heavy_shock(
    shock: HeavyShock,
    turn: &mut Turn,
    bodies: &mut [Body],
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) {
    let params = turn.params;
    let mut left = shock.targets;
    for (i, body) in bodies.iter_mut().enumerate() {
        let Some(spec) = params.body(i) else { continue };
        let distance = params.scene_3d.as_ref().map_or_else(
            || {
                crate::rules::space::Vec2::new(shock.center.0[0], shock.center.0[2])
                    .distance(body.state.at)
            },
            |scene| scene.root(i).minus(shock.center).length(),
        );
        if distance > 4.0 || body.state.phase != Phase::Physical {
            continue;
        }
        process_ticks(
            turn.w,
            body,
            turn.gal,
            turn.arc,
            shock.at + 1e-9,
            params,
            turn.active,
            r,
            rec,
            &mut turn.d.status,
            spec.params,
            i,
        );
        if let Some(factor) = shock.damage_factor {
            let base = weapon_status_scale(turn, turn.active, shock.at).mb_live * factor;
            let field = crate::build::loadout::ResolvedLingering {
                damage: DamageVector::new().with(DamageType::Electricity, base),
                modified_base: base,
                excludes_live_base_damage: true,
                crit_damage: 1.0,
                ..Default::default()
            };
            let killed = field_tick(
                turn.w,
                shock.owner,
                &field,
                1.0,
                shock.at,
                turn.ctx,
                body,
                i,
                turn.gal,
                turn.arc,
                params,
                turn.active,
                r,
                rec,
                turn.d,
                spec.params,
                crate::record::Origin::Field,
                None,
                false,
            );
            if killed {
                body.debuffs
                    .on_death(shock.at, shock.owner, params.acid_shells, spec.params);
            }
        } else {
            if body.debuffs.charge_shock_until[shock.owner.0] > shock.at {
                continue;
            }
            body.debuffs.charge_shock_until[shock.owner.0] = shock.at + 0.75;
            let mit = body.debuffs.mitigation(
                shock.at,
                params.status_duration_multiplier,
                params.armor_strip_per_puncture,
                params.squad.enemy_armor_multiplier,
            );
            let mut scale = weapon_status_scale(turn, turn.active, shock.at);
            scale.mb_live = 0.0;
            settle_procs(
                &[DamageType::Electricity],
                shock.owner,
                shock.at,
                i,
                scale,
                &mut body.debuffs,
                turn.gal,
                turn.arc,
                &mut body.state,
                params,
                turn.active,
                &mit,
                r,
                rec,
                &mut turn.d.status,
                spec.params,
                DEPTH_PROC,
            );
            if !spec
                .params
                .status_immunities
                .contains(&DamageType::Electricity)
                && *turn.influence_until <= shock.at
                && params.arcane.influence_chance > 0.0
                && turn.d.extra.chance(params.arcane.influence_chance)
            {
                *turn.influence_until = shock.at + params.arcane.influence_seconds;
            }
        }
        left -= 1;
        if left == 0 {
            break;
        }
    }
}
