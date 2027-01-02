// SPDX-License-Identifier: AGPL-3.0-or-later
//! ONE PELLET, from the barrel to what it left behind — the damage pipeline of
//! `docs/MECHANICS.md` for a single projectile: where it lands, what it rolls,
//! what it settles into the target's pools, what it spreads to the bodies
//! around it, and what it writes down.
//!
//! The shot resolved its numbers once and every pellet reads the same ones
//! (`Strike`); what a pellet CHANGES is the run's live state (`Live`). The two
//! are destructured at the top, so the pipeline below names each piece the way
//! the rest of the fight does.

use super::*;
use super::bumps::{bump_buffs, bump_status_buffs};

/// WHAT THIS PELLET IS, as the shot resolved it.
/// EVERYTHING ONE ATTACK NEEDS, composed once and resolved through
/// [`settle_pellet`].
///
/// NOT `Shot`: a melee swing, a lingering field's tick and an ability are none
/// of them a shot, and this is the one path all of them resolve through. A
/// strike is what a combatant does.
#[derive(Debug, Clone)]
pub(super) struct Melee3dStrike {
    pub hits: Vec<crate::rules::geometry::MeleeSweepHit>,
    pub ignore_headshot_bonus: bool,
    pub player_pos: crate::rules::geometry::Vec3,
    pub is_projectile: bool,
    pub glaive_blast: Option<crate::rules::geometry::Vec3>,
    pub glaive_pierced: bool,
    pub shot_id: Option<u32>,
}

#[derive(Clone, Copy)]
pub(super) struct Strike<'a> {
    pub(super) paid_ammo: f64,
    pub(super) falloff_scale: f64,
    pub(super) trace_range: f64,
    pub(super) spread: Option<crate::model::Spread>,
    pub(super) body_index: usize,
    pub(super) spatial: Option<&'a super::spatial::SpatialLanding>,
    pub(super) melee_3d: Option<&'a Melee3dStrike>,
    pub(super) radial_only: bool,
    pub(super) skip_radial: bool,
    pub(super) ordinary_projectile_count: Option<u32>,
    /// The multishot one round carries (`resolve::Rounds::per_round`).
    pub(super) round_multishot: f64,
    /// WHO THREW IT. Every instance this strike settles is credited here, so
    /// the seat travels with the attack rather than being named again at each
    /// of the places one lands.
    pub(super) seat: Seat,
    pub(super) arena: &'a FightParams,
    pub(super) active: &'a FightParams,
    pub(super) qvec: &'a DamageVector,
    pub(super) shot_damage: Option<&'a DamageSummary>,
    /// Unquantized composition after the swing, before live added elements.
    pub(super) direct_pre_snap: &'a DamageVector,
    pub(super) variants: &'a [(DamageVector, f64, f64)],
    pub(super) variant_rad: &'a [DamageVector],
    pub(super) modded_base: f64,
    pub(super) co_base: crate::model::CoBase,
    pub(super) combo_multiplier: f64,
    pub(super) melee_combo: f64,
    pub(super) planar_position: Option<crate::rules::space::Vec2>,
    pub(super) combo_spec: Option<crate::model::SniperCombo>,
    pub(super) swing: &'a Option<crate::model::ComboHit>,
    pub(super) swing_mult: f64,
    pub(super) throw_factor: f64,
    pub(super) swing_forced_types: &'a [DamageType],
    pub(super) swing_forced_independent: &'a [&'static str],
    pub(super) tennokai: bool,
    pub(super) tennokai_heavy: bool,
    pub(super) tennokai_chained: bool,
    /// Does the in-flight explosion go off — see `MeleeState::detonating`.
    pub(super) detonates: bool,
    pub(super) recalls: bool,
    pub(super) melee_struck: &'a [usize],
    pub(super) struck: &'a [usize],
    /// The metres a live grant added to this shot's punch through — see
    /// `Landing::pierce_live_m`.
    pub(super) pierce_live_m: f64,
    pub(super) body_at: &'a [crate::rules::space::Vec2],
    pub(super) spread_geometry: &'a spread::SpreadGeometry<'a>,
    pub(super) bounce_bodies: &'a [crate::rules::space::Vec2],
    pub(super) chain_layout: &'a Option<crate::rules::chain::Layout>,
    pub(super) chain_multishot: Option<&'a [crate::rules::chain::Instance]>,
    pub(super) ricochet_layout: &'a Option<crate::rules::chain::Layout>,
    pub(super) aim_off_axis: f64,
    pub(super) crit_chance_relative: f64,
    pub(super) flat_crit: f64,
    pub(super) cc_mult: f64,
    pub(super) sc_mult: f64,
    pub(super) shot_seq: u32,
    pub(super) link_cap: u32,
    pub(super) sc_arc_shot: f64,
    pub(super) weakpoint_cd: f64,
    pub(super) weakpoint_sc: f64,
    pub(super) power_shot_crit_damage: f64,
    pub(super) bd_reload_add: f64,
    pub(super) bd_eximus_add: f64,
    pub(super) dt_mult: f64,
    pub(super) ms_damage: f64,
    pub(super) pellet_spool_sc_scale: f64,
    pub(super) passthrough_crit_damage_multiplier: f64,
    pub(super) status_damage: f64,
    pub(super) live_rate: f64,
    pub(super) beam_ramp: f64,
    pub(super) target_ramp_ctx: Option<TargetRampCtx>,
    /// Longbow Sharpshot's bonus on THIS shot — 0.0 unless the last one hit a
    /// weak point. Every pellet and the explosion of the shot carry it.
    pub(super) next_shot_bonus: f64,
    pub(super) t: f64,
    pub(super) bar: &'a BuffBar,
    pub(super) rec_roster: &'a [BuffSeries],
    pub(super) rec_buff_index: &'a [Option<usize>],
    pub(super) params: &'a FightParams,
}

/// WHAT IT CHANGES — the run, as it stands at this pellet.
pub(super) struct Live<'a> {
    pub(super) r: &'a mut RunResult,
    pub(super) rec: &'a mut crate::record::Record,
    pub(super) d: &'a mut crate::rules::rng::Draws,
    /// EVERY BODY, THE AIMED ONE FIRST — see `Fight::bodies`. One list rather
    /// than the aimed body beside the rest, because a pellet's five spread
    /// mechanisms do not know which one they reached.
    pub(super) bodies: &'a mut [Body],
    pub(super) gal: &'a mut GalStacks,
    pub(super) arc: &'a mut ArcRuntime,
    pub(super) buff_stacks: &'a mut Vec<LiveStacks>,
    pub(super) windows: &'a mut CardWindows,
    pub(super) ammo: &'a mut Ammo,
    pub(super) incarnon: &'a mut IncarnonState,
    pub(super) meter: &'a mut Meter,
    pub(super) tendril: &'a mut Tendrils,
    pub(super) crit_per_hit: &'a mut CritPerHit,
    pub(super) sniper_combo: &'a mut SniperComboCount,
    pub(super) weakpoint_pile: &'a mut LiveStacks,
    pub(super) strike_spread: &'a mut Option<SpreadStrike>,
    pub(super) entities: &'a mut Vec<Entity>,
    pub(super) any_big: &'a mut bool,
    pub(super) any_head: &'a mut bool,
    pub(super) beam_merge: &'a mut f64,
    pub(super) field_duration_boost: &'a mut bool,
    pub(super) influence_until: &'a mut f64,
    pub(super) landed_this_shot: &'a mut bool,
    pub(super) blob_contact: &'a mut Option<(usize, bool, bool, bool)>,
    pub(super) super_crit_armed: &'a mut bool,
    pub(super) bespoke: &'a mut BespokeState,
    pub(super) round_aim: &'a mut RoundAim,
    pub(super) target_ramps: &'a mut Vec<TargetRamp>,
    pub(super) radial_damage: &'a mut RadialDamageCache,
    pub(super) variant_damage: &'a mut DamageSummaryCache,
}

/// WHERE A ROUND WENT — the part it found and the spread it drew — so every
/// instance multishot adds to it lands there too (`resolve::Rounds`).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RoundAim {
    /// Which list the part came from (0 aimed, 1 unaimed, 2 gauge) and where in it.
    list: u8,
    part: usize,
    dev: f64,
    phi: f64,
    /// A round a LOCK-ON put nowhere (`model::LockOn`).
    lock_miss: bool,
    round: u32,
}

/// WHAT A WEAK-POINT KILL GRANTS — one site, because "headshot kill" has to
/// mean ONE thing across the engine: an eligible direct instance entered a
/// weak point and killed that body. Stug's declared area direct explosion
/// qualifies (M127); ordinary radial and status kills do not.
///
/// Called once per body the round killed that way — the aimed one, and each
/// one behind it the same round punched through.
/// DOES THIS INSTANCE STRIKE AGAIN? Melee Duplicate: *"On Base Critical
/// Hits"* — yellow, and only yellow, which is what the wiki's best-crit-chance
/// formula `(3M - 4) / (2M - 2)` requires — and not off a hit that killed,
/// since *"If a hit that would trigger an Extra Hit kills the enemy, the Extra
/// Hit will not be triggered"*. A replay arms nothing, and a zero-damage
/// instance (a heavy slam's empty swing) has nothing to repeat.
#[wfsim_gas_macro::metered]
pub(super) fn arms_replay(
    params: &FightParams,
    replay: bool,
    tier: u32,
    damage: f64,
    killed: bool,
    d: &mut crate::rules::rng::Draws,
) -> bool {
    let chance = params.arcane.duplicate_chance;
    chance > 0.0 && !replay && tier == 1 && damage > 0.0 && !killed && d.spine.chance(chance)
}

#[wfsim_gas_macro::metered]
pub(super) fn weakpoint_kill(
    params: &FightParams,
    arc: &mut ArcRuntime,
    windows: &mut CardWindows,
    t: f64,
) {
    // Deadhead's precision boundary.
    arc.bump_trigger(&params.arcane.buffs, ArcTrigger::HeadshotKill, t);
    // Galvanized Scope / Crosshairs: EACH STACK KEEPS ITS OWN 12 s CLOCK,
    // which is what `push_capped`'s list of expiries is — the mod's second
    // half is the one Galvanized family member that does not decay together.
    if let Some(s) = &params.crit_chance_stack {
        crate::fight::debuffs::DebuffState::push_capped(
            &mut windows.crit_on_headshot_stacks,
            t + s.duration,
            s.max_stacks as usize,
            t,
        );
    }
}

/// Direct projectiles and declared area direct hits share weak-point events.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn weakpoint_contact(
    params: &FightParams, arc: &mut ArcRuntime, windows: &mut CardWindows,
    stacks: &mut [LiveStacks], weakpoint_pile: &mut LiveStacks,
    rec_index: &[Option<usize>], rec: &mut crate::record::Record,
    t: f64, d: &mut crate::rules::rng::Draws, weakpoint: bool, head: bool, eximus: bool,
) {
    if !weakpoint {
        for (i, b) in params.stacking_buffs.iter().enumerate() {
            if b.per_stack != 0.0 && b.trigger == crate::model::BuffTrigger::ConsecutiveHeadshot {
                stacks[i] = LiveStacks::seed(0, b.max_stacks, b.duration);
            }
        }
        return;
    }
    if let Some(b) = params.crit_chance_on_headshot { windows.crit_on_headshot = t + b.duration; }
    if let Some(b) = params.on_weakpoint { windows.weakpoint_buff = t + b.duration; }
    if eximus {
        if let Some(b) = params.base_damage_on_eximus_weakpoint { windows.base_damage_eximus = t + b.duration; }
    }
    bump_buffs!(params, stacks, rec_index, rec, crate::model::BuffTrigger::Headshot, t, d.extra, head);
    if let Some(w) = params.weakpoint_stacks {
        weakpoint_pile.bump(t, w.duration_seconds, w.max_stacks);
    }
    arc.bump_trigger(&params.arcane.buffs, ArcTrigger::WeakpointHit, t);
    bump_buffs!(params, stacks, rec_index, rec, crate::model::BuffTrigger::ConsecutiveHeadshot, t, d.extra);
}

/// Fire one pellet of this shot.
///
/// ALWAYS INLINED, and measured: the loop fires this per pellet, and left to
/// the compiler it costs 13% a shot on `one_fight` (gotva_prime, braton_prime)
/// — with plain `#[inline]` too. Inlined always, what is left is 1-2%, which
/// is what moving the pipeline into its own file costs.
#[inline(always)]
#[allow(clippy::manual_map)]
#[wfsim_gas_macro::metered]
pub(super) fn settle_pellet(
    pellet_idx: u32,
    follows: bool,
    multishot_copy: bool,
    shot: &Strike,
    live: &mut Live,
    direct_proc_draw: &mut status::SceneProcDraw<'_>,
) {
    // BryskoShotgun.lua OnProjectileContact caps successive hits per missile.
    // 3D fights schedule turnaround passes via LandingQueue; planar fights
    // resolve remaining contacts at impact time.
    let limit = if shot.spatial.is_some()
        && shot.active.bespoke.as_deref().is_some_and(|b| b.homing_return.is_some())
    {
        1
    } else {
        shot.active.bespoke.as_deref().and_then(|b| b.max_projectile_contacts).unwrap_or(1)
    };
    for pass in 0..limit {
        let generation = live.bodies[shot.body_index].state.generation;
        let hits = live.r.pellets;
        pellet_contact(pellet_idx, follows || pass > 0, multishot_copy, shot, live, direct_proc_draw);
        if limit == 1 || live.r.pellets == hits || live.bodies[shot.body_index].fallen
            || live.bodies[shot.body_index].state.generation != generation {
            break;
        }
    }
}

#[inline(always)]
#[allow(clippy::manual_map)]
#[wfsim_gas_macro::metered]
fn pellet_contact(
    pellet_idx: u32,
    follows: bool,
    multishot_copy: bool,
    shot: &Strike,
    live: &mut Live,
    direct_proc_draw: &mut status::SceneProcDraw<'_>,
) {
    let Strike {
        spread,
        body_index,
        spatial,
        melee_3d,
        radial_only,
        skip_radial,
        ordinary_projectile_count,
        round_multishot,
        seat,
        arena,
        active,
        qvec,
        shot_damage,
        direct_pre_snap,
        variants,
        variant_rad,
        modded_base,
        co_base,
        combo_multiplier,
        melee_combo,
        planar_position,
        combo_spec,
        swing,
        swing_mult,
        throw_factor,
        swing_forced_types,
        swing_forced_independent,
        tennokai,
        tennokai_heavy,
        tennokai_chained,
        detonates,
        recalls,
        melee_struck,
        struck,
        pierce_live_m,
        body_at,
        spread_geometry,
        bounce_bodies,
        chain_layout,
        chain_multishot,
        ricochet_layout,
        aim_off_axis,
        crit_chance_relative,
        flat_crit,
        cc_mult,
        sc_mult,
        shot_seq, link_cap,
        sc_arc_shot,
        weakpoint_cd,
        weakpoint_sc,
        power_shot_crit_damage,
        bd_reload_add,
        bd_eximus_add,
        dt_mult,
        ms_damage,
        pellet_spool_sc_scale,
        passthrough_crit_damage_multiplier,
        status_damage,
        live_rate,
        beam_ramp,
        target_ramp_ctx,
        next_shot_bonus,
        t,
        bar,
        rec_roster,
        rec_buff_index,
        params,
        paid_ammo,
        falloff_scale,
        trace_range,
    } = *shot;
    let r = &mut *live.r;
    let rec = &mut *live.rec;
    let d = &mut *live.d;
    let bodies = &mut *live.bodies;
    let gal = &mut *live.gal;
    let arc = &mut *live.arc;
    let buff_stacks = &mut *live.buff_stacks;
    let windows = &mut *live.windows;
    let ammo = &mut *live.ammo;
    let incarnon = &mut *live.incarnon;
    let meter = &mut *live.meter;
    let tendril = &mut *live.tendril;
    let crit_per_hit = &mut *live.crit_per_hit;
    let sniper_combo = &mut *live.sniper_combo;
    let weakpoint_pile = &mut *live.weakpoint_pile;
    let strike_spread = &mut *live.strike_spread;
    let round_aim = &mut *live.round_aim;
    let entities = &mut *live.entities;
    let any_big = &mut *live.any_big;
    let any_head = &mut *live.any_head;
    let beam_merge = &mut *live.beam_merge;
    let field_duration_boost = &mut *live.field_duration_boost;
    let influence_until = &mut *live.influence_until;
    let landed_this_shot = &mut *live.landed_this_shot;
    let super_crit_armed = &mut *live.super_crit_armed;
    let bespoke = &mut *live.bespoke;
    let target_ramps = &mut *live.target_ramps;
    let mut ranged_sampled_dev_phi: Option<(f64, f64)> = None;
    let ranged_m3d_owned: Option<Melee3dStrike> = match (arena.scene_3d.as_ref(), melee_3d) {
        (Some(scene), Some(m)) if m.is_projectile && spatial.is_none() => {
            let scene = super::displacement::posed(scene.clone(), bodies, t, &mut bespoke.moved_scene);
            if !follows && pellet_idx > 0 {
                round_aim.round += 1;
            }
            let (dev_rm, phi_rm) = match spread {
                Some(s) if follows && !s.is_pinpoint() => (round_aim.dev, round_aim.phi),
                Some(s) if s.sampling.is_some() && !s.is_pinpoint() => s.sample(
                    d.aim.next_f64(),
                    d.blast_dir.next_f64(),
                    d.aim.next_f64(),
                    round_aim.round,
                    active.base_multishot.max(1.0) as u32,
                ),
                Some(s) if !s.is_pinpoint() => (s.draw(d.aim.next_f64()), d.blast_dir.next_f64()),
                _ => (0.0, 0.0),
            };
            ranged_sampled_dev_phi = Some((dev_rm, phi_rm));
            let head_w: f64 = arena.body_parts.iter().filter(|p| p.is_head).map(|p| p.aim_weight).sum();
            let all_w: f64 = arena.body_parts.iter().map(|p| p.aim_weight).sum();
            let head_aim = scene.weakpoint_aim.unwrap_or(head_w / all_w.max(1e-20)) >= 0.5;
            let eligible: Vec<bool> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
            let every_body = active.infinite_body_punch_through
                || active.ballistics.is_some_and(|b| b.free_avatar_pierce);
            let speed = active.projectile_speed_mps.or_else(|| {
                active
                    .ballistics
                    .filter(|b| b.initial_speed_mps > 0.0)
                    .map(|b| f64::from(b.initial_speed_mps))
            });
            let max_range = active
                .ballistics
                .filter(|b| b.max_life_seconds > 0.0 && !active.range_m.is_finite())
                .and_then(|b| speed.map(|v| v * f64::from(b.max_life_seconds)))
                .unwrap_or(active.range_m);
            let (flight, hits) = scene.trace_ranged_melee_pellet(
                m.player_pos,
                active.ranged_melee_3d,
                active.ballistics.and_then(|b| b.wave_resize),
                head_aim,
                dev_rm,
                phi_rm,
                active.projectile_width_m * 0.5,
                active.punch_through_m + pierce_live_m,
                every_body,
                speed,
                max_range,
                &eligible,
            );
            rec.trace_spatial(t, m.shot_id, pellet_idx, flight);
            let ignore_hs = m.ignore_headshot_bonus
                || active.ranged_melee_3d.is_some_and(|rm| rm.ignore_hs)
                || active.wave_ignore_headshot;
            Some(Melee3dStrike {
                hits,
                ignore_headshot_bonus: ignore_hs,
                player_pos: m.player_pos,
                is_projectile: false,
                glaive_blast: None,
                glaive_pierced: true,
                shot_id: m.shot_id,
            })
        }
        _ => None,
    };
    let mut body_index = body_index;
    let mut params_owned: Option<FightParams> = None;
    if let Some(first_hit_body) = ranged_m3d_owned.as_ref().and_then(|m| m.hits.first().map(|h| h.body)) {
        if first_hit_body != body_index {
            if let Some(spec) = arena.body(first_hit_body) {
                let mut p_clone = arena.clone();
                p_clone.gauge_charging_body_parts.clear();
                p_clone.foe.clone_from(spec.params);
                p_clone.faction_multiplier = arena.faction_multiplier_for(spec.params.faction);
                p_clone.body_parts.clear();
                p_clone.body_parts.extend_from_slice(spec.body_parts);
                p_clone.target_at = spec.at;
                params_owned = Some(p_clone);
                body_index = first_hit_body;
            }
        }
    }
    let params: &FightParams = params_owned.as_ref().unwrap_or(params);
    // PLENTIFUL MAYHEM, discrete branch: "Damage bonus from multishot
    // consuming ammo only applies to projectiles GENERATED BY
    // multishot" — pellet 0 is the weapon's own projectile and never
    // takes it. An INDEPENDENT multiplier ("multiplicative to base
    // damage bonuses like Serration"), so it multiplies the finished
    // instance rather than joining a bucket. With no multishot source
    // there is no pellet 1 and the perk is worth exactly nothing.
    let pm_mult = if pellet_idx > 0 {
        1.0 + active.multishot_ammo_bonus
    } else {
        1.0
    };
    // EXPIRE WHAT HAS RUN OUT, before anything reads a stack count.
    //
    // ITS OWN CALL, not a side effect of the mitigation snapshot:
    // that snapshot lives in the stage loop, and the per-pellet reads
    // below — Cold's flat crit damage received and Condition Overload's
    // type count — would go with it and count a stack that had already
    // expired. `mitigation` still
    // prunes and pruning is idempotent, so this is the one call that
    // decides WHEN, rather than a second copy of the rule.
    bodies[body_index].debuffs.prune(t, status_damage);
    // Live target-side state for THIS pellet (earlier pellets' procs
    // already count): Cold's flat crit damage received, and Condition
    // Overload's type count. The MITIGATION amps are read one level
    // further in — see the stage loop.
    // Crit damage: resolved multiplier + Cold's flat bonus received
    // + Sharpened Bullets' live on-kill buff + the arcane's
    // stacks (Outburst's are the count set on its card).
    // Primary Blight / Frostbite: a stacking crit-damage grant,
    // already resolved to an ABSOLUTE per-stack value against the
    // weapon's base crit damage (ArcaneDef::fx), so it adds straight
    // into the same total as Cold's flat bonus.
    // Same split as crit chance above: `crit_damage_relative` is a bucket bonus every
    // stage scales by its OWN base crit damage; `cd_abs` is a flat add
    // every stage takes as-is.
    let (bf_cc_rel, bf_cd_rel) = match params.tenno.biting_frost {
        Some(pair) if bodies[body_index].debuffs.frozen_until.is_some_and(|e| e > t) => pair,
        _ => (0.0, 0.0),
    };
    let lifted_sc = if bodies[body_index].debuffs.lifted.is_some_and(|e| e > t) {
        active.status_chance_on_lifted
    } else {
        0.0
    };
    let sc_arc_shot = sc_arc_shot + lifted_sc;
    let weakened_cc =
        WEAKENED_FLAT_CC_PER_STACK * bodies[body_index].debuffs.weakened_active(t) as f64;
    let undamaged = (active.crit_chance_on_undamaged > 0.0
        || active.crit_damage_on_undamaged > 0.0)
        && target_undamaged(&bodies[body_index].state, &params.foe, t);
    let derived_cc = match active.derived_crit_from_status {
        Some((rate, cap, folded)) => {
            let live_sc = active.status_chance + active.base_status_chance * sc_arc_shot;
            (rate * live_sc).min(cap) - folded
        }
        None => 0.0,
    };
    let concealed = active.bespoke.as_ref().filter(|_| t < bespoke.invisible_until);
    // ShotgunBuffWeakpointHit and ShotgunBuffBodyHit use STACKING_MULTIPLY.
    // Read the live windows before this pellet can advance either counter.
    let chipflip_cc = arc.chipflip_cc(params, t);
    let crit_chance_relative = crit_chance_relative + chipflip_cc;
    let direct_flat_crit_no_target = flat_crit + derived_cc;
    let weapon_effective_cc = active.direct_crit_chance(crit_chance_relative, direct_flat_crit_no_target);
    let direct_flat_crit = direct_flat_crit_no_target
        + weakened_cc
        + if undamaged { active.crit_chance_on_undamaged } else { 0.0 };
    let effective_cc = active.direct_crit_chance(crit_chance_relative, direct_flat_crit);
    let crit_damage_relative = arc.chipflip_cd(params, t) + bespoke.discharge_live_bonus + concealed.map_or(0.,|b|b.concealed_crit) + bespoke.reload_critical + arc.total(&params.arcane.buffs, ArcGrant::CritDamage, t)
        + arc.cd_bonus(active, t)
        + buff_total(active, crate::model::BuffGrant::CritDamage, &mut *buff_stacks, t)
        // DREAMER'S WRATH: `+32% critical damage for Tennokai attacks`
        // — on the one swing the window bought and no other.
        + if tennokai && !active.form.is_throw() { active.tennokai.crit_damage } else { 0.0 }
        // CRITICAL MUTATION: "additive with mods such as Target Cracker" (M107).
        + gal.mutation.bonus
        + params.arcane.crit_damage_relative
        + power_shot_crit_damage
        + bf_cd_rel
        + match active.tek_set {
            Some(tek) if t < bespoke.tek_zone_until => tek.collateral_crit_damage,
            _ => 0.0,
        }
        + match active.strain_set {
            Some(st) if active.strain_infection_crit_damage_per_cyst > 0.0 => {
                active.strain_infection_crit_damage_per_cyst * f64::from(st.live_cysts(t))
            }
            _ => 0.0,
        };
    // SPITEFUL DEFILEMENT rides the same after-mods FLAT bucket Cold's
    // received bonus does — "Bonus is added after mods as a flat value"
    // (wiki, supplied measured 2026-08-10), so it is added to the
    // finished multiplier rather than scaling the weapon's base.
    //
    // The counter is DISTINCT TYPES, which is what the card's own
    // example insists on ("having 5 corrosive and 5 radiation status
    // effects on a target will not disable this buff") — and it is
    // Condition Overload's counter, read here rather than recomputed,
    // so the anti-CO perk and CO can never disagree about the number
    // they are both reading.
    let spiteful = match params.crit_damage_below_status_count {
        Some((threshold, bonus))
            if (bodies[body_index].debuffs.distinct_statuses() as u32) < threshold =>
        {
            bonus
        }
        _ => 0.0,
    };
    // COLD'S SHARE IS KEPT APART: it "does not apply to Area of Effect damage"
    // (wiki `Damage/Cold_Damage`, measured M117), so the radial takes it back off.
    let cold_cd = bodies[body_index].debuffs.cold_cd_bonus(t);
    let cd_abs = cold_cd
        + spiteful
        + weakpoint_cd
        + crate::data::abilities::final_crit_damage_at(&params.abilities_now(), t);
    // PRELUDE OF MIGHT is the one perk whose condition is read at the
    // MOMENT OF THE HIT rather than off the arsenal: "With Critical
    // Chance below 40%", plus the wiki's note on the same row —
    // "Condition is affected by the critical chance increase effect of
    // Puncture status". So the value tested is `effective_cc`, the very
    // number the crit roll is about to use, and every live source is in
    // it: Weakened, a flat grant (Arcane Avenger), a relative one
    // (Crosshairs, an arcane's stacks). Puncture is only the one the
    // wiki names, being the sole source that sits on the TARGET and so
    // can raise your crit chance without your panel ever moving.
    //
    // Read PER SHOT, not per pellet: `effective_cc` is the weapon's
    // crit chance, while a pellet's may go higher on a weak point
    // (Pistol Acuity) or be REPLACED outright (Gotva Prime's set
    // chance). Those are properties of where a projectile landed, not
    // of the weapon the condition asks about.
    //
    // Nothing to take back when the perk is absent, and nothing to take
    // back when the panel already failed the condition — `resolve` then
    // never granted it and leaves this `None`.
    let prelude_lost = match active.crit_multiplier_below_crit_chance {
        Some((granted, below)) if effective_cc >= below => granted,
        _ => 0.0,
    };
    let puncture_cd = if params.arcane.crit_damage_per_puncture_chance > 0.0 {
        let vector = params.with_live_elements_unquantized(*direct_pre_snap, modded_base, t, windows);
        params.arcane.puncture_crit_damage(&vector, active.status_chance + active.base_status_chance * sc_arc_shot)
    } else {
        0.0
    };
    let damage_flat = cd_abs + puncture_cd
        + buff_total(active, crate::model::BuffGrant::BaseCritDamage, &mut *buff_stacks, t)
        + if undamaged { active.crit_damage_on_undamaged } else { 0.0 };
    let cd_total = (match active.critical_inputs {
        Some(inputs) => inputs.damage(effective_cc, crit_damage_relative, damage_flat),
        None => active.crit_multiplier - prelude_lost + active.unmodded_crit_damage * crit_damage_relative + damage_flat,
    }) * passthrough_crit_damage_multiplier * arc.evolution.crit(active, t);
    // Live BASE-DAMAGE bucket additions, evaluated per instance:
    //  - arcane stacks (Merciless/Deadhead/Dexterity/Cascadia Flare)
    //  - Overwhelming Attrition's earned stacks — VERBATIM (wiki
    //    Laetum): "Damage bonus is ADDITIVE to base damage bonuses
    //    such as Hornet Strike", the opposite of its tier sibling
    //    Devouring Attrition, which the same page calls
    //    multiplicative. Both therefore also scale ModifiedBase, so
    //    status payloads follow, exactly like Hornet Strike.
    // The stacks read here are the ones EARNED so far; the hit that
    // grants a stack does not benefit from it (the bump happens
    // after the status roll below).
    // STATUS DAMAGE A LIVE BUFF IS ADDING, read before this hit bumps any —
    // what the statuses this hit leaves burn at (Synergist Surety).
    arc.shot_invisible = active.tenno.state.invisible || t < bespoke.invisible_until;
    arc.shot_combo_multiplier = shot.combo_multiplier;
    let status_damage_live = buff_total(active, crate::model::BuffGrant::StatusDamage, &mut *buff_stacks, t)
        + match active.bespoke.as_deref().and_then(|b| b.dice_roll.as_ref()).map(|dr| (dr, bespoke.dice_face)) {
            Some((dr, 3 | 6)) => dr.status_damage_bonus,
            _ => 0.0,
        };
    let strain_fever_add = match active.strain_set {
        Some(st) if st.fever_per_cyst > 0.0 => {
            st.fever_per_cyst * f64::from(st.live_cysts(t))
        }
        _ => 0.0,
    };
    let arcane_base_damage = live_base_damage_additions(params, active, arc, buff_stacks,
        bd_reload_add + bd_eximus_add + concealed.map_or(0.,|b|b.concealed_damage) + f64::from(t < bespoke.mercy_boon_until) + strain_fever_add, t, tennokai_heavy)
        + if bespoke.precision_live { active.bespoke.as_ref().map_or(0., |b| b.melee_precision_bonus) } else { 0. };
    // FEIGNED RETREAT / SWIFT CONCLUSION: a condition on the TARGET,
    // evaluated per instance because the target's health is falling
    // while the shot is being resolved.
    //
    // HEALTH, not the pools in front of it: a target still on its
    // shields or overguard is not below half HEALTH, and reading the
    // total would have turned this on at the start of every fight
    // against an Eximus.
    //
    // WHERE IT LANDS IS THE WEAPON'S CO BRACKET, and the Kunai's page
    // is what says so: "additive with Hornet Strike in basic Kunai
    // form, and multiplicative in Incarnon form. It is also additive
    // with Galvanized Strike in BOTH forms." Galvanized Strike IS the CO
    // bonus — so the rule is not two rules, it is one: this bonus goes
    // wherever CO goes. `gunco_bucket` routes it.
    let half_hp = if active.base_damage_below_half_health != 0.0
        && bodies[body_index].state.max_health > 0.0
        && bodies[body_index].state.health < 0.5 * bodies[body_index].state.max_health
    {
        active.base_damage_below_half_health
    } else {
        0.0
    };
    let base_damage = active.base_damage_bonus;
    let arc_ratio = (1.0 + base_damage + arcane_base_damage) / (1.0 + base_damage);
    // GunCO family — ONE machinery (wiki CO catalog; user
    // 2026-07-27): every source contributes rate × TARGET-COUNTER
    // into the same bracket, is scaled by the original-base
    // fraction (evolution flat damage excluded), and combines per
    // the weapon's CoBehavior, direct hits only. Sources differ
    // ONLY in their counter:
    //   Condition Overload (Galvanized Strike + innate, one merged
    //     rate since they share it) → distinct status TYPES;
    //   Secondary Shiver → live Cold STACKS (Frozen counts as 10).
    let co_mult = gunco_bucket(
        params, active, &mut bodies[body_index].debuffs, &mut *gal, t, base_damage, arcane_base_damage, arc_ratio,
        half_hp,
        co_base,
        crate::model::CoStage::Direct,
        active.co_behavior,
        None,
    );
    // The explosion's own, and only when it differs — an evolution
    // that raises the radial's damage without raising its CO base
    // (the Burston's +42) makes these two numbers diverge. Computed
    // beside the direct hit's so both read the SAME counters at the
    // same instant.
    // ...off the ACTIVE form. `active`, not `params`: in a cycle the two
    // differ for the whole base phase, and this line reading the outer
    // params gave a base-form shot the Incarnon's explosion (M32).
    let co_mult_radial = match &active.radial {
        // AN EXPLOSION carries no half-health term either — a
        // DIRECT-hit bonus, like the CO it rides beside.
        Some(r) if r.takes_condition_overload && r.co_base.stage() != crate::model::CoStage::MeleeSlam => gunco_bucket(
            params, active, &mut bodies[body_index].debuffs, &mut *gal, t, base_damage, arcane_base_damage, arc_ratio, 0.0,
            r.co_base, crate::model::CoStage::Radial, active.co_behavior, None,
        ),
        // A DETONATED GLAIVE IS A HEAVY ATTACK and its swing is not: Killing
        // Blow's term joins the explosion's bracket alone — *"increase the
        // damage of their mid-air explosion, but will not affect the damage of
        // the thrown weapon itself"* (wiki, Killing Blow).
        Some(r) if r.blast_kind == crate::model::BlastKind::InFlight => Gunco {
            bucket: (1.0 + base_damage + arcane_base_damage + heavy_attack_base_damage(active, true, arc, t))
                / (1.0 + base_damage),
            ..Default::default()
        },
        _ => Gunco { bucket: arc_ratio, ..Default::default() },
    };
    let co_mult_bomblet_contact = match active
        .cluster
        .as_ref()
        .and_then(|c| c.contact_co_behavior.map(|beh| (c, beh)))
    {
        Some((c, beh)) => gunco_bucket(
            params,
            active,
            &mut bodies[body_index].debuffs,
            &mut *gal,
            t,
            base_damage,
            arcane_base_damage,
            arc_ratio,
            0.0,
            crate::model::CoBase::unclamped(
                c.contact_co_base_fraction.unwrap_or(1.0),
                1.0,
                crate::model::CoStage::Direct,
            ),
            crate::model::CoStage::Direct,
            beh,
            None,
        ),
        None => Gunco { bucket: arc_ratio, ..Default::default() },
    };

    // Part FIRST, crit roll second: weak-point crit chance (Pistol
    // Acuity; Cascadia Accuracy under assumed-max) exists only on
    // the pellet that actually lands on a weak point.
    //
    // The landing spot is rolled PER PELLET, not per trigger pull: aiming at the head does not put every
    // pellet of a spread on it, so `headshot_pct` is a per-pellet
    // aim weight. Consequences that follow from this and are
    // deliberate: the Incarnon gauge charges per headshot PELLET
    // (multishot fills it faster), on-headshot buffs trigger from
    // any one pellet, and the reported headshot rate is
    // pellets/pellets. Do NOT "fix" this into a per-pull roll.
    // WHERE THIS PELLET LANDED. An aimed shot draws against the
    // scenario's aim weights; an UNAIMED attack draws against its own
    // flat chance, because `headshot_pct` describes the player and the
    // player is not pointing this one. Same helper the field's ticks
    // use, so the six strikes of one orb cannot answer differently.
    //
    // AN INSTANCE MULTISHOT ADDED takes its round's part rather than a draw of
    // its own: the round is the only thing that flew (`resolve::Rounds`).
    let (list, parts): (u8, &[BodyPart]) = match active.unaimed_headshot_chance {
        Some(_) => (1, &params.body_parts),
        // …AND WHILE THE BASE FORM CHARGES ITS GAUGE, the aim the scenario
        // gives that phase: a player aiming for weak points to fill it.
        None if params.cycle.is_some() && incarnon.in_base_form && !params.gauge_charging_body_parts.is_empty() => {
            (2, &params.gauge_charging_body_parts)
        }
        None => (0, &params.body_parts),
    };
    // INSIDE A LOCK-ON'S REACH THE ROUND PICKS ITS OWN SPOT: `(miss chance,
    // chance a head-aimed round keeps the head)` for this gap and the bodies
    // the rifles can take (`model::LockOn`). `None` on every other weapon.
    let lock = match active.lock_on.filter(|_| spatial.is_none()) {
        Some(l) => {
            let aim = params.aim_at.unwrap_or(params.target_at);
            let n = crate::rules::chain::acquired(body_at, params.player_at, aim, l.acquire_deg, l.range_m).len();
            l.at(params.gap(), u32::try_from(n).unwrap_or(u32::MAX))
        }
        None => None,
    };
    let cached_part = if follows && round_aim.list == list {
        parts.get(round_aim.part)
    } else {
        None
    };
    let m3d_sweep = ranged_m3d_owned.as_ref().or(melee_3d).filter(|m| !m.is_projectile);
    let sweep = spatial.and_then(|s| s.sweep.as_ref());
    let sweep_share = sweep.map(|s| s.share);
    let ignore_proxy = active.wave_ignore_headshot
        || (sweep_share.is_some() && active.melee_sweep.is_some_and(|m| m.ignore_headshot_bonus));
    let radial_view = spatial.filter(|s| s.impact.radial && !ignore_proxy)
        .and_then(|s| params.foe.body_part_for_proxy(s.impact.proxy, parts))
        .filter(|part| part.radial_preserves_crit)
        .map(|part| BodyPart { is_head: false, multiplier: 1., ..part.clone() });
    let spatial_part = spatial.map(|s| {
        if let Some(part) = &radial_view { return part; }
        if !s.impact.radial && !ignore_proxy {
            if let Some(part) = params.foe.body_part_for_proxy(s.impact.proxy, parts) { return part; }
        }
        let head = !s.impact.radial && !ignore_proxy
            && s.impact.part == 1
            && s.beam.as_ref().is_none_or(|b| b.kind.is_none() || (b.kind == Some(crate::scene::BeamContactKind::Radius)
                && active.bespoke.as_ref().is_some_and(|spec| spec.beam_radius_hits_nearest_part)));
        parts.iter().find(|p| p.is_head == head).unwrap_or(&parts[0])
    }).or_else(|| m3d_sweep.map(|m| {
        m.hits.first().map_or_else(
            || parts.iter().find(|p| !p.is_head).unwrap_or(&parts[0]),
            |hit| crate::scene::sweep_part(&params.foe, parts, hit, m.ignore_headshot_bonus),
        )
    }));
    let part = if active.bespoke.as_ref().is_some_and(|b| b.marked_volley.is_some()) && spatial.is_none() {
        parts.iter().find(|p| !p.is_head && !p.is_weak_point).unwrap_or(&parts[0])
    } else if let Some(p) = spatial_part { p } else { match cached_part {
        Some(p) => p,
        None => {
            let p = match active.unaimed_headshot_chance {
                Some(c) => unaimed_part(parts, c, &mut d.spine),
                None => pick_part(parts, &mut d.spine),
            };
            // …A HEAD IT LOSES lands on the body part the player weighs most.
            let p = match lock {
                Some((_, keep)) if p.is_head && keep < 1.0 && d.aim.next_f64() >= keep => {
                    let mut best_part = p;
                    let mut has_non_head = false;
                    for q in parts {
                        if !q.is_head
                            && (!has_non_head || !q.aim_weight.total_cmp(&best_part.aim_weight).is_lt())
                        {
                            best_part = q;
                            has_non_head = true;
                        }
                    }
                    best_part
                }
                _ => p,
            };
            round_aim.lock_miss = match lock {
                Some((m, _)) => m > 0.0 && d.aim.next_f64() < m,
                None => false,
            };
            round_aim.list = list;
            let mut pos = 0usize;
            for (idx, q) in parts.iter().enumerate() {
                if std::ptr::eq(q, p) {
                    pos = idx;
                    break;
                }
            }
            round_aim.part = pos;
            p
        }
    }
    };
    let shard_cc = if !bodies[body_index].debuffs.shard_proxies.is_empty() {
        let contact = spatial.filter(|s| !s.miss && !s.impact.radial && !s.redirected).map(|s| {
            let hit = s.impact;
            let start = hit.exit.minus(hit.point).normalized().map(|v| hit.point.along(v, -hit.travel));
            (hit.proxy, hit.point, start)
        }).or_else(|| m3d_sweep.and_then(|m| m.hits.first()).map(|h| (h.proxy, h.point, None)));
        contact.map_or(0.0, |(proxy, point, start)| bodies[body_index].debuffs.shard_proxies.iter()
            .map(|s| s.bonus(t, proxy, point, start)).fold(0.0, f64::max))
    } else { 0.0 };
    let shard_part;
    let part = if shard_cc > 0.0 {
        shard_part = BodyPart { is_weak_point: true, is_head: false, crit_bonus: false, multiplier: 1.0, ..part.clone() };
        &shard_part
    } else { part };
    let weakpoint_relative = if part.is_weak_point {
        active.weakpoint_crit_chance_relative + params.arcane.weakpoint_crit_chance_relative
    } else { 0.0 };
    let per_status_cc = active
        .bespoke
        .as_deref()
        .filter(|b| b.flat_crit_chance_per_status_type > 0.0)
        .map_or(0.0, |b| b.flat_crit_chance_per_status_type * f64::from(bodies[body_index].debuffs.distinct_statuses() as u32));
    let cc_pellet = effective_cc + shard_cc + active.unmodded_crit_chance * (weakpoint_relative + bf_cc_rel) + per_status_cc;
    // KING'S GAMBIT, the other half of the same bullet: "x0 Critical
    // Chance on Bodyshots". MULTIPLICATIVE, and the card's own note is
    // why it is applied here rather than folded into a bucket —
    // "Bodyshot modifier is multiplicative with all sources of Critical
    // Chance, effectively making non-headshot critical hits impossible".
    // A bucket term could be cancelled by enough crit chance; a x0 here
    // cannot, which is the whole perk.
    let cc_pellet =
        if part.is_head { cc_pellet } else { cc_pellet * active.bodyshot_crit_chance_multiplier };
    // GOTVA PRIME: an armed pellet's crit chance is SET, replacing the
    // modded value and the weak-point bonus alike — "Set Critical
    // Chance ignores all other modifiers, whether from mods or Warframe
    // abilities". The tier UPGRADE still runs on the result, which is
    // how Vigilante reaches a Tier-4 hit off it, so the lock binds the
    // chance and not the ceiling.
    let cc_pellet = cc_pellet + part.flat_crit_chance;
    let super_crit_fired = params.super_crit_on_status.is_some() && *super_crit_armed;
    let cc_pellet = match params.super_crit_on_status {
        Some(sc) if *super_crit_armed => {
            *super_crit_armed = false;
            sc.crit_chance
        }
        _ => cc_pellet,
    };
    let local_tiers = shard_cc as u32 + if super_crit_fired { 0 } else { part.flat_crit_chance as u32 };
    let tier = if let Some(base) = sweep.and_then(|s| s.crit_tier.get()) {
        base + local_tiers
    } else {
        let rolled = upgrade_crit_tier(roll_crit_tier(cc_pellet, &mut d.spine), active.crit_tier_upgrade_chance, &mut d.spine);
        if let Some(contact) = sweep { contact.crit_tier.set(Some(rolled.saturating_sub(local_tiers))); }
        rolled
    };
    let sweep_base_tier = tier.saturating_sub(local_tiers);
    let tier = tier.saturating_add_signed(part.crit_tier_bonus);
    // Headshot bonuses form an additive bracket that MULTIPLIES
    // the base multiplier (Enemy_Body_Parts, verbatim template:
    // 3 × (1 + Deadhead 30% + Target Acquired 75%) = 6.15x). A 1x
    // head still benefits (1 × 1.3). Acuity's Weak Point Damage is
    // ADDED to the part multiplier first (at 1.5× the listed value
    // on true weak points — wiki Pistol_Acuity: 3 + 3.5×1.5 =
    // 8.25x) and the bracket multiplies the sum. Rides the part
    // context into DoT snapshots.
    // The additive bracket, and the ONE weapon whose innate share is
    // not in it: "Cernos Prime's headshot bonus is unique and stacks
    // MULTIPLICATIVELY with Primary Deadhead's headshot bonus" — a
    // per-weapon anomaly carried on the weapon. On a 3x head with
    // Deadhead that is 3 x 1.3 x 1.5 = 5.85x against 5.4x additive.
    // LINGERING JUDGEMENT and SEQUENTIAL SKULLBUSTER are ADDITIVE:
    // "Headshot damage bonus stacks additively with Primary Deadhead's
    // headshot damage bonus", so they sum with the arcane's before the
    // bracket is spent — which is why a Deadhead build gets much less
    // than +50% out of one. They sit with the ARCANE's term because
    // that is the group the card names; no weapon carries both a
    // multiplicative innate and one of these.
    let streak_bonus = match params.headshot_streak {
        Some(s) if t < windows.streak => s.value,
        _ => 0.0,
    } + buff_total(active, crate::model::BuffGrant::HeadshotDamage, &mut *buff_stacks, t);
    // WHAT A HEAD WOULD BE WORTH, computed whether or not THIS pellet
    // found one: a RICOCHET rolls its own head, on another body, later
    // in the same shot, and it is worth exactly what a head is worth
    // here. Split out rather than duplicated so the two can never say
    // different things.
    let (hb_head, hi_head) = if active.headshot_bonus_multiplicative {
        (params.arcane.headshot_multiplier_bonus + streak_bonus, active.headshot_damage_bonus)
    } else {
        (
            params.arcane.headshot_multiplier_bonus + streak_bonus + active.headshot_damage_bonus,
            0.0,
        )
    };
    let marked_head = crate::data::abilities::marked_headshot_at(&params.abilities_now(), t);
    let hi_head = (1.0 + hi_head) * marked_head - 1.0;
    let (head_bonus, head_innate) =
        if part.is_head { (hb_head, hi_head) } else { (0.0, 0.0) };
    // …and the same arithmetic `part_factor` does below, for a head on
    // SOME OTHER body — whose own parts decide the multiplier, because a
    // formation may hold more than one kind of enemy.
    // PER PELLET, because each pellet is its own projectile with its own
    // flight. Filled on the first attack part that needs it and read by
    // the second, so the collision and the explosion are one flight.
    let mut ric_path: Option<Vec<(usize, bool)>> = None;
    let ric_head_brackets = (1.0 + hb_head, 1.0 + hi_head);
    let head_mult = active.headshot_multiplier.unwrap_or(part.location_multiplier(active.form.is_melee()));
    // WEAK POINT DAMAGE IS ADDED AT A RATE THE TWO FLAGS DECIDE, verbatim from
    // the wiki (Enemy Body Parts): a weak point that is ALSO a head takes it at
    // 1.5x, one that is not takes it at 1.0x, and a part that is no weak point
    // takes none of it however big its own multiplier.
    //
    //   (3 + 1.5 * (3.5 + 0.75)) = 9.375x   head weak point
    //   (3 + 1.0 * (3.5 + 0.75)) = 7.25x    weak point, not a head
    let no_headshot_bonus = active.ignore_headshot_bonus
        || active.bespoke.as_ref().is_some_and(|b| b.ignore_headshot_bonus)
        || m3d_sweep.is_some_and(|m| m.ignore_headshot_bonus)
        || (spatial.is_some() && active.wave_ignore_headshot);
    let wp_rate = weak_point_damage_rate(part);
    let wp_mult = if no_headshot_bonus {
        1.0
    } else {
        active.part_value_at(part, params, t,
            buff_total(active, crate::model::BuffGrant::WeakpointDamage, buff_stacks, t))
    };
    let part_factor = part.fixed_damage_multiplier * if no_headshot_bonus {
        1.0
    } else {
        wp_mult * (1.0 + head_bonus) * (1.0 + head_innate)
            * if part.is_head { 1. } else { 1. + active.bodyshot_damage_bonus }
    };
    // …AND WHAT AN ELECTRICITY OR GAS TICK IS WORTH WHERE IT LANDS: the
    // same brackets over a 1x base, acuity left out (`lands_on_a_part`).
    let head_landing = (1.0 + hb_head) * (1.0 + hi_head);
    let landing = if no_headshot_bonus { 1.0 } else { (1.0 + head_bonus) * (1.0 + head_innate) };
    // Wiki Critical_Hit §Critical Headshots: a crit on an eligible
    // >1x location doubles cd inside the tier formula (a cd_total
    // that INCLUDES Cold's flat bonus — freeze.yaml notes).
    let cd = if no_headshot_bonus { cd_total } else { part.critical_damage(head_mult, cd_total) };
    let crit_multiplier = crate::rules::critical::factor(tier, cd as f32) as f64;

    // Faction bonus (System A) is a total-damage multiplier applied
    // once per instance; DoT/status ticks apply it a SECOND time
    // (fm² below) — the wiki "double dip".
    // Secondary Surge (assumed-max): a FINAL multiplier on the shot,
    // multiplicative with Hornet Strike (wiki notes). Secondary
    // Fortifier is NOT here: it is a fact about the body at the moment
    // the damage lands, so `apply` decides it (M120).
    // Primary Compression's `multiplies` row rides the same slot, and
    // it is `active`'s rather than `params`' — the form being fired owns
    // it, because one arcane is worth +240% in the Torid's base form
    // and nothing in its Incarnon.
    // Primary Compression's `multiplies` row is NOT here: an adding CO's
    // recalculation omits it, so it joins `beside_adding_co` below.
    // …AND MELEE CAREEN, on the aimed body's own Cold. A body the hit
    // spreads to reads its own (`spread_hit`), so it is divided back out of
    // what the spread carries.
    let careen = careen_factor(params, &mut bodies[body_index].debuffs, t);
    let arc_final = params.arcane.final_multiplier * careen;

    // ---- ATTACK PARTS (MECHANICS §7) -------------------------
    // A projectile carries TWO instances where the weapon declares a
    // radial, resolved SEPARATELY because they ARE separate damage —
    // wiki (Laetum): "Initial hit and explosion apply status
    // separately". The per-stage bindings SHADOW the direct-hit names,
    // so the proc block below serves whichever is in flight. The radial
    // fires ONCE PER PULL where the weapon says so, from the ACTIVE
    // form (M32).
    // ---- WHERE THIS PELLET WENT (MECHANICS §11) --------------
    // Spread samples retain both angle and direction, including vertical scatter.
    // A spatial impact already supplies the hit and its detonation point.
    let check_planar_aim = spatial.is_none();
    let range = if check_planar_aim {
        params.range_to_centre()
    } else {
        0.0
    };
    let gap_m = spatial.map_or_else(
        || {
            params.scene_3d.as_ref().filter(|_| active.uses_melee_volume())
                .map_or_else(|| planar_position.map_or_else(|| params.gap(), |p| crate::rules::space::gap(p, params.target_at)), |s| s.aimed_melee_gap())
        },
        |s| s.impact.travel,
    );
    // HOW FAR THE TARGET ALREADY IS FROM THE AIM LINE, before a degree
    // of spread is added. Zero whenever the weapon points at it, which
    // is every fight this engine ran before aim became a place you
    // choose — and zero is what makes the whole clause below collapse
    // to what it was.
    let off_axis = aim_off_axis;
    if ranged_sampled_dev_phi.is_none() && !follows && pellet_idx > 0 { round_aim.round += 1; }
    // THE DEVIATION AND ITS DIRECTION ARE KEPT, not collapsed into
    // one scalar. How far the pellet passed the aimed body is the only
    // thing ONE body can be asked; a crowd asks WHERE, so both survive
    // to build the epicentre below.
    let beam_locked = lock.is_some() && active.lock_on.is_some_and(|l| l.beam_auto_lock);
    let (dev, phi) = if let Some(sampled) = ranged_sampled_dev_phi {
        sampled
    } else if spatial.is_some() || beam_locked { (0., 0.) } else { match spread {
        Some(s) if follows && !s.is_pinpoint() && range > 0.0 => (round_aim.dev, round_aim.phi),
        Some(s) if s.sampling.is_some() && !s.is_pinpoint() && range > 0.0 => s.sample(
            d.aim.next_f64(), d.blast_dir.next_f64(), d.aim.next_f64(),
            round_aim.round, active.base_multishot.max(1.0) as u32,
        ),
        Some(s) if !s.is_pinpoint() && range > 0.0 => {
            let dev = s.draw(d.aim.next_f64());
            // WHICH WAY IT WENT, drawn whenever the weapon points away
            // from the body OR there is a crowd.
            // Against one body only the magnitude decides anything;
            // with a crowd the side decides who is in the blast. Off
            // `blast_dir`, a stream of its own, so adding the draw
            // shifts no other roll — see `rules::rng::Draws`. No board ruler
            // sets an aim point, so nothing that was drawn from `aim`
            // before is drawn from it now either.
            let phi = if off_axis > 0.0 || !params.others.is_empty() {
                d.blast_dir.next_f64()
            } else {
                0.0
            };
            (dev, phi)
        }
        // A PINPOINT WEAPON POINTED ELSEWHERE still misses: no spread
        // does not mean no aim.
        _ => (0.0, 0.0),
    }
    };
    (round_aim.dev, round_aim.phi) = (dev, phi);
    let (off_axis_miss, aim_offset) = if check_planar_aim {
        if off_axis > 0.0 {
            let aim = params.aim_point();
            let projected = crate::rules::space::detonation_of_miss(
                crate::rules::space::muzzle(params.player_at, aim),
                aim,
                params.target_at,
                dev,
                phi,
            );
            (Some(projected), projected.distance_to(params.target_at))
        } else {
            // R*sin(deviation) is the ray distance without a basis.
            (None, crate::rules::space::miss_distance(range, dev))
        }
    } else {
        (None, 0.0)
    };
    // …AND A BODY IS A CIRCLE OF ONE RADIUS: hitting the circle is a
    // hit, so this is ray-versus-circle and nothing more
    // (`rules::space::miss_distance`). It asks only whether the pellet reached
    // the target; where on it a landed pellet went is `headshot_pct`'s
    // question, already pinned per pellet, and folding a silhouette's
    // height in here would ask that twice. `rules::space::BODY_RADIUS_M` is
    // the model's one free parameter.
    //
    // AT CONTACT THIS IS ALWAYS TRUE at any cone width, because the
    // muzzle is then one radius from the target's centre — a property
    // of the geometry rather than a special case in it.
    // …AND IT HAS TO REACH. A weapon's RANGE is a wall, not a ramp:
    // past it the shot does not exist and a target beyond takes
    // literally zero. The Phantasma's page lists *"Limited range of 20
    // meters"* and *"No Damage Falloff"* in one breath, which are two
    // separate facts.
    //
    // MEASURED TO THE SURFACE, like every distance a reader is shown:
    // `gap` is what the shot flies and what the arena prints, so "20 m"
    // is the number on the scene. `INFINITY` where none is declared.
    let contact = active.target_preference.is_some() && m3d_sweep.is_none() && sweep_share.is_none();
    let effective_range_m = active
        .ballistics
        .filter(|b| {
            active.orb.is_none()
                && b.explode_on_expiry
                && !b.explode_on_impact
                && b.max_life_seconds > 0.0
                && !active.range_m.is_finite()
        })
        .and_then(|b| active.projectile_speed_mps.map(|v| v * f64::from(b.max_life_seconds)))
        .unwrap_or(trace_range)
        + if tennokai && active.follow_through.is_some() { active.tennokai.range_m } else { 0.0 };
    let in_range = m3d_sweep.is_some() || contact || gap_m <= effective_range_m;
    let pellet_lands = if let Some(m) = m3d_sweep {
        !m.hits.is_empty()
    } else {
        spatial.is_some() || contact || (aim_offset <= crate::rules::space::BODY_RADIUS_M && in_range && !round_aim.lock_miss)
    };
    // WHERE THE ROUND WENT OFF — ONE EPICENTRE FOR THE WHOLE
    // EXPLOSION.
    //
    // NOT TWO. With the aimed body reading its falloff from the miss
    // distance and every OTHER body reading its distance from the aimed
    // body's SURFACE, a shot nine metres wide drops the aimed body's
    // damage by 61% and leaves the body two metres behind it taking a
    // direct hit's blast. Measured on the
    // wire before this landed: 7115 with the shot on target, 7120 with
    // it nine metres off.
    //
    // Hits use the model's facing surface; misses use the 3D ray's closest point.
    let det = if let Some(s) = spatial {
        crate::rules::space::Detonation {at: crate::rules::space::Vec2::new(s.impact.point.0[0], s.impact.point.0[2]), height_m:s.impact.point.0[1].abs()}
    } else if let Some(h0) = m3d_sweep.and_then(|m| m.hits.first()) {
        crate::rules::space::Detonation {
            at: crate::rules::space::Vec2::new(h0.point.0[0], h0.point.0[2]),
            height_m: h0.point.0[1].abs(),
        }
    } else if pellet_lands {
        crate::rules::space::Detonation {
            at: crate::rules::space::detonation_point(params.target_at, params.player_at),
            height_m: 0.0,
        }
    } else {
        match off_axis_miss {
            Some(miss) => miss,
            None => {
                let aim = params.aim_point();
                crate::rules::space::detonation_of_miss(
                    crate::rules::space::muzzle(params.player_at, aim),
                    aim,
                    params.target_at,
                    dev,
                    phi,
                )
            }
        }
    };
    if pellet_lands {
        *landed_this_shot = true;
    }
    // A PELLET THAT WENT NOWHERE IS STILL SOMETHING THAT HAPPENED.
    //
    // Three exits below produce no damage at all — outside the cone,
    // out of the weapon's range, an explosion that reached nobody — and
    // until this landed they produced no ROW either, so "why did a
    // three-pellet shot pop two numbers" had no answer anywhere in the
    // ledger. It is not a per-pellet row: on every official ruler the
    // target is at contact and this never fires at all.
    //
    // THE ARRIVAL ITSELF IS NOT A ROW. It was, for an afternoon, with
    // the flight on it — how far the round went, what was left of the
    // reach and of the punch-through budget. Against a target at
    // contact that is one row per pellet saying "it arrived, 0.00 m",
    // which is half the stream to say nothing, and the owner took it
    // back out the same day. What it was going to answer —
    // which numbers are one arrival — is still answerable from the shot
    // they share; what is genuinely lost is the flight, and no scenario
    // this app ships makes that a number worth a row.
    if rec.is_on() && m3d_sweep.is_none() {
        if !in_range {
            // OUT OF RANGE IS NOT A MISS in the aiming sense — the
            // round never arrived, so its explosion does not go off
            // either. Both facts are the same sentence to a reader.
            rec.push(t, Some(body_index as u16), crate::record::Kind::Miss {
                reason: "out of the weapon's range",
            });
        } else if !pellet_lands {
            rec.push(t, Some(body_index as u16), crate::record::Kind::Miss {
                reason: "outside the cone",
            });
        }
    }
    if let Some(cast) = active.glass_cast {
        if !radial_only && !bespoke.glass_cast_fired {
            bespoke.glass_cast_fired = true;
            if !pellet_lands { return; }
            let at = bodies[body_index].state.at;
            let center = spatial.map(|s| s.impact.point).or_else(|| m3d_sweep.and_then(|m| m.hits.first().map(|h| h.point)));
            if let Some(burst) = active.radial {
                for (i, body) in bodies.iter_mut().enumerate() {
                    let inside = match (&arena.scene_3d, center) {
                        (Some(scene), Some(point)) => scene.distance_to_body(point, i) <= cast.radius_m,
                        _ => arena.melee_area_distance(body_index, i, at.distance(body.state.at), cast.radius_m).is_some(),
                    };
                    if inside && body.state.phase == Phase::Physical && body.state.overguard <= 0.0 {
                        body.state.glass = Some(Box::new(target_state::Glass {
                            expires: t + cast.duration_seconds, burst,
                            outer: cast.outer_weights.scale(burst.modified_base),
                        }));
                    }
                }
                r.pellets += 1;
            }
        }
        return;
    }
    // M127: contact feeds an entity; only that entity deals damage.
    if active.blob.is_some() {
        if pellet_lands {
            *live.blob_contact = Some((round_aim.part, part.is_head, part.is_weak_point,
                part.is_head && part.crit_bonus && part.multiplier > 1.0));
            r.pellets += 1;
        }
        return;
    }
    // A THROWN GLAIVE'S BOUNCES — docs/MELEE.md §10. Decided once for the
    // pellet, before anything goes off, because the detonation reads where the
    // glaive stopped and the bounce explosions read where it turned.
    //
    // A BOUNCE IS A BODY IT CANNOT PASS: the first one stops it on the line and
    // is its first bounce, then it reflects (`bounce_path`) off one body after
    // another until its count is spent. A glaive that passes every body bounces
    // off nothing, since this arena has no walls. One that is detonated is called
    // home at its first, so it makes no more.
    let mut glaive_stop_along: Option<f64> = None;
    let mut bounce_blasts: Vec<crate::rules::space::Vec2> = Vec::new();
    if let Some(tb) = active.thrown_bounce {
        if pellet_lands && pellet_idx == 0 {
            if let Some(m) = m3d_sweep {
                if !m.glaive_pierced && !m.hits.is_empty() {
                    if tb.explosion_chance > 0.0 {
                        for h in &m.hits {
                            if d.spine.chance(tb.explosion_chance) {
                                bounce_blasts.push(crate::rules::space::Vec2::new(h.point.0[0], h.point.0[2]));
                            }
                        }
                    }
                    let rp: Vec<(usize, bool)> = m.hits.iter().skip(1).map(|h| (h.body, h.part == 1)).collect();
                    ric_path = Some(rp);
                }
            } else {
                let aim = params.aim_point();
                let muzzle = crate::rules::space::muzzle(params.player_at, aim);
                let walk = crate::rules::space::traverse(
                    muzzle,
                    crate::rules::space::Vec2::new(aim.x - muzzle.x, aim.y - muzzle.y),
                    body_at,
                    params.pierce_with(pierce_live_m),
                    params.projectile_width_m,
                );
                if let Some(stop) = walk.stopped_in {
                    let (dx, dy) = (aim.x - muzzle.x, aim.y - muzzle.y);
                    let len = crate::rules::math::Portable::hypot_portable(dx, dy).max(1e-12);
                    let b = body_at[stop];
                    glaive_stop_along = Some(
                        ((b.x - muzzle.x) * dx + (b.y - muzzle.y) * dy) / len - crate::rules::space::BODY_RADIUS_M,
                    );
                    let hops = if detonates || recalls || active.embed.is_some_and(|e| e.hover_seconds.is_some()) || tb.bounces <= 1 {
                        Vec::new()
                    } else {
                        crate::rules::space::bounce_path(
                            params.player_at,
                            body_at,
                            stop,
                            tb.bounces - 1,
                            // WHERE ON THE BODY IT LANDED — `bounce_path`'s one assumption.
                            d.spine.next_f64() * 2.0 - 1.0,
                        )
                    };
                    if tb.explosion_chance > 0.0 {
                        if d.spine.chance(tb.explosion_chance) {
                            bounce_blasts.push(body_at[stop]);
                        }
                        for &body in &hops {
                            if d.spine.chance(tb.explosion_chance) {
                                bounce_blasts.push(body_at[body]);
                            }
                        }
                    }
                    let mut rp = Vec::with_capacity(hops.len());
                    for b in hops {
                        rp.push((b, false));
                    }
                    ric_path = Some(rp);
                }
            }
        }
    }
    // A TERMINAL BLAST GOES OFF WHERE THE ROUND DISSIPATES, not on the
    // first body it touched — see `data::weapons::BlastKind` and
    // MEASUREMENTS M53. The budget buys MATERIAL,
    // so the round crosses bodies until it cannot get out of one and
    // detonates there; what is left over when it clears them all is
    // spent as flight, since this arena has no wall to stop it.
    // With no punch through nothing moves.
    //
    // Only on a pellet that LANDS. One that missed never touched
    // anything to punch through, so where it ends up is the ordinary
    // miss geometry's question and is left to it.
    // A SLAM GOES OFF AT THE WIELDER'S OWN FEET, whatever the swing
    // touched — which is what makes it the one melee attack with no
    // reach problem: nothing has to be hit for it to detonate, and the
    // 2.5 m a hammer swings has nothing to do with the 10 m the floor
    // does. It is checked FIRST because it does not care whether the
    // pellet landed.
    let player_slam_at = melee_3d.map_or(params.player_at, |m| {
        crate::rules::space::Vec2::new(m.player_pos.0[0], m.player_pos.0[2])
    });
    let swing_slam = swing.as_ref().is_some_and(|h| h.slam_multiplier.is_some()) && active.slam.is_some();
    let det = match active.radial {
        Some(r) if r.blast_kind == crate::model::BlastKind::Slam => {
            crate::rules::space::Detonation { at: player_slam_at, height_m: 0.0 }
        }
        _ if swing_slam => {
            crate::rules::space::Detonation { at: player_slam_at, height_m: 0.0 }
        }
        Some(r) if (pellet_lands || m3d_sweep.is_some_and(|m| m.glaive_blast.is_some())) && r.blast_kind == crate::model::BlastKind::InFlight => {
            if let Some(gb) = m3d_sweep.and_then(|m| m.glaive_blast) {
                crate::rules::space::Detonation {
                    at: crate::rules::space::Vec2::new(gb.0[0], gb.0[2]),
                    height_m: gb.0[1].abs(),
                }
            } else {
                let aim = params.aim_point();
                let stop_cap = match glaive_stop_along {
                    Some(s) => s.min(active.range_m),
                    None => active.range_m,
                };
                crate::rules::space::Detonation {
                    at: crate::rules::space::best_detonation(
                        det.at,
                        crate::rules::space::muzzle(params.player_at, aim),
                        aim,
                        body_at,
                        r.radius_m,
                        // NO FURTHER THAN THE BODY IT COULD NOT PASS.
                        stop_cap,
                    ),
                    height_m: det.height_m,
                }
            }
        }
        Some(r) if pellet_lands && r.blast_kind == crate::model::BlastKind::Terminal => {
            let aim = params.aim_point();
            crate::rules::space::Detonation {
                at: crate::rules::space::dissipation_point(
                    det.at,
                    crate::rules::space::muzzle(params.player_at, aim),
                    aim,
                    body_at,
                    // …WITH WHAT A LIVE GRANT ADDS, the line `land_the_shot`
                    // walked for this shot's `struck`.
                    params.pierce_with(pierce_live_m),
                    params.projectile_width_m,
                ),
                height_m: det.height_m,
            }
        }
        _ => det,
    };
    // A COMBO SWING THAT ENDS ON A SLAM fires the weapon's own, and
    // it REPLACES the attack's radial rather than joining it: a light
    // melee attack has no explosion of its own, so there is never a
    // second one to conflict with, and one radial stage per shot is
    // what the loop is built around.
    let swing_slam_mult = match swing.as_ref() {
        Some(h) => h.slam_multiplier,
        None => None,
    };
    let attack_radial = match (swing_slam_mult, active.slam) {
        (Some(k), Some(slam)) => {
            let scale = k + (1. - k) * active.melee_perks.stance_slam_flat_fraction;
            Some(crate::build::loadout::ResolvedRadial {
                damage: slam.damage.scale(scale),
                modified_base: slam.modified_base * scale,
                ..slam
            })
        }
        _ => match active.radial {
            Some(r) => Some(active.piled_radial(r, windows, t)),
            None => None,
        },
    };
    let expiry_only_fuse_m = active
        .ballistics
        .filter(|b| active.orb.is_none() && b.explode_on_expiry && !b.explode_on_impact && b.max_life_seconds > 0.0)
        .and_then(|b| active.projectile_speed_mps.map(|v| v * f64::from(b.max_life_seconds)));
    let miss_fuse = expiry_only_fuse_m.or_else(|| active.range_fuse());
    let det = match (miss_fuse, spatial) {
        (Some(fuse_m), None) if !pellet_lands => {
            let aim = params.aim_point();
            let muz = crate::rules::space::muzzle(params.player_at, aim);
            crate::rules::space::Detonation {
                at: muz.toward(aim, fuse_m),
                height_m: 0.0,
            }
        }
        _ => det,
    };
    let under_arming = active.ballistics.is_some_and(|b| {
        b.arming_distance_m > 0.0 && spatial.map_or_else(
            || params.range_to(det.at) < f64::from(b.arming_distance_m),
            |s| s.impact.travel < f64::from(b.arming_distance_m),
        )
    });
    let early_impact_dud = !spatial.is_some_and(|s| s.remote_detonation)
        && expiry_only_fuse_m.is_some_and(|fuse_m| {
            let remote_planar = spatial.is_none()
                && active.bespoke.as_deref().is_some_and(|b| b.remote_airburst);
            if remote_planar {
                let manual_s = active.tenno.state.airborne_detonation_seconds;
                if manual_s > 0.0 {
                    active.projectile_speed_mps.is_some_and(|v| v * manual_s >= params.gap())
                } else {
                    params.gap() <= 0.75
                }
            } else {
                spatial.map_or(pellet_lands && params.gap() < fuse_m, |s| s.impact.travel + 1e-6 < fuse_m)
            }
        });
    let planar_dissolve = spatial.is_none() && !radial_only && active.impact_explosion
        .is_some_and(|b| b.dissolves_projectile && d.extra.chance(b.chance));
    let dissolved = planar_dissolve || spatial.is_some_and(|s| s.dissolving_blast.is_some());
    let attack_radial = if spatial.is_some_and(|s| s.dissolving_blast == Some(true)) {
        active.impact_explosion.map(|b| b.part)
    } else if dissolved { None } else { attack_radial };
    let struck = if planar_dissolve || beam_locked { &struck[..struck.len().min(1)] } else { struck };
    let head_embed_suppresses_radial = pellet_lands
        && part.is_head
        && !no_headshot_bonus
        && active.embed.is_some_and(|e| e.head_only);
    let attached = spatial.map_or(pellet_lands && struck.len() <= 1, |s| !s.unattached);
    let child = spatial.and_then(|s| s.child);
    let radial_stage = if let Some((packet, c)) = child.zip(active.cluster) {
        Some(match packet {
            super::spatial::ChildPacket::Contact => c.contact,
            super::spatial::ChildPacket::Blast => c.blast,
        })
    } else { match attack_radial.map(|r| r.for_attachment(attached)) {
        _ if skip_radial || under_arming || early_impact_dud || head_embed_suppresses_radial || spatial.is_some_and(|s| s.impact_pulse) => None,
        Some(r) if pellet_lands && !r.on_direct_hit && spatial.is_none_or(|s| !s.splash) => None,
        Some(r) if !r.takes_multishot && multishot_copy => None,
        // A THROW NOBODY DETONATES explodes not at all.
        Some(r) if r.blast_kind == crate::model::BlastKind::InFlight && !detonates => None,
        other => other,
    } };
    let stance_slam = !tennokai_heavy
        && active.slam.is_some()
        && swing_slam_mult.is_some();
    let radial_mult = if stance_slam {
        (if active.spends_combo || active.stance_slam_combo_scales { combo_multiplier } else { 1.0 })
            * (1.0 + active.slam_damage)
    } else if matches!(radial_stage, Some(r) if r.blast_kind == crate::model::BlastKind::InFlight) {
        // THE DETONATION TAKES THE COUNTER AND THE THROW DOES NOT — *"Only
        // explosive damage will use the Combo Multiplier"* (wiki, Melee, 26.0.7).
        let tk_dmg = if tennokai {
            1.0 + if active.tennokai.damage_needs_chain && !tennokai_chained {
                0.0
            } else {
                active.tennokai.damage
            }
        } else {
            1.0
        };
        swing_mult * combo_multiplier * tk_dmg
    } else if matches!(radial_stage, Some(r) if r.blast_kind == crate::model::BlastKind::Slam) {
        swing_mult * (1.0 + active.slam_damage)
    } else {
        swing_mult
    };
    let mut radial_stage = match radial_stage {
        Some(r) if (radial_mult - 1.0).abs() > 1e-12 => Some(crate::build::loadout::ResolvedRadial {
            damage: r.damage.scale(radial_mult),
            modified_base: r.modified_base * radial_mult,
            ..r
        }),
        other => other,
    };
    if let (Some(r), Some(b)) = (radial_stage.as_mut(), active.bespoke.as_deref()) {
        if b.clip_explosion_bonus_per_round > 0.0 && bespoke.clip_rounds_consumed > 0.0 {
            let clip_mult = 1.0 + b.clip_explosion_bonus_per_round * bespoke.clip_rounds_consumed;
            r.damage = r.damage.scale(clip_mult);
            r.modified_base *= clip_mult;
        }
        if let Some(sc) = b.slam_capacitor.filter(|_| bespoke.slam_capacitor_stacks > 0 && r.blast_kind == crate::model::BlastKind::Slam) {
            let n = f64::from(std::mem::take(&mut bespoke.slam_capacitor_stacks));
            let slam_mult = 1.0 + sc.damage_bonus_per_stack * n;
            r.damage = r.damage.scale(slam_mult);
            r.modified_base *= slam_mult;
            r.radius_m += sc.radius_per_stack_m * n;
        }
    }
    let spatial_children = spatial.is_some() && active.bespoke.as_ref().is_some_and(|b| b.cluster_flight.is_some());
    let cluster = if radial_stage.is_some() && !dissolved && !spatial_children {
        active.cluster
    } else {
        None
    };
    let bomblets = match cluster {
        Some(c) => c.count.round().clamp(0.0, 20.0) as usize,
        None => 0,
    };
    let shockwave = match active.shockwave {
        Some(sw)
            if pellet_idx == 0
                && radial_stage.is_some()
                && match swing.as_ref() {
                    Some(h) if h.slam_multiplier.is_some() => h.sends_shockwave || sw.all_slams,
                    _ => matches!(active.radial, Some(r) if r.blast_kind == crate::model::BlastKind::Slam),
                } =>
        {
            Some(sw)
        }
        _ => None,
    };
    let shock_radial = match (shockwave, radial_stage) {
        (Some(sw), Some(r)) => {
            let mut base_rad = active
                .melee_profiles
                .get("shockwave")
                .and_then(|p| p.radial)
                .map_or(r, |mut custom| {
                    let shock_mult = (if (active.spends_combo || tennokai_heavy) && active.combo_damage_applies {
                        combo_multiplier
                    } else {
                        1.0
                    }) * (1.0 + active.slam_damage);
                    if (shock_mult - 1.0).abs() > 1e-12 {
                        custom.damage = custom.damage.scale(shock_mult);
                        custom.modified_base *= shock_mult;
                    }
                    custom
                });
            base_rad.radius_m = sw.width_m / 2.0;
            Some(base_rad)
        }
        _ => None,
    };
    let impact_radial_stage = match active.impact_radial {
        Some(r) if spatial.map_or(!radial_only, |s| s.impact_pulse)
            && (r.takes_multishot || !multishot_copy) => Some(r),
        _ => None,
    };
    let is_any_slam = swing_slam || matches!(active.radial, Some(r) if r.blast_kind == crate::model::BlastKind::Slam);
    let melee_extra_rad = if !radial_only && pellet_idx == 0 {
        if is_any_slam {
            active.secondary_slam.map(|s| {
                let m = (if s.combo_scales && active.spends_combo { combo_multiplier } else { 1.0 })
                    * (1.0 + active.slam_damage);
                (
                    crate::build::loadout::ResolvedRadial {
                        damage: s.damage.scale(m),
                        modified_base: s.modified_base * m,
                        ..s
                    },
                    true,
                )
            })
        } else if (active.spends_combo || tennokai_heavy) && !active.form.is_throw() {
            active.heavy_radial.map(|s| {
                let m = (if s.combo_scales { combo_multiplier } else { 1.0 }) * (1.0 + active.slam_damage);
                (
                    crate::build::loadout::ResolvedRadial {
                        damage: s.damage.scale(m),
                        modified_base: s.modified_base * m,
                        ..s
                    },
                    true,
                )
            })
        } else {
            None
        }
    } else {
        None
    };
    let ie_extra_rad = active.impact_explosion.and_then(|b| {
        let (chance, ie_rad) = (b.chance, b.part);
        if b.dissolves_projectile { return planar_dissolve.then_some((ie_rad, false)); }
        let primary_impact = !radial_only
            && pellet_lands
            && spatial.is_none_or(|s| !s.impact.radial && s.contact == 0);
        (primary_impact && d.extra.chance(chance)).then_some((ie_rad, false))
    });
    let pod_count = match active.glaive_pods {
        Some(gp) if !radial_only && pellet_idx == 0 => {
            let on_hit = u32::from(pellet_lands && gp.on_hit_chance > 0.0 && d.extra.chance(gp.on_hit_chance));
            let on_det = if detonates && radial_stage.is_some() { gp.on_detonate_count } else { 0 };
            (on_hit + on_det) as usize
        }
        _ => 0,
    };
    let first_shock = 1 + usize::from(radial_stage.is_some()) + 2 * bomblets;
    let first_bounce = first_shock + match shockwave {
        Some(sw) => (sw.lines * sw.explosions) as usize,
        None => 0,
    };
    let first_impact_radial = first_bounce + bounce_blasts.len();
    let first_melee_extra = first_impact_radial + usize::from(impact_radial_stage.is_some());
    let first_ie_extra = first_melee_extra + usize::from(melee_extra_rad.is_some());
    let first_pod_extra = first_ie_extra + usize::from(ie_extra_rad.is_some());
    let n_stages = first_pod_extra + pod_count;
    // MELEE DUPLICATE: every stage has a REPLAY slot after it, which runs only
    // when the stage armed it — a base (yellow) crit that did not kill, won
    // on the card's chance. The replay is the same instance with its crit and
    // status rolled anew (wiki, Extra Hit) and arms nothing itself.
    let mut replay_armed = false;
    for slot in 0..2 * n_stages {
        let stage = slot / 2;
        // RadialOnMissImpactBehavior re-enters before the direct packet (0x016e6ae0).
        let stage = if active.radial_first && radial_stage.is_some() && stage < 2 { 1 - stage } else { stage };
        let replay = slot % 2 == 1;
        if replay && !std::mem::take(&mut replay_armed) {
            continue;
        }
        let t = if stage >= first_shock && stage < first_bounce {
            let step_delay = match shockwave {
                Some(sw) if sw.step_interval_seconds > 0.0 => {
                    f64::from(((stage - first_shock) as u32) % sw.explosions.max(1))
                        * sw.step_interval_seconds
                }
                _ => 0.0,
            };
            if shot.t + step_delay >= params.duration_seconds {
                continue;
            }
            shot.t + step_delay
        } else {
            shot.t
        };
        let is_inline_radial = stage >= first_melee_extra;
        let rad = match stage {
            s if s >= first_pod_extra => active.glaive_pods.map(|gp| gp.explosion),
            s if s >= first_ie_extra => ie_extra_rad.map(|(r, _)| r),
            s if s >= first_melee_extra => melee_extra_rad.map(|(r, _)| r),
            s if s >= first_impact_radial => impact_radial_stage,
            // FIRST, because without a detonation the first bounce is stage 1.
            s if s >= first_bounce => match active.thrown_bounce {
                Some(tb) => Some(tb.explosion),
                None => None,
            },
            0 => None,
            1 => radial_stage,
            s if s >= first_shock => shock_radial,
            s => match cluster {
                Some(c) => Some(if s % 2 == 0 { c.contact } else { c.blast }),
                None => None,
            },
        };
        let throw_explosion = (stage == 1 && radial_stage.is_some())
            || (first_bounce..first_impact_radial).contains(&stage);
        let rad = if throw_factor != 1.0 && throw_explosion {
            rad.map(|r| r.with_throw_factor(throw_factor))
        } else { rad };
        let det = if stage >= first_melee_extra && stage < first_ie_extra && melee_extra_rad.is_some_and(|(_, at_feet)| at_feet) {
            crate::rules::space::Detonation { at: player_slam_at, height_m: 0.0 }
        } else if stage >= first_impact_radial {
            det
        } else if stage >= first_bounce {
            crate::rules::space::Detonation {
                at: bounce_blasts[stage - first_bounce],
                height_m: 0.0,
            }
        } else if stage >= first_shock && stage < first_bounce {
            match shockwave {
                Some(sw) => crate::rules::space::Detonation {
                    at: sw
                        .epicentres(player_slam_at, params.aim_point())
                        .nth(stage - first_shock)
                        .unwrap_or(det.at),
                    height_m: det.height_m,
                },
                None => det,
            }
        } else {
            det
        };
        let direct = rad.is_none();
        let ground_finisher = swing.as_ref().is_some_and(|h| h.event_timing.is_some_and(|e| e.ground_finisher));
        if ground_finisher && !direct { continue; }
        if radial_only && direct { continue; }
        if !is_inline_radial && spatial.is_some_and(|s| s.impact.radial == direct) { continue; }
        let body_index = if direct || (is_inline_radial && spatial.is_some()) || melee_3d.is_none() { body_index } else { 0 };
        let params = if direct || (is_inline_radial && spatial.is_some()) || melee_3d.is_none() { params } else { arena };
        // EVERY INSTANCE RE-READS THE TARGET — not every shot, and not
        // even every pellet.
        //
        // A pellet that carries an explosion is TWO instances, and the
        // explosion settles against the state its own collision left
        // one instant earlier: a weapon forcing a Viral proc on both
        // halves pops `200 / 1,200 / 450 / 1,500`, which is the ladder
        // read at 0 / 1 / 2 / 3 stacks. Reading it once per pellet gave
        // `200 / 600 / 450 / 1,350` — each explosion sharing its
        // collision's snapshot, a step behind all fight. It is a few
        // per cent on a status build, always in the direction of "this
        // build is good", and invisible in every mean this engine
        // reports; the combat record is what made it visible, because
        // the row states the stacks it read.
        // `a_volley_settles_pellet_by_pellet_and_each_instance_re_reads_the_target`
        // is the golden test.
        rec.begin_instance();
        let mit = bodies[body_index].debuffs.amps(
            t,
            status_damage,
            active.armor_strip_per_puncture,
            params.squad.enemy_armor_multiplier,
        );
        // …AND WHAT THE SHOOTER HAD UP, for THIS instance. The same
        // rule as the line above, on the other side of the fight: a
        // volley changes the SHOOTER's state too — Secondary Enervate
        // stacks on a headshot, so pellet 1's hit is what pellet 2
        // reads — and it was sampled once at the shot and stamped on
        // every row of it.
        //
        // That made the panel say something its own numbers denied: two
        // rows one pellet apart showed the same buffs and the same
        // stacks on the target, and one carried a Condition Overload
        // bracket the other did not, because the factor was current and
        // the column was not. A state column that does not match the
        // number beside it is worse than no column.
        let sniper_resets = active
            .bespoke
            .as_deref()
            .and_then(|b| b.scoped_combo)
            .is_some_and(|c| c.resets_completely);
        if rec.wants(t) {
            let stacks = sample_stacks(
                params, rec_roster, t, &mut *arc, &mut *gal, &mut *buff_stacks,
                &windows.crit_on_headshot_stacks, windows.crit_on_headshot, windows.weakpoint_buff,
                windows.fire_rate_after_reload,
                windows.base_damage_after_reload, windows.base_damage_eximus,
                windows.streak, tendril.count, crit_per_hit.stacks, bar,
                combo_at_with_reset(combo_spec, params.combo_held, sniper_resets, sniper_combo.count, sniper_combo.last_hit, t)
                    + u32::from(direct && pellet_lands && active.sniper_combo.is_some() && params.combo_builds),
                melee_combo,
                incarnon.incarnon_until,
        *influence_until,
            );
            rec.set_stacks(stacks);
        }
        // A MISSED PELLET DEALS NOTHING AND DOES NOTHING. Skipping the
        // stage rather than zeroing its damage is the whole point: the
        // status draw, the gauge charge, the on-hit buffs and the combo
        // count all live inside it, and a hit that dealt zero is not
        // what a miss is.
        //
        // A BEAM THAT STRUCK NOBODY THEREFORE DEALS NOTHING, which is
        // the owner's own rule read straight: *"if it
        // hits, it hits; if it does not, it is zero"*. What it does NOT
        // do yet is leave its damage sphere on the floor where it
        // landed — see docs/UNMODELLED.md. Trying it by keeping the
        // instance alive and zeroing the damage made a MISS proc
        // status, charge the gauge and feed the on-kill buffs, which is
        // what the paragraph above exists to prevent.
        if direct && !pellet_lands {
            continue;
        }
        // A range fuse can still put a target inside the blast.
        if !in_range
            && miss_fuse.is_none()
            && rad.is_none_or(|r| r.blast_kind != crate::model::BlastKind::Slam)
        {
            continue;
        }
        // …AND THE EXPLOSION STILL GOES OFF. A missed grenade lands
        // beside the target rather than vanishing, so the radial is
        // resolved from where the pellet actually crossed — which is
        // the first thing in this engine that ever gave the explosion's
        // own falloff a distance to read. Past the blast
        // radius there is no explosion to resolve at all.
        if let Some((s, r)) = spatial.zip(rad) {
            if r.falloff_at(s.impact.radial_distance) <= 0.0 {
                continue;
            }
        }
        if let Some(r) = rad.filter(|_| spatial.is_none()) {
            // DOES IT REACH ANYBODY? Asked of the whole formation
            // and not of the AIMED body: a wide shot that leaves that
            // one body out of range still detonates on the bodies
            // standing where it landed. Asked with
            // `blast_reach(aim_offset)`, the same reach the damage
            // below uses, or it fires one body radius early.
            let mut reaches_any = r.falloff_at(crate::rules::space::blast_reach(det.distance_to(params.target_at))) > 0.0;
            if !reaches_any {
                for f in &params.others {
                    if r.falloff_at(crate::rules::space::blast_reach(det.distance_to(f.at))) > 0.0 {
                        reaches_any = true;
                        break;
                    }
                }
            }
            if !reaches_any {
                continue;
            }
        }
        // Instance values — the shadowing happens here. The explosion
        // rolls its own crit tier off its own crit chance, and the live
        // crit buffs reach it: the relative ones scale ITS base, the
        // absolute ones add flat. Under AssumedMax those same bonuses
        // arrive through the mod bucket in `r.crit_chance`, so this is
        // what makes the two policies agree about one mod.
        // THIS PROJECTILE'S OWN VECTOR, when the weapon has one per
        // projectile. `pellet_idx` wraps, so a multishot source that
        // did add projectiles would cycle the elements again rather
        // than run off the end of the list.
        let own = if variants.is_empty() {
            None
        } else {
            Some(pellet_idx as usize % variants.len())
        };
        let radial_spatial = (!direct).then(|| spatial.filter(|s| s.impact.radial)).flatten();
        let radial_is_head = radial_spatial.is_some_and(|s| s.impact.part == 1);
        let radial_is_weakpoint = radial_is_head
            || radial_spatial
                .and_then(|s| params.foe.body_part_for_proxy(s.impact.proxy, parts))
                .is_some_and(|p| p.is_weak_point);
        let mut radial_damage = None;
        let (base_vector, tier) = match &rad {
            None if replay => (
                match own {
                    Some(i) => &variants[i].0,
                    None => qvec,
                },
                upgrade_crit_tier(roll_crit_tier(cc_pellet, &mut d.spine), active.crit_tier_upgrade_chance, &mut d.spine).saturating_add_signed(part.crit_tier_bonus),
            ),
            None => (
                match own {
                    Some(i) => &variants[i].0,
                    None => qvec,
                },
                tier,
            ),
            Some(r) if r.fixed_damage => {
                let prepared = live.radial_damage.get(&r.damage, None);
                radial_damage = Some(&prepared.summary);
                (&r.damage, 0)
            }
            Some(r) => {
                // NO `weakened_cc` here. Puncture's Weakened is a flat
                // crit-chance buff on the VICTIM, and the wiki states
                // its one exclusion outright: "This is a flat critical
                // chance buff (like Arcane Avenger), but does not apply
                // to Area of Effect damage or Warframe abilities"
                // (Damage/Puncture_Damage). An explosion is Area of
                // Effect damage, so it does not get it — the lingering
                // field never did, and the radial's copy of this line
                // was the odd one out.
                // Weak-point relative crit chance (`0xF6`: Acuity / Cascadia
                // Accuracy) runs in `EvalCritAndPacketUpgrades` after the
                // radial HitProxy rollback, gated only on `IsWeakpointProxy`.
                let radial_wp_cc_rel = if radial_is_weakpoint {
                    active.weakpoint_crit_chance_relative + params.arcane.weakpoint_crit_chance_relative
                } else {
                    0.0
                };
                let rcc = match r.critical_inputs {
                    Some(inputs) => inputs.chance(crit_chance_relative + bf_cc_rel + radial_wp_cc_rel, flat_crit),
                    None => r.crit_chance + flat_crit + r.base_crit_chance * (crit_chance_relative + bf_cc_rel + radial_wp_cc_rel),
                };
                // The set promotes a critical hit "from Primary
                // Weapons" with no qualifier about which attack part
                // made it, and the direct hit and the lingering field
                // both get it — an explosion left out would be an
                // artifact of where the code was edited, not a rule.
                let t2 = upgrade_crit_tier(
                    roll_crit_tier(rcc + if part.radial_preserves_crit { part.flat_crit_chance } else { 0. }, &mut d.spine),
                    active.crit_tier_upgrade_chance,
                    &mut d.spine,
                );
                let rq = match own {
                    Some(i) => &variant_rad[i],
                    None => {
                        let prepared = live.radial_damage.get(&r.damage, Some(r.modified_base));
                        radial_damage = Some(&prepared.summary);
                        &prepared.vector
                    }
                };
                (rq, t2.saturating_add_signed(part.crit_tier_bonus))
            }
        };
        let fixed_stage = rad.is_some_and(|r| r.fixed_damage);
        let stage_mb = match &rad {
            None => modded_base,
            Some(r) => r.modified_base,
        };
        let pre_quantization = match &rad {
            None => match own {
                Some(i) => &active.pellet_damage[i].0,
                None => direct_pre_snap,
            },
            Some(r) if r.fixed_damage => &r.damage,
            Some(r) => match own {
                Some(i) => &active.pellet_damage[i].1,
                None => &r.damage,
            },
        };
        let adaptive_enabled = !fixed_stage
            && swing_slam_mult.is_none()
            && !matches!(rad, Some(r) if r.blast_kind == crate::model::BlastKind::Slam)
            && !matches!(active.radial, Some(r) if r.blast_kind == crate::model::BlastKind::Slam);
        let bespoke_toxin = if direct && t < bespoke.status_frenzy_until {
            active.bespoke.as_deref().and_then(|b| b.status_frenzy).map_or(0.0, |sf| sf.toxin_damage_bonus)
        } else {
            0.0
        };
        let shard_cycle = direct && active.bespoke.as_deref().is_some_and(|b| b.shard_damage_cycle);
        let ric_spatial_scale = if direct && spatial.is_some_and(|s| s.redirected) {
            active.ricochet.filter(|r| !r.reflects_from_surfaces).map_or(1.0, |r| r.damage_scale)
        } else {
            1.0
        };
        let pm_scale = if direct {
            active.bespoke.as_deref().and_then(|b| b.peacemaker_ramp).map_or(1.0, |pm| {
                1.0 + f64::from(bespoke.peacemaker_shots.saturating_sub(1)) * pm.bonus_per_shot
            })
        } else {
            1.0
        } * ric_spatial_scale;
        let has_adaptive_element = adaptive_enabled && active.adaptive_element.is_some();
        let no_composition_edits = bespoke_toxin == 0.0
            && !shard_cycle
            && pm_scale == 1.0
            && !params.has_live_elements(t, windows)
            && !has_adaptive_element;
        let is_plain_direct = direct && own.is_none() && no_composition_edits;
        let live_vector;
        let adaptive_vector;
        let stage_shares;
        let (qvec, pre_ability_total, live_element_total, final_total, spread_vector, shares) =
            if fixed_stage || no_composition_edits {
                let prepared = if direct && own.is_none() { shot_damage } else { radial_damage };
                let summary = match prepared {
                    Some(summary) => summary,
                    None => {
                        let variant = if direct { own.map(|i| (&variants[i].0, variants[i].1)) } else { None };
                        live.variant_damage.get(base_vector, variant)
                    }
                };
                let total = summary.total;
                (base_vector, total, total, total, base_vector, &summary.shares)
            } else {
                let pre_ability_total = if rec.is_on() { base_vector.total() } else { 0.0 };
                let mut qvec = if shard_cycle {
                    let mut rot = crate::rules::damage::DamageVector::new();
                    for dt in crate::rules::damage::DamageType::ALL {
                        let v = base_vector.get(dt);
                        if v == 0.0 {
                            continue;
                        }
                        match (dt, bespoke.current_shard) {
                            (DamageType::Impact, 0) | (DamageType::Puncture, 1) | (DamageType::Slash, 2) => {
                                rot.add(dt, v * 3.0);
                            }
                            (DamageType::Impact | DamageType::Puncture | DamageType::Slash, _) => {}
                            _ => rot.add(dt, v),
                        }
                    }
                    rot
                } else {
                    *base_vector
                };
                if pm_scale != 1.0 {
                    qvec = qvec.scale(pm_scale);
                }
                let mut qvec = params.with_live_elements(qvec, stage_mb, t, windows);
                if bespoke_toxin != 0.0 {
                    qvec.add(DamageType::Toxin, stage_mb * bespoke_toxin);
                }
                live_vector = qvec;
                let live_total = live_vector.total();
                let (landed_vector, landed_total) = if has_adaptive_element {
                    adaptive_vector = active.with_adaptive_element(
                        live_vector, stage_mb, &params.foe, &bodies[body_index].state, adaptive_enabled,
                    );
                    (&adaptive_vector, adaptive_vector.total())
                } else {
                    (&live_vector, live_total)
                };
                stage_shares = TypeShares::of_total(landed_vector, landed_total);
                (landed_vector, pre_ability_total, live_total, landed_total, &live_vector, &stage_shares)
            };
        let shares = if ground_finisher { TypeShares::single(DamageType::True) } else { *shares };
        let qtotal = if fixed_stage { final_total } else { final_total * *beam_merge };
        let displaces = |kind| if let Some(r) = &rad {
            r.forced_procs.independent(kind)
        } else {
            active.independent_procs.contains(&kind) || (swing_forced_independent.contains(&kind)
                && swing.as_ref().and_then(|h| h.forced_hits).is_none_or(|n| pellet_idx < n))
        };
        let displacement = afflictions::Displacement {
            knockdown: displaces("knockdown") || (direct && active.knockdown_on_contact),
            lifted: displaces("lifted"),
            ragdoll: displaces("ragdoll"),
        };
        let mut spread_composition = TargetComposition {
            echo: None,
            displacement,
            vector: *spread_vector,
            stage_mb,
            aimed_total: final_total,
            adaptive_enabled,
            chain_crit: None,
        };
        let crit_multiplier = match &rad {
            None if replay => crate::rules::critical::factor(tier, cd as f32) as f64,
            None => crit_multiplier,
            Some(r) if r.fixed_damage => 1.0,
            Some(r) => {
                // No Cold either: Area of Effect damage (M117).
                let rad_cd_rel = crit_damage_relative
                    + if tennokai && active.form.is_throw() && r.blast_kind == crate::model::BlastKind::InFlight {
                        active.tennokai.crit_damage
                    } else {
                        0.0
                    };
                let radial_flat = cd_abs - cold_cd + if params.arcane.crit_damage_per_puncture_chance > 0.0 {
                    let vector = params.with_live_elements_unquantized(*pre_quantization, stage_mb, t, windows);
                    params.arcane.puncture_crit_damage(&vector, r.status_chance + r.base_status_chance * sc_arc_shot)
                } else {
                    0.0
                };
                let rcd = match r.critical_inputs {
                    Some(inputs) => inputs.damage(0.0, rad_cd_rel, radial_flat),
                    None => r.crit_damage + r.base_crit_damage * rad_cd_rel + radial_flat,
                };
                let rcd = rcd * arc.evolution.crit(active, t);
                let rcd = if part.radial_preserves_crit { rcd * part.crit_damage_multiplier.unwrap_or(1.) } else { rcd };
                crate::rules::critical::factor(tier, rcd as f32) as f64
            }
        };
        // In the native damage pipeline (`0x15083c1..0x1508439`), `WEAPON_HEADSHOT_MULTIPLIER`
        // (`0x11f`: Deadhead +30%, Caput Mortuum +50%, Target Acquired, zoom) and
        // `WEAPON_NON_HEADSHOT_MULTIPLIER` (`0x11e`) run BEFORE the HitProxy stack snapshot
        // (`0x181a56` / `0x0150a015`), gated only on `mPart == HEAD (1)`. The radial rollback
        // (`0x181f87` / `0x0150a610`) restores to that snapshot, stripping 3x head body-part,
        // 2x crit-headshot, and Acuity weak-point damage while preserving `head_landing` and
        // `mPart = HEAD` (which also sets Electricity/Gas proc landing via `0x8654b3`).
        let part_factor = if direct {
            part_factor
        } else if fixed_stage {
            1.0
        } else if radial_is_head {
            head_landing
        } else if radial_spatial.is_some() {
            1.0 + active.bodyshot_damage_bonus
        } else {
            1.0
        };
        let landing = if direct {
            ProcLanding::at(landing, part)
        } else if !fixed_stage && radial_is_head {
            let head_p = parts.iter().find(|p| p.is_head).unwrap_or(&parts[0]);
            ProcLanding::at(head_landing, head_p)
        } else {
            ProcLanding::default()
        };
        // The direct hit always carries CO. An explosion does NOT by
        // default — the mods say direct hits only — but the engine
        // supports the case the mods forbid, because some entries do it
        // anyway and the CO catalog lists them one at a time: the
        // Zylok's Incarnon radial has a row reading "Radial hit only
        // receives CO bonus on target DIRECTLY HIT by bullet", which
        // the single-target arena always is. Per-entry weapon data, so
        // no roster weapon is affected until one declares it.
        // THE BRACKET, AND WHAT IT IS MADE OF. The engine multiplies
        // by `gunco.bucket`; the ledger shows the terms, which is the
        // difference between an algebraic rearrangement and a fiction.
        let is_bomblet_contact = child == Some(super::spatial::ChildPacket::Contact) || !replay
            && stage >= 2
            && stage < first_shock
            && (stage - 2) % 2 == 0
            && cluster.is_some_and(|c| c.contact_co_behavior.is_some());
        let gunco = match &rad {
            None if replay || spatial.is_some_and(|s| s.lightning) => Gunco { bucket: arc_ratio, ..Default::default() },
            None => co_mult,
            Some(r) if !replay && r.co_base.stage() == crate::model::CoStage::MeleeSlam => gunco_bucket(
                params, active, &mut bodies[body_index].debuffs, &mut *gal, t, base_damage,
                arcane_base_damage, arc_ratio, 0., r.co_base, r.co_base.stage(), crate::model::CoBehavior::Independent, None,
            ),
            Some(r) if r.fixed_damage => Gunco { bucket: 1.0, ..Default::default() },
            Some(_) if is_bomblet_contact => co_mult_bomblet_contact,
            // …or the explosion's own bracket: Killing Blow's term on a
            // detonated glaive, and CO where the entry takes it on Hit 1 only.
            Some(r) if r.blast_kind == crate::model::BlastKind::InFlight => co_mult_radial,
            Some(r) if !replay && r.takes_co_on(pellet_lands && spatial.is_none_or(|s| !s.splash)) => co_mult_radial,
            Some(_) => Gunco { bucket: arc_ratio, ..Default::default() },
        };
        let bucket = gunco.bucket;
        let spread_mb = if fixed_stage {
            stage_mb
        } else {
            *beam_merge
                * match &rad {
                    None => modded_base * beam_ramp,
                    Some(r) => r.modified_base,
                }
                * cc_mult
                * sc_mult
                * ms_damage
                * ric_spatial_scale * sweep_share.unwrap_or(1.)
        };
        let mb_live = spread_mb * bucket;
        let sc_arc = sc_arc_shot;
        let derived_sc = match active.derived_status_from_crit {
            // `WeaponAddBaseStatForModdedStat.lua` queries weapon crit without a victim pointer.
            Some((rate, cap, folded)) if rad.is_none() => {
                (rate * weapon_effective_cc).min(cap) - folded
            }
            _ => 0.0,
        };
        let swing_status_mult = match swing.as_ref() {
            Some(h) => h.status_multiplier,
            None => 1.0,
        };
        let mut status_chance = match &rad {
            Some(r) if r.fixed_damage => r.status_chance,
            _ => (*beam_merge
                * (match &rad {
                    None => (active.status_chance + active.base_status_chance * sc_arc) * pellet_spool_sc_scale,
                    Some(r) => r.status_chance + r.base_status_chance * sc_arc,
                } + derived_sc)
                // Death Knell's, on the FINISHED number.
                + weakpoint_sc) * swing_status_mult,
        };
        if !fixed_stage {
            if let Some(ss) = active.bespoke.as_deref().and_then(|b| b.super_status_on_crit) {
                if bespoke.super_status_armed {
                    bespoke.super_status_armed = false;
                    status_chance = ss.status_chance;
                }
            }
        }
        if active.bespoke.as_ref().is_some_and(|b| b.flux_status_range.is_some()) { status_chance *= bespoke.flux_multiplier; }
        if ground_finisher { status_chance = 0.0; }
        let has_abilities = params.has_any_abilities();
        let ability_forced = if fixed_stage || !has_abilities {
            Vec::new()
        } else {
            crate::data::abilities::forced_status_elements_at(&params.abilities_now(), t)
        };
        let mut forced_buf = [DamageType::Impact; DamageType::ALL.len()];
        let mut forced_len = forced_procs(
            active, &rad, direct, swing, swing_forced_types, &ability_forced, pellet_idx,
            &mut forced_buf,
        );
        if let Some(b) = active.bespoke.as_deref() {
            if !direct && !fixed_stage && b.radial_random_nonrepeating_primary_proc {
                let chosen = if let Some(preset) = spatial.and_then(|s| s.forced_radial_proc) {
                    preset
                } else {
                    const PRIMARY_ELEMENTS: [DamageType; 4] = [
                        DamageType::Heat,
                        DamageType::Cold,
                        DamageType::Electricity,
                        DamageType::Toxin,
                    ];
                    let mut candidates = [DamageType::Heat; 4];
                    let mut n_cand = 0usize;
                    for &elem in &PRIMARY_ELEMENTS {
                        if Some(elem) != bespoke.last_nonrepeating_proc {
                            candidates[n_cand] = elem;
                            n_cand += 1;
                        }
                    }
                    let idx = ((d.extra.next_f64() * n_cand as f64) as usize).min(n_cand.saturating_sub(1));
                    let c = candidates[idx];
                    bespoke.last_nonrepeating_proc = Some(c);
                    c
                };
                if !forced_buf[..forced_len].contains(&chosen) {
                    forced_buf[forced_len] = chosen;
                    forced_len += 1;
                }
            }
            if let Some(dr) = &b.dice_roll {
                if direct && bespoke.dice_face == 6
                    && dr.signature_warframe.as_deref() == Some(params.tenno.id.as_str())
                {
                    const PRIMARY_ELEMENTS: [DamageType; 4] = [
                        DamageType::Heat,
                        DamageType::Cold,
                        DamageType::Electricity,
                        DamageType::Toxin,
                    ];
                    let idx = ((d.extra.next_f64() * 4.0) as usize).min(3);
                    let chosen = PRIMARY_ELEMENTS[idx];
                    if !forced_buf[..forced_len].contains(&chosen) {
                        forced_buf[forced_len] = chosen;
                        forced_len += 1;
                    }
                }
            }
        }
        let forced: &[DamageType] = &forced_buf[..forced_len];

        let attrition = if fixed_stage { 1.0 } else { noncrit_mult(active.noncrit_bonus, tier, &mut d.spine) };
        let combo_counts = direct && active.sniper_combo.is_some() && params.combo_builds
            && spatial.is_none_or(|s| !s.lightning);
        let combo_now =
            combo_at_with_reset(combo_spec, params.combo_held, sniper_resets, sniper_combo.count, sniper_combo.last_hit, t)
                + u32::from(combo_counts);
        let combo_multiplier = match active.sniper_combo {
            Some(c) if !fixed_stage => c.multiplier(combo_now),
            _ => 1.0,
        };
        let falloff = match (spatial, rad) {
            (Some(s), Some(r)) => r.falloff_at(if is_inline_radial { 0.0 } else { s.impact.radial_distance }),
            (Some(s), None) => (falloff_factor(active, params, None, det, gap_m/falloff_scale)-active.damage_loss_per_body*s.contact as f64).max(0.),
            _ => falloff_factor(active, params, rad.as_ref(), det, gap_m/falloff_scale),
        };
        let (range_falloff, falloff) = if rad.is_none() { (falloff, 1.0) } else { (1.0, falloff) };
        let part_factor = if direct { part_factor } else { part_factor * part.fixed_damage_multiplier };
        let body_part_denom = part_factor.max(1e-9);
        let omitted = active.compression_multiplier * range_falloff * (1.0 + next_shot_bonus);
        let beside_co = if fixed_stage {
            1.0
        } else {
            beside_adding_co(omitted, gunco.co_share, gunco.behavior)
        };
        let dt_here = if fixed_stage
            || (direct && active.consecutive_hit_radial_only)
        {
            1.0
        } else {
            dt_mult
        };
        let faction_now = params.faction_at_time(t);
        let eclipse_now = if fixed_stage { 1.0 } else { eclipse_at(params.weapon_final_at(active, t), gunco.co_share) };
        macro_rules! raw_before_roll {
            ($cm:expr, $attr:expr) => {
                if fixed_stage {
                    qtotal * faction_now
                } else {
                    crate::rules::critical::apply_factor(qtotal as f32, ($cm) as f32) as f64
                        * part_factor
                        * bucket
                        * faction_now
                        * arc_final
                        * beside_co
                        * ($attr)
                        * dt_here
                        * sc_mult
                        * cc_mult
                        * eclipse_now
                        * beam_ramp
                        * combo_multiplier
                        * ms_damage
                        * pm_mult * sweep_share.unwrap_or(1.)
                }
            };
        }
        let spore_mult = match bodies[body_index].debuffs.spore_buff_until {
            Some(until) if !fixed_stage && t < until && active.bespoke.as_deref().is_some_and(|b| b.spore_on_kill.is_some()) => {
                bodies[body_index].debuffs.spore_damage_multiplier.max(1.0)
            }
            _ => 1.0,
        };
        let punch_raw = if struck.len() > 1 { raw_before_roll!(1.0, 1.0) * falloff / bucket } else { 0.0 };
        let raw_at_epicentre = raw_before_roll!(crit_multiplier, attrition) * spore_mult
            * if ground_finisher { 1.0 + active.ground_finisher_damage + arc.evolution.finisher_damage } else { 1.0 };
        let raw = raw_at_epicentre * falloff;
        if raw < 0. && forced.is_empty() { continue; }
        let excluded = pellet_lands && spatial.is_none_or(|s| !s.splash)
            && active.bespoke.as_ref().is_some_and(|b| b.exclude_direct_from_blast);
        if !direct && (excluded || falloff <= 0.0 || bodies[body_index].fallen) {
            if let (Some(rr), false) = (rad.filter(|_| spatial.is_none() || is_inline_radial), bodies.len() < 2) {
                let arena_f_norm = if std::ptr::eq(params, arena) { 1.0 } else { arena.faction_at_time(t) / faction_now.max(1e-12) };
                let rpbpf = ((raw_at_epicentre / bucket) / body_part_denom) * arena_f_norm;
                let mut plain_hits = spread_from_blast(
                    seat, windows, det, body_index, bodies, arena, active, &rr,
                    rpbpf,
                    shares, crit_multiplier, tier, attrition, spread_mb, status_chance, forced, &spread_composition,
                    &mut *gal, &mut *arc, &mut *r, rec, d, t,
                );
                if stage == 1 && active.radial_on_every_pierced_body && pellet_lands && struck.len() > 1 {
                    for &pb in struck.iter().skip(1) {
                        let Some(fs) = arena.body(pb) else { continue };
                        plain_hits += blast_at_ex(
                            seat, windows,
                            crate::rules::space::Detonation {
                                at: crate::rules::space::detonation_point(fs.at, arena.player_at),
                                height_m: 0.0,
                            },
                            None, bodies, arena, active, &active.radial.unwrap_or(rr).for_attachment(Some(&pb) == struck.last()), rpbpf,
                            shares, crit_multiplier, tier, attrition, spread_mb, status_chance, forced,
                            &spread_composition, &mut *gal, &mut *arc, &mut *r, rec, d, t,
                            SpreadBy::Blast,
                        );
                    }
                }
                for _ in 0..plain_hits {
                    bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PlainHit, t, d.extra);
                }
            }
            replay_armed = arms_replay(params, replay, tier, qtotal, false, d);
            continue;
        }
        let punch = PunchRolls {
            multishot: round_multishot,
            crit_chance: cc_pellet,
            crit_damage: cd,
        };
        if direct && contact {
            let mut contact_seeds = Vec::new();
            spread_from_melee(
                seat, windows, bodies, params, active, melee_struck, &mut contact_seeds,
                1.0, SpreadBy::MeleeRadius, raw / bucket, shares, crit_multiplier, tier,
                part, part_factor, sweep_base_tier, cd_total,
                attrition, spread_mb, co_base, status_chance, forced, &spread_composition,
                &mut *gal, &mut *arc, &mut *r, rec, d, t, tennokai_heavy, None,
            );
            continue;
        }
        if direct && bodies[body_index].fallen {
            if !follows && spatial.is_none() && active.beam.is_none() && struck.len() > 1 {
                spread_from_punch_through(
                    seat, windows, bodies, params, active, struck, punch_raw, shares, punch,
                    spread_mb, status_chance, forced, &spread_composition, part.is_head, part_factor,
                    landing.factor, &mut *gal, &mut *arc, &mut *r, rec, d, t,
                    target_ramp_ctx, target_ramps,
                );
            }
            continue;
        }
        let hit_generation = bodies[body_index].state.generation;
        if direct && raw > 0.0 && active.melee_perks.undamaged_combo > 0.0 && target_undamaged(&bodies[body_index].state, &params.foe, t) {
            arc.extra_combo(seat, t, active.melee_perks.undamaged_combo);
        }
        let head_direct = direct && part.is_head && !no_headshot_bonus;
        let col = bodies[body_index].state.incoming_column(&params.foe);
        let mut breakdown = watching(rec);
        if rad.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Slam) && active.shockwave.is_some_and(|wave| wave.shatters_glass) {
            bespoke.glass_cast_fired = false;
            arc.shatter_glass(seat, &mut bodies[body_index], body_index, arena, t);
        }
        let mercy_wp_scale = if direct
            && active.mercy_weakpoint_damage > 0.0
            && wp_rate > 0.0
            && !no_headshot_bonus
            && active.headshot_multiplier.is_none()
            && wp_mult > 0.0
            && bodies[body_index].can_mercy(&params.foe, t)
        {
            (wp_mult + wp_rate * active.mercy_weakpoint_damage) / wp_mult
        } else {
            1.0
        };
        let mercy =
            spatial.is_some_and(|impact| impact.mercy) && direct && bodies[body_index].can_mercy(&params.foe, t);
        let stage_orig_base = if fixed_stage || mercy || params.arcane.dauntless_overguard_cost <= 0.0 {
            0.0
        } else {
            match &rad {
                None => modded_base / (1.0 + active.base_damage_bonus).max(1e-9),
                Some(r) => r.modified_base / (1.0 + active.base_damage_bonus).max(1e-9),
            }
        };
        let dauntless_scale = arc.try_consume_dauntless(params, active, t, stage_orig_base);
        let hunter_mult = if !fixed_stage
            && active.hunter_slash_damage_bonus > 0.0
            && bodies[body_index].debuffs.has_live_bleed(t)
        {
            1.0 + active.hunter_slash_damage_bonus
        } else {
            1.0
        };
        let mecha_mult = if !fixed_stage
            && active.mecha_empowered_bonus > 0.0
            && bodies[body_index].debuffs.mecha_marked_until > t
        {
            1.0 + active.mecha_empowered_bonus
        } else {
            1.0
        };
        let was_aero_slept = bodies[body_index].debuffs.is_aero_slept(t);
        let aero_mult = if !fixed_stage && active.form.is_melee() && was_aero_slept {
            8.0
        } else {
            1.0
        };
        let melee_mult = params.foe.melee_damage_multiplier(active.player_melee(seat));
        let raw_here = raw * mercy_wp_scale * dauntless_scale * hunter_mult * mecha_mult * aero_mult * melee_mult;
        let mb_live = mb_live * dauntless_scale * hunter_mult * mecha_mult;
        let part_factor_here = part_factor * mercy_wp_scale;
        let target_had_overguard = bodies[body_index].state.overguard > 0.0;
        let target_before_health = bodies[body_index].state.health;
        let mut settled_types = None;
        let settled = if mercy {
            let (hit, account) = bodies[body_index]
                .state
                .execution(&params.foe, t, &mit, rec, DamageType::Cinematic);
            breakdown = account;
            if let Some(scene) = &params.scene_3d {
                let root = scene.root(body_index);
                let dir = scene
                    .player_origin()
                    .minus(root)
                    .normalized()
                    .unwrap_or(crate::rules::geometry::Vec3([0., 0., -1.]));
                bespoke.teleport_shift = Some(root.along(dir, 1.).minus(scene.player_origin()));
            }
            bespoke.mercy_boon_until = t + active.bespoke.as_ref().map_or(0., |b| b.mercy_boon_seconds);
            hit
        } else {
            bodies[body_index].state.apply_weapon(
            raw_here,
            shares,
            head_direct,
            t,
            &params.foe,
            ground_finisher,
            &mit,
            {
                let mut rules = active.ranged_rules(seat, live_rate);
                if !direct { rules.kind = super::target_state::HitKind::Radial; }
                rules.hit_part = spatial.map(|s| s.impact.part)
                    .or_else(|| m3d_sweep.and_then(|m| m.hits.first()).map(|h| h.part));
                rules
            },
            breakdown.as_mut(),
            &mut settled_types,
        )
        };
        if !settled.killed && settled.effective > 0.0 {
            let after_health = bodies[body_index].state.health;
            let after_og = bodies[body_index].state.overguard;
            bodies[body_index]
                .debuffs
                .note_sleep_damage(settled.effective, after_health, t);
            if !was_aero_slept {
                if let Some(aero) = active.aero_set {
                    if active.tenno.state.aim_gliding && after_og <= 0.0 {
                        let slept = bodies.iter().filter(|b| b.debuffs.is_aero_slept(t)).count() as u32;
                        if slept < aero.max_marked {
                            bodies[body_index].debuffs.apply_aero_sleep(t, aero, after_og);
                        }
                    }
                }
            }
            // GrineerStaggerEvaluator (`0x1243445..0x124345b`): impulse-independent Stagger
            // strictly when health crosses an integer-division `floor(max_hp * 0.2)` bucket.
            if after_og <= 0.0 && after_health < target_before_health {
                if let Some(scene) = params.scene_3d.as_deref().filter(|s| s.hp_bucket_stagger(body_index)) {
                    let max_hp = bodies[body_index].state.max_health;
                    let bucket = (max_hp * 0.2).floor().max(1.0);
                    let prev_bucket = (target_before_health.floor() / bucket).floor();
                    let next_bucket = (after_health.floor() / bucket).floor();
                    if next_bucket < prev_bucket {
                        let cd = scene.stagger_cd_s(body_index);
                        let u01 = if cd[1] > cd[0] { d.blast_dir.next_f64() } else { 0.0 };
                        let dir_q = if !direct {
                            let off = super::displacement::live_offset(&bodies[body_index], t);
                            let origin = spatial
                                .map(|s| s.impact.point)
                                .unwrap_or_else(|| scene.player_origin());
                            super::displacement::blast_dir_quadrant(scene, body_index, origin, off)
                        } else {
                            0
                        };
                        let entered = bodies[body_index].debuffs.apply_stagger_checked(
                            t,
                            false,
                            dir_q,
                            scene.pose_idx(body_index),
                            cd,
                            u01,
                        );
                        if entered && scene.can_apply_knockdown(body_index) {
                            let origin = if !direct {
                                spatial
                                    .map(|s| s.impact.point)
                                    .unwrap_or_else(|| scene.player_origin())
                            } else {
                                scene.player_origin()
                            };
                            super::displacement::flinch_debuffs_from(
                                &mut bodies[body_index].debuffs,
                                after_og,
                                scene,
                                body_index,
                                origin,
                                0.12,
                                0.18,
                                t,
                            );
                        }
                    }
                }
            }
        }
        if direct && !settled.killed && !mercy {
            if let Some(mites) = active.bespoke.as_ref().and_then(|b| b.mite_launcher) {
                entities.push(Entity::Mite(MiteTick {
                    owner: seat,
                    body: body_index,
                    generation: hit_generation,
                    at: t + 1.,
                    remaining: mites.ticks,
                }));
            }
        }
        let culling = active
            .bespoke
            .as_ref()
            .filter(|b| b.ink_cull_fraction > 0.0)
            .filter(|_| !fixed_stage && settled.effective > 0.0)
            .and_then(|ink| {
                let body = &mut bodies[body_index];
                if !direct && ink.ink_on_blast_seconds > 0.0 {
                    body.debuffs.ink_until = body.debuffs.ink_until.max(t + ink.ink_on_blast_seconds);
                }
                let in_pool = params.scene_3d.as_ref().is_some_and(|scene| {
                    bespoke.ink_puddles.iter().any(|&(at, start, end, radius)| {
                        t >= start && t < end && scene.distance_to_body(at, body_index) <= radius
                    })
                });
                if (in_pool || !direct && ink.ink_on_blast_seconds > 0.) && !settled.killed {
                    if let Some(signature) = ink.signature.as_ref().filter(|s| s.matches(&active.tenno.id)) {
                        body.debuffs.inkblot_until = body.debuffs.inkblot_until.max(t + signature.inkblot_seconds);
                    }
                }
                if !in_pool && body.debuffs.ink_until <= t && body.debuffs.inkblot_until <= t {
                    return None;
                }
                if direct && ink.ink_ammo_hits_per_round > 0 {
                    if bespoke.ink_last_paid_hit != Some(shot.t) {
                        let before = ammo.loaded;
                        ammo.loaded = (ammo.loaded + paid_ammo).min(ammo.cap);
                        if active.spends_ammo_pool() {
                            r.ammo_spent = (r.ammo_spent - (ammo.loaded - before)).max(0.0);
                        }
                        bespoke.ink_last_paid_hit = Some(shot.t);
                    }
                    bespoke.free_ammo_until = t + 0.2;
                    bespoke.ink_ammo_hits += 1;
                    if bespoke.ink_ammo_hits >= ink.ink_ammo_hits_per_round {
                        bespoke.ink_ammo_hits = 0;
                        let before = ammo.loaded;
                        ammo.loaded = (ammo.loaded + 1.0).min(ammo.cap);
                        if active.spends_ammo_pool() {
                            r.ammo_spent = (r.ammo_spent - (ammo.loaded - before)).max(0.0);
                        }
                    }
                }
                if settled.killed {
                    None
                } else {
                    body.state.cull_inked(&params.foe, ink.ink_cull_fraction, t, &mit, rec)
                }
            });
        let (effective, killed, broke) =
            (settled.effective, settled.killed || culling.as_ref().is_some_and(|(hit, _)| hit.killed), settled.broken);
        if !fixed_stage && !mercy {
            let contacted = settled.contacted_damage();
            if contacted > 0. && shares.share(DamageType::Slash) > 0. {
                arc.ability_slash_hit(active, t);
            }
            arc.note_darkshot_hit(params, arc.shot_invisible, target_had_overguard, contacted, t);
            if direct && contacted > 0.0 {
                if settled.killed && !no_headshot_bonus && part.is_weak_point && part.multiplier >= 1.5 {
                    arc.pistol_weakpoint_kill(active, t, &mut d.extra);
                }
                arc.note_chipflip_pellet(params, arc.shot_key, (body_index, hit_generation), part.is_weak_point && !no_headshot_bonus, killed, t, 1);
            }
        }
        let random_heavy_status = active.heavy_random_status_at_combo > 0.0
            && shot.combo_multiplier >= active.heavy_random_status_at_combo
            && (active.spends_combo || tennokai_heavy) && effective > 0.0 && !bespoke.heavy_status_spent;
        if random_heavy_status {
            bespoke.heavy_status_spent = true;
        }
        let grabbed = if let Some(hook) = active
            .bespoke
            .as_ref()
            .and_then(|b| b.harpoon)
            .filter(|_| direct && !killed && effective > 0. && !fixed_stage)
        {
            params
                .scene_3d
                .as_ref()
                .is_some_and(|scene| super::displacement::reel(&mut bodies[body_index], scene, body_index, hook, t))
        } else {
            false
        };
        if !killed && effective > 0. {
            if let Some((spatial, scene)) = spatial.zip(params.scene_3d.as_ref()) {
                if !direct {
                    if let Some(velocity) = active.bespoke.as_ref().and_then(|b| b.radial_launch_velocity) {
                        super::displacement::blast_push(
                            &mut bodies[body_index],
                            scene,
                            body_index,
                            spatial.impact.point,
                            velocity,
                            t,
                        );
                    }
                } else if active.bespoke.as_ref().is_some_and(|b| b.support_spear_radius > 0.) {
                    super::displacement::impale(&mut bodies[body_index], scene, body_index, spatial.impact, t);
                }
            }
        }
        if direct && effective > 0. { arc.evolution.weapon_hit(active); }
        if direct && effective > 0. && !killed {
            if let Some((limit, duration)) = active.bespoke.as_ref().and_then(|b| b.petrify_hits) {
                let actor = &mut bodies[body_index];
                if actor.state.overguard <= 0. {
                    let n = &mut actor.debuffs.petrify_hits[seat.0];
                    *n += 1;
                    if *n >= limit {
                        *n = 0;
                        actor.debuffs.apply_petrify(t, duration);
                        actor.debuffs.last_interrupt = Some(t);
                    }
                }
            }
        }
        if let Some(weapon) = active.bespoke.as_ref().filter(|_| effective > 0.) {
            if weapon.airborne_trap_seconds > 0.
                && (params.foe.flying
                    || params.scene_3d.as_ref().is_some_and(|scene| {
                        let root = scene.root(body_index);
                        let pos = bodies[body_index]
                            .debuffs
                            .displacement
                            .map_or(root, |m| root.along(m.offset(t), 1.));
                        pos.0[1] > scene.player_origin().0[1] + 1.
                    }))
            {
                bodies[body_index].debuffs.trap_mark = Some((seat, weapon.airborne_trap_seconds));
            }
            if killed && direct && !no_headshot_bonus && part.is_weak_point && weapon.weakpoint_kill_energy > 0. {
                r.incoming.weakpoint_energy += arc
                    .wielder_at(&params.tenno, t)
                    .gain_energy(weapon.weakpoint_kill_energy);
            }
            if direct && weapon.energy_orb_per_cold > 0. {
                bodies[body_index].debuffs.orb_contributors[seat.0] = weapon.energy_orb_per_cold;
            }
            if killed && direct && !no_headshot_bonus && part.is_weak_point && weapon.weakpoint_element_window > 0. {
                bespoke.elemental_boon_until = t + 15.;
            }
            if !killed
                && weapon.disarm_on_hit > 0.
                && bodies[body_index].state.overguard <= 0.
                && !bodies[body_index].debuffs.disarmed
                && d.extra.chance(weapon.disarm_on_hit)
            {
                bodies[body_index].debuffs.disarmed = true;
                bodies[body_index].debuffs.last_interrupt = Some(t);
            }
        }
        if grabbed {
            bump_buffs!(
                active,
                buff_stacks,
                rec_buff_index,
                rec,
                crate::model::BuffTrigger::ReelTarget,
                t,
                d.extra
            );
        }
        if head_direct && settled.health > 0.0 {
            if let Some(spec) = active.bespoke.as_ref().filter(|b| b.headshot_health_steal > 0.0) {
                r.incoming.headshot_health_restored += arc.wielder_at(&params.tenno, t).life_steal(settled.health, spec.headshot_health_steal, &mut r.incoming);
            }
        }
        if active.base_armor_strip_on_impact > 0.0 && !fixed_stage && !killed && effective > 0.0
            && shares.share(DamageType::Impact) > 0.0 {
            bodies[body_index].state.strip_base_armor(&params.foe, active.base_armor_strip_on_impact);
        }

        if let Some((rate, seconds)) = active.melee_perks.finisher_kill_regen.filter(|_| direct && settled.killed && (ground_finisher || mercy)) {
            let dt = params.scene_3d.as_ref().map_or(1. / 60., |scene| scene.input().frame_seconds);
            let wielder = arc.wielder_at(&params.tenno, t);
            for condition in 0..2 {
                wielder.start_melee_regen(rate * 0.5, seconds, dt, condition);
            }
        }
        if ground_finisher && active.melee_perks.finisher_radius > 0.0 {
            finisher_radial(seat, body_index, raw, active.melee_perks.finisher_radius, arena, active, t,
                bodies, r, rec, gal, arc, &mut d.status);
        }
        if ground_finisher && active.melee_perks.finisher_knockdown_radius_m > 0.0 {
            finisher_knockdown(body_index, active.melee_perks.finisher_knockdown_radius_m, arena, t, bodies);
        }
        replay_armed = arms_replay(params, replay, tier, qtotal, killed, d);
        if let (Some(rr), false) = (rad.filter(|_| spatial.is_none() || is_inline_radial), bodies.len() < 2) {
            let arena_f_norm = if std::ptr::eq(params, arena) { 1.0 } else { arena.faction_at_time(t) / faction_now.max(1e-12) };
            let rpbpf = if falloff > 0.0 {
                ((raw / bucket / falloff) / body_part_denom) * arena_f_norm
            } else {
                0.0
            };
            let mut plain_hits = spread_from_blast(
                seat,
                windows,
                det,
                body_index,
                bodies,
                arena,
                active,
                &rr,
                rpbpf,
                shares,
                crit_multiplier,
                tier,
                attrition,
                spread_mb,
                status_chance,
                forced,
                &spread_composition,
                &mut *gal,
                &mut *arc,
                &mut *r,
                rec,
                d,
                t,
            );
            if stage == 1 && active.radial_on_every_pierced_body && pellet_lands && struck.len() > 1 {
                for &pb in struck.iter().skip(1) {
                    let Some(fs) = arena.body(pb) else { continue };
                    plain_hits += blast_at_ex(
                        seat,
                        windows,
                        crate::rules::space::Detonation {
                            at: crate::rules::space::detonation_point(fs.at, arena.player_at),
                            height_m: 0.0,
                        },
                        None,
                        bodies,
                        arena,
                        active,
                        &active.radial.unwrap_or(rr).for_attachment(Some(&pb) == struck.last()),
                        rpbpf,
                        shares,
                        crit_multiplier,
                        tier,
                        attrition,
                        spread_mb,
                        status_chance,
                        forced,
                        &spread_composition,
                        &mut *gal,
                        &mut *arc,
                        &mut *r,
                        rec,
                        d,
                        t,
                        SpreadBy::Blast,
                    );
                }
            }
            for _ in 0..plain_hits {
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PlainHit, t, d.extra);
            }
        }
        // …AND ONE EXPLOSION PER BOUNCE, centred on the body the
        // projectile came off rather than on the aimed one. "Dealing
        // damage once for any collision on enemies, and AGAIN FOR THE
        // EXPLOSION" — this is the second half of that sentence, and it
        // is the larger half on this family: 140 to the collision's 50.
        if let (Some(rr), Some(path), Some(_)) = (rad, ric_path.as_deref(), params.ricochet) {
            for &(body, _) in path {
                // NOT THE AIMED ONE: it is where the projectile came FROM, and
                // its own explosion went off on the aimed path.
                if body == 0 {
                    continue;
                }
                let Some(fs) = params.body(body) else { continue };
                blast_at(
                seat,
                windows,
                    crate::rules::space::Detonation {
                        at: fs.at,
                        height_m: 0.0,
                    },
                    bodies,
                    params,
                    active,
                    &rr,
                    if falloff > 0.0 {
                        (raw / bucket / falloff) / body_part_denom
                    } else {
                        0.0
                    },
                    shares,
                    crit_multiplier,
                    tier,
                    attrition,
                    spread_mb,
                    status_chance,
                    forced,
                    &spread_composition,
                    &mut *gal,
                    &mut *arc,
                    &mut *r,
                    rec,
                    d,
                    t,
                    SpreadBy::Ricochet,
                );
            }
        }
        // WHERE THE PROJECTILE BOUNCED, and whether each arrival found
        // a head — decided ONCE for this pellet, because the collision
        // (direct part) and the explosion (radial part) are two passes
        // over the same flight and must not disagree about it.
        if direct && !active.continuous && ric_path.is_none() {
            if let Some(rc) = params.ricochet.filter(|rc| {
                spatial.is_none() && (!rc.weakpoint_only || part.is_head || part.is_weak_point)
            }) {
                let from = struck.first().copied().unwrap_or(0);
                let n = params.body_count();
                // TWO MECHANICS, and the field each wiki page publishes
                // is what tells them apart (MECHANICS §Bounce).
                //
                //   · RICOCHET is hitscan and SEEKS: it "redirects to
                //     hit another enemy" inside a stated `range_m`.
                //     The neighbour walk IS that mechanic.
                //   · BOUNCE is a projectile and REFLECTS at the angle
                //     of incidence, with no range at all. It gets the
                //     geometry.
                // `range_m` is INFINITY when the data states none, and
                // stating none is exactly what a BOUNCE weapon does.
                let hops = if !rc.reflects_from_surfaces && rc.chance < 1.0 && !d.spine.chance(rc.chance) {
                    Vec::new()
                } else if rc.range_m.is_finite() {
                    match ricochet_layout.as_ref() {
                        Some(l) => crate::rules::chain::bounce_path(l, n, from, rc.bounces),
                        None => Vec::new(),
                    }
                } else {
                    crate::rules::space::bounce_path(
                        params.player_at,
                        bounce_bodies,
                        from,
                        rc.bounces,
                        // WHERE ON THE FIRST BODY IT LANDED, uniform
                        // across the width. The one assumption in the
                        // path; see `rules::space::bounce_path`.
                        d.spine.next_f64() * 2.0 - 1.0,
                    )
                };
                let mut rp = Vec::with_capacity(hops.len());
                for b in hops {
                    rp.push((b, d.spine.chance(rc.headshot_chance)));
                }
                ric_path = Some(rp);
            }
        }
        // WHAT THIS PELLET LEFT ON EVERY BODY IT STRUCK — the aimed
        // one and each body the swing followed through to. Melee
        // Influence spreads from all of them, so they are gathered here
        // and fired once the aimed body's own statuses have landed.
        let mut influence_seeds: Vec<(usize, Landed)> = Vec::new();
        // WHAT THE ROUND DID BEHIND THE FIRST BODY — read below, where a
        // weak point's triggers are fired.
        arc.shot_rate = Some(live_rate);
        let mut punched = PunchedWeakPoints::default();
        if direct && bodies.len() > 1 {
            if params.arcane.echo_share > 0. {
                // Secondary Irradiate queries a fresh body hit. A beam merges
                // status opportunities but contributes one weapon damage seed.
                let weapon_scale = cc_mult * sc_mult * ms_damage;
                let chance = active.direct_crit_chance(crit_chance_relative, flat_crit)
                    * active.bodyshot_crit_chance_multiplier;
                spread_composition.echo = Some(irradiate::WeaponHit {
                    raw: final_total * arena.faction_at_time(t) * params.arcane.final_multiplier
                        * beside_co * dt_here * weapon_scale * eclipse_now * combo_multiplier * pm_mult,
                    modified_base: modded_base * weapon_scale,
                    chance,
                    crit_damage: cd_total - cold_cd - weakpoint_cd - spiteful,
                    status_chance: (status_chance - weakpoint_sc).max(0.),
                });
            }
            // …and the SHOT's own factors, kept for the half that fires
            // once rather than per pellet — recorded on a MISS too, so
            // the sphere that went off on the floor still has a number
            // behind it.
            // ONE BEAM'S WORTH, never the merge: a continuous weapon fires
            // one pellet carrying multishot as `beam_merge`, so leaving it
            // in hands the shot's multishot to the half that must not take it.
            let for_chain = spatial.and_then(|s| s.beam.as_ref()).is_some_and(|b| !b.links.is_empty());
            let planar_chain = active.beam.is_some() && spatial.is_none();
            let unmerged = if for_chain { 1.0 } else { 1.0 / (*beam_merge).max(1e-9) };
            let needs_body_spread = (strike_spread.is_none() && (spatial.is_none() || for_chain)) || planar_chain;
            // Chain hops, radius seeds and tendrils land on bodies, never heads:
            // strip weakpoint crit chance and the 2x critical-headshot multiplier.
            let (body_tier, body_crit, body_attrition, body_raw_per_bucket) =
                if needs_body_spread && (part.is_head || part.is_weak_point || (part.crit_bonus && head_mult > 1.0 && part.multiplier > 1.0)) {
                    let body_cc = if super_crit_fired {
                        cc_pellet
                    } else {
                        effective_cc * active.bodyshot_crit_chance_multiplier
                    };
                    let (bt, ba) = if (body_cc - cc_pellet).abs() > 1e-12 {
                        let bt = upgrade_crit_tier(
                            roll_crit_tier(body_cc, &mut d.extra),
                            active.crit_tier_upgrade_chance,
                            &mut d.extra,
                        );
                        (bt, noncrit_mult(active.noncrit_bonus, bt, &mut d.extra))
                    } else {
                        (tier, attrition)
                    };
                    let bc = crate::rules::critical::factor(bt, cd_total as f32) as f64;
                    let braw = if bt == tier && (bc - crit_multiplier).abs() <= 1e-12
                        && (ba - attrition).abs() <= 1e-12
                    {
                        (raw / bucket / careen) / body_part_denom
                    } else {
                        (raw_before_roll!(bc, ba) * falloff / bucket / careen) / body_part_denom
                    };
                    (bt, bc, ba, braw)
                } else {
                    (tier, crit_multiplier, attrition, (raw / bucket / careen) / body_part_denom)
                };
            if strike_spread.is_none() && (spatial.is_none() || for_chain) {
                if for_chain {
                    let cc_without_weakened = if active.bodyshot_crit_chance_multiplier == 1.0 {
                        active.direct_crit_chance(
                            crit_chance_relative,
                            direct_flat_crit_no_target
                                + if undamaged { active.crit_chance_on_undamaged } else { 0.0 },
                        )
                    } else {
                        active.direct_crit_chance(
                            crit_chance_relative,
                            direct_flat_crit_no_target
                                + if undamaged { active.crit_chance_on_undamaged } else { 0.0 },
                        ) * active.bodyshot_crit_chance_multiplier
                    };
                    spread_composition.chain_crit = Some(super::spread::ChainCrit {
                        cc_without_weakened: cc_without_weakened.max(0.0),
                        cd_without_cold: cd_total - cold_cd,
                        seed_crit: body_crit,
                        seed_attrition: body_attrition,
                    });
                }
                *strike_spread = Some(SpreadStrike {
                    raw_per_bucket: body_raw_per_bucket * unmerged,
                    shares,
                    crit_multiplier: body_crit,
                    crit_tier: body_tier,
                    attrition: body_attrition,
                    modded_base: spread_mb * unmerged,
                    status_chance: (status_chance - weakpoint_sc) * unmerged + weakpoint_sc,
                    forced: crate::rules::status::HitProcs::from_slice(forced),
                    triggered_procs: None,
                    status_vector: spread_composition,
                });
            }
            // …AND EVERY BOUNCE'S COLLISION. The projectile arriving
            // again, in full, at a body it has not hit — and the one
            // spread that may land on a head.
            if let Some(path) = ric_path.as_deref() {
                // "Ricochets can headshot and trigger Frenzy" (wiki, Dual
                // Toxocyst Incarnon Genesis): a bounce's head is this shot's.
                for &(b, head) in path {
                    if head && b != 0 {
                        *any_head = true;
                        break;
                    }
                }
                let ric_dmg_scale = params.ricochet.map_or(1.0, |rc| rc.damage_scale);
                spread_from_ricochet(
                seat,
                windows,
                    bodies,
                    params,
                    active,
                    path,
                    ((raw / bucket) / body_part_denom) * ric_dmg_scale,
                    shares,
                    crit_multiplier,
                    tier,
                    attrition,
                    spread_mb * ric_dmg_scale,
                    status_chance,
                    forced,
                    &spread_composition,
                    ric_head_brackets,
                    head_landing,
                    &mut *gal,
                    &mut *arc,
                    &mut *r,
                    rec,
                    d,
                    t,
                );
            }
            if params.arcane.echo_share > 0.0
                && bodies[body_index].debuffs.confusion.len() >= params.arcane.echo_needs_radiation_stacks as usize
                && arc.irradiate_slot.is_none_or(|(shot, owner)| shot != irradiate::frame(params, t).0 || owner == body_index)
            {
                // Reserve the single Sleep(0) conditional slot on the primary target before
                // chain hops run, so a 10-Rad primary suppresses chain-hop activations.
                arc.irradiate_slot = Some((irradiate::frame(params, t).0, body_index));
            }
            // …AND EVERYTHING BEHIND THE TARGET that this pellet
            // punched through to, at full damage. Only where there is
            // no beam: with one, these bodies are the chain's seeds
            // and `spread_from_seeds` below already pays them.
            // …AND EVERY BODY THIS SWING REACHED, at `FT^(n-1)`.
            //
            // MELEE'S OWN ANSWER TO "who else did that hit", and it is
            // exclusive with punch through rather than beside it: a
            // swing has no punch-through budget (nothing in the melee
            // pool grants one and the wiki excludes slams and AoE from
            // Follow Through by name), so the two can never both fire.
            let melee_ft = if direct && sweep_share.is_none() {
                let vendetta_ft = active
                    .bespoke
                    .as_deref()
                    .and_then(|b| b.vendetta)
                    .filter(|_| bespoke.vendetta_attacks_left > 0)
                    .map_or(0.0, |v| v.follow_through_bonus);
                match active.follow_through {
                    Some(ft) => Some((ft + vendetta_ft).min(1.0)),
                    None if active.melee_radius.is_some()
                        || m3d_sweep.is_some_and(|m| m.glaive_pierced && m.hits.len() > 1) =>
                    {
                        Some(1.0)
                    }
                    None => None,
                }
            } else {
                None
            };
            if let Some(ft) = melee_ft {
                let m3d_spread = m3d_sweep.map(|m| spread::Melee3dSpread {
                    hits: &m.hits,
                    ignore_headshot_bonus: m.ignore_headshot_bonus,
                    qtotal,
                    non_crit_non_part_scale: arena.faction_at_time(t)
                        * params.arcane.final_multiplier
                        * beside_co
                        * attrition
                        * dt_here
                        * sc_mult
                        * cc_mult
                        * eclipse_now
                        * beam_ramp
                        * combo_multiplier
                        * ms_damage
                        * pm_mult
                        * spore_mult
                        * falloff,
                    hb_head,
                    hi_head,
                });
                let spread_params = if m3d_spread.is_some() { arena } else { params };
                spread_from_melee(
                seat,
                windows,
                    bodies,
                    spread_params,
                    active,
                    melee_struck,
                    &mut influence_seeds,
                    ft,
                    if active.melee_radius.is_some() { SpreadBy::MeleeRadius } else { SpreadBy::FollowThrough },
                    raw / bucket,
                    shares,
                    crit_multiplier,
                    tier,
                    part, part_factor, sweep_base_tier, cd_total,
                    attrition,
                    spread_mb,
                    co_base,
                    status_chance,
                    forced,
                    &spread_composition,
                    &mut *gal,
                    &mut *arc,
                    &mut *r,
                    rec,
                    d,
                    t,
                    tennokai_heavy,
                    m3d_spread,
                );
            }
            // ONE ROUND, ONE FLIGHT: the instances multishot added to it do not
            // punch through, the round does, and rolls them again at each body.
            if active.beam.is_none() && !follows && spatial.is_none() && m3d_sweep.is_none() {
                punched = spread_from_punch_through(
                seat,
                windows,
                    bodies,
                    params,
                    active,
                    struck,
                    punch_raw,
                    shares,
                    punch,
                    spread_mb,
                    status_chance,
                    forced,
                    &spread_composition,
                    head_direct,
                    part_factor,
                    landing.factor,
                    &mut *gal,
                    &mut *arc,
                    &mut *r,
                    rec,
                    d,
                    t,
                    target_ramp_ctx,
                    target_ramps,
                );
            }
            // THE AIMED SEED'S CHAINS take multishot by firing per
            // landing pellet — so a pellet that landed on nobody starts
            // none of them. The radius-caught seeds' half fires once
            // after the loop, miss or not.
            if let Some(beam) = active.beam.filter(|_| spatial.is_none()) {
                spread_from_seeds(
                    seat,
                    windows,
                    bodies,
                    params,
                    active,
                    beam,
                    body_raw_per_bucket,
                    shares,
                    body_crit,
                    body_tier,
                    body_attrition,
                    spread_mb,
                    status_chance,
                    forced,
                    &spread_composition,
                    &mut *gal,
                    &mut *arc,
                    &mut *r,
                    rec,
                    d,
                    t,
                    chain_layout.as_ref(),
                    chain_multishot,
                    true,
                    struck,
                    target_ramp_ctx,
                    target_ramps,
                );
            }
        }
        // THE ACCOUNT OF THIS HIT — written HERE because this is the
        // one place every factor exists at the same time. Anywhere else
        // and the list would be reconstructed, which is how a breakdown
        // comes to disagree with the number it explains.
        //
        // ONE WRITER, TWO READERS. The panel's worked example and the
        // combat record's row for this hit are the same list of
        // factors, so it is built once and handed to both. Two lists
        // would be two things to keep in step.
        let hit_steps: Vec<crate::record::Step> = if rec.is_on() {
            if fixed_stage {
                vec![
                    (crate::record::Factor::BodyPart, 1.0),
                    (crate::record::Factor::Critical, 1.0),
                    (crate::record::Factor::ConditionOverload, 1.0),
                    faction_layers(params, t, DEPTH_HIT)[0],
                    faction_layers(params, t, DEPTH_HIT)[1],
                    (crate::record::Factor::TargetMultiplier, melee_mult),
                    (crate::record::Factor::ArcaneFinal, 1.0),
                    (crate::record::Factor::Attrition, 1.0),
                    (crate::record::Factor::WarframeAbility, 1.0),
                    (crate::record::Factor::BeamRamp, 1.0),
                    (crate::record::Factor::DoubleTap, 1.0),
                    (crate::record::Factor::SynthCharge, 1.0),
                    (crate::record::Factor::ChamberFirstRound, 1.0),
                    (crate::record::Factor::SniperCombo, 1.0),
                    (crate::record::Factor::MultishotAsDamage, 1.0),
                    (crate::record::Factor::MultishotGenerated, 1.0),
                    (crate::record::Factor::DamageFalloff, falloff),
                ]
            } else {
                vec![
                    (crate::record::Factor::BodyPart, part_factor),
                    (crate::record::Factor::Critical, crit_multiplier),
                    (crate::record::Factor::ConditionOverload, bucket),
                    faction_layers(params, t, DEPTH_HIT)[0],
                    faction_layers(params, t, DEPTH_HIT)[1],
                    (crate::record::Factor::TargetMultiplier, melee_mult),
                    (crate::record::Factor::ArcaneFinal, arc_final * beside_co / range_falloff.max(1e-12)),
                    (crate::record::Factor::Attrition, attrition),
                    (crate::record::Factor::WarframeAbility, eclipse_now),
                    (crate::record::Factor::BeamRamp, beam_ramp),
                    (crate::record::Factor::DoubleTap, dt_here),
                    (crate::record::Factor::SynthCharge, sc_mult),
                    (crate::record::Factor::ChamberFirstRound, cc_mult),
                    (crate::record::Factor::SniperCombo, combo_multiplier),
                    (crate::record::Factor::MultishotAsDamage, ms_damage),
                    (crate::record::Factor::MultishotGenerated, pm_mult),
                    (crate::record::Factor::DamageFalloff, range_falloff * falloff * sweep_share.unwrap_or(1.)),
                ]
            }
        } else {
            Vec::new()
        };
        let indirect_beam = spatial.and_then(|s| s.beam.as_ref()).is_some_and(|b| b.kind.is_some());
        let redirected = spatial.is_some_and(|s| s.redirected);
        let indirect_spatial = indirect_beam || redirected || spatial.is_some_and(|s| s.lightning);
        if direct {
            if !indirect_spatial && !mercy {
                if active.projectile_speed_mps.is_none() && active.continuous {
                    arc.bank_damage(active, effective);
                }
                arc.heal_weapon_hit(active, t, effective, r);
            }
            if combo_counts && !indirect_spatial {
                sniper_combo.count = combo_now;
                sniper_combo.last_hit = t;
            }
            r.sources.direct += effective;
            if let Some(types) = settled_types {
                for (ty, value) in types.iter_nonzero() { r.sources.direct_by_type[ty as usize] += value; }
            } else if mercy {
                r.sources.direct_by_type[DamageType::Cinematic as usize] += effective;
            } else {
                add_by_type(&mut r.sources.direct_by_type, shares, effective, &col);
            }
        } else {
            r.sources.radial += effective;
            if let Some(types) = settled_types {
                for (ty, value) in types.iter_nonzero() { r.sources.radial_by_type[ty as usize] += value; }
            } else {
                add_by_type(&mut r.sources.radial_by_type, shares, effective, &col);
            }
        }
        if killed {
            for ent in entities.iter_mut() {
                if let Entity::Embed(em) = ent {
                    if em.part.detonate_on_host_death && em.body == body_index {
                        if let Some(exp) = em.explodes_at.as_mut() {
                            *exp = (*exp).min(t);
                        }
                    }
                }
            }
            let pickup_in_range = params.drop_is_in_reach(bodies[body_index].state.at);
            if spatial.and_then(|s| s.beam.as_ref()).and_then(|beam| beam.kind)
                == Some(crate::scene::BeamContactKind::Tendril)
            {
                r.note_tendril_kills(1, t, pickup_in_range);
            } else {
                r.note_kills(1, t, pickup_in_range);
            }
        }
        let corpse_motion = if killed && direct && active.pins_corpses {
            spatial.zip(active.projectile_speed_mps).and_then(|(arrival, speed)| {
                let scene = arena.scene_3d.as_deref()?;
                let configured = active.bespoke.as_ref().map_or(0., |b| b.corpse_speed_fraction);
                let speed = speed * if configured > 0. { configured } else { 0.25 };
                super::displacement::launch_corpse(
                    seat,
                    scene,
                    arrival.impact,
                    hit_generation,
                    t,
                    speed,
                    shot.modded_base,
                    bodies,
                    entities,
                )
            })
        } else {
            None
        };
        if killed && direct && (active.projectile_speed_mps.is_none() || active.pins_corpses) {
            r.dismember(seat, &params.foe, &bodies[body_index].debuffs, t);
        }
        if killed && direct && leaves_one(active, params, body_index, bodies[body_index].state.at) {
            r.ghost_kills += 1;
        }
        if let Some(s) = params.headshot_streak {
            if head_direct && s.hits > 0 {
                windows.headshot_times.retain(|&x| t - x < s.within);
                for _ in 0..=punched.hits {
                    windows.headshot_times.push(t);
                }
                if windows.headshot_times.len() >= s.hits as usize {
                    windows.streak = t + s.duration;
                    windows.headshot_times.clear();
                }
            }
        }
        roll_instant_reload(active, params, d, head_direct, killed, incarnon, ammo);
        if head_direct {
            if let Some(chance) = active
                .bespoke
                .as_deref()
                .and_then(|b| b.signature.as_ref())
                .filter(|s| s.matches(&params.tenno.id))
                .map(|s| s.headshot_instant_reload_chance)
                .filter(|&c| c > 0.0)
            {
                if d.extra.chance(chance) {
                    ammo.instant_reload_now = true;
                }
            }
        }
        for i in 0..punched.hits {
            roll_instant_reload(active, params, d, head_direct, i < punched.kills, incarnon, ammo);
        }
        if direct && !dissolved {
            if let Some(rule) = active.bespoke.as_ref().and_then(|b| b.snare) {
                let point = spatial.map_or_else(|| carriers::planar(body_at[body_index]), |s| s.impact.point);
                carriers::bind_nearest(rule, link_cap, body_index, hit_generation, point,
                    seat, params, active, t, bodies, windows, gal, arc, r, rec, d);
            }
            if let Some(fp) = active
                .lingering
                .as_ref()
                .filter(|_| spatial.is_none() || active.bespoke.as_ref().is_none_or(|b| b.attraction_field.is_none()))
                .filter(|_| {
                    active
                        .bespoke
                        .as_ref()
                        .and_then(|b| b.harpoon)
                        .is_none_or(|h| !h.contact_ticks || grabbed)
                })
            {
                // Renewed Horror doubles THIS field's lifetime, so it
                // ticks 20 times instead of 10 — ✅ measured (M13): one
                // direct number plus twenty field numbers.
                let boost = if *field_duration_boost {
                    active.field_duration_on_empty_reload
                } else {
                    1.0
                };
                let mut part = *fp;
                part.duration_seconds *= boost;
                if let Some(s) = part.melee_scaling {
                    if s.duration_per_combo {
                        part.duration_seconds *= shot.combo_multiplier;
                    }
                    if s.duration_per_combo_seconds != 0.0 {
                        part.duration_seconds = (part.duration_seconds + s.duration_per_combo_seconds * (shot.combo_multiplier - 1.0).max(0.0)).max(0.0);
                    }
                }
                if part.melee_scaling.is_some_and(|s| s.damage_per_combo) {
                    part.damage = part.damage.scale(shot.combo_multiplier);
                    part.modified_base *= shot.combo_multiplier;
                }
                let turret = active.bespoke.as_ref().and_then(|b| b.turret_disc);
                let defer = spatial.map_or(0.0, |s| s.defer_lingering_seconds);
                let start_t = t + defer;
                let fresh = FieldState { attack: modular::Attack::Ordinary,
                    disc: None,
                    carrier: active.pins_corpses.then_some((body_index, hit_generation)), corpse_motion,
                    attraction: None, attached_host: grabbed.then_some((body_index, hit_generation)),
                    evolution: false, glass_recipient: None,
                    co_host: part.takes_condition_overload.then_some((body_index, hit_generation)),
                    expires_at: (turret.is_some() || part.melee_scaling.is_some()).then_some(start_t + part.duration_seconds),
                    owner: seat,
                    next_tick: start_t + part.first_tick_delay_seconds,
                    ticks_left: if part.melee_scaling.is_some() { u32::MAX } else { super::fields::lingering_tick_count(&part) },
                    part,
                    damage_multiplier: pm_mult,
                    center: spatial.map(|s| s.impact.point),
                };
                if fp.stacking == crate::model::FieldStacking::Refresh {
                    entities.retain(|e| !matches!(e, Entity::Cloud(field) if field.owner == seat));
                }
                if fresh.expires_at.is_none_or(|end| fresh.next_tick < end) {
                    let mut fresh = fresh;
                    if let Some(td) = turret {
                        let impact = fresh.center.unwrap_or_else(|| carriers::planar(
                            crate::rules::space::detonation_point(body_at[body_index], params.player_at)));
                        let flight = spatial.map_or_else(|| active.flight_seconds(params.gap()), |s| s.impact.seconds);
                        carriers::deploy(&mut fresh, td, bespoke, params, impact, start_t, paid_ammo, flight);
                    }
                    entities.push(Entity::Cloud(fresh));
                }
            }
            if let Some(e) = active.embed.filter(|e| {
                (!e.head_only || head_direct)
                    && (e.hover_seconds.is_none() || (!detonates && !recalls && !killed))
                    && !(e.hit.radius_m <= 0.0 && e.head_explosion_hits == 0 && !e.detonate_on_host_death && killed)
            }) {
                if let Some(duration) = e.hover_seconds.filter(|_| bodies[body_index].state.overguard <= 0.0) {
                    bodies[body_index].debuffs.stunned_until = bodies[body_index].debuffs.stunned_until.max(t + duration);
                }
                let mut embed = e;
                if active.bespoke.as_ref().is_some_and(|b| b.pierce_embed_once) {
                    if let Some(s) = spatial {
                        if s.impact.remaining > 0. || active.infinite_body_punch_through {
                            embed.body_more_hits = 0;
                        }
                    } else if active.pierce_with(pierce_live_m).passes_a_body() {
                        let aim = params.aim_point();
                        let muzzle = crate::rules::space::muzzle(params.player_at, aim);
                        let dir = crate::rules::space::Vec2::new(aim.x - muzzle.x, aim.y - muzzle.y);
                        let path = crate::rules::space::traverse(
                            muzzle, dir, body_at, active.pierce_with(pierce_live_m), active.projectile_width_m,
                        );
                        for &other in struck.iter().skip(1) {
                            if bodies[other].fallen { continue; }
                            let mut part = e;
                            if path.stopped_in != Some(other) { part.body_more_hits = 0; }
                            entities.push(Entity::Embed(EmbedState::new(
                                seat, part, other, t, false, bodies[other].state.generation,
                                pm_mult * cc_mult * sc_mult * combo_multiplier, 1., 0,
                            )));
                        }
                        if path.stopped_in != Some(body_index) { embed.body_more_hits = 0; }
                    }
                }
                if e.hover_seconds.is_some() && throw_factor != 1.0 {
                    embed.hit = e.hit.with_throw_factor(throw_factor);
                    embed.explosion = e.explosion.with_throw_factor(throw_factor);
                }
                let embed_gen = if e.detonate_on_host_death {
                    hit_generation
                } else {
                    bodies[body_index].state.generation
                };
                let mut state = EmbedState::new(
                    seat,
                    embed,
                    body_index,
                    t,
                    head_direct,
                    embed_gen,
                    pm_mult * cc_mult * sc_mult * combo_multiplier,
                    landing.factor,
                    co_mult.types as u32,
                );
                if killed && e.detonate_on_host_death {
                    if let Some(exp) = state.explodes_at.as_mut() {
                        *exp = t;
                    }
                }
                entities.push(Entity::Embed(state));
            }
        }
        if direct && !replay {
            bespoke.shot_hit_bodies_mask |= 1u64 << body_index.min(63);
        }
        if direct && !indirect_spatial {
            if let Some(m) = active.meter {
                meter.seconds += m.seconds_per_hit;
            }
            r.pellets += 1;
            let hit_gen_before_apply = if killed && params.foe.mode == TargetMode::InstantRespawn && params.foe.spectral.is_none() {
                bodies[body_index].state.generation.wrapping_sub(1)
            } else {
                bodies[body_index].state.generation
            };
            if body_index == 0
                && params.respawn_cooldown_seconds <= 0.0
                && !active.infinite_body_punch_through
                && active.punch_through_m <= 0.0
                && pierce_live_m <= 0.0
                && hit_gen_before_apply != bespoke.shot_aimed_generation
            {
                bespoke.overkill_respawn_pellets += 1;
                bespoke.overkill_respawn_headshots += u32::from(part.is_weak_point);
            }
            if let Some(rule) = active.reload_return {
                let blades = matches!(rule, crate::build::loadout::ResolvedReloadReturn::ReturningBlades { .. });
                let host = if blades && spatial.is_none() { struck.last().copied().unwrap_or(body_index) } else { body_index };
                let point = spatial.map_or_else(|| carriers::planar(body_at[host]), |s| s.impact.point);
                let generation = if host == body_index { hit_gen_before_apply } else { bodies[host].state.generation };
                let round = Lodged {
                    host, generation, point, shot_seq, instance: spatial.map_or(pellet_idx, |s| s.instance),
                    offset: displacement::live_offset(&bodies[host], t), last_multiplier: sc_mult,
                };
                if shot_seq <= bespoke.recalled_through {
                    let key = (shot_seq, round.instance);
                    let full = matches!(rule, crate::build::loadout::ResolvedReloadReturn::EmbeddedBlast { max_embedded, .. }
                        if bespoke.recalled_keys.len() >= max_embedded as usize);
                    if !full && !bespoke.recalled_keys.contains(&key) {
                        bespoke.recalled_keys.push(key);
                        recall(params, seat, t, round, bodies, entities);
                    }
                } else {
                    round.store(rule, &mut bespoke.lodged_rounds);
                }
            }
            if let Some(b) = active.bespoke.as_deref() {
                if let Some(dur) = b.beacon_duration_seconds {
                    bespoke.beacon_until = t + dur;
                }
                if b.toxin_death_burst.is_some() {
                    bodies[body_index].debuffs.spinnerex_hit_at = Some((seat, t));
                }
                if let Some(fa) = b.free_ammo_on_headshots.filter(|_| head_direct) {
                    let times = &mut bespoke.ammo_headshot_times;
                    times.retain(|&at| t - at <= fa.within_seconds);
                    times.push(t);
                    if times.len() >= fa.hits || killed {
                        bespoke.free_ammo_until = t + fa.duration_seconds;
                        if times.len() >= fa.hits {
                            times.clear();
                        }
                    }
                }
                if let Some(fa) = b.free_ammo_on_hit {
                    if d.extra.chance(fa.chance) {
                        bespoke.free_ammo_until = t + fa.duration_seconds;
                    }
                }
                if b.vendetta.is_some() && bespoke.vendetta_attacks_left > 0 && !bespoke.vendetta_spent_this_shot {
                    bespoke.vendetta_attacks_left -= 1;
                    bespoke.vendetta_spent_this_shot = true;
                }
                if (active.spends_combo || tennokai_heavy) && b.heavy_hit_flat_status_chance > 0.0 {
                    bespoke.heavy_hit_status_until = t + b.heavy_hit_flat_status_duration_seconds;
                }
                if let Some(dr) = &b.dice_roll {
                    bespoke.dice_hits += 1;
                    if dr.hits_per_roll > 0 && bespoke.dice_hits.is_multiple_of(dr.hits_per_roll) {
                        bespoke.dice_pity = (bespoke.dice_pity + 0.1).min(1.0);
                        let p6 = bespoke.dice_pity * bespoke.dice_pity;
                        if d.extra.chance(p6) {
                            bespoke.dice_face = 6;
                            bespoke.dice_pity = 0.0;
                        } else {
                            bespoke.dice_face = 1 + ((d.extra.next_f64() * 5.0) as u8).min(4);
                        }
                    }
                }
            }
            if struck.len() > 1 {
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PunchThrough, t, d.extra);
            }
            if !params.infinite_reserve && (active.punch_through_m + pierce_live_m > 0.0 || active.infinite_body_punch_through) {
                if let Some((chance, fraction)) = active.bespoke.as_ref().and_then(|b| b.reserve_on_pierce) {
                    let hits = spatial.map_or(struck.len().max(1), |_| 1);
                    for _ in 0..hits {
                        if d.extra.chance(chance) {
                            let before = ammo.reserve;
                            ammo.reserve = (ammo.reserve + (params.reserve_ammo * fraction).ceil()).min(params.reserve_ammo);
                            if active.spends_ammo_pool() {
                                r.ammo_spent = (r.ammo_spent - (ammo.reserve - before)).max(0.0);
                            }
                        }
                    }
                }
            }
            if spatial.map_or(struck.len() >= 3, |s| s.contact == 2) {
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PierceThreeTargets, t, d.extra);
            }
            let effective_head = part.is_head && !no_headshot_bonus;
            let effective_wp = part.is_weak_point && !no_headshot_bonus;
            r.crits += (tier >= 1) as u32;
            r.big_crits += (tier >= 2) as u32;
            r.crit_tier_sum += tier;
            r.headshots += effective_head as u32;
            r.weakpoint_hits += effective_wp as u32;
            r.headshots_on_others += punched.hits;
            *any_head |= effective_head;
            *any_big |= tier >= 2;

            if effective_wp {
                for _ in 0..punched.kills {
                    weakpoint_kill(params, arc, windows, t);
                    bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::HeadshotKill, t, d.extra);
                    if let Some(od) = active.bespoke.as_deref().and_then(|b| b.overdrive_on_weakpoint_kill) {
                        if od.can_reproc || t >= bespoke.overdrive_until {
                            bespoke.overdrive_until = t + od.duration_seconds;
                        }
                    }
                }
            }
            for _ in 0..=punched.hits {
                weakpoint_contact(active, arc, windows, buff_stacks, weakpoint_pile,
                    rec_buff_index, rec, t, d, effective_wp, effective_head, params.foe.eximus);
            }
        } else if direct && redirected {
            // Ricochet hit events share the pull's perks, outside its direct-hit gauge (M111).
            if spatial.is_some_and(|s| !s.impact.radial && !s.lightning) && !indirect_beam {
                *any_head |= head_direct;
                *any_big |= tier >= 2;
            }
            if !no_headshot_bonus && part.is_weak_point {
                weakpoint_contact(active, arc, windows, buff_stacks, weakpoint_pile,
                    rec_buff_index, rec, t, d, true, head_direct, params.foe.eximus);
            }
        }

        let break_killed = match broke {
            Some(pool) if !killed => push_break_proc(
                &mut bodies[body_index].debuffs, seat, params, t, pool, active, &params.foe,
                &mut bodies[body_index].state, gal, arc, r, rec, &mut d.status, status_damage_live, 0,
            ),
            _ => false,
        };
        let ledger_throw = if !fixed_stage && (direct || throw_explosion) { throw_factor } else { 1.0 };
        let ledger_bd = if fixed_stage { 0.0 } else { base_damage };
        let ledger_arc_bd = if fixed_stage { 0.0 } else { arcane_base_damage };
        let ledger_merge = if fixed_stage { 1.0 } else { *beam_merge };
        let ledger_eclipse = if fixed_stage {
            (0.0, 1.0)
        } else {
            (params.weapon_final_at(active, t) - 1.0, 1.0 - gunco.co_share.clamp(0.0, 1.0))
        };
        macro_rules! log_this_pellet {
            ($procs:expr) => {
            ledger::settle(
                &mut *r, rec,
                t,
                seat,
                body_index,
                || if mercy { DamageType::Cinematic } else { qvec.dominant() },
                match (part.is_head && !fixed_stage, tier > 0) {
                    (true, true) => PopKind::HeadCrit,
                    (true, false) => PopKind::Head,
                    (false, true) => PopKind::Crit,
                    (false, false) => PopKind::Direct,
                },
                breakdown.as_ref(), Settled {
                    callback_origin: if !direct && rec.damage_callbacks.is_some() {
                        Some([det.at.x as f32, det.height_m as f32, det.at.y as f32])
                    } else { None },
                    ..settled
                },
                Some(&bodies[body_index].debuffs),
                ledger::Clock::Hit,
                || if mercy { Instance { base: settled.raw, ..Default::default() } } else { Instance {
                    origin: if spatial.is_some_and(|s| s.lightning) {
                        crate::record::Origin::Chain
                    } else if spatial.is_some_and(|s| s.redirected) {
                        crate::record::Origin::Ricochet
                    } else if spatial.and_then(|s| s.beam.as_ref()).is_some_and(|b| b.kind.is_some()) {
                        crate::record::Origin::Chain
                    } else if spatial.is_some_and(|s| s.splash) {
                        crate::record::Origin::Splash
                    } else if sweep.is_some_and(|s| s.ordinal > 0) {
                        crate::record::Origin::FollowThrough
                    } else if spatial.is_some_and(|s| s.contact > 0) {
                        crate::record::Origin::PunchThrough
                    } else if pellet_idx < ordinary_projectile_count.unwrap_or(1)
                        || swing.as_ref().is_some_and(|h| h.hits > 1)
                    {
                        crate::record::Origin::Own
                    } else {
                        crate::record::Origin::Multishot
                    },
                    pellet: Some(pellet_idx + 1),
                    radial: !direct,
                    base: if (1.0 + ledger_bd).abs() > 1e-12 {
                        stage_mb / (1.0 + ledger_bd)
                    } else {
                        stage_mb
                    } / ledger_throw,
                    layers: pellet_layers(
                        stage_mb,
                        ledger_throw,
                        gunco,
                        ledger_bd,
                        ledger_arc_bd,
                        pre_quantization,
                        if pre_ability_total > 0.0 { live_element_total / pre_ability_total } else { 1.0 },
                        if live_element_total > 0.0 { final_total / live_element_total } else { 1.0 },
                        ledger_merge,
                        &hit_steps,
                        part.multiplier,
                        params.headshot_damage_bonus,
                        part.is_head && !fixed_stage,
                        cd,
                        active.unmodded_crit_damage,
                        ledger_eclipse,
                    ),
                    crit_damage: cd,
                    part: Some(part.name.clone()),
                    head: part.is_head && !fixed_stage,
                    crit_tier: tier,
                    procs: $procs,
                } },
            );
            };
        }
        if let Some(sp) = active.bespoke.as_deref().and_then(|b| b.spore_on_kill) {
            bodies[body_index].debuffs.spore_contact(sp, t, killed);
        }
        for _ in 0..punched.shocked {
            bump_buffs!(active, buff_stacks, rec_buff_index, rec,
                crate::model::BuffTrigger::HitEnemyWithStatus(DamageType::Electricity), t, d.extra);
        }
        let force = !replay && params.arcane.force > 0.;
        if force {
            for (_, landed) in &influence_seeds {
                arc.force_procs(seat, active, t, swing_mult, &landed.procs, &mut d.extra);
            }
        }
        if killed {
            if params.tenno.state.airborne || params.tenno.state.aim_gliding {
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::AirborneKill, t, d.extra);
            }
            if bodies[body_index].debuffs.cold_status_count(t) >= 3 {
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::ColdKill, t, d.extra);
            }
            bodies[body_index].fallen = true;
            gal.bump_on_kill(params, t);
            if !replay {
                arc.weapon_kill(seat, active, t, body_index, bodies[body_index].state.at,
                    displacement::live_offset(&bodies[body_index], t),
                    direct && part.is_head && !no_headshot_bonus);
            }
            arc.body_kill(seat, params, active, t, body_index, bodies[body_index].state.at, &bodies[body_index].debuffs);
            if direct && (active.spends_combo || tennokai_heavy) {
                arc.heavy_kill(active, t);
                if let Some(hk) = active.bespoke.as_deref().and_then(|b| b.heavy_kill_speed) {
                    let dur = hk.base_duration_seconds + hk.duration_per_combo_tier_seconds * (shot.combo_multiplier - 1.0).max(0.0);
                    bespoke.heavy_kill_expiries.push(t + dur);
                }
            }
            if direct && !no_headshot_bonus && part.is_weak_point {
                weakpoint_kill(params, arc, windows, t);
                bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::HeadshotKill, t, d.extra);
                if let Some(od) = active.bespoke.as_deref().and_then(|b| b.overdrive_on_weakpoint_kill) {
                    if od.can_reproc || t >= bespoke.overdrive_until {
                        bespoke.overdrive_until = t + od.duration_seconds;
                    }
                }
            }
            if direct && !indirect_spatial && active.bespoke.as_ref().is_some_and(|b| b.gas_on_direct_kill) {
                let duration = arc.status_duration(params, t);
                super::procs::gas_on_direct_kill(
                    seat, params, active, body_index, t, raw, status_damage_live, duration,
                    &mut bodies[body_index].debuffs, rec,
                );
            }
            let mut killing_toxin = 0u32;
            let want_toxin_burst = active.bespoke.as_deref().is_some_and(|b| b.toxin_death_burst.is_some())
                && !params.foe.status_immunities.contains(&DamageType::Toxin);
            let want_prolif = params.tenno.contagious_bond.is_some()
                || bodies[body_index].debuffs.mecha_marked_until > t;
            let want_tau_impact = bodies.len() > 1
                && (qvec.get(DamageType::TauImpact) > 0.0 || forced.contains(&DamageType::TauImpact))
                && !params.foe.status_immunities.contains(&DamageType::TauImpact);
            let want_irradiate = direct
                && params.arcane.echo_share > 0.0
                && bodies[body_index].debuffs.confusion.len() >= params.arcane.echo_needs_radiation_stacks as usize;
            let want_melee_vortex = bodies.len() > 1
                && params.arcane.melee_vortex_chance > 0.0
                && seat == Seat::WIELDER
                && (qvec.get(DamageType::Magnetic) > 0.0 || forced.contains(&DamageType::Magnetic))
                && !params.foe.status_immunities.contains(&DamageType::Magnetic);
            if force || want_toxin_burst || want_prolif || want_tau_impact || want_melee_vortex || want_irradiate {
                let received_sc = bodies[body_index].debuffs.received_proc_chance(status_chance, t);
                let handlers = bodies[body_index].state.proc_handlers;
                let mut killing_procs = if is_plain_direct {
                    direct_proc_draw.hit_procs(forced, received_sc, handlers, &mut d.status)
                } else {
                    status::procs_for_hit(forced, received_sc, qvec, handlers, &mut d.status)
                };
                if want_prolif {
                    packet_extras(active, tier, &params.foe.status_immunities, d, &mut killing_procs, sc_arc);
                    roll_proc_conversion(active, d, live_rate, &params.foe.status_immunities, &mut killing_procs);
                }
                if force {
                    let applied: Vec<_> = status::applied_procs(&killing_procs, &params.foe.status_immunities).collect();
                    arc.force_procs(seat, active, t, swing_mult, &applied, &mut d.extra);
                }
                if want_irradiate {
                    let source = if spatial.is_some() { active } else { params };
                    irradiate::submit_direct_echo(t, &mut bodies[body_index], body_index, source, arc, || SpreadStrike {
                        raw_per_bucket: (raw / bucket) / body_part_denom, shares, crit_multiplier,
                        crit_tier: tier, attrition, modded_base: spread_mb, status_chance,
                        forced: crate::rules::status::HitProcs::from_slice(forced),
                        triggered_procs: Some(killing_procs.clone()),
                        status_vector: spread_composition,
                    });
                }
                if want_toxin_burst {
                    killing_toxin = killing_procs.iter().filter(|&&p| p == DamageType::Toxin).count() as u32;
                }
                if want_tau_impact {
                    for &kp in killing_procs.iter() {
                        if kp == DamageType::TauImpact {
                            bodies[body_index].debuffs.tau_impact.push(t + 8.0);
                        }
                    }
                }
                if want_melee_vortex && killing_procs.iter().any(|&p| p == DamageType::Magnetic) {
                    bodies[body_index].debuffs.disrupt.push(t + 6.0);
                }
                if want_prolif {
                    let target_foe = params.body(body_index).map_or(&params.foe, |s| s.params);
                    bodies[body_index].debuffs.add_lethal_procs_for_proliferation(
                        &killing_procs, seat, t, mb_live, crit_multiplier, part_factor,
                        status_damage_live, params, active, target_foe,
                    );
                }
            }
            // The killing instance's procs die with the old
            // individual; the CLOUDS do not — see the note in
            // `field_tick`. What follows hits the fresh spawn, standing
            // in whatever is still burning where it spawned.
            if !arc.ready_echoes.is_empty() {
                irradiate::drain_echoes(seat, windows, bodies, arena, active, spread_geometry,
                    gal, arc, r, rec, d, t);
            }
            let explosion = if ground_finisher { active.ground_finisher_explosion.or(params.acid_shells) } else { params.acid_shells };
            if params.saxum_set.is_some()
                && displacement.lifted
                && !target_had_overguard
                && params.scene_3d.as_ref().is_none_or(|s| s.can_apply_lifted(body_index))
            {
                let until = t + super::debuffs::proc_duration(LIFTED_SECONDS, active.status_duration_multiplier);
                bodies[body_index].debuffs.lifted = Some(bodies[body_index].debuffs.lifted.map_or(until, |e| e.max(until)));
            }
            bodies[body_index].debuffs.on_death(t, seat, explosion, &params.foe);
            if killing_toxin > 0 {
                if let Some(last) = bodies[body_index]
                    .debuffs
                    .pending_toxin_bursts
                    .last_mut()
                    .filter(|(o, m, _)| *o == seat && (*m - t).abs() < 1e-12)
                {
                    last.2 += killing_toxin;
                } else if bodies[body_index].debuffs.spinnerex_hit_at.is_some() || direct {
                    bodies[body_index].debuffs.queue_toxin_burst((seat, t, killing_toxin));
                }
            }
            log_this_pellet!(Vec::new());
            if let Some((hit, cull_breakdown)) = culling {
                r.sources.direct += hit.effective;
                r.sources.direct_by_type[DamageType::Corrosive as usize] += hit.effective;
                ledger::settle(
                    r,
                    rec,
                    t,
                    seat,
                    body_index,
                    || DamageType::Corrosive,
                    PopKind::Crit,
                    cull_breakdown.as_ref(),
                    hit,
                    None,
                    ledger::Clock::Hit,
                    || Instance {
                        base: hit.raw,
                        crit_tier: 6,
                        crit_damage: 1.,
                        procs: vec![DamageType::Corrosive],
                        ..Instance::default()
                    },
                );
            }
            continue;
        }
        if break_killed {
            bodies[body_index].fallen = true;
            log_this_pellet!(Vec::new());
            continue;
        }
        // THE EXTRA HIT, off a WEAPON damage instance — the direct
        // pellet and the explosion alike, since both are hits the gun
        // dealt ("Most non-standard weapon hits will trigger an Extra
        // Hit, including Acid Shells and Concealed Explosives").
        //
        // AFTER the kill check, which is the wiki's rule and costs one
        // line here rather than a condition: "If a hit that would
        // trigger an Extra Hit kills the enemy, the Extra Hit will not
        // be triggered."
        //
        // `stage_bracket` is the correction: the extra hit is scaled by
        // the BASE ATTACK's unquantized elemental/IPS bracket, and `raw`
        // already carries THIS stage's quantized one. On the direct hit
        // they differ by the snap alone; on an explosion whose damage
        // type is not the gun's, by the whole bracket. A hidden reading
        // (`extra_hit_reads_shift`) moves the first, per stage.
        let has_extra_hits = has_abilities || windows.perfect_reload_heat;
        let xh_base = if has_abilities {
            active.extra_hit_bracket(t, windows)
        } else {
            1.0
        };
        // Melee Duplicate Hit 2 is DoT-typed and cannot trigger Extra Hits.
        if !replay && has_extra_hits && settled.contacted_damage() > 0. {
            let stage_bracket = if stage_mb > 0.0 { spread_composition.aimed_total / stage_mb } else { 1.0 };
            let denom = stage_bracket.max(1e-12);
            let reads_shift = match &rad {
                Some(r) => r.extra_hit_reads_shift,
                None => active.extra_hit_reads_shift,
            };
            let xh_bracket_card = xh_base / denom;
            let xh_bracket_hidden = (xh_base + reads_shift) / denom;
            // …and the BODY PART, a second time, on a direct hit only and for
            // Xata's Whisper only (`body_part_again`). A radial struck no body
            // part, so `part_factor` is already 1.0 there.
            let target_foe = params.body(body_index).map_or(&params.foe, |s| s.params);
            // `BrokenRot.lua` creates a fresh non-radial packet preserving `hitPart`,
            // so 3D radial hits on `HEAD` receive both the weakpoint and source-headshot multipliers.
            let extra_part_factor = if !direct && !fixed_stage && radial_is_head {
                let head_p = parts.iter().find(|p| p.is_head).unwrap_or(&parts[0]);
                head_p.multiplier * head_landing
            } else {
                part_factor
            };
            let extra_head = head_direct || (!direct && !fixed_stage && radial_is_head);
            if fire_extra_hits(
                seat,
                raw,
                xh_bracket_card,
                xh_bracket_hidden,
                extra_part_factor,
                ExtraHitTrigger::Direct,
                windows.perfect_reload_heat,
                extra_head,
                status_chance,
                t,
                body_index,
                target_foe,
                true,
                &mut bodies[body_index].debuffs,
                &mut *gal,
                &mut *arc,
                &mut bodies[body_index].state,
                params,
                active,
                &mit,
                &mut *r,
                rec,
                &mut d.status,
            ) {
                // …and the clouds stay where they were. See `field_tick`.
                continue;
            }
        }
        // N07A generates counters before final immunity; the scene supplies this instance.
        let received_sc = bodies[body_index].debuffs.received_proc_chance(status_chance, t);
        let handlers = bodies[body_index].state.proc_handlers;
        let mut ranged_forced;
        let forced = if direct && active.forced_impact_range.is_some_and(|range| range.contains(gap_m))
            && !forced.contains(&DamageType::Impact) {
            ranged_forced = forced_buf;
            ranged_forced[forced_len] = DamageType::Impact;
            &ranged_forced[..forced_len + 1]
        } else { forced };
        let mut procs = if is_plain_direct {
            direct_proc_draw.hit_procs(forced, received_sc, handlers, &mut d.status)
        } else {
            status::procs_for_hit(forced, received_sc, qvec, handlers, &mut d.status)
        };
        if direct && params.arcane.echo_share > 0.0 {
            let source = if spatial.is_some() { active } else { params };
            irradiate::submit_direct_echo(t, &mut bodies[body_index], body_index, source, arc, || SpreadStrike {
                raw_per_bucket: (raw / bucket) / body_part_denom, shares, crit_multiplier,
                crit_tier: tier, attrition, modded_base: spread_mb, status_chance,
                forced: crate::rules::status::HitProcs::from_slice(forced),
                triggered_procs: Some(procs.clone()),
                status_vector: spread_composition,
            });
            if !arc.ready_echoes.is_empty() {
                irradiate::drain_echoes(seat, windows, bodies, arena, active, spread_geometry,
                    gal, arc, r, rec, d, t);
            }
        }
        packet_extras(active, tier, &params.foe.status_immunities, d, &mut procs, sc_arc);
        if random_heavy_status {
            let pool = &status::ORDINARY_DAMAGE_TYPES;
            procs.push(pool[d.extra.index(pool.len())]);
        }
        arc.encumber(params, t, &params.foe, &mut procs);
    // Internal Bleeding / Hemorrhage: one roll per damage INSTANCE
    // when a `from` status landed and no `to` status did; chance ×2
    // while the LIVE fire rate is strictly below 2.5.
    //
    // The `!procs.contains(to)` guard is the whole stacking rule, and
    // it is STRICTER than Hunter Munitions': this one "cannot produce
    // multiple procs in a single instance of damage alongside ANY
    // other Slash sources, such as a weapon's innate Slash, Hunter
    // Munitions, or the debuff from Seeking Talons" (wiki) — innate
    // Slash included, which is why it reads `procs` rather than
    // `forced_procs`. Hunter Munitions pushes above, so it is already
    // in `procs` here and this roll is skipped, which is exactly
    // "if both proc at the same time, only 1 slash proc is applied".
    roll_proc_conversion(active, d, live_rate, &params.foe.status_immunities, &mut procs);
    let applied_count = status::applied_procs_count(&procs, &params.foe.status_immunities);
    if applied_count > 0 && direct {
        if let Some((hits, health)) = active.bespoke.as_ref().and_then(|b| b.heal_every_status_hits) {
            bespoke.status_heal_hits += 1;
            if bespoke.status_heal_hits >= hits {
                bespoke.status_heal_hits = 0;
                r.incoming.status_health_restored += arc.wielder_at(&params.tenno, t).heal(health, &mut r.incoming);
            }
        }
    }
    // Overwhelming Attrition's TRIGGER, evaluated once the proc
    // list is final: "On Hit that is neither Critical nor applies
    // a Status Effect" (wiki). PER DAMAGE INSTANCE — measured
    // (MEASUREMENTS M11: one shot into a crowd fills all 3 stacks,
    // and one shot at a LONE target grants exactly 2 — the direct
    // hit and the explosion each arm it). So a shot whose direct hit
    // and whose explosion are both plain arms the buff twice,
    // bounded by the stack cap.
    // STRIKING SUCCESSION: "On Hit", with no qualifier at all — so it
    // is armed by the same damage instance the line below inspects, and
    // simply does not read what the instance did. Per instance for the
    // same measured reason (M11): a direct hit and its explosion are
    // two.
    bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::Hit, t, d.extra);
    if direct && !indirect_spatial {
        bump_buffs!(active, buff_stacks, rec_buff_index, rec,
            crate::model::BuffTrigger::DirectHit, t, d.extra);
    }
    if tier > 0 {
        bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::Crit, t, d.extra);
    }
    if tier == 0 && applied_count == 0 {
        bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PlainHit, t, d.extra);
    }
    if direct && active.applies_microwave {
        let body = &mut bodies[body_index];
        body.debuffs.microwave_contact(params.body(body_index).map_or(&params.foe, |s| s.params), body.state.overguard, t);
    }
    // ...and ARM it for the next pellet. ONE roll per pellet that
    // landed at least one status — "Applying multiple status effects in
    // a single hit does not increase the chance for the effect" — and
    // per PELLET rather than per trigger pull, since the card says it
    // triggers "separately for each bullet when using Multishot".
    //
    // Rolled BEFORE `settle_procs` consumes `procs`, and after the spend
    // above: a pellet that spends the buff can re-arm it with its own
    // status, which is what makes a high-status weapon hold it up.
    if let Some(sc) = params.super_crit_on_status {
        if applied_count > 0 && d.extra.chance(sc.chance) {
            *super_crit_armed = true;
        }
    }
    if let Some(b) = active.bespoke.as_deref() {
        if let Some(ss) = b.super_status_on_crit {
            if tier > 0 && d.extra.chance(ss.chance) {
                bespoke.super_status_armed = true;
            }
        }
        if applied_count > 0 {
            if let Some(sf) = b.status_frenzy {
                if t >= bespoke.status_frenzy_until {
                    bespoke.status_frenzy_until = t + sf.duration_seconds;
                }
            }
            if b.extra_tau_on_status_chance > 0.0
                && !params.foe.status_immunities.contains(&DamageType::Tau)
                && !procs.contains(&DamageType::Tau)
                && d.extra.chance(b.extra_tau_on_status_chance)
            {
                procs.push(DamageType::Tau);
            }
        }
    }
    // PARAGON ESSENCE: "On Status Effect", one stack per status that
    // LANDS. Read literally — the card names the effect, not the hit —
    // so a pellet that procs twice earns two. Bumped before
    // `settle_procs` consumes the list, and only here: this is where a
    // PELLET's own statuses land, and a field tick's or an extra hit's
    // are a different sentence that no card in the roster has written
    // yet.
    if direct && active.form == crate::model::FormKind::Neutral && swing.as_ref().is_some_and(|h| h.next_swing_index.is_some()) {
        bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::FinalNeutralHit, t, d.extra);
    }
    if !params.foe.status_immunities.contains(&DamageType::Puncture) {
        for _ in procs.iter().filter(|p| **p == DamageType::Puncture) {
            bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::PunctureStatus, t, d.extra);
        }
    }
    for _ in 0..applied_count {
        bump_buffs!(active, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::StatusApplied, t, d.extra);
    }
    // INDEPENDENT PROCS land on the HIT, not on the roll — that is what
    // "independent from damage" means, and it is why this is here
    // rather than inside `settle_procs`: a weapon that lifts lifts with
    // no status chance at all, and a field tick or an Extra Hit that
    // borrows this weapon's vector does NOT lift, because it is not
    // this attack landing.
    //
    // Against one target at the centre the direct and the radial of the
    // Mausolon's laser always arrive together, so no distinction is
    // drawn between which of the two lifts.
    let scene_cc = arena.scene_3d.as_deref();
    let duplicate = params.arcane.displacement_stacks > 0 && displacement.accepted(&bodies[body_index], scene_cc, body_index, t);
    let og_blocks_cc = scene_cc.is_some() && bodies[body_index].state.overguard > 0.0;
    if let Some(scene) = scene_cc.filter(|_| !killed && effective > 0.0 && (body_index != 0 || !active.uses_melee_volume())) {
        if bodies[body_index].debuffs.lifted.is_some_and(|e| e > t) {
            super::displacement::nudge_lifted_on_hit(
                &mut bodies[body_index],
                scene,
                body_index,
                t,
                params.status_duration_multiplier,
            );
        }
    }
    let lift_interrupted = scene_cc.is_some()
        && (bodies[body_index].debuffs.knockdown.is_some_and(|e| e > t) || bodies[body_index].debuffs.stunned_until > t);
    let can_lift = !og_blocks_cc && !lift_interrupted && scene_cc.is_none_or(|s| s.can_apply_lifted(body_index));
    let can_kd = !og_blocks_cc && scene_cc.is_none_or(|s| s.can_apply_knockdown(body_index));
    if (active.independent_procs.contains(&"lifted") || swing_forced_independent.contains(&"lifted")) && can_lift {
        let heavy_bonus = if active.spends_combo || tennokai_heavy {
            shot.combo_multiplier
        } else {
            0.0
        };
        let dur = super::debuffs::proc_duration(LIFTED_SECONDS, params.status_duration_multiplier) + heavy_bonus;
        bodies[body_index].debuffs.apply_lifted(t, dur, false);
    }
    if swing_forced_independent.contains(&"knockdown") && can_kd {
        let pose_idx = scene_cc.and_then(|s| s.pose_idx(body_index));
        bodies[body_index].debuffs.apply_knockdown(t, pose_idx, params.status_duration_multiplier);
    }
    if direct && can_kd {
        if active.stun_on_contact_seconds > 0.0 {
            bodies[body_index].debuffs.stunned_until = t + active.stun_on_contact_seconds;
            if scene_cc.is_some() {
                bodies[body_index].debuffs.lifted = None;
            }
        }
        if swing.as_ref().is_some_and(|h| h.event_timing.is_some_and(|timing| timing.starts_input && timing.input == 0)) {
            if let Some(sig) = active.bespoke.as_ref().and_then(|b| b.signature.as_ref()).filter(|s|
                s.opening_sleep_seconds > 0.0 && s.matches(&params.tenno.id)) {
                bodies[body_index].debuffs.sleep_until = t + sig.opening_sleep_seconds;
            }
        }
    }
    if (active.independent_procs.contains(&"knockdown") || direct && active.knockdown_on_contact) && can_kd {
        let pose_idx = scene_cc.and_then(|s| s.pose_idx(body_index));
        bodies[body_index].debuffs.apply_knockdown(t, pose_idx, params.status_duration_multiplier);
    }
    if direct && active.independent_procs.contains(&"big_stagger") {
        apply_independent_forced(
            crate::rules::damage::ForcedProcs::from_names(["big_stagger"]),
            &mut bodies[body_index], body_index, scene_cc, t, params.status_duration_multiplier,
        );
    }
    if let Some(radial) = radial_stage {
        apply_independent_forced(
            radial.forced_procs,
            &mut bodies[body_index],
            body_index,
            scene_cc,
            t,
            params.status_duration_multiplier,
        );
    }
        // …AND THE ORDINARY END OF A PELLET, which does get to name
        // what it applied.
        log_this_pellet!(status::applied_procs(&procs, &params.foe.status_immunities).collect());
        // …AND WHAT MELEE INFLUENCE WILL COPY, taken before
        // `settle_procs` consumes the list. Cloned only when the arcane
        // is equipped: this is the hot loop and every other build pays
        // an empty `Vec`.
        let aimed_procs = if !replay && (params.arcane.influence_chance > 0.0 || params.arcane.force > 0.) {
            status::applied_procs(&procs, &params.foe.status_immunities).collect()
        } else {
            Vec::new()
        };
        if direct
            && !killed
            && !no_headshot_bonus
            && part.is_weak_point
            && part.multiplier >= 1.5
            && bodies[body_index].debuffs.point_attraction(&params.foe, t, active.weakpoint_void_proc_seconds)
        {
            r.procs += 1;
        }
        settle_procs(
            &procs,
            seat,
            t,
            body_index,
            // THE HIT'S ATTRITION ROLL TRAVELS WITH ITS STATUSES. A proc's
            // magnitude is the applying instance's — which is why
            // `crit_multiplier` is already here — and Devouring/Devastating
            // Attrition is a per-instance multiplier of exactly that shape,
            // so a DoT applied by a 21x hit ticks for 21x.
            //
            // Measured through the Debilitate chain: the
            // final DoT eats, i.e. 21x21. Two layers for three faction
            // layers — the split instance rolls one, and the other can
            // only be the applying hit's, carried here. A DoT is not a
            // hit, so it never rolls one of its own. MEASUREMENTS M37.
            InstanceScale { extra_proc_seconds: active.bespoke.as_ref().map_or(0.0, |b| if direct { b.direct_extra_proc_seconds } else { b.radial_extra_proc_seconds }), native_source: None, native_part: None,
                mb_live,
                crit_multiplier,
                part_factor: part_factor_here,
                landing,
                attrition,
                // The BASE ATTACK's, so a Blast stack this instance applies
                // remembers the bracket its detonation's extra hit takes —
                // not this stage's, which the detonation itself never gets.
                xh_bracket: xh_base,
                status_damage_live,
            },
            &mut bodies[body_index].debuffs,
            &mut *gal,
            &mut *arc,
            &mut bodies[body_index].state,
            params,
            active,
            &mit,
            &mut *r,
            rec,
            &mut d.status,
            &params.foe,
            DEPTH_PROC,
        );
        // NotifyChallengeManager sees the status applied by this hit.
        bump_status_buffs!(active, buff_stacks, &bodies[body_index].debuffs, t, d.extra);
        if direct && !replay && !fixed_stage && bodies[body_index].state.generation == hit_generation {
            let mut scourge_buf = crate::rules::status::ORDINARY_DAMAGE_TYPES;
            let scourge_len = ArcRuntime::sample_scourge_procs(
                params,
                arc.shot_combo_multiplier,
                &mut d.extra,
                &mut scourge_buf,
            );
            if scourge_len > 0 {
                settle_procs(
                    &scourge_buf[..scourge_len],
                    seat,
                    t,
                    body_index,
                    InstanceScale {
                        extra_proc_seconds: 0.0,
                        native_source: None,
                        native_part: None,
                        mb_live: 0.0,
                        crit_multiplier: 1.0,
                        part_factor: 1.0,
                        landing: ProcLanding::default(),
                        attrition: 1.0,
                        xh_bracket: 1.0,
                        status_damage_live: 0.0,
                    },
                    &mut bodies[body_index].debuffs,
                    &mut *gal,
                    &mut *arc,
                    &mut bodies[body_index].state,
                    params,
                    active,
                    &mit,
                    &mut *r,
                    rec,
                    &mut d.status,
                    &params.foe,
                    DEPTH_PROC,
                );
            }
        }
        if direct && active.melee_perks.shard_echo.is_some() && bodies[body_index].state.generation == hit_generation {
            if active.melee_perks.shard_proxy.is_some() {
                let proxy = spatial.map(|s| s.impact.proxy).or_else(|| m3d_sweep.and_then(|m| m.hits.first()).map(|h| h.proxy));
                if let (Some(proxy), Some(scene)) = (proxy, &arena.scene_3d) {
                    melee_shards::install(seat, active, &mut bodies[body_index], body_index, proxy, scene, t, &mut d.extra);
                }
            }
            arc.shard_contact(seat, active, body_index, hit_generation, active.spends_combo || tennokai_heavy, t);
        }
        if duplicate && bodies[body_index].state.generation == hit_generation
            && afflictions::duplicate_status(seat, body_index, &mut bodies[body_index], &params.foe,
                params, active, t, gal, arc, r, rec, &mut d.status, status_damage_live) { continue; }
        if direct && !ground_finisher && active.form == crate::model::FormKind::Neutral
            && arc.evolution.prompt_chance > 0. && bodies[body_index].state.generation == hit_generation
            && bodies[body_index].state.overguard <= 0. && d.extra.chance(arc.evolution.prompt_chance) {
            let db = &mut bodies[body_index].debuffs;
            db.stunned_until = db.stunned_until.max(t + 3.);
            db.finisher_until = t + 3.;
        }
        if direct && active.form == crate::model::FormKind::Neutral && active.melee_perks.neutral_stun_chance > 0.0
            && bodies[body_index].state.generation == hit_generation && bodies[body_index].state.overguard <= 0.0
            && d.extra.chance(active.melee_perks.neutral_stun_chance) {
            bodies[body_index].debuffs.stunned_until = t + 3.0;
        }
        if active.status_vulnerability_on_heated_hit > 0.0 && bodies[body_index].state.generation == hit_generation {
            bodies[body_index].debuffs.mark_heated_target(active.status_vulnerability_on_heated_hit, t);
        }
        if direct {
            detonate_heavy_status(seat, body_index, &mut bodies[body_index], &params.foe, params, active, windows,
                active.spends_combo || tennokai_heavy, t, gal, arc, r, rec, &mut d.status);
        }
        // MELEE INFLUENCE — every eligible status this swing applied,
        // arriving on everything standing around the body that took it.
        //
        // THE WHOLE SWING SEEDS IT, aimed body and Follow Through
        // alike: *"Melee Influence only triggers from direct melee
        // strikes"*, and a swing reaching past the first body is one of
        // those. A body the swing KILLED seeds nothing — *"hits that
        // one-hit-kill enemies cannot trigger nor benefit"*, which the
        // wiki files under Bugs and which is the behaviour all the same.
        // Melee Duplicate Hit 2 is DoT-typed and carries a damage intermediate,
        // so it neither opens nor spreads Melee Influence.
        if force {
            arc.force_procs(seat, active, t, swing_mult, &aimed_procs, &mut d.extra);
        }
        if !replay && params.arcane.influence_chance > 0.0 {
            influence_seeds.push((body_index, Landed { plain_blast: false, procs: aimed_procs, raw, shares, mb_live, killed: false }));
            // THE SPREAD READS THE WINDOW THIS SWING FOUND OPEN, and the
            // grant below is rolled after: the buff is what an
            // Electricity status GRANTS, so the swing that grants it has
            // already resolved. Nothing published says the granting hit
            // also spreads, and assuming it would invent a copy of the
            // swing.
            let open = t < *influence_until;
            let mut scale = InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None,
                // THE STATUS IS THE SWING'S OWN, one derivation further
                // out — so it burns off the base the struck body's statuses
                // burn off, and only the faction rung differs. The wiki
                // checks it from that side: an ordinary Electricity proc
                // of 228 spreads as 353, and 353 / 228 is exactly one
                // more faction multiplier.
                mb_live,
                crit_multiplier,
                part_factor,
                landing,
                attrition,
                xh_bracket: xh_base,
                status_damage_live,
            };
            if open {
                for (from, landed) in &influence_seeds {
                    if landed.killed {
                        continue;
                    }
                    scale.mb_live = landed.mb_live;
                    let carried: Vec<(DamageType, f64)> = landed
                        .procs
                        .iter()
                        .copied()
                        .filter(|ty| influence_can_spread(*ty))
                        .map(|ty| (ty, landed.raw * landed.shares.share(ty)))
                        .collect();
                    spread_from_influence(
                        seat,
                        body_at,
                        bodies,
                        arena,
                        active,
                        *from,
                        &carried,
                        scale,
                        params.arcane.influence_radius_m,
                        &mut *gal,
                        &mut *arc,
                        &mut *r,
                        rec,
                        d,
                        t,
                    );
                }
            }
            // …AND THE ROLL THAT OPENS IT, off any Electricity status
            // this swing landed. One roll for the swing rather than one
            // per body: the card is *"On Melee Electricity Status"* and
            // a window that is already open cannot be refreshed, so a
            // second success in the same instant buys nothing anyway.
            if !open
                && influence_seeds.iter().any(|(_, l)| {
                    !l.killed && l.procs.contains(&DamageType::Electricity)
                })
                && d.extra.chance(params.arcane.influence_chance)
            {
                *influence_until = t + params.arcane.influence_seconds;
            }
        }
    }
}
