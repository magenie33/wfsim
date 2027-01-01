// SPDX-License-Identifier: AGPL-3.0-or-later
//! Surface tether acquisition and entry into a short-lived incendiary patch.
use super::interactive_orbs::OrbCentre;
use super::*;
use crate::{model::GrenadePayload, rules::geometry::Vec3};

#[derive(Clone)]
pub(super) struct Patch {
    center: Vec3,
    expires: f64,
    pub(super) next: f64,
    inside: Vec<Option<u32>>,
}

#[wfsim_gas_macro::metered]
pub(super) fn start_patch(
    payload: Option<GrenadePayload>,
    center: OrbCentre,
    at: f64,
    patches: &mut Vec<Patch>,
    count: usize,
) {
    if let (Some(GrenadePayload::Napalm), OrbCentre::Spatial(center)) = (payload, center) {
        patches.push(Patch {
            center,
            expires: at + 5.,
            next: at,
            inside: vec![None; count],
        });
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn pull(
    payload: Option<GrenadePayload>,
    center: OrbCentre,
    at: f64,
    params: &FightParams,
    bodies: &mut [Body],
) {
    let (Some(GrenadePayload::Tether { targets, radius_m }), OrbCentre::Spatial(center), Some(scene)) =
        (payload, center, params.scene_3d.as_deref())
    else {
        return;
    };
    let mut candidates: Vec<_> = bodies
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            if b.state.phase != Phase::Physical
                || b.state.overguard > 0.
                || !scene.can_apply_knockdown(i)
                || params.body(i).is_some_and(|s| s.params.tether_immune)
            {
                return None;
            }
            let gap = super::displacement::distance(b, scene, i, center, at);
            (gap <= radius_m).then_some((i, gap))
        })
        .collect();
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (i, _) in candidates.into_iter().take(targets as usize) {
        let root = scene.root(i);
        let live = bodies[i]
            .debuffs
            .displacement
            .map_or(root, |m| root.along(m.offset(at), 1.));
        let gap = live.minus(center);
        let end = center.along(gap.normalized().unwrap_or(Vec3([0.; 3])), gap.length().min(3.));
        super::displacement::attract(&mut bodies[i], scene, i, end, 20., at);
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn patches(
    patches: &mut Vec<Patch>,
    at: f64,
    params: &FightParams,
    active: &FightParams,
    owner: Seat,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) -> bool {
    let mut acted = false;
    let fixed = (params.status_duration_multiplier != 1.).then(|| {
        let mut p = params.clone();
        p.status_duration_multiplier = 1.;
        p
    });
    patches.retain_mut(|patch| {
        if patch.next > at + 1e-9 {
            return true;
        }
        acted = true;
        if at >= patch.expires {
            return false;
        }
        patch.next += 0.25;
        let Some(scene) = params.scene_3d.as_ref() else {
            return false;
        };
        for (i, b) in bodies.iter_mut().enumerate() {
            let Some(foe) = params.body(i).map(|s| s.params) else {
                continue;
            };
            if b.state.phase != Phase::Physical || super::displacement::distance(b, scene, i, patch.center, at) > 4. {
                patch.inside[i] = None;
                continue;
            }
            if patch.inside[i] == Some(b.state.generation) {
                continue;
            }
            patch.inside[i] = Some(b.state.generation);
            if foe.status_immunities.contains(&DamageType::Heat) {
                continue;
            }
            let mit = b.debuffs.mitigation(
                at,
                1.,
                active.armor_strip_per_puncture,
                params.squad.enemy_armor_multiplier,
            );

            let scale = InstanceScale {
                extra_proc_seconds: 0.,
                native_source: None,
                native_part: None,
                mb_live: 100.,
                crit_multiplier: 1.,
                part_factor: 1.,
                landing: ProcLanding::default(),
                attrition: 1.,
                xh_bracket: 1.,
                status_damage_live: 0.,
            };
            settle_procs(
                &[DamageType::Heat],
                owner,
                at,
                i,
                scale,
                &mut b.debuffs,
                gal,
                arc,
                &mut b.state,
                fixed.as_ref().unwrap_or(params),
                active,
                &mit,
                r,
                rec,
                &mut d.status,
                foe,
                DEPTH_PROC,
            );
        }
        true
    });
    acted
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ArcTrap {
    pub(super) center: Vec3,
    pub(super) at: f64,
    pub(super) end: f64,
    pub(super) owner: Seat,
}

#[wfsim_gas_macro::metered]
pub(super) fn shock(
    trap: ArcTrap,
    turn: &mut Turn,
    bodies: &mut [Body],
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) {
    let Some(scene) = turn.params.scene_3d.as_ref() else {
        return;
    };
    let dest = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| b.state.phase == Phase::Physical)
        .map(|(i, b)| (i, super::displacement::distance(b, scene, i, trap.center, trap.at)))
        .filter(|(_, d)| *d <= 4.)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((i, _)) = dest else { return };
    let Some(spec) = turn.params.body(i) else {
        return;
    };
    let actor = &mut bodies[i];
    let mit = actor
        .debuffs
        .mitigation(trap.at, 1., 0., turn.params.squad.enemy_armor_multiplier);
    let raw = if turn.d.extra.chance(0.5) { 6. } else { 7. };
    let mut bd = watching(rec);
    let hit = actor.state.apply(
        raw,
        TypeShares::single(DamageType::Electricity),
        false,
        trap.at,
        spec.params,
        false,
        &mit,
        WeaponDamageRules { kind: super::target_state::HitKind::Radial, owner: trap.owner, ..1.0.into() },
        bd.as_mut(),
    );
    ledger::settle(
        r,
        rec,
        trap.at,
        trap.owner,
        i,
        || DamageType::Electricity,
        PopKind::Field,
        bd.as_ref(),
        hit,
        Some(&actor.debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin: crate::record::Origin::Field,
            base: raw,
            ..Default::default()
        },
    );
    r.sources.field += hit.effective;
    r.sources.field_by_type[DamageType::Electricity as usize] += hit.effective;
    if hit.killed {
        r.note_kills(1, trap.at, turn.params.drop_is_in_reach(actor.state.at));
        actor.debuffs.trap_mark = None;
        actor.debuffs.on_death(trap.at, trap.owner, None, spec.params);
    } else if !spec.params.status_immunities.contains(&DamageType::Electricity) {
        let scale = InstanceScale {
            extra_proc_seconds: 0.,
            native_source: None,
            native_part: None,
            mb_live: raw,
            crit_multiplier: 1.,
            part_factor: 1.,
            landing: ProcLanding::default(),
            attrition: 1.,
            xh_bracket: 1.,
            status_damage_live: 0.,
        };
        settle_procs(
            &[DamageType::Electricity],
            trap.owner,
            trap.at,
            i,
            scale,
            &mut actor.debuffs,
            turn.gal,
            turn.arc,
            &mut actor.state,
            turn.params,
            turn.active,
            &mit,
            r,
            rec,
            &mut turn.d.status,
            spec.params,
            DEPTH_PROC,
        );
    }
}
