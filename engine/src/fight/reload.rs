use super::*;
use crate::rules::math::Portable;

/// Static and live arcane bonuses share the reload bucket on both mode switches (INCARNON §Entry and exit timing).
#[wfsim_gas_macro::metered]
pub(super) fn arcane_reload_speed(outer: &FightParams, arc: &mut ArcRuntime, t: f64) -> f64 {
    outer.arcane.reload_bonus + arc.total(&outer.arcane.buffs, ArcGrant::ReloadSpeed, t)
}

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
    let add = arcane_reload_speed(outer, arc, t) + live_rs;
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

use crate::build::loadout::ResolvedReloadReturn as Return;
use crate::rules::geometry::Vec3;

/// RemoteMineStateBehavior snapshots the last-round multiplier on emission.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lodged {
    pub host: usize,
    pub generation: u32,
    pub point: Vec3,
    pub offset: Vec3,
    pub shot_seq: u32,
    pub instance: u32,
    pub last_multiplier: f64,
}

#[wfsim_gas_macro::metered]
impl Lodged {
    pub(super) fn store(self, rule: Return, rounds: &mut Vec<Self>) {
        // Multiple penetration contacts belong to one physical round.
        if let Some(slot) = rounds
            .iter_mut()
            .rev()
            .find(|r| r.shot_seq == self.shot_seq && r.instance == self.instance)
        {
            *slot = self;
            return;
        }
        if let Return::EmbeddedBlast { max_embedded, .. } = rule {
            if rounds.len() >= max_embedded as usize {
                return;
            }
        }
        rounds.push(self);
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ReturnHit {
    pub owner: Seat,
    pub at: f64,
    index: usize,
    generation: u32,
    scale: f64,
}

/// WS_RELOAD.OnEnter, reload-triggered-weapons-matrix. The return intersects
/// the whole segment once per actor, with independent arrival times.
#[wfsim_gas_macro::metered]
pub(super) fn recall(
    p: &FightParams,
    owner: Seat,
    at: f64,
    round: Lodged,
    bodies: &[Body],
    entities: &mut Vec<Entity>,
) {
    let Some(rule) = p.reload_return else { return };
    let host = &bodies[round.host];
    let attached = host.state.generation == round.generation && host.state.phase == Phase::Physical && !host.fallen;
    let start = if attached {
        round
            .point
            .along(displacement::live_offset(host, at).minus(round.offset), 1.)
    } else {
        round.point
    };
    let mut eligible: Vec<_> = bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            b.state.phase == Phase::Physical && !b.fallen && b.state.health > 0. && (i != round.host || attached)
        })
        .collect();
    let mut push = |index: usize, delay: f64, multiplier: f64| {
        entities.push(Entity::Recall(ReturnHit {
            owner,
            at: at + delay,
            index,
            generation: bodies[index].state.generation,
            scale: round.last_multiplier * multiplier,
        }));
    };
    match rule {
        Return::ReturningBlades { speed_mps, .. } => {
            let scene = p
                .scene_3d
                .as_ref()
                .map(|s| displacement::posed(s.clone(), bodies, at, &mut None));
            let end = scene.as_ref().map_or_else(
                || carriers::planar(p.player_at),
                |s| s.launch_flight(false, 0., 0., &eligible, None).muzzle,
            );
            let path = end.minus(start);
            if eligible[round.host] {
                push(round.host, 0., 1.);
                eligible[round.host] = false;
            }
            let Some(dir) = path.normalized() else { return };
            while let Some((index, dist, _)) =
                carriers::first(scene.as_deref(), bodies, &eligible, start, dir, path.length())
            {
                eligible[index] = false;
                push(index, dist / speed_mps, 1.);
            }
        }
        Return::EmbeddedBlast { explosion, .. } => {
            for (i, b) in bodies.iter().enumerate() {
                if !eligible[i] {
                    continue;
                }
                let dist = if i == round.host {
                    0.
                } else {
                    p.scene_3d.as_ref().map_or_else(
                        || crate::rules::space::blast_reach(carriers::planar(b.state.at).minus(start).length()),
                        |s| displacement::distance(b, s, i, start, at),
                    )
                };
                if dist <= explosion.radius_m {
                    push(i, 0., explosion.falloff_at(dist));
                }
            }
        }
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn settle_reload_return(
    hit: ReturnHit,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let ReturnHit {
        owner,
        at,
        index,
        generation,
        scale,
    } = hit;
    let p = turn.params;
    let Some(rule) = p.reload_return else { return };
    let Some(spec) = p.body(index) else { return };
    let b = &mut bodies[index];
    let foe = spec.params;
    process_ticks(
        turn.w,
        b,
        turn.gal,
        turn.arc,
        at + 1e-9,
        p,
        p,
        r,
        rec,
        &mut turn.d.status,
        foe,
        index,
    );
    if b.fallen || b.state.phase != Phase::Physical || b.state.health <= 0. || generation != b.state.generation {
        return;
    }
    let mut buf = [DamageType::Impact; DamageType::ALL.len()];
    let (damage, mb, cc, cd, sc, forced, radial) = match rule {
        Return::ReturningBlades {
            forced_crit_chance,
            buff_hits_required,
            buff_duration_seconds,
            ..
        } => {
            turn.arc.recall_hits += 1;
            if turn.arc.recall_hits >= buff_hits_required {
                turn.arc.recall_bonus_until = at + buff_duration_seconds;
            }
            (
                p.damage,
                p.dot_modified_base.unwrap_or_else(|| p.damage.total()),
                forced_crit_chance,
                p.crit_multiplier,
                p.status_chance,
                p.forced_procs.as_slice(),
                false,
            )
        }
        Return::EmbeddedBlast { explosion: e, .. } => {
            let n = e.forced_procs.fill(&mut buf);
            (
                e.damage,
                e.modified_base,
                e.crit_chance,
                e.crit_damage,
                e.status_chance,
                &buf[..n],
                true,
            )
        }
    };
    let vector = damage.quantized_against(mb);
    let shares = TypeShares::of(&vector);
    let tier = upgrade_crit_tier(
        roll_crit_tier(cc, &mut turn.d.spine),
        p.crit_tier_upgrade_chance,
        &mut turn.d.spine,
    );
    let crit = crate::rules::critical::factor(tier, cd as f32);
    let raw = crate::rules::critical::apply_factor(vector.total() as f32, crit) as f64
        * scale
        * p.faction_at_time_for(at, foe)
        * p.arcane.final_multiplier;
    let mit = b.debuffs.amps(
        at,
        p.status_duration_multiplier,
        p.armor_strip_per_puncture,
        p.squad.enemy_armor_multiplier,
    );
    let col = b.state.incoming_column(foe);
    let mut breakdown = watching(rec);
    let settled = b.state.apply(
        raw,
        shares,
        false,
        at,
        foe,
        false,
        &mit,
        WeaponDamageRules {
            owner,
            ..p.weapon_damage_rules()
        },
        breakdown.as_mut(),
    );
    ledger::settle(
        r,
        rec,
        at,
        owner,
        index,
        || DamageType::Cinematic,
        if radial { PopKind::BlastArea } else { PopKind::Crit },
        breakdown.as_ref(),
        settled,
        Some(&b.debuffs),
        ledger::Clock::Hit,
        || Instance {
            radial,
            crit_tier: tier,
            base: vector.total(),
            layers: mul_layers(
                vector.total(),
                &[
                    (crate::record::Factor::Critical, f64::from(crit)),
                    (crate::record::Factor::FieldDamage, scale),
                    (crate::record::Factor::ArcaneFinal, p.arcane.final_multiplier),
                ],
            ),
            ..Default::default()
        },
    );
    if radial {
        r.sources.radial += settled.effective;
        add_by_type(&mut r.sources.radial_by_type, shares, settled.effective, &col);
    } else {
        r.pellets += 1;
        r.crits += u32::from(tier >= 1);
        r.big_crits += u32::from(tier >= 2);
        r.crit_tier_sum += tier;
        r.sources.direct += settled.effective;
        add_by_type(&mut r.sources.direct_by_type, shares, settled.effective, &col);
    }
    r.note_kills(settled.killed as u32, at, p.drop_is_in_reach(b.state.at));
    if settled.killed {
        turn.gal.bump_on_kill(p, at);
        turn.arc.body_kill(owner, p, p, at, index, b.state.at, &b.debuffs);
        b.debuffs.on_death(at, owner, p.acid_shells, foe);
        return;
    }
    let received = b.debuffs.received_proc_chance(sc, at);
    let procs =
        crate::rules::status::procs_for_hit(forced, received, &vector, b.state.proc_handlers, &mut turn.d.status);
    let seed = InstanceScale {
        extra_proc_seconds: 0.,
        native_source: None,
        native_part: None,
        mb_live: mb * scale,
        crit_multiplier: crit as f64,
        part_factor: 1.,
        landing: ProcLanding::default(),
        attrition: 1.,
        xh_bracket: 1.,
        status_damage_live: 0.,
    };
    settle_procs(
        &procs,
        owner,
        at,
        index,
        seed,
        &mut b.debuffs,
        turn.gal,
        turn.arc,
        &mut b.state,
        p,
        p,
        &mit,
        r,
        rec,
        &mut turn.d.status,
        foe,
        DEPTH_PROC,
    );
}
