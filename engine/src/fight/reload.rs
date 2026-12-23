use super::*;
use crate::rules::math::Portable;

/// Battery delay scales with reload speed while `capacity / regen_per_second` stays constant.
#[wfsim_gas_macro::metered]
pub(super) fn live_reload_time_for_capacity(
    form: &FightParams,
    outer: &FightParams,
    arc: &mut ArcRuntime,
    live_rs: f64,
    t: f64,
    from_empty: bool,
    capacity: f64,
) -> f64 {
    let add = outer.arcane.reload_bonus
        + arc.total(&outer.arcane.buffs, ArcGrant::ReloadSpeed, t)
        + live_rs;
    if let Some(b) = form.battery {
        let bucket = form.reload_bonus + if from_empty { form.reload_from_empty_speed } else { 0.0 };
        let divisor = crate::rules::sim::reload_divisor(1.0 + bucket + add);
        let delay = if from_empty { b.delay_empty_seconds } else { b.delay_partial_seconds };
        let scaled_delay = delay / divisor;
        let refill = capacity / b.regen_per_second.max(1e-9);
        return match b.empty_animation_seconds.filter(|_| from_empty) {
            Some(anim) => (anim / divisor).max(scaled_delay + refill),
            None => scaled_delay + refill,
        };
    }
    if let Some(cc_spec) = form.bespoke.as_deref().and_then(|b| b.clip_charge) {
        let bucket = form.reload_bonus + if from_empty { form.reload_from_empty_speed } else { 0.0 };
        let divisor = crate::rules::sim::reload_divisor(1.0 + bucket + add);
        let scaled_delay = cc_spec.empty_delay_seconds / divisor;
        let refill = form.clip_charge_modded_magazine / cc_spec.regen_per_second.max(1e-9);
        return scaled_delay + refill;
    }
    let (secs, bucket) = match form.reload_from_empty_speed {
        innate if from_empty && innate != 0.0 => {
            let b = form.reload_bonus;
            (reload_span(form.reload_seconds, b, innate), b + innate)
        }
        _ => (form.reload_seconds, form.reload_bonus),
    };
    reload_span(secs, bucket, add)
}

/// Rescale a time already divided by `(1 + bucket)` so it also carries a
/// LIVE addition to the same bucket — the transmute animations, which the
/// wiki ties to reload speed.
#[wfsim_gas_macro::metered]
pub(super) fn rescale_reload(secs: f64, bucket: f64, live: f64) -> f64 {
    if live == 0.0 { return secs; }
    secs * crate::rules::sim::time_divisor(1.0 + bucket)
        / crate::rules::sim::time_divisor(1.0 + bucket + live)
}

/// A RELOAD IS PAID FOR WHILE IT RUNS, not priced when it starts.
///
/// The arithmetic is a work integral, which is what makes a reload-speed total
/// mean anything: a reload is `secs x (1 + bucket)` seconds of WORK and a total
/// of `add` retires it at `1 + bucket + add` per second.
///
/// NO LAPSING WINDOW. Ready Retaliation changes only when a reload or a
/// transform ENDS, so it is up for a whole reload or not at all — nothing lapses
/// mid-reload and there is no partial-rate branch. If a lapsing reload buff
/// ever exists, this is where it goes.
///
/// `secs` arrives ALREADY divided by `(1 + bucket)` — it is the modded reload —
/// so multiplying it back out is what recovers the work, and a weapon with no
/// live bonus at all falls straight through to `secs`.
#[wfsim_gas_macro::metered]
pub(super) fn reload_span(secs: f64, bucket: f64, add: f64) -> f64 {
    if add == 0.0 {
        return secs;
    }
    secs * crate::rules::sim::reload_divisor(1.0 + bucket)
        / crate::rules::sim::reload_divisor(1.0 + bucket + add)
}

/// EVERY LIVE ADDITION TO THE RELOAD-SPEED BUCKET, in one place.
///
/// `owner` is the form the perks belong to — the base half of a cycle, whose
/// evolutions are on it — while `params` carries the buff bar. They differ, and
/// reading the wrong one is not a small mistake: Ready Retaliation is dropped
/// on a charge-backed form, so taking it off the outer params gave every
/// transform animation a bonus of exactly nothing on the only weapon that has
/// the perk.
///
/// READY RETALIATION IS A BUFF THAT IS UP OR DOWN, with no duration and no
/// condition of its own. So it is summed here, where the
/// total is asked for, and NOT tested at each of the four places that ask —
/// the events that REMOVE it are the only place it is reasoned about. Four
/// copies of one `if` is how three of them come to
/// disagree with the fourth.
#[wfsim_gas_macro::metered]
pub(super) fn live_reload_speed(
    params: &FightParams,
    owner: &FightParams,
    rs_armed: bool,
    stacks: &mut [LiveStacks],
    t: f64,
) -> f64 {
    let ready = if rs_armed { owner.rs_on_reload } else { 0.0 };
    ready +
        params
            .stacking_buffs
            .iter()
            .enumerate()
            .filter(|(_, b)| b.grant == crate::model::BuffGrant::ReloadSpeed)
            .map(|(i, b)| b.per_stack * stacks[i].current(t, b.duration) as f64)
            .sum::<f64>()
}

/// Instant reload-start Cold pulse, queued with the other timed effects.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReloadCold {
    pub(super) owner: Seat,
    pub(super) at: f64,
    pub(super) center: crate::rules::space::Vec2,
    pub(super) rounds: u32,
    pub(super) radius_m: f64,
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn schedule_reload_effects(
    form: &FightParams,
    ammo: &mut Ammo,
    loaded: f64,
    capacity: f64,
    at: f64,
    seconds: f64,
    from_empty: bool,
) {
    if let Some(g) = &form.reload_grenade {
        let share = if from_empty { g.from_empty_release_share } else { g.partial_release_share };
        ammo.grenade_thrown_at = Some((at + seconds * share, from_empty));
    }
    if let Some(radius) = form.reload_cold_radius_per_round_m {
        let rounds = reload_draw(capacity, loaded).max(0.0) as u32;
        ammo.reload_cold = Some(ReloadCold {
            owner: Seat::WIELDER,
            at,
            center: form.player_at,
            rounds,
            radius_m: f64::from(rounds) * radius,
        });
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn enqueue_reload_effects(ammo: &mut Ammo, owner: Seat, entities: &mut Vec<Entity>) {
    if let Some((at, from_empty)) = ammo.grenade_thrown_at.take() {
        entities.push(Entity::Volley(Volley { owner, at, from_empty }));
    }
    if let Some(wave) = ammo.reload_cold.take() {
        entities.push(Entity::ReloadCold(ReloadCold { owner, ..wave }));
    }
}

/// Aksondol wiki: no hit, no lingering field, no Frostbite or Empowered trigger.
/// This arena has no occluders; every body in reach has line of sight.
#[wfsim_gas_macro::metered]
pub(super) fn reload_cold_wave(
    wave: ReloadCold,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let active = match &turn.params.cycle {
        Some(cy) if turn.active.reload_cold_radius_per_round_m.is_none() => &cy.base_form,
        _ => turn.active,
    };
    if turn.params.status_duration_multiplier <= 0.0 { return; }
    for (i, here) in bodies.iter_mut().enumerate() {
        let Some(spec) = turn.params.body(i) else { continue };
        if wave.rounds == 0 || !crate::rules::space::caught_by_blast(spec.at.distance(wave.center), wave.radius_m) {
            continue;
        }
        process_ticks(turn.w, here, turn.gal, turn.arc, wave.at + 1e-9,
            turn.params, active, r, rec, &mut turn.d.status, spec.params, i);
        if !matches!(here.state.phase, Phase::Physical)
            || spec.params.status_immunities.contains(&DamageType::Cold)
        {
            continue;
        }
        here.debuffs.prune(wave.at, turn.params.status_duration_multiplier);
        let mut bonus = None;
        for _ in 0..wave.rounds {
            let applied = here.debuffs.apply_cold_to_target(&mut here.state, spec.params, wave.at, turn.params.status_duration_multiplier);
            r.procs += u32::from(applied);
            let mut payload = if applied { vec![DamageType::Cold] } else { Vec::new() };
            turn.arc.encumber(turn.params, wave.at, spec.params, &mut payload);
            if payload.len() > usize::from(applied) { bonus = payload.last().copied(); }
        }
        if let Some(proc) = bonus.filter(|p| !spec.params.status_immunities.contains(p)) {
            let mit = here.debuffs.mitigation(wave.at, turn.params.status_duration_multiplier,
                active.armor_strip_per_puncture, turn.params.squad.enemy_armor_multiplier);
            let scale = weapon_status_scale(turn, active, wave.at);
            settle_procs(&[proc], wave.owner, wave.at, i, scale , &mut here.debuffs, turn.gal, turn.arc, &mut here.state, turn.params,
                active, &mit, r, rec, &mut turn.d.status, spec.params, DEPTH_PROC);
        }
    }
}

/// An ordinary weapon status has the weapon's own base and live damage buffs.
#[wfsim_gas_macro::metered]
pub(super) fn weapon_status_scale(turn: &mut Turn, active: &FightParams, at: f64) -> InstanceScale {
    let (reload, eximus) = turn.w.base_damage_additions(active, at);
    let add = live_base_damage_additions(turn.params, active, turn.arc, turn.buff_stacks,
        reload + eximus, at, false);
    let base = active.dot_modified_base.unwrap_or_else(|| active.damage.total());
    let mb_live = base * (1.0 + active.base_damage_bonus + add) / (1.0 + active.base_damage_bonus);
    let status_damage_live = buff_total(active, crate::model::BuffGrant::StatusDamage, turn.buff_stacks, at);
    InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None, mb_live, crit_multiplier: 1.0, part_factor: 1.0, landing: ProcLanding::default(),
        attrition: 1.0, xh_bracket: active.extra_hit_bracket(at, turn.w), status_damage_live }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ColdTrailTick {
    pub(super) owner: Seat,
    pub(super) body: usize,
    pub(super) at: f64,
    pub(super) left: u32,
    pub(super) interval_seconds: f64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MiteTick {
    pub(super) owner: Seat,
    pub(super) body: usize,
    pub(super) generation: u32,
    pub(super) at: f64,
    pub(super) remaining: u32,
}

#[wfsim_gas_macro::metered]
pub(super) fn mite_tick(
    tick: MiteTick,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let active = turn.params;
    let Some(spec) = active.body(tick.body) else { return };
    let here = &mut bodies[tick.body];
    let mit = here.debuffs.mitigation(
        tick.at,
        active.status_duration_multiplier,
        active.armor_strip_per_puncture,
        active.squad.enemy_armor_multiplier,
    );
    let mut procs = vec![DamageType::Impact, DamageType::Magnetic];
    procs.retain(|p| !spec.params.status_immunities.contains(p));
    let mut scale = weapon_status_scale(turn, active, tick.at);
    scale.mb_live = 0.;
    settle_procs(
        &procs,
        tick.owner,
        tick.at,
        tick.body,
        scale,
        &mut here.debuffs,
        turn.gal,
        turn.arc,
        &mut here.state,
        turn.params,
        active,
        &mit,
        r,
        rec,
        &mut turn.d.status,
        spec.params,
        DEPTH_PROC,
    );
}

/// Static bodies enter the trail when the projectile passes them.
#[wfsim_gas_macro::metered]
pub(super) fn lay_cold_trail(owner: Seat, active: &FightParams, at: f64, entities: &mut Vec<Entity>) {
    let Some(trail) = active.cold_trail else { return };
    assert!(trail.tick_interval_seconds > 0.0);
    let ticks = (trail.duration_seconds / trail.tick_interval_seconds).floor() as u32;
    if ticks == 0 { return; }
    for body in active.struck_bodies() {
        let Some(spec) = active.body(body) else { continue };
        let flight = active.flight_seconds((active.range_to(spec.at) - crate::rules::space::BODY_RADIUS_M).max(0.0));
        entities.push(Entity::ColdTrail(ColdTrailTick { owner, body,
            at: at + flight + trail.tick_interval_seconds, left: ticks,
            interval_seconds: trail.tick_interval_seconds }));
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn cold_trail_tick(tick: ColdTrailTick, turn: &mut Turn, r: &mut RunResult,
    rec: &mut crate::record::Record, bodies: &mut [Body]) {
    let active = turn.params;
    let Some(spec) = turn.params.body(tick.body) else { return };
    let Some(here) = bodies.get_mut(tick.body) else { return };
    process_ticks(turn.w, here, turn.gal, turn.arc, tick.at + 1e-9, turn.params, active,
        r, rec, &mut turn.d.status, spec.params, tick.body);
    if !matches!(here.state.phase, Phase::Physical) || spec.params.status_immunities.contains(&DamageType::Cold) { return; }
    let mit = here.debuffs.mitigation(tick.at, turn.params.status_duration_multiplier,
        active.armor_strip_per_puncture, turn.params.squad.enemy_armor_multiplier);
    let mut procs = vec![DamageType::Cold];
    turn.arc.encumber(turn.params, tick.at, spec.params, &mut procs);
    procs.retain(|p| !spec.params.status_immunities.contains(p));
    let scale = weapon_status_scale(turn, active, tick.at);
    settle_procs(&procs, tick.owner, tick.at, tick.body, scale, &mut here.debuffs, turn.gal, turn.arc,
        &mut here.state, turn.params, active, &mit, r, rec, &mut turn.d.status, spec.params, DEPTH_PROC);
}

/// Each released trail has its own entry and interval clock. The floor strip
/// coalesces overlapping patches from the same arrow over a static recipient.
#[wfsim_gas_macro::metered]
pub(super) fn lay_spatial_cold_trail(owner: Seat, active: &FightParams, scene: &crate::scene::Scene,
    flight: &crate::scene::Flight, fired: f64, copies: u32, entities: &mut Vec<Entity>) {
    let Some(trail) = active.cold_trail else { return };
    let speed = active.projectile_speed_mps.unwrap_or(0.);
    let horizontal = flight.direction.0[0].hypot_portable(flight.direction.0[2]);
    if horizontal <= 1e-6 || speed <= 0.0 { return; }
    let timed_reach = active.ballistics.filter(|b| b.max_life_seconds > 0.0)
        .map_or(scene.input().maximum_flight_seconds, |b| f64::from(b.max_life_seconds)) * speed;
    let reach = flight.stopped_at.map_or(active.range_m.min(timed_reach), |p| p.minus(flight.muzzle).length());
    let floor = scene.player_origin().0[1];
    let ticks = (trail.duration_seconds / trail.tick_interval_seconds).floor() as u32;
    for body in 0..scene.body_count() {
        let foot = scene.root(body);
        if foot.0[1] > floor + trail.height_m || foot.0[1] < floor - trail.height_m { continue; }
        let offset = foot.minus(flight.muzzle);
        let along = (offset.0[0] * flight.direction.0[0] + offset.0[2] * flight.direction.0[2])
            / (horizontal * horizontal);
        let point = flight.muzzle.along(flight.direction, along.clamp(0.0, reach));
        if point.0[1] - floor > trail.ground_probe_m || point.0[1] < floor { continue; }
        if (foot.0[0] - point.0[0]).hypot_portable(foot.0[2] - point.0[2]) > trail.half_width_m { continue; }
        for _ in 0..copies {
            entities.push(Entity::ColdTrail(ColdTrailTick { owner, body,
                at: fired + along.clamp(0.0, reach) / speed, left: ticks, interval_seconds: trail.tick_interval_seconds }));
        }
    }
}

/// Settle returning-blade or embedded-dart damage triggered on reload completion.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn settle_reload_return(
    owner: Seat,
    params: &FightParams,
    at: f64,
    rounds: u32,
    windows: &mut CardWindows,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    bespoke: &mut BespokeState,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
) {
    let Some(rr) = params.reload_return else { return };
    if rounds == 0 || bodies.is_empty() {
        return;
    }
    process_ticks(
        windows,
        &mut bodies[0],
        gal,
        arc,
        at + 1e-9,
        params,
        params,
        r,
        rec,
        &mut d.status,
        &params.foe,
        0,
    );
    match rr {
        crate::build::loadout::ResolvedReloadReturn::ReturningBlades {
            forced_crit_chance,
            buff_hits_required,
            buff_duration_seconds,
            ..
        } => {
            let mb = params.dot_modified_base.unwrap_or_else(|| params.damage.total());
            let qvec = params.damage.quantized_against(mb);
            let qtotal = qvec.total();
            let shares = TypeShares::of(&qvec);
            let mut forced_buf = [DamageType::Impact; DamageType::ALL.len()];
            let mut forced_n = 0usize;
            for &ft in &params.forced_procs {
                if !forced_buf[..forced_n].contains(&ft) {
                    forced_buf[forced_n] = ft;
                    forced_n += 1;
                }
            }
            let forced = &forced_buf[..forced_n];
            let faction = params.faction_at_time(at);
            let mut landed = 0u32;
            for _ in 0..rounds {
                if bodies[0].state.phase != Phase::Physical || bodies[0].state.health <= 0.0 {
                    break;
                }
                landed += 1;
                let tier = upgrade_crit_tier(
                    roll_crit_tier(forced_crit_chance, &mut d.spine),
                    params.crit_tier_upgrade_chance,
                    &mut d.spine,
                );
                let crit_mult = crate::rules::critical::factor(tier, params.crit_multiplier as f32) as f64;
                let raw = (crate::rules::critical::apply_factor(qtotal as f32, crit_mult as f32) as f64)
                    * faction
                    * params.arcane.final_multiplier;
                let mit = bodies[0].debuffs.amps(
                    at,
                    params.status_duration_multiplier,
                    params.armor_strip_per_puncture,
                    params.squad.enemy_armor_multiplier,
                );
                let col = bodies[0].state.incoming_column(&params.foe);
                let settled = bodies[0].state.apply(
                    raw,
                    shares,
                    false,
                    at,
                    &params.foe,
                    false,
                    &mit,
                    WeaponDamageRules { owner, ..params.weapon_damage_rules() },
                    None,
                );
                r.pellets += 1;
                r.crits += u32::from(tier >= 1);
                r.big_crits += u32::from(tier >= 2);
                r.crit_tier_sum += tier;
                r.sources.direct += settled.effective;
                add_by_type(&mut r.sources.direct_by_type, shares, settled.effective, &col);
                r.note_kills(settled.killed as u32, at, params.drop_is_in_reach(bodies[0].state.at));
                if settled.killed {
                    gal.bump_on_kill(params, at);
                    arc.body_kill(owner, params, params, at, 0, bodies[0].state.at, &bodies[0].debuffs);
                    bodies[0].debuffs.on_death(at, owner, params.acid_shells, &params.foe);
                } else {
                    let received_sc = bodies[0].debuffs.received_proc_chance(params.status_chance, at);
                    let procs = crate::rules::status::procs_for_hit(
                        forced,
                        received_sc,
                        &qvec,
                        bodies[0].state.proc_handlers,
                        &mut d.status,
                    );
                    let scale = InstanceScale { extra_proc_seconds: 0.0,
                        native_source: None,
                        native_part: None,
                        mb_live: mb,
                        crit_multiplier: crit_mult,
                        part_factor: 1.0,
                        landing: ProcLanding::default(),
                        attrition: 1.0,
                        xh_bracket: 1.0,
                        status_damage_live: 0.0,
                    };
                    settle_procs(
                        &procs,
                        owner,
                        at,
                        0,
                        scale,
                        &mut bodies[0].debuffs,
                        gal,
                        arc,
                        &mut bodies[0].state,
                        params,
                        params,
                        &mit,
                        r,
                        rec,
                        &mut d.status,
                        &params.foe,
                        DEPTH_PROC,
                    );
                }
            }
            if landed >= buff_hits_required {
                bespoke.cantare_reload_until = at + buff_duration_seconds;
            }
        }
        crate::build::loadout::ResolvedReloadReturn::EmbeddedBlast { max_embedded, explosion } => {
            let count = rounds.min(max_embedded);
            let qvec = explosion.damage.quantized_against(explosion.modified_base);
            let qtotal = qvec.total();
            let shares = TypeShares::of(&qvec);
            let mut forced_buf = [DamageType::Impact; DamageType::ALL.len()];
            let forced_n = explosion.forced_procs.fill(&mut forced_buf);
            let forced = &forced_buf[..forced_n];
            let epicentre = params.target_at;
            for _ in 0..count {
                let tier = upgrade_crit_tier(
                    roll_crit_tier(explosion.crit_chance, &mut d.spine),
                    params.crit_tier_upgrade_chance,
                    &mut d.spine,
                );
                let crit_mult = crate::rules::critical::factor(tier, explosion.crit_damage as f32) as f64;
                let base_hit = crate::rules::critical::apply_factor(qtotal as f32, crit_mult as f32) as f64
                    * params.arcane.final_multiplier;
                for (bi, body) in bodies.iter_mut().enumerate() {
                    let Some(spec) = params.body(bi) else { continue };
                    if body.state.phase != Phase::Physical || body.state.health <= 0.0 {
                        continue;
                    }
                    let falloff = if bi == 0 {
                        1.0
                    } else {
                        let dist = spec.at.distance(epicentre);
                        if !crate::rules::space::caught_by_blast(dist, explosion.radius_m) {
                            continue;
                        }
                        explosion.falloff_at(crate::rules::space::blast_reach(dist))
                    };
                    if falloff <= 0.0 {
                        continue;
                    }
                    let faction = params.faction_at_time_for(at, spec.params);
                    let raw = base_hit * faction * falloff;
                    let mit = body.debuffs.amps(
                        at,
                        params.status_duration_multiplier,
                        params.armor_strip_per_puncture,
                        params.squad.enemy_armor_multiplier,
                    );
                    let col = body.state.incoming_column(spec.params);
                    let settled = body.state.apply(
                        raw,
                        shares,
                        false,
                        at,
                        spec.params,
                        false,
                        &mit,
                        WeaponDamageRules { owner, ..params.weapon_damage_rules() },
                        None,
                    );
                    r.sources.radial += settled.effective;
                    add_by_type(&mut r.sources.radial_by_type, shares, settled.effective, &col);
                    r.note_kills(settled.killed as u32, at, params.drop_is_in_reach(body.state.at));
                    if settled.killed {
                        gal.bump_on_kill(params, at);
                        arc.body_kill(owner, params, params, at, bi, body.state.at, &body.debuffs);
                        body.debuffs.on_death(at, owner, if bi == 0 { params.acid_shells } else { None }, spec.params);
                    } else {
                        let received_sc = body.debuffs.received_proc_chance(explosion.status_chance, at);
                        let procs = crate::rules::status::procs_for_hit(
                            forced,
                            received_sc,
                            &qvec,
                            body.state.proc_handlers,
                            &mut d.status,
                        );
                        let scale = InstanceScale { extra_proc_seconds: 0.0,
                            native_source: None,
                            native_part: None,
                            mb_live: explosion.modified_base * falloff,
                            crit_multiplier: crit_mult,
                            part_factor: 1.0,
                            landing: ProcLanding::default(),
                            attrition: 1.0,
                            xh_bracket: 1.0,
                            status_damage_live: 0.0,
                        };
                        settle_procs(
                            &procs,
                            owner,
                            at,
                            bi,
                            scale,
                            &mut body.debuffs,
                            gal,
                            arc,
                            &mut body.state,
                            params,
                            params,
                            &mit,
                            r,
                            rec,
                            &mut d.status,
                            spec.params,
                            DEPTH_PROC,
                        );
                    }
                }
            }
        }
    }
}
