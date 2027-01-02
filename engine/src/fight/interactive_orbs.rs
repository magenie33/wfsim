// SPDX-License-Identifier: AGPL-3.0-or-later
//! Interactive firearm orbs, shootable cubes, and manual-detonation mines.

use super::*;
use crate::rules::math::Portable;
use crate::rules::space::Vec2;
use crate::rules::geometry::Vec3;

#[derive(Debug, Clone, Copy)]
pub(super) enum OrbCentre {
    Planar(Vec2),
    Spatial(Vec3),
}

#[wfsim_gas_macro::metered]
impl OrbCentre {
    pub(super) fn within_distance(self, other: Self, max_m: f64) -> bool {
        match (self, other) {
            (Self::Spatial(a), Self::Spatial(b)) => a.minus(b).length() <= max_m,
            (Self::Planar(a), Self::Planar(b)) => a.distance(b) <= max_m,
            _ => false,
        }
    }

    pub(super) fn within_merge_range(self, other: Self) -> bool {
        // Projectile group overlap (0x0138b200).
        self.within_distance(other, 3.5)
    }

    fn reach(self, params: &FightParams, body: usize, pos: Vec2) -> f64 {
        match self {
            Self::Spatial(point) => params.scene_3d.as_ref().expect("spatial orb").distance_to_radial_body(point, body),
            Self::Planar(point) => crate::rules::space::blast_reach(pos.distance(point)),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LiveSimulorOrb {
    pub(super) group: u32,
    pub(super) stacks: u32,
    pub(super) at: OrbCentre,
    pub(super) expires_at: f64,
    pub(super) vortex_active: bool,
    pub(super) next_vortex_tick: f64,
    pub(super) expires_silently: bool,
    pub(super) compression: bool,
    pub(super) parts: crate::build::loadout::ResolvedSimulorParts,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LiveMutalistOrb {
    pub(super) stacks: u32,
    pub(super) at: OrbCentre,
    pub(super) expires_at: f64,
    pub(super) next_contact_tick: f64,
    pub(super) accumulated_damage: DamageVector,
    pub(super) accumulated_mb: f64,
    pub(super) compression: bool,
    pub(super) bursting_mass: Option<(f64, f64)>,
    pub(super) parts: crate::build::loadout::ResolvedMutalistParts,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PlantedMine {
    /// Body slot, spawn generation, anatomical part and contact offset.
    attachment: Option<(usize, u32, u8, Vec3)>,
    expires: f64,
    next_pull: f64,
    payload: Option<crate::model::GrenadePayload>,
    pub(super) part: crate::build::loadout::ResolvedRadial,
    pub(super) at: OrbCentre,
    pub(super) compression: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct LiveQuantaCube {
    pub(super) shot_blast: crate::build::loadout::ResolvedRadial,
    pub(super) expiry_blast: crate::build::loadout::ResolvedRadial,
    pub(super) at: OrbCentre,
    pub(super) expires_at: f64,
    pub(super) compression: bool,
}

#[wfsim_gas_macro::metered]
#[allow(clippy::too_many_arguments)]
pub(super) fn drag_stop_position(
    params: &FightParams,
    active: &FightParams,
    initial_speed_mps: f64,
    drag_per_second: f64,
    bodies: &[Body],
    aim_rng: &mut Rng,
    emission: (u32, u32),
    fired_at: f64,
    rec: &mut crate::record::Record,
) -> (OrbCentre, f64) {
    let aim = params.aim_point();
    let muz = crate::rules::space::muzzle(params.player_at, aim);
    let (index, count) = emission;
    let (dev, phi) = match active.spread.filter(|s| count > 1 && !s.is_pinpoint()) {
        Some(s) => s.sample(aim_rng.next_f64(), aim_rng.next_f64(), aim_rng.next_f64(), index, count),
        None => (0., 0.),
    };
    let flight = params.scene_3d.as_ref().map(|scene| {
        let eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
        let head_weight = params.body_parts.iter().filter(|p| p.is_head).map(|p| p.aim_weight).sum::<f64>();
        let total = params.body_parts.iter().map(|p| p.aim_weight).sum::<f64>();
        let head = aim_rng.chance(scene.weakpoint_aim.unwrap_or(head_weight / total.max(1e-20)));
        scene.launch_flight_with_regime(head, dev, phi, &eligible, None,
            scene.active_aim_regime(Some(active.form.id())))
    });
    let gap = flight.as_ref().map_or_else(|| muz.distance(aim), |f| f.aim_target.minus(f.muzzle).length());
    let speed_mult = active
        .projectile_speed_mps
        .map_or(1.0, |v| v / initial_speed_mps.max(1e-6))
        .max(0.05);
    let v0 = initial_speed_mps * speed_mult;
    let d_stop = v0 / drag_per_second.max(1e-6);
    let travel = gap.min(d_stop);
    let ratio = (travel / d_stop.max(1e-6)).clamp(0.0, 0.99);
    let flight_t = if drag_per_second > 0.0 {
        -(1.0 - ratio).ln_portable() / drag_per_second
    } else {
        travel / v0.max(1e-6)
    };
    let centre = match flight {
        Some(mut f) => {
            let point = f.muzzle.along(f.direction, travel);
            f.stopped_at = Some(point);
            rec.trace_spatial(fired_at, rec.shot(), index, f);
            OrbCentre::Spatial(point)
        }
        None if dev > 0. => OrbCentre::Planar(crate::rules::space::detonation_of_miss(
            muz, aim, muz.toward(aim, travel), dev, phi,
        ).at),
        None => OrbCentre::Planar(muz.toward(aim, travel)),
    };
    (centre, flight_t)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn settle_area_radial(
    seat: Seat,
    w: &mut CardWindows,
    part: &crate::build::loadout::ResolvedRadial,
    centre: OrbCentre,
    compression: bool,
    at: f64,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
    origin: crate::record::Origin,
) {
    let mut area = lingering_of(part, None);
    area.takes_compression = compression;
    let mut live_ctx = *ctx;
    live_ctx.flat_crit = bar.total_contributions().flat_crit_chance
        + crate::data::abilities::flat_crit_at(&params.abilities_now(), at);
    live_ctx.direct_hit = false;
    live_ctx.weakpoint_direct = false;
    live_ctx.critical_head_direct = false;
    let body_at = params.body_positions();
    let base_scene = params.scene_3d.as_deref();
    let (mut hit, mut big_crit) = (false, false);
    for (b, &pos) in body_at.iter().enumerate() {
        let (Some(spec), Some(here)) = (params.body(b), bodies.get_mut(b)) else { continue };
        process_ticks(
            w,
            here,
            gal,
            arc,
            at + 1e-9,
            params,
            active,
            r,
            rec,
            &mut d.status,
            spec.params,
            b,
        );
        let (reach, off_pose) = match (centre, base_scene) {
            (OrbCentre::Spatial(point), Some(scene)) => {
                let off = super::displacement::live_offset(here, at);
                let pose = super::displacement::active_pose(here, at);
                let reach = scene.distance_if_near_radial_body_posed(point, b, off, pose, area.radius_m);
                (reach, Some((off, pose)))
            }
            _ => (centre.reach(params, b, pos), None),
        };
        let falloff = area.falloff_at(reach);
        if falloff <= 0.0 {
            continue;
        }
        let body_ctx = match (centre, base_scene, off_pose) {
            (OrbCentre::Spatial(point), Some(scene), Some((off, pose))) => {
                let (radial_head, radial_weakpoint, radial_non_head) =
                    radial_part_flags_posed(scene, params, point, b, off, pose);
                FieldCtx {
                    radial_head,
                    radial_weakpoint,
                    radial_non_head,
                    ..live_ctx
                }
            }
            _ => live_ctx,
        };
        let outcome = field_tick_seeded(
            w,
            seat,
            &area,
            falloff,
            at,
            &body_ctx,
            here,
            b,
            gal,
            arc,
            params,
            active,
            r,
            rec,
            d,
            spec.params,
            origin,
            None,
            true,
            None,
        );
        hit = true;
        big_crit |= outcome.crit_tier >= 2;
        if outcome.killed {
            bodies[b].debuffs.on_death(
                at,
                seat,
                if b == 0 { params.acid_shells } else { None },
                spec.params,
            );
        }
    }
    if hit {
        if let Some(en) = enervate.as_mut() {
            en.on_event(&Event::Hit(Hit { big_crit, ..Hit::default() }), at, bar);
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn settle_area_field_tick(
    seat: Seat,
    w: &mut CardWindows,
    area: &crate::build::loadout::ResolvedLingering,
    can_crit: bool,
    centre: OrbCentre,
    at: f64,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    let mut live_ctx = *ctx;
    live_ctx.flat_crit = if can_crit {
        bar.total_contributions().flat_crit_chance
            + crate::data::abilities::flat_crit_at(&params.abilities_now(), at)
    } else {
        0.0
    };
    live_ctx.direct_hit = false;
    live_ctx.weakpoint_direct = false;
    live_ctx.critical_head_direct = false;
    let body_at = params.body_positions();
    let base_scene = params.scene_3d.as_deref();
    for (b, &pos) in body_at.iter().enumerate() {
        let (Some(spec), Some(here)) = (params.body(b), bodies.get_mut(b)) else { continue };
        process_ticks(
            w,
            here,
            gal,
            arc,
            at + 1e-9,
            params,
            active,
            r,
            rec,
            &mut d.status,
            spec.params,
            b,
        );
        let (reach, off_pose) = match (centre, base_scene) {
            (OrbCentre::Spatial(point), Some(scene)) => {
                let off = super::displacement::live_offset(here, at);
                let pose = super::displacement::active_pose(here, at);
                let reach = scene.distance_if_near_radial_body_posed(point, b, off, pose, area.radius_m);
                (reach, Some((off, pose)))
            }
            _ => (centre.reach(params, b, pos), None),
        };
        let falloff = area.falloff_at(reach);
        if falloff <= 0.0 {
            continue;
        }
        let body_ctx = match (centre, base_scene, off_pose) {
            (OrbCentre::Spatial(point), Some(scene), Some((off, pose))) => {
                let (radial_head, radial_weakpoint, radial_non_head) =
                    radial_part_flags_posed(scene, params, point, b, off, pose);
                FieldCtx {
                    radial_head,
                    radial_weakpoint,
                    radial_non_head,
                    ..live_ctx
                }
            }
            _ => live_ctx,
        };
        let outcome = field_tick_seeded(
            w,
            seat,
            area,
            falloff,
            at,
            &body_ctx,
            here,
            b,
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
            None,
        );
        if outcome.killed {
            bodies[b].debuffs.on_death(
                at,
                seat,
                if b == 0 { params.acid_shells } else { None },
                spec.params,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn detonate_mutalist_orb(
    orb: LiveMutalistOrb,
    at: f64,
    seat: Seat,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    settle_area_radial(
        seat,
        w,
        &orb.parts.expiry,
        orb.at,
        orb.compression,
        at,
        ctx,
        bar,
        enervate,
        gal,
        arc,
        params,
        active,
        r,
        rec,
        d,
        bodies,
        crate::record::Origin::Orb,
    );
    if let Some((share, radius_m)) = orb.bursting_mass {
        if orb.accumulated_damage.total() > 0.0 && share > 0.0 {
            let bm_rad = crate::build::loadout::ResolvedRadial {
                unattached_radius_m: None,
                co_from_direct_hit: false,
                co_direct_target_only: false,
                delay_max_seconds: None,
                falloff_exponent: None,
                critical_inputs: None,
                delay_seconds: 0.0,
                blast_kind: crate::model::BlastKind::Contact,
                damage: orb.accumulated_damage.scale(share),
                modified_base: orb.accumulated_mb * share,
                crit_chance: 0.0,
                crit_damage: 1.0,
                base_crit_chance: 0.0,
                base_crit_damage: 1.0,
                status_chance: 0.0,
                base_status_chance: 0.0,
                radius_m,
                falloff_start_m: 0.0,
                falloff_reduction: 0.0,
                forced_procs: crate::rules::damage::ForcedProcs::default(),
                takes_condition_overload: false,
                takes_multishot: false,
                on_direct_hit: true,
                co_base: crate::model::CoBase::whole_for(crate::model::CoStage::Radial),
                extra_hit_reads_shift: 0.0,
                combo_scales: false,
                fixed_damage: false,
            };
            settle_area_radial(
                seat,
                w,
                &bm_rad,
                orb.at,
                false,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Orb,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn tick_interactive_orbs(
    until: f64,
    seat: Seat,
    bespoke: &mut BespokeState,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    if bespoke.simulor_orbs.is_empty()
        && bespoke.mutalist_orbs.is_empty()
        && bespoke.live_cubes.is_empty()
        && bespoke.live_mines.iter().all(|m| !m.expires.is_finite())
        && bespoke.heat_patches.is_empty()
    {
        return;
    }
    loop {
        let mut next_event = f64::INFINITY;
        for m in &bespoke.live_mines {
            next_event = next_event.min(m.next_pull.min(m.expires));
        }
        for p in &bespoke.heat_patches {
            next_event = next_event.min(p.next);
        }

        for o in &bespoke.simulor_orbs {
            if o.vortex_active && o.next_vortex_tick < o.expires_at - 1e-9 {
                next_event = next_event.min(o.next_vortex_tick);
            }
            next_event = next_event.min(o.expires_at);
        }
        for o in &bespoke.mutalist_orbs {
            if o.next_contact_tick < o.expires_at - 1e-9 {
                next_event = next_event.min(o.next_contact_tick);
            }
            next_event = next_event.min(o.expires_at);
        }
        for c in &bespoke.live_cubes {
            next_event = next_event.min(c.expires_at);
        }
        if next_event > until + 1e-9 || next_event >= params.duration_seconds {
            break;
        }
        let mut progressed = false;
        let mut mine_index = 0;
        while mine_index < bespoke.live_mines.len() {
            let m = bespoke.live_mines[mine_index];
            if m.expires <= next_event + 1e-9 {
                bespoke.live_mines.remove(mine_index);
                ground_grenades::start_patch(m.payload, m.at, next_event, &mut bespoke.heat_patches, bodies.len());
                settle_area_radial(
                    seat,
                    w,
                    &m.part,
                    m.at,
                    m.compression,
                    next_event,
                    ctx,
                    bar,
                    enervate,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                    crate::record::Origin::Own,
                );
                progressed = true;
            } else {
                if m.next_pull <= next_event + 1e-9 {
                    ground_grenades::pull(m.payload, m.at, next_event, params, bodies);
                    bespoke.live_mines[mine_index].next_pull += 0.25;
                    progressed = true;
                }
                mine_index += 1;
            }
        }
        if ground_grenades::patches(
            &mut bespoke.heat_patches,
            next_event,
            params,
            active,
            seat,
            gal,
            arc,
            r,
            rec,
            d,
            bodies,
        ) {
            progressed = true;
        }
        let mut i = 0;
        while i < bespoke.simulor_orbs.len() {
            if bespoke.simulor_orbs[i].vortex_active
                && bespoke.simulor_orbs[i].next_vortex_tick <= next_event + 1e-9
                && bespoke.simulor_orbs[i].next_vortex_tick < bespoke.simulor_orbs[i].expires_at - 1e-9
            {
                let orb = bespoke.simulor_orbs[i];
                let interval = orb.parts.spec.vortex_interval_seconds.max(1e-3);
                bespoke.simulor_orbs[i].next_vortex_tick += interval;
                if let (OrbCentre::Spatial(center), Some(scene)) = (orb.at, params.scene_3d.as_deref()) {
                    // LotusBlackHole::Pull (0x00b13490) uses SpacePullDescriptor linear attenuation.
                    let (accel, stop) = if orb.expires_silently { (1.5, 1.5) } else { (6.0, 0.5) };
                    for (b, foe) in bodies.iter_mut().enumerate() {
                        if foe.state.phase != Phase::Physical {
                            continue;
                        }
                        let live = scene.root(b).along(super::displacement::live_offset(foe, next_event), 1.0);
                        let gap = center.minus(live);
                        let distance = gap.length();
                        if distance > orb.parts.spec.vortex_radius_m || distance <= stop {
                            continue;
                        }
                        let horizontal = Vec3([gap.0[0], 0.0, gap.0[2]]);
                        let planar = horizontal.length();
                        if planar <= stop {
                            continue;
                        }
                        let atten = 1.0 / (1.0 + 0.05 * distance);
                        let step = (0.5 * accel * atten * interval * interval).min(planar - stop);
                        // attract moves horizontally at constant speed and stops 0.5 m short of its target.
                        let target = live.along(horizontal, (step + 0.5) / planar);
                        super::displacement::attract(foe, scene, b, target, step / interval, next_event);
                    }
                }
                settle_area_field_tick(
                    seat,
                    w,
                    &orb.parts.vortex,
                    orb.expires_silently,
                    orb.at,
                    next_event,
                    ctx,
                    bar,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                );
                progressed = true;
                i += 1;
            } else if bespoke.simulor_orbs[i].expires_at <= next_event + 1e-9 {
                let orb = bespoke.simulor_orbs.remove(i);
                if !orb.expires_silently {
                    let idx = (orb.stacks.clamp(1, 4) - 1) as usize;
                    settle_area_radial(
                        seat,
                        w,
                        &orb.parts.detonate[idx],
                        orb.at,
                        orb.compression,
                        next_event,
                        ctx,
                        bar,
                        enervate,
                        gal,
                        arc,
                        params,
                        active,
                        r,
                        rec,
                        d,
                        bodies,
                        crate::record::Origin::Orb,
                    );
                }
                progressed = true;
            } else {
                i += 1;
            }
        }
        let mut j = 0;
        while j < bespoke.mutalist_orbs.len() {
            if bespoke.mutalist_orbs[j].next_contact_tick <= next_event + 1e-9
                && bespoke.mutalist_orbs[j].next_contact_tick < bespoke.mutalist_orbs[j].expires_at - 1e-9
            {
                let orb = bespoke.mutalist_orbs[j];
                bespoke.mutalist_orbs[j].next_contact_tick += 1.0;
                settle_area_field_tick(
                    seat,
                    w,
                    &orb.parts.contact,
                    true,
                    orb.at,
                    next_event,
                    ctx,
                    bar,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                );
                progressed = true;
                j += 1;
            } else if bespoke.mutalist_orbs[j].expires_at <= next_event + 1e-9 {
                let orb = bespoke.mutalist_orbs.remove(j);
                detonate_mutalist_orb(
                    orb,
                    next_event,
                    seat,
                    w,
                    ctx,
                    bar,
                    enervate,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                );
                progressed = true;
            } else {
                j += 1;
            }
        }
        let mut k = 0;
        while k < bespoke.live_cubes.len() {
            if bespoke.live_cubes[k].expires_at <= next_event + 1e-9 {
                let cube = bespoke.live_cubes.remove(k);
                settle_area_radial(seat, w, &cube.expiry_blast, cube.at, cube.compression, next_event,
                    ctx, bar, enervate, gal, arc, params, active, r, rec, d, bodies, crate::record::Origin::Orb);
                progressed = true;
            } else {
                k += 1;
            }
        }
        if !progressed {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn land_simulor_shot(
    group: u32,
    n_pellets: u32,
    at: f64,
    orb_pos: OrbCentre,
    parts: &crate::build::loadout::ResolvedSimulorParts,
    seat: Seat,
    bespoke: &mut BespokeState,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    tick_interactive_orbs(
        at, seat, bespoke, w, ctx, bar, enervate, gal, arc, params, active, r, rec, d, bodies,
    );
    let compression = active.compression_multiplier != 1.0;
    if let Some((_, vortex_chance)) = active.spontaneous_singularity {
        for _ in 0..n_pellets {
            settle_area_radial(
                seat,
                w,
                &parts.spontaneous_impact,
                orb_pos,
                compression,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Orb,
            );
            if vortex_chance > 0.0 && d.extra.chance(vortex_chance) {
                bespoke.simulor_orbs.push(LiveSimulorOrb {
                    group,
                    stacks: parts.spec.max_stacks,
                    at: orb_pos,
                    expires_at: at + 5.0,
                    vortex_active: true,
                    next_vortex_tick: at + parts.spec.vortex_interval_seconds,
                    expires_silently: true,
                    compression,
                    parts: *parts,
                });
            }
        }
        return;
    }
    let spec = parts.spec;
    for _ in 0..n_pellets {
        // RMSB::OnProjectileSpawned (0x015d94f0) reserves the incoming slot before collision.
        let live_count = bespoke
            .simulor_orbs
            .iter()
            .filter(|o| !o.expires_silently)
            .count();
        if live_count >= spec.max_live_orbs as usize {
            if let Some(old_pos) = bespoke
                .simulor_orbs
                .iter()
                .position(|o| !o.expires_silently)
            {
                let old = bespoke.simulor_orbs.remove(old_pos);
                let det_idx = (old.stacks.clamp(1, 4) - 1) as usize;
                settle_area_radial(
                    seat,
                    w,
                    &old.parts.detonate[det_idx],
                    old.at,
                    old.compression,
                    at,
                    ctx,
                    bar,
                    enervate,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                    crate::record::Origin::Orb,
                );
            }
        }
        if let Some(idx) = bespoke
            .simulor_orbs
            .iter()
            .position(|o| {
                o.group != group
                    && !o.expires_silently
                    && o.stacks < spec.max_stacks
                    && o.at.within_distance(orb_pos, spec.merge_max_radius_m)
            })
        {
            bespoke.simulor_orbs[idx].stacks += 1;
            bespoke.simulor_orbs[idx].expires_at = at + spec.merged_life_seconds;
            let new_stacks = bespoke.simulor_orbs[idx].stacks;
            let pos = bespoke.simulor_orbs[idx].at;
            let merge_idx = (new_stacks.clamp(2, 4) - 2) as usize;
            settle_area_radial(
                seat,
                w,
                &parts.merge[merge_idx],
                pos,
                compression,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Orb,
            );
            if new_stacks >= spec.max_stacks && !bespoke.simulor_orbs[idx].vortex_active {
                bespoke.simulor_orbs[idx].vortex_active = true;
                bespoke.simulor_orbs[idx].next_vortex_tick = at + spec.vortex_interval_seconds;
            }
        } else {
            bespoke.simulor_orbs.push(LiveSimulorOrb {
                group,
                stacks: 1,
                at: orb_pos,
                expires_at: at + spec.unmerged_life_seconds,
                vortex_active: false,
                next_vortex_tick: f64::INFINITY,
                expires_silently: false,
                compression,
                parts: *parts,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn land_mutalist_orb_shot(
    n_pellets: u32,
    at: f64,
    orb_pos: OrbCentre,
    parts: &crate::build::loadout::ResolvedMutalistParts,
    seat: Seat,
    bespoke: &mut BespokeState,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    tick_interactive_orbs(
        at, seat, bespoke, w, ctx, bar, enervate, gal, arc, params, active, r, rec, d, bodies,
    );
    let compression = active.compression_multiplier != 1.0;
    let spec = parts.spec;
    for _ in 0..n_pellets {
        if let Some(idx) = bespoke
            .mutalist_orbs
            .iter()
            .position(|o| o.stacks < spec.max_stacks && o.at.within_merge_range(orb_pos))
        {
            bespoke.mutalist_orbs[idx].stacks += 1;
            bespoke.mutalist_orbs[idx].expires_at = at + spec.life_seconds;
            let pos = bespoke.mutalist_orbs[idx].at;
            settle_area_radial(
                seat,
                w,
                &parts.merge,
                pos,
                compression,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Orb,
            );
        } else {
            bespoke.mutalist_orbs.push(LiveMutalistOrb {
                stacks: 1,
                at: orb_pos,
                expires_at: at + spec.life_seconds,
                next_contact_tick: at,
                accumulated_damage: DamageVector::new(),
                accumulated_mb: 0.0,
                compression,
                bursting_mass: active.bursting_mass,
                parts: *parts,
            });
        }
    }
    tick_interactive_orbs(
        at, seat, bespoke, w, ctx, bar, enervate, gal, arc, params, active, r, rec, d, bodies,
    );
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn apply_mutalist_passthrough(
    t: f64,
    n_pellets: u32,
    bespoke: &mut BespokeState,
    direct_pre_snap: &mut DamageVector,
    qvec: &mut DamageVector,
    modded_base: &mut f64,
    flat_crit: &mut f64,
    passthrough_crit_damage_multiplier: &mut f64,
) {
    let mut active_count = 0u32;
    let mut elec_mult = 0.0f64;
    for orb in &bespoke.mutalist_orbs {
        if orb.expires_at > t + 1e-9 {
            active_count += 1;
            elec_mult += 1.0 + 2.0 * f64::from(orb.stacks.saturating_sub(1));
        }
    }
    if active_count == 0 {
        return;
    }
    let atten = 0.66_f64.powi_portable(active_count as i32);
    *direct_pre_snap = direct_pre_snap.scale(atten);
    *modded_base *= atten;
    let elec_add = *modded_base * elec_mult;
    direct_pre_snap.add(DamageType::Electricity, elec_add);
    *qvec = direct_pre_snap.quantized_against(*modded_base);
    *flat_crit += 0.25 * f64::from(active_count);
    *passthrough_crit_damage_multiplier = 1.25;

    let pellets = f64::from(n_pellets.max(1));
    let share = 1.0 / f64::from(active_count);
    let passed_vec = qvec.scale(pellets * share);
    let passed_mb = *modded_base * pellets * share;
    for orb in &mut bespoke.mutalist_orbs {
        if orb.expires_at > t + 1e-9 && orb.bursting_mass.is_some() {
            for (ty, v) in passed_vec.iter_nonzero() {
                orb.accumulated_damage.add(ty, v);
            }
            orb.accumulated_mb += passed_mb;
        }
    }
}

#[wfsim_gas_macro::metered]
impl PlantedMine {
    pub(super) fn attach(&mut self, scene: &crate::scene::Scene, hit: &crate::scene::Impact, body: &Body, at: f64) {
        let origin = scene.body_part_origin_posed(hit.body, hit.part,
            displacement::live_offset(body, at), displacement::active_pose(body, at));
        self.attachment = Some((hit.body, body.state.generation, hit.part, hit.point.minus(origin)));
    }

    pub(super) fn center(&self, params: &FightParams, bodies: &[Body], at: f64) -> OrbCentre {
        let (Some((b, generation, part, delta)), Some(scene)) = (self.attachment, &params.scene_3d) else {
            return self.at;
        };
        let body = &bodies[b];
        if body.state.generation != generation || body.state.phase != Phase::Physical { return self.at; }
        let origin = scene.body_part_origin_posed(b, part,
            displacement::live_offset(body, at), displacement::active_pose(body, at));
        OrbCentre::Spatial(origin.along(delta, 1.))
    }

    pub(super) fn new(
        mut part: crate::build::loadout::ResolvedRadial,
        at: OrbCentre,
        compression: bool,
        when: f64,
        fuse: Option<(f64, bool)>,
        payload: Option<crate::model::GrenadePayload>,
    ) -> Self {
        let tether = matches!(payload, Some(crate::model::GrenadePayload::Tether { .. }));
        if tether && fuse.is_some_and(|(_, air)| air) {
            part.damage = part.damage.scale(1.2);
            part.modified_base *= 1.2;
        }
        Self {
            part,
            at,
            compression,
            payload,
            attachment: None,
            next_pull: if tether { when } else { f64::INFINITY },
            expires: fuse.map_or(f64::INFINITY, |(delay, _)| when + delay),
        }
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn plant_mines(n_pellets: u32, cap: u32, mine: PlantedMine, bespoke: &mut BespokeState) {
    for _ in 0..n_pellets {
        if bespoke.live_mines.len() >= cap.max(1) as usize {
            bespoke.live_mines.remove(0);
        }
        bespoke.live_mines.push(mine);
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spawn_quanta_cubes(
    n_pellets: u32,
    t: f64,
    sc: crate::model::ShootableCubeSpec,
    base_rad: crate::build::loadout::ResolvedRadial,
    compression_keeps: f64,
    at: OrbCentre,
    compression: bool,
    bespoke: &mut BespokeState,
) {
    let uncompressed_r = base_rad.radius_m / compression_keeps.max(1e-6);
    let radius_lost = uncompressed_r * (1.0 - compression_keeps);
    let mut shot_blast = base_rad;
    shot_blast.damage = base_rad.damage.scale(sc.damage_multiplier);
    shot_blast.modified_base = base_rad.modified_base * sc.damage_multiplier;
    shot_blast.radius_m = (uncompressed_r * sc.radius_multiplier - radius_lost).max(0.1);
    shot_blast.falloff_reduction = 0.0;
    for _ in 0..n_pellets {
        bespoke.live_cubes.push(LiveQuantaCube {
            shot_blast,
            expiry_blast: base_rad,
            at,
            expires_at: t + sc.life_seconds,
            compression,
        });
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn detonate_quanta_cubes(
    at: f64,
    seat: Seat,
    bespoke: &mut BespokeState,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    if bespoke.live_cubes.is_empty() {
        return;
    }
    let cubes: Vec<LiveQuantaCube> = bespoke.live_cubes.drain(..).collect();
    for cube in cubes {
        if cube.expires_at > at - 1e-9 {
            settle_area_radial(
                seat,
                w,
                &cube.shot_blast,
                cube.at,
                cube.compression,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Orb,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn detonate_manual_alt_fire(
    at: f64,
    seat: Seat,
    bespoke: &mut BespokeState,
    w: &mut CardWindows,
    ctx: &FieldCtx,
    bar: &mut BuffBar,
    enervate: &mut Option<SecondaryEnervate>,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) -> bool {
    let mut fired = false;
    if !bespoke.live_mines.is_empty() {
        let mines: Vec<PlantedMine> = bespoke.live_mines.drain(..).collect();
        for mut mine in mines {
            mine.at = mine.center(params, bodies, at);
            if let (OrbCentre::Spatial(point), Some(scene), Some(impulse)) =
                (mine.at, &params.scene_3d, active.radial_impulse)
            {
                displacement::eval_player_self_stagger_parts(arc, bespoke, d, active,
                    scene.player_origin(), point, mine.part.radius_m, &impulse.self_tiers, at);
            }
            ground_grenades::start_patch(mine.payload, mine.at, at, &mut bespoke.heat_patches, bodies.len());
            settle_area_radial(
                seat,
                w,
                &mine.part,
                mine.at,
                mine.compression,
                at,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
                crate::record::Origin::Own,
            );
            fired = true;
        }
    }
    if !bespoke.simulor_orbs.is_empty() {
        let mut kept = Vec::new();
        for orb in bespoke.simulor_orbs.drain(..) {
            if orb.expires_silently {
                kept.push(orb);
            } else {
                let idx = (orb.stacks.clamp(1, 4) - 1) as usize;
                settle_area_radial(
                    seat,
                    w,
                    &orb.parts.detonate[idx],
                    orb.at,
                    orb.compression,
                    at,
                    ctx,
                    bar,
                    enervate,
                    gal,
                    arc,
                    params,
                    active,
                    r,
                    rec,
                    d,
                    bodies,
                    crate::record::Origin::Orb,
                );
                fired = true;
            }
        }
        bespoke.simulor_orbs = kept;
    }
    if !bespoke.mutalist_orbs.is_empty() {
        let orbs: Vec<LiveMutalistOrb> = bespoke.mutalist_orbs.drain(..).collect();
        for orb in orbs {
            detonate_mutalist_orb(
                orb,
                at,
                seat,
                w,
                ctx,
                bar,
                enervate,
                gal,
                arc,
                params,
                active,
                r,
                rec,
                d,
                bodies,
            );
            fired = true;
        }
    }
    fired
}
