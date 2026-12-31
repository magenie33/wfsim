// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT HAPPENS BEFORE A SHOT — everything the fight settles between one shot
//! resolving and the next one being fired: the replay's frames, the clock's
//! end, a battery's regen, what the kills since the last shot earned, and the
//! reload or transform the magazine now calls for.
//!
//! IT DECIDES WHETHER THERE IS A SHOT AT ALL, which is why it returns a
//! [`Flow`]: the clock can end the engagement here, and a reload or a
//! transform takes the whole turn.

use super::*;

/// Settle the fight up to this shot's trigger pull.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn before_the_shot(
    params: &FightParams,
    apl: &crate::data::apl::Apl,
    tennokai: bool,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    d: &mut crate::rules::rng::Draws,
    t_at: &mut f64,
    arc: &mut ArcRuntime,
    gal: &mut GalStacks,
    buff_stacks: &mut [LiveStacks],
    bar: &mut BuffBar,
    windows: &mut CardWindows,
    tendril: &mut Tendrils,
    crit_per_hit: &mut CritPerHit,
    incarnon: &mut IncarnonState,
    r: &mut RunResult,
    bodies: &mut [Body],
    ammo: &mut Ammo,
    last_shot_t: f64,
    weakpoint_pile: &mut LiveStacks,
    kill_buff_mark: &mut u32,
    ghost_pile: &mut Ghosts,
    double_tap: &mut DoubleTap,
    rs_armed: &mut bool,
    opening_closed: &mut bool,
    field_duration_boost: &mut bool,
    beam: &mut BeamRamp,
    target_ramps: &mut Vec<TargetRamp>,
    spool: &Spool,
    bespoke: &mut BespokeState,
    in_flight_count: usize,
    switch_to: Option<super::cycle::SwitchTo>,) -> Flow {
    arc.evolution.sample_crowd(params, bodies);
    let t = *t_at;
    bespoke.advance_guard(params, incarnon, t);
    if params.bespoke.as_ref().is_some_and(|b| b.energy_orb_per_cold > 0.) {
        for actor in bodies.iter_mut() {
            actor.debuffs.pending_orbs.retain(|(recipient, chance)| {
                if *recipient != arc.owner_seat {
                    return true;
                }
                if d.extra.chance(*chance) && params.drop_is_in_reach(actor.state.at) {
                    r.incoming.orb_energy += arc.wielder_at(&params.tenno, t).gain_energy(25.);
                }
                false
            });
        }
    }
    if !bespoke.arrow_pickups.is_empty() {
        let before = bespoke.arrow_pickups.len();
        bespoke.arrow_pickups.retain(|at| *at > t);
        let recovered = (before - bespoke.arrow_pickups.len()) as f64;
        let actual = if params.infinite_reserve {
            recovered
        } else {
            (ammo.reserve + recovered).min(params.reserve_ammo) - ammo.reserve
        };
        ammo.reserve = (ammo.reserve + recovered).min(params.reserve_ammo);
        if params.spends_ammo_pool() {
            r.ammo_spent = (r.ammo_spent - actual).max(0.0);
        }
    }
        // THE FRAME FOR THIS INSTANT IS ALREADY DRAWN, by the scan loop just
        // before it chose whose turn this is. It has to be sampled there: a
        // frame carries EVERY seat's buffs and this function holds only the
        // acting one, so sampling here could report no seat's fight but the
        // one that happened to move.
        if t >= params.duration_seconds {
            return Flow::Break;
        }

        // The buff bar has to be settled BEFORE the reload decision, not after:
        // whether an empty magazine reloads depends on what the NEXT shot would
        // cost, and that is a live buff read. Expiry is monotone, so the second
        // `bar.expire` below (at the post-reload t) is still correct.
        // Whether the NEXT shot costs zero ammo — it decides whether an empty
        // magazine reloads, so it has to be known before that branch.
        // A BATTERY REFILLS WHILE NOBODY IS SHOOTING, counted BEFORE anything
        // asks whether this shot can be fired — otherwise an empty magazine
        // goes straight to the reload branch and the mechanic never gets a
        // turn. The gap is the one a spool reads: `t - spool_due` is what the
        // weapon spent not firing (`data::weapons::Battery`).
        //
        // THE EMPTY CASE IS NOT HERE — that is the ordinary reload, whose
        // `reload_seconds` already IS `delay_empty + magazine/rate` (1.25 s on
        // the Shedu). What this adds is the battery filling BETWEEN shots,
        // which on a weapon slowed below one shot per `delay_partial` means it
        // never empties at all.
        if let Some(b) = params.battery {
            let idle = t - last_shot_t;
            let from_empty = ammo.loaded < 1e-9;
            let raw_delay = if from_empty { b.delay_empty_seconds } else { b.delay_partial_seconds };
            let bucket = params.reload_bonus + if from_empty { params.reload_from_empty_speed } else { 0.0 };
            let add = params.arcane.reload_bonus
                + arc.total(&params.arcane.buffs, ArcGrant::ReloadSpeed, t)
                + live_reload_speed(params, params, *rs_armed, buff_stacks, t);
            let delay = raw_delay / crate::rules::sim::reload_divisor(1.0 + bucket + add);
            if last_shot_t.is_finite() && b.regen_per_second > 0.0 && idle > delay {
                let gained = (idle - delay) * b.regen_per_second;
                ammo.loaded = (ammo.loaded + gained).min(ammo.cap);
            }
        }

        let next_cost = {
            let active: &FightParams = match &params.cycle {
                Some(cy) if incarnon.in_base_form => &cy.base_form,
                _ if incarnon.power_shot_armed => params.melee_profiles.get("power_shot").unwrap_or(params),
                _ => params,
            };
            bar.expire(t);
            for lock in &params.locked_buffs {
                if lock.mode == LockMode::Permanent {
                    match lock.buff {
                        LockedBuff::Frenzy => {
                            if active.frenzy {
                                bar.upsert(Frenzy::permanent_buff());
                            }
                        }
                    }
                }
            }
            // Does the next shot cost anything? Feeds `can_fire` below. Only
            // infinite ammo makes it free; efficiency stops at its cap.
            let contribs = bar.total_contributions();
            let (abil_add_eff, abil_mult_eff) = {
                let abils = params.abilities_now();
                (
                    crate::data::abilities::additive_ammo_efficiency_at(&abils, t),
                    crate::data::abilities::ammo_efficiency_at(&abils, t),
                )
            };
            let eff = ammo_efficiency(
                active.ammo_efficiency_applies,
                contribs.ammo_efficiency + arc.evolution.efficiency
                    + buff_total(active, crate::model::BuffGrant::AmmoEfficiency, buff_stacks, t)
                    + abil_add_eff,
                params.arcane.ammo_efficiency,
                arc.total(&params.arcane.buffs, ArcGrant::AmmoEfficiency, t),
                abil_mult_eff,
                contribs.infinite_ammo
                    || weakpoint_ammo(params.weakpoint_stacks, weakpoint_pile, t)
                    || buff_total(active, crate::model::BuffGrant::InfiniteAmmo, buff_stacks, t) > 0.0
                    || (bespoke.ferocity > 0 && active.bespoke.as_ref().is_some_and(|b| b.precision_on_headshot > 0))
                    || t < arc.pistol_ammo_until
                    || t < bespoke.free_ammo_until
                    || t < bespoke.overdrive_until,
            );
            // `active` already picks the form whose magazine is about to be
            // checked, so this is THAT form's cost.
            if active.bespoke.as_ref().is_some_and(|b| b.clip_explosion_bonus_per_round > 0.) {
                if bespoke.dry_throw_ready { 0. } else { 1. }
            } else if eff >= 1.0 - 1e-9 {
                0.0
            } else if active.charges_from_magazine || active.bespoke.as_ref().is_some_and(|b| b.magazine_fraction_damage) {
                1.0
            } else if let Some(ps) = active.bespoke.as_ref().and_then(|b| b.pellet_spool) {
                let cost = |n| ps.ammo_debit(n, bespoke.pellet_ammo_carry).0 * (1.0 - eff);
                // Reprice after reload. A partial refill may only buy the opening shot.
                if ammo.rounds_this_mag == 0 && bespoke.held_pellets.is_some_and(|n| !can_fire(ammo.loaded, cost(n))) {
                    bespoke.held_pellets = None;
                }
                cost(bespoke.held_pellets.unwrap_or_else(|| ps.pellets_at(spool_after_pause(active, spool, t))))
            } else {
                active.ammo_cost * (1.0 - eff)
            }
        };

        // A KILL IS A KILL WHEREVER IT CAME FROM, so on-kill stacks are read
        // off the counter rather than bumped at each of the six places one can
        // happen — a direct hit, a DoT tick, a field tick and three more. The
        // same mark-and-diff Sentient Surge's refill and the tendrils use, two
        // blocks down, and for the same reason: a list of call sites is a list
        // to forget one from.
        if let Some(v) = params.bespoke.as_ref().and_then(|b| b.vendetta) {
            if r.kills != bespoke.vendetta_kill_mark {
                let fresh = r.kills - bespoke.vendetta_kill_mark;
                bespoke.vendetta_kill_mark = r.kills;
                if bespoke.vendetta_attacks_left == 0 {
                    bespoke.vendetta_kills = bespoke.vendetta_kills.saturating_add(fresh);
                    if bespoke.vendetta_kills >= v.kills_required {
                        bespoke.vendetta_kills = 0;
                        bespoke.vendetta_attacks_left = v.enhanced_attacks;
                    }
                }
            }
        }
        if let Some(sc) = params.bespoke.as_ref().and_then(|b| b.slam_capacitor) {
            if r.kills != bespoke.slam_capacitor_kill_mark {
                let fresh = r.kills - bespoke.slam_capacitor_kill_mark;
                bespoke.slam_capacitor_kill_mark = r.kills;
                if params.form != crate::model::FormKind::HeavySlam {
                    bespoke.slam_capacitor_stacks = bespoke.slam_capacitor_stacks.saturating_add(fresh).min(sc.max_stacks);
                }
            }
        }

        if r.kills != *kill_buff_mark {
            let fresh = r.kills - *kill_buff_mark;
            *kill_buff_mark = r.kills;
            for _ in 0..fresh {
                bump_on_trigger(params, buff_stacks, crate::model::BuffTrigger::Kill, t, &mut d.extra);
                // EXACT PENANCE, on the same counter and for the same reason:
                // "Kills from status effects can also trigger the effect", and
                // a DoT kill happens nowhere near the direct-hit site that
                // `instant_reload_on_headshot` is wired to.
                if let Some(chance) = params.instant_reload_on_kill {
                    if d.extra.chance(chance) {
                        ammo.instant_reload_now = true;
                    }
                }
                // PYRANA PRIME'S STREAK, off the same counter and held on the bar:
                // each kill restarts the clock `bar.expire` already runs, so a
                // lapse drops the whole streak. A kill while the second gun is
                // up starts nothing — "will not refresh the duration".
                if let Some(s) = params.kill_streak_summon {
                    use crate::model::KillStreakSummonSpec as K;
                    if bar.get(K::BUFF_ID).is_none() {
                        let streak = bar.get(K::STREAK_BUFF_ID).map_or(0, |b| b.stacks) + 1;
                        if streak >= s.kills {
                            bar.remove(K::STREAK_BUFF_ID);
                            bar.upsert(summoned_gun(s, t));
                        } else {
                            bar.upsert(kill_streak(s, streak, t));
                        }
                    }
                }
            }
        }
        ammo.resize_for_summon(params, bar);

        // TENDRILS and the magazine they keep alive, both re-derived from the
        // counters above before anything decides to reload.
        ammo.refill_on_kill(params, r);
        tendril.settle(params, r);

        // …AND THE SAME MARK-AND-DIFF FOR WHAT IS STANDING. The kills were
        // counted where they happened; this is where they become a duration.
        // The DURATION is the weapon's, so it is read off whichever form
        // carries it — the kills were already filtered by the form that fired.
        let spawner = params
            .spawn_on_kill
            .or_else(|| params.cycle.as_ref().and_then(|c| c.base_form.spawn_on_kill));
        if let Some(g) = spawner {
            ghost_pile.settle(g, t, r);
        }

        // HATA-SATYA's pile, the same mark-and-diff one block up with the
        // counter swapped: hits instead of kills. `r.pellets` is the count of
        // DIRECT pellet hits, which is exactly the qualifying set — "Additional
        // hits from Multishot and Punch Through also count towards the bonus",
        // and both land here.
        //
        // Read at the START of the shot, so the hit that earns a stack does not
        // carry it. That is the rule every other trigger in this loop follows.
        if params.crit_chance_per_hit.is_some() {
            crit_per_hit.settle(params, r, ammo);
        }

        // THE SYNDICATE GAUGE. Affinity the WEAPON earned, which is half of
        // each kill's — "Kill with weapons: Half Affinity goes to the Warframe
        // and half to the killing weapon" (wiki Affinity).
        if let Some(sy) = params.syndicate_radial {
            let syndicate = &mut r.syndicate_accounts[arc.owner_seat.0];
            if syndicate.points >= sy.affinity_to_fill && t >= syndicate.ready_at {
                // Fires, then BOTH rules: points to zero and no conversion at
                // all until the cooldown is out.
                syndicate.points = 0.0;
                syndicate.ready_at = t + sy.cooldown_seconds;
                let wielder = arc.wielder_at(&params.tenno, t);
                wielder.surge(sy, t, &mut r.incoming);
                let moving_center = params.scene_3d.as_ref().and_then(|scene| scene.input().player_travel
                    .map(|travel| (scene, scene.player_origin().along(wielder.travel_offset(travel), 1.))));

                for (index, body) in bodies.iter_mut().enumerate() {
                    let distance = moving_center.map_or_else(|| params.player_distance_m(index, body.state.at), |(scene, center)| {
                        let root = scene.root(index);
                        let pos = body.debuffs.displacement.map_or(root, |m| root.along(m.offset(t), 1.));
                        pos.minus(center).length()
                    });
                    if body.state.phase != Phase::Physical || distance > sy.radius_m {
                        continue;
                    }
                    let foe = params.body(index).expect("arena body").params;
                    fire_syndicate_radial(arc.owner_seat, &sy, r, rec, body, index, foe, gal, arc,
                        params, &mut d.status, t);
                }
            }
        }

        // Phase transitions and reloads.
        // A WEAPON WITH NO MAGAZINE NEVER EMPTIES, so it never reaches the
        // reload below. Topping it up here rather than making `can_fire` lie is
        // what keeps the whole reload path — the event, the animation, the
        // buffs, the windows, the ammo draw — from happening at all, which is
        // the only way to be sure none of it fires: there is no list of
        // reload-keyed effects to keep in step, because the reload does not
        // occur.
        //  rather than the active form: having a clip is a property of
        // the WEAPON, not of which of its forms is being fired, and this is
        // read before the form is decided anyway.
        if params.no_magazine {
            ammo.loaded = ammo.cap;
        }
        let active = params.cycle.as_ref().filter(|_| incarnon.in_base_form)
            .map_or(params, |cy| &cy.base_form);
        if let Some((mites, scene)) = active.bespoke.as_ref().and_then(|b| b.mite_launcher).zip(params.scene_3d.as_deref()) {
            let eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
            let offset = bespoke.teleport_shift.unwrap_or(crate::rules::geometry::Vec3([0.; 3]));
            let origin = scene.player_origin().along(offset, 1.);
            let camera = scene.camera().along(offset, 1.);
            let flight = scene.launch_flight(false, 0., 0., &eligible, None);
            let dir = flight.aim_target.minus(camera).normalized().unwrap_or(flight.direction);
            let reach = active.range_m * active.projectile_speed_mps.unwrap_or(40.) / 40.;
            if scene.beam_acquire(origin, camera, dir, mites.cone_deg, reach, &eligible).is_empty() {
                return Flow::Break;
            }
        }
        if let Some(weapon) = active.bespoke.as_ref().filter(|b| b.magazine_deployment_seconds > 0.0) {
            if bespoke.deployment_refill != Some(ammo.refills) && can_fire(ammo.available(params, incarnon), next_cost) {
                let speed = live_reload_speed(params, active, *rs_armed, buff_stacks, t);
                let spent = crate::rules::sim::reload_time(weapon.magazine_deployment_seconds, active.reload_bonus + speed);
                r.downtime_seconds += spent.min((params.duration_seconds - t).max(0.0));
                *t_at += spent;
                bespoke.deployment_refill = Some(ammo.refills);
                return if *t_at >= params.duration_seconds { Flow::Break } else { Flow::Continue };
            }
        }
        if active.bespoke.as_ref().and_then(|b| b.charge_input.as_ref())
            .zip(active.tenno.state.charge_release_ratio).is_some_and(|(rule, fraction)| fraction < rule.minimum_ratio) {
            return Flow::Break;
        }
        if active.uses_reserve_arrows() && !can_fire(ammo.available(params, incarnon), next_cost) {
            if let Some(at) = bespoke.arrow_pickups.iter().copied().min_by(f64::total_cmp) {
                *t_at = at;
                return Flow::Continue;
            }
            return Flow::Break;
        }
        // …AND A CLOCK ENDS THE OTHER KIND, before the magazine block below,
        // which is entirely about a magazine a melee weapon does not have.
        // *"activate Incarnon Form for 90 seconds"* — the window runs from the
        // swing that armed it, is not refreshed by anything, and re-arms the
        // same way it armed the first time.
        if let Some(cy) = &params.cycle {
            if let Ends::After(_) = cy.ends {
                let remains = crate::fight::cycle::ability_remains(params, t);
                let out = apl.pick(&incarnon.now(params, ammo, next_cost, t, tennokai, &remains, None))
                    == crate::data::apl::Action::TransformOut;
                if out {
                    if params.beam_ramp.is_some_and(|s| s.reset_on_release) {
                        *beam = BeamRamp::default();
                    }
                    incarnon.power_shot_armed = false;
                    incarnon.frozen_beam.swap(beam, target_ramps, t, t);
                    incarnon.in_base_form = true;
                    record_weapon(params, rec, ammo, incarnon);
                }
            }
        }
        if let Some(cy) = params.cycle.as_ref().filter(|c| c.ends == Ends::SingleShot) {
            if let Arms::Gauge { charge_on, .. } = cy.arms {
                let was_base = incarnon.in_base_form;
                charge_the_gauge(params, apl, tennokai, rec, rng, d, cy, charge_on, true,
                    r.pellets, r.weakpoint_hits + r.headshots_on_others,
                    t_at, r, ammo, incarnon, double_tap, buff_stacks, rs_armed, opening_closed,
                    beam, target_ramps, bespoke, arc);
                if was_base && !incarnon.in_base_form { return Flow::Continue; }
            }
        }
        let flow = charge_magazine_cycle(
            params, apl, tennokai, rec, rng, next_cost, t_at, r, ammo, incarnon, double_tap,
            windows, arc, buff_stacks, rs_armed, opening_closed,
            field_duration_boost, beam, target_ramps, last_shot_t, spool, bespoke, in_flight_count, switch_to,
        );
        if let Some((ret_at, ret_rounds)) = bespoke.pending_reload_return.take() {
            super::reload::settle_reload_return(
                Seat::WIELDER, params, ret_at, ret_rounds, windows, gal, arc, bespoke, r, rec, d, bodies,
            );
        }
        flow
}
