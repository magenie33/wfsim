// SPDX-License-Identifier: AGPL-3.0-or-later
//! THE INCARNON CYCLE'S TRANSITIONS — the two ways in and the two ways out,
//! and what each of them costs the fight: an animation, a magazine, the piles
//! a refill takes, and the buffs a reload arms.

use super::*;
use crate::data::apl::Action;

/// HOW LONG EACH ABILITY'S WINDOW HAS LEFT — the one fact a `buff.X.remains`
/// rule reads. Zero for an ability nobody picked and for one already lapsed.
#[wfsim_gas_macro::metered]
pub(super) fn ability_remains(params: &FightParams, t: f64) -> impl Fn(&str) -> f64 + '_ {
    move |id: &str| {
        params
            .abilities_now()
            .iter()
            .filter(|a| a.id == id && a.live_at(t))
            .map(|a| a.ends_at_seconds - t)
            .fold(0.0, f64::max)
    }
}

/// WHAT THE SHOT LOOP DOES NEXT, when a transition has decided it.
pub(super) enum Flow {
    /// The shot never happens: the loop starts again at the new `t`.
    Continue,
    /// The engagement is over — a dry reserve, or the clock.
    Break,
    /// Nothing here stopped the shot; carry on with it.
    Go,
    /// The switch to the other mode has run (`t` is past it): the seat takes
    /// up the other mode's params, and the loop starts again.
    Switch,
    /// Manual alt-fire detonation of live mines or interactive orbs.
    DetonateAltFire,
}

/// WHERE A SEAT HOLDING TWO MODES CAN SWITCH TO, and what it costs: the form
/// kind's id, the switch already divided by `1 + bucket`, and the bucket.
#[derive(Debug, Clone, Copy)]
pub(super) struct SwitchTo {
    pub(super) form: &'static str,
    pub(super) seconds: f64,
    pub(super) bucket: f64,
}

/// THE CHARGE-MAGAZINE CYCLE: a form that ends when its magazine runs out.
///
/// Both ways across the boundary are here — the revert when the charge
/// magazine empties, and the base form's own reload — because the two share
/// the animation, the refill and the piles either of them takes.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn charge_magazine_cycle(
    params: &FightParams,
    apl: &crate::data::apl::Apl,
    tennokai: bool,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    next_cost: f64,
    t: &mut f64,
    r: &mut RunResult,
    ammo: &mut Ammo,
    incarnon: &mut IncarnonState,
    double_tap: &mut DoubleTap,
    windows: &mut CardWindows,
    arc: &mut ArcRuntime,
    buff_stacks: &mut [LiveStacks],
    rs_armed: &mut bool,
    opening_closed: &mut bool,
    field_duration_boost: &mut bool,
    beam: &mut BeamRamp,
    target_ramps: &mut Vec<TargetRamp>,
    // When the last shot left — what a battery's delay counts from.
    last_shot_t: f64,
    spool: &Spool,
    bespoke: &mut BespokeState,
    in_flight_count: usize,
    switch_to: Option<SwitchTo>,
) -> Flow {
        // WHAT THE LIST CALLS FOR AT THIS INSTANT. Asked once and matched
        // against, so the branches below are what the fight DOES and the list
        // is what decides — a rule inserted above `reload` stops the reload.
        let remains = ability_remains(params, *t);
        let mut now_state = incarnon.now(params, ammo, next_cost, *t, tennokai, &remains, switch_to.map(|s| s.form));
        if bespoke.paired_swap_pending { now_state.switch_to = None; }
        now_state.paired_charges = [bespoke.precision, bespoke.ferocity];
        now_state.beacon_needed = params.bespoke.as_ref().is_some_and(|b| b.beacon_crit_chance_bonus > 0.0)
            && *t >= bespoke.beacon_until
            && in_flight_count == 0
            && ammo.loaded >= 2.0 - 1e-9;
        now_state.beacon_sent = params.bespoke.as_ref().is_some_and(|b| b.beacon_duration_seconds.is_some())
            && (*t < bespoke.beacon_until || in_flight_count > 0 || !can_fire(ammo.loaded, next_cost));
        now_state.detonate_ready = if let Some(cap) = params.max_live_projectiles {
            let planted = bespoke.live_mines.len() + in_flight_count;
            planted >= cap.max(1) as usize
                || (!now_state.can_fire && planted > 0)
                || (planted > 0 && *t + 1.0 / params.fire_rate.max(0.1) >= params.duration_seconds)
        } else if let Some(sp) = &params.simulor_parts {
            let has_live = bespoke.simulor_orbs.iter().any(|o| !o.expires_silently) || in_flight_count > 0;
            bespoke.simulor_orbs.iter().any(|o| !o.expires_silently && o.stacks >= sp.spec.max_stacks)
                || (!now_state.can_fire && has_live)
        } else if params.mutalist_parts.is_some()
            || params.bespoke.as_deref().is_some_and(|b| b.mutalist_passthrough)
        {
            !bespoke.mutalist_orbs.is_empty()
                && (!now_state.can_fire || bespoke.mutalist_orbs.iter().any(|o| o.expires_at - *t <= 1.0))
        } else {
            false
        };
        now_state.orb_needed = match params.bespoke.as_deref() {
            Some(b) if b.mutalist_passthrough => {
                let stacks = bespoke
                    .mutalist_orbs
                    .iter()
                    .filter(|o| o.expires_at > *t + 0.5)
                    .map(|o| o.stacks)
                    .max()
                    .unwrap_or(0);
                stacks + (in_flight_count as u32) < 3 && ammo.loaded >= 5.0 - 1e-9
            }
            Some(b) if b.detonates_live_cubes => {
                bespoke.live_cubes.iter().all(|c| c.expires_at <= *t + 1e-9)
                    && in_flight_count == 0
                    && ammo.loaded >= 10.5 - 1e-9
            }
            Some(b) if b.deploys_turret_mode => {
                *t >= bespoke.turret_active_until && in_flight_count == 0 && ammo.loaded >= 1.0 - 1e-9
            }
            _ => false,
        };
        now_state.orb_active = if params.mutalist_parts.is_some() {
            let stacks = bespoke
                .mutalist_orbs
                .iter()
                .filter(|o| o.expires_at > *t + 0.5)
                .map(|o| o.stacks)
                .max()
                .unwrap_or(0);
            stacks + (in_flight_count as u32) >= 3 || ammo.loaded < next_cost.max(5.0) - 1e-9
        } else if params.bespoke.as_deref().is_some_and(|b| b.shootable_cube.is_some()) {
            !bespoke.live_cubes.is_empty() || in_flight_count > 0 || ammo.loaded < 10.5 - 1e-9
        } else if params.bespoke.as_deref().is_some_and(|b| b.turret_disc.is_some()) {
            *t < bespoke.turret_active_until || in_flight_count > 0 || !now_state.can_fire
        } else {
            false
        };
        let want = if bespoke.dump_left>0 && now_state.can_fire {Action::MagazineBurst} else {apl.pick(&now_state)};
        if want==Action::MagazineBurst && bespoke.dump_left==0 {
            if let Some((delay,_))=params.bespoke.as_ref().and_then(|b|b.magazine_burst) {
                bespoke.dump_left=ammo.loaded.ceil().max(0.) as u32;
                bespoke.dump_spent=0.;bespoke.dump_kills=0;bespoke.dump_rate=Some(delay);
            }
        }
        if want == Action::AltFire
            && params.cycle.is_none()
            && params.form != crate::model::FormKind::AltFire
        {
            return Flow::DetonateAltFire;
        }
        let active = params.cycle.as_ref().filter(|_| incarnon.in_base_form)
            .map_or(params, |cy| &cy.base_form);
        if want == Action::Reload && params.tenno.state.holster_to_refill && !params.tenno.state.solo_weapon
            && active.holstered_reload_fraction > 0.0 && active.ammo_efficiency_applies
            && !active.uses_reserve_arrows() && active.battery.is_none() {
            let (loaded, cap) = if incarnon.in_base_form && params.cycle.is_some() {
                (&mut incarnon.base_magazine, ammo.base_cap(active))
            } else { (&mut ammo.loaded, ammo.cap) };
            let want = reload_draw(cap, *loaded);
            let available = if params.infinite_reserve { want } else { want.min(ammo.reserve) };
            if available <= 0.0 { return Flow::Break; }
            // WEAPON_AUTO_RELOAD_RATE accumulates fractional clip per second without rounding.
            let per_second = (cap * active.holstered_reload_fraction).max(1e-9);
            let seconds = (available / per_second).ceil();
            let elapsed = seconds.min((params.duration_seconds - *t).max(0.0));
            for (buff, stack) in active.stacking_buffs.iter().zip(buff_stacks.iter_mut()) {
                if buff.per_stack != 0.0 && buff.trigger == crate::model::BuffTrigger::Equip {
                    stack.stacks = 0;
                    stack.each.clear();
                    stack.expiry = *t;
                }
            }
            let start_t = *t;
            let refilled = draw_from(&mut ammo.reserve, params.infinite_reserve, available.min((elapsed * per_second).floor()));
            *loaded += refilled;
            if refilled > 0.0 && active.battery.is_none() {
                // PrimaryDamagePerAmmoOnReload.lua polls GetAmmoInClip() live while
                // holstered; each AutoReloadHolstered tick adds 1 round, overwriting
                // the bonus to the 1-round value and resetting duration at the last tick.
                let last_tick_t = start_t + refilled / per_second;
                arc.note_plated_round(&params.arcane, refilled.min(1.0), cap, last_tick_t);
            }
            r.downtime_seconds += elapsed;
            *t += elapsed;
            if *t < params.duration_seconds {
                bump_on_trigger(active, buff_stacks, crate::model::BuffTrigger::Equip, *t, rng);
            }
            record_weapon(params, rec, ammo, incarnon);
            if active.bespoke.as_ref().is_some_and(|b| b.pellet_spool.is_some()) && refilled > 0.0 {
                return Flow::Continue;
            }
            return if *t >= params.duration_seconds || !can_fire(ammo.available(params, incarnon), next_cost) {
                Flow::Break
            } else { Flow::Go };
        }
        if active.uses_reserve_arrows() && want == Action::Reload {
            return if can_fire(ammo.available(params, incarnon), next_cost) { Flow::Go } else { Flow::Break };
        }
        if let Some(cy) = params.cycle.as_ref().filter(|c| c.ends == Ends::ChargeMagazine || (c.ends == Ends::SingleShot && incarnon.in_base_form)) {
            let base_cap = ammo.base_cap(&cy.base_form);
            if want == Action::TransformOut {
                let suspend_at = *t;
                if params.beam_ramp.is_some_and(|s| s.reset_on_release) {
                    *beam = BeamRamp::default();
                }
                incarnon.power_shot_armed = false;
                // Only entry increments the transform count.
                // COMING OUT OF INCARNON FORM is scaled by reload speed, so it
                // takes Ready Retaliation when the buff is up — and, not being
                // a reload, neither arms nor drops it.
                let spent = rescale_reload(cy.transmute_out_seconds, cy.reload_bucket,
                    live_reload_speed(params, &cy.base_form, *rs_armed, buff_stacks, *t)
                        + super::reload::arcane_reload_speed(params, arc, *t));
                rec.push(*t, None, crate::record::Kind::TransformStart {
                    seconds: spent,
                    into_transmuted: false,
                });
                r.downtime_seconds += spent;
                *t += spent;
                // …but it is NOT a reload, and one perk can tell the difference:
                // see `ClearedBy::Reload`.
                magazine_refilled(&cy.base_form, ammo, r, buff_stacks, rs_armed, opening_closed, false, None);
                incarnon.in_base_form = true;
                incarnon.frozen_beam.swap(beam, target_ramps, suspend_at, *t);
                double_tap.swap(*t);
                incarnon.charges = 0;
                // The outgoing behavior owns ReloadDuringModeSwitch.
                if cy.base_form.by_round_reload.is_some() || params.bespoke.as_deref().is_some_and(|b| b.reload_on_exit) {
                    let loaded = draw_from(&mut ammo.reserve, params.infinite_reserve,
                        reload_draw(base_cap, incarnon.base_magazine));
                    incarnon.base_magazine += loaded;
                    if cy.base_form.battery.is_none() && loaded > 0.0 {
                        arc.note_plated_round(&params.arcane, loaded, base_cap, *t);
                    }
                    let shells = loaded.round().max(0.0) as u32;
                    if shells > 0 && cy.base_form.by_round_reload.is_some() {
                        bump_shells(&cy.base_form, buff_stacks, shells, *t, rng);
                        bump_on_trigger(&cy.base_form, buff_stacks, crate::model::BuffTrigger::ReloadComplete, *t, rng);
                    }
                    ammo.owed_shells = 0;
                } else if ammo.owed_shells > 0 {
                    bump_shells(&cy.base_form, buff_stacks, ammo.owed_shells, *t, rng);
                    ammo.owed_shells = 0;
                    bump_on_trigger(&cy.base_form, buff_stacks, crate::model::BuffTrigger::ReloadComplete, *t, rng);
                }
                record_weapon(params, rec, ammo, incarnon);
                rec.push(*t, None, crate::record::Kind::TransformEnd { transmuted: false });
                return Flow::Continue;
            }
            if want == Action::Reload {
                // Base-form reload. A dry finite reserve stops the gun here
                // exactly as it does outside the cycle — the weapon is out of
                // ammo, not out of one of its two forms.
                if !params.infinite_reserve && ammo.reserve < 1e-9 {
                    return Flow::Break;
                }
                // FROM EMPTY OR NOT, read before anything refills it — see the
                // plain path below, which asks the same question the same way.
                let from_empty = !can_fire(incarnon.base_magazine, 1.0);
                // THE SAME CLEAR as the plain path below: an empty magazine
                // takes the pile whichever branch notices it, and a CYCLE
                // reloads the base form here.
                let clears = if from_empty {
                    crate::model::ClearedBy::EmptyMagazine
                } else {
                    crate::model::ClearedBy::PartialReload
                };
                for (i, b) in cy.base_form.stacking_buffs.iter().enumerate() {
                    if b.per_stack != 0.0 && b.cleared_by == clears {
                        buff_stacks[i] = LiveStacks::seed(0, b.max_stacks, b.duration);
                    }
                }
                let rs = live_reload_speed(&cy.base_form, &cy.base_form, *rs_armed, buff_stacks, *t);
                let spent = live_reload_time_for_capacity(&cy.base_form, params, arc, rs, *t, from_empty, base_cap);
                if cy.base_form.bespoke.as_ref().is_some_and(|b| b.aimed_guard.is_some()) {
                    bespoke.shield_closed_until = bespoke.shield_closed_until.max(*t + spent);
                }
                schedule_reload_effects(&cy.base_form, ammo, incarnon.base_magazine, base_cap, *t, spent, from_empty);
                windows.perfect_reload_heat = false;
                if let Some(rad) = cy.base_form.empty_reload_radial.filter(|_| from_empty) {
                    bespoke.empty_reload_burst_at = Some(*t + spent * rad.delay_seconds / cy.base_form.reload_seconds.max(1e-9));
                }
                // THE OPENING WINDOW closes when the first reload STARTS, which
                // is here — everything dealt up to this instant is what the
                // magazine you walked in with was worth.
                rec.push(*t, None, crate::record::Kind::ReloadStart { seconds: spent });
                r.downtime_seconds += spent;
                *t += spent;
                magazine_refilled(&cy.base_form, ammo, r, buff_stacks, rs_armed, opening_closed, true, Some(from_empty));
                if cy.base_form.bespoke.as_ref().is_some_and(|b| b.reload_chamber.is_some()) {
                    bespoke.speed_chamber = !bespoke.speed_chamber;
                }
                r.reloads += 1;
                if let Some(b) = cy.base_form.fire_rate_on_reload {
                    windows.fire_rate_after_reload = *t + b.duration;
                }
                if let Some(b) = cy.base_form.base_damage_on_reload {
                    windows.base_damage_after_reload = *t + b.duration;
                }
                // Same whole-rounds rule as the plain reload below (M14), and
                // the same shared reserve: a short draw is a short magazine.
                if from_empty {
                    super::run::grow_base_magazine(&cy.base_form, ammo);
                }
                let base_cap = ammo.base_cap(&cy.base_form);
                let loaded = draw_from(&mut ammo.reserve, params.infinite_reserve,
                    reload_draw(base_cap, incarnon.base_magazine));
                incarnon.base_magazine += loaded;
                if cy.base_form.battery.is_none() {
                    let (pr_loaded, pr_at) = match cy.base_form.by_round_reload {
                        Some((_, _, end_s)) => {
                            let add = params.arcane.reload_bonus
                                + arc.total(&params.arcane.buffs, ArcGrant::ReloadSpeed, *t)
                                + rs;
                            let end_offset = crate::rules::sim::reload_time(end_s, cy.base_form.reload_bonus + add);
                            (loaded.min(1.0), (*t - end_offset).max(0.0))
                        }
                        None => (loaded, *t),
                    };
                    arc.note_plated_round(&params.arcane, pr_loaded, base_cap, pr_at);
                }
                record_weapon(params, rec, ammo, incarnon);
                rec.push(*t, None, crate::record::Kind::ReloadEnd);
                // ONE STACK PER SHELL THIS RELOAD LOADED, counted here and not
                // from a number resolved once at the panel.
                //
                // The static `stacks_per_trigger` is the OUTER form's magazine,
                // and in a cycle the outer form is the INCARNON one — so a
                // base-form reload of 6 shells was granting 60 stacks, straight
                // to +600% fire rate (measured 61 on the Felarx).
                // Counting the draw is the same rule the Incarnon route already
                // used and it needs no second number to stay true: a dry
                // reserve loads fewer shells and pays fewer stacks, with
                // nothing written down to say so.
                bump_shells(&cy.base_form, buff_stacks, loaded.round().max(0.0) as u32, *t, rng);
                bump_on_trigger(&cy.base_form, buff_stacks, crate::model::BuffTrigger::ReloadComplete, *t, rng);
                if from_empty {
                    bump_on_trigger(&cy.base_form, buff_stacks, crate::model::BuffTrigger::ReloadFromEmpty, *t, rng);
                    // Renewed Horror: "On Reload from Empty".
                    *field_duration_boost = true;
                }
                return Flow::Continue;
            }
        } else if let (Action::SwitchMode { .. }, Some(sw)) = (&want, switch_to) {
            // THE SWITCH IS ON THE RELOAD CLOCK ("Mode swapping speed is
            // affected by Reload Speed", wiki Haalvu) and is not a reload:
            // nothing keyed to one fires, and a battery refills through it as
            // through any other pause.
            let spent = rescale_reload(sw.seconds, sw.bucket, live_reload_speed(params, params, *rs_armed, buff_stacks, *t));
            r.downtime_seconds += spent;
            *t += spent.max(1e-6);
            if *t >= params.duration_seconds {
                return Flow::Break;
            }
            return Flow::Switch;
        } else if let (Action::Recharge, Some(b)) = (&want, params.battery) {
            let from = if last_shot_t.is_finite() { last_shot_t } else { *t };
            let add = params.arcane.reload_bonus
                + arc.total(&params.arcane.buffs, ArcGrant::ReloadSpeed, *t)
                + live_reload_speed(params, params, *rs_armed, buff_stacks, *t);
            let delay = b.delay_partial_seconds / crate::rules::sim::reload_divisor(1.0 + params.reload_bonus + add);
            let regen_from = (from + delay).max(ammo.battery_synced_at);
            let full = regen_from + (ammo.cap - (ammo.loaded + ammo.battery_credit)).max(0.0) / b.regen_per_second.max(1e-9);
            let wait = (full - *t).max(0.0);
            r.downtime_seconds += wait;
            *t += wait;
            if *t >= params.duration_seconds {
                return Flow::Break;
            }
            return Flow::Continue;
        } else if matches!(want, Action::Reload | Action::PerfectReload) {
            let perfect = want == Action::PerfectReload;
            // U45-PELLET-SPOOL-AMMO-01. The blocked trigger waits one more
            // refire interval before auto-reload. Keep only its native packet.
            if let Some(ps) = active.bespoke.as_ref().and_then(|b| b.pellet_spool).filter(|_|
                !now_state.can_fire && !perfect && bespoke.held_pellets.is_none()
                && last_shot_t.is_finite() && spool.due > last_shot_t
                && *t <= spool.due + 1e-9 && active.tenno.state.trigger_release_seconds == 0.0
                && (params.infinite_reserve || ammo.reserve > 0.0)
            ) {
                bespoke.held_pellets = Some(ps.pellets_at(spool.shots));
                let wait = spool.due - last_shot_t;
                r.downtime_seconds += wait.min((params.duration_seconds - *t).max(0.0));
                *t += wait;
                return Flow::Continue;
            }
            bespoke.flux_next_roll = 0.;
            let from_empty = !can_fire(ammo.loaded, next_cost.max(1.0));
            let clears = if from_empty {
                crate::model::ClearedBy::EmptyMagazine
            } else {
                crate::model::ClearedBy::PartialReload
            };
            for (i, b) in params.stacking_buffs.iter().enumerate() {
                if b.per_stack != 0.0 && b.cleared_by == clears {
                    buff_stacks[i] = LiveStacks::seed(0, b.max_stacks, b.duration);
                }
            }
            if !params.infinite_reserve && ammo.reserve < 1e-9 {
                return Flow::Break;
            }
            let cantare_rs = match params.reload_return {
                Some(crate::build::loadout::ResolvedReloadReturn::ReturningBlades { reload_speed_bonus, .. })
                    if *t < arc.recall_bonus_until => reload_speed_bonus,
                _ => 0.0,
            };
            let rs = live_reload_speed(params, params, *rs_armed, buff_stacks, *t) + cantare_rs;
            let full_spent = live_reload_time_for_capacity(params, params, arc, rs, *t, from_empty, ammo.cap);
            let spent = match params.bespoke.as_ref().and_then(|b| b.perfect_reload).filter(|_| perfect) {
                Some(pr) => full_spent * pr.window_pct,
                None => full_spent,
            };
            if params.bespoke.as_ref().is_some_and(|b| b.aimed_guard.is_some()) {
                bespoke.shield_closed_until = bespoke.shield_closed_until.max(*t + spent);
            }
            schedule_reload_effects(params, ammo, ammo.loaded, ammo.cap, *t, spent, from_empty);
            if let Some(rad) = params.empty_reload_radial.filter(|_| from_empty) {
                bespoke.empty_reload_burst_at = Some(*t + spent * rad.delay_seconds / params.reload_seconds.max(1e-9));
            }
            rec.push(*t, None, crate::record::Kind::ReloadStart { seconds: spent });
            r.downtime_seconds += spent;
            if params.reload_return.is_some() {
                bespoke.recalled_through = r.shots;
                bespoke.pending_reload_return = Some(*t);
                arc.recall_hits = 0;
            }
            *t += spent;
            windows.perfect_reload_heat = perfect && params.bespoke.as_ref().is_some_and(|b| b.perfect_reload.is_some());
            let is_magazine_reload = params.battery.is_none();
            magazine_refilled(params, ammo, r, buff_stacks, rs_armed, opening_closed, is_magazine_reload, is_magazine_reload.then_some(from_empty));
            if is_magazine_reload && params.bespoke.as_ref().is_some_and(|b| b.reload_chamber.is_some()) {
                bespoke.speed_chamber = !bespoke.speed_chamber;
            }
            r.reloads += 1;
            if is_magazine_reload {
                if let Some(b) = params.fire_rate_on_reload {
                    windows.fire_rate_after_reload = *t + b.duration;
                }
                if let Some(b) = params.base_damage_on_reload {
                    windows.base_damage_after_reload = *t + b.duration;
                }
            }
            let want = reload_draw(ammo.cap, ammo.loaded);
            let mut requested = want;
            if let Some(rule) = params.bespoke.as_ref().filter(|b| b.reload_health_fraction > 0.0 && *t <= params.duration_seconds) {
                let wielder = arc.wielder_at(&params.tenno, *t);
                if rule.reload_critical_per_step > 0. {
                    let (rounds, paid) = if params.infinite_health {
                        wielder.reload_health_infinite(ammo.loaded, ammo.cap, want)
                    } else {
                        wielder.reload_health(ammo.loaded, ammo.cap, want)
                    };
                    requested = rounds;
                    r.incoming.reload_health_paid += paid;
                    bespoke.reload_critical = super::wielder::reload_critical(paid, rule.reload_critical_per_step);
                    if requested <= 0. { return Flow::Break; }
                } else {
                    let available = if params.infinite_reserve { want } else { want.min(ammo.reserve) };
                    let frac = rule.reload_health_fraction * (available / ammo.cap.max(1.0)).clamp(0.0, 1.0);
                    r.incoming.reload_health_paid += if params.infinite_health {
                        wielder.pay_health_infinite(frac)
                    } else {
                        wielder.pay_health(frac)
                    };
                }
            }
            let loaded = draw_from(&mut ammo.reserve, params.infinite_reserve, requested);
            ammo.loaded += loaded;
            record_weapon(params, rec, ammo, incarnon);
            rec.push(*t, None, crate::record::Kind::ReloadEnd);
            if is_magazine_reload {
                let (pr_loaded, pr_at) = match params.by_round_reload {
                    Some((_, _, end_s)) => {
                        let add = params.arcane.reload_bonus
                            + arc.total(&params.arcane.buffs, ArcGrant::ReloadSpeed, *t)
                            + rs;
                        let end_offset = crate::rules::sim::reload_time(end_s, params.reload_bonus + add);
                        (loaded.min(1.0), (*t - end_offset).max(0.0))
                    }
                    None => (loaded, *t),
                };
                arc.note_plated_round(&params.arcane, pr_loaded, ammo.cap, pr_at);
                bump_shells(params, buff_stacks, loaded.round().max(0.0) as u32, *t, rng);
                bump_on_trigger(params, buff_stacks, crate::model::BuffTrigger::ReloadComplete, *t, rng);
                if from_empty {
                    bump_reload_from_empty(params, buff_stacks, ammo, *t, rng);
                    *field_duration_boost = true;
                }
            }
            if *t >= params.duration_seconds {
                return Flow::Break;
            }
            if bespoke.held_pellets.is_some() {
                // Efficiency can expire or activate while refilling. Recheck at completion.
                return Flow::Continue;
            }
        }
    Flow::Go
}

/// THE GAUGE, AND THE WAY IN. Kills and pellets charge it; a full one
/// transmutes, which is an animation, a refill and a pile swap — the same
/// three the way out pays (`charge_magazine_cycle`).
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn charge_the_gauge(
    params: &FightParams,
    apl: &crate::data::apl::Apl,
    tennokai: bool,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    d: &mut crate::rules::rng::Draws,
    cy: &IncarnonCycle,
    charge_on: crate::model::ChargeOn,
    base_hit: bool,
    pellets_before: u32,
    headshots_before: u32,
    t: &mut f64,
    r: &mut RunResult,
    ammo: &mut Ammo,
    incarnon: &mut IncarnonState,
    double_tap: &mut DoubleTap,
    buff_stacks: &mut [LiveStacks],
    rs_armed: &mut bool,
    opening_closed: &mut bool,
    beam: &mut BeamRamp,
    target_ramps: &mut Vec<TargetRamp>,
    bespoke: &mut BespokeState,
    arc: &mut ArcRuntime,
) {
        let fresh_kills = r.kills - incarnon.kill_mark;
        incarnon.kill_mark = r.kills;
        let overkill_pellets = std::mem::take(&mut bespoke.overkill_respawn_pellets);
        let overkill_headshots = std::mem::take(&mut bespoke.overkill_respawn_headshots);
        let contacts = (r.pellets + r.punched_contacts).saturating_sub(overkill_pellets);
        let weakpoints = (r.weakpoint_hits + r.headshots_on_others).saturating_sub(overkill_headshots);
        let weighted = contacts.saturating_sub(incarnon.contact_mark)
            + weakpoints.saturating_sub(incarnon.weakpoint_mark)
            + r.blast_gauge_hits.saturating_sub(incarnon.blast_mark);
        incarnon.contact_mark = r.pellets + r.punched_contacts;
        incarnon.weakpoint_mark = r.weakpoint_hits + r.headshots_on_others;
        incarnon.blast_mark = r.blast_gauge_hits;
        // Hits retain their firing form when they land after a return.
        let recharge = !base_hit && params.bespoke.as_ref().is_some_and(|b|b.recharge_critical>0.);
        if incarnon.in_base_form && (base_hit || recharge && bespoke.recharge_armed) {
            incarnon.charges += match charge_on {
                crate::model::ChargeOn::WeakpointHits => {
                    ((r.weakpoint_hits + r.headshots_on_others) - headshots_before)
                        .saturating_sub(overkill_headshots)
                }
                crate::model::ChargeOn::DirectHits => {
                    (r.pellets - pellets_before).saturating_sub(overkill_pellets)
                }
                crate::model::ChargeOn::Kills => if recharge {0} else {fresh_kills},
                crate::model::ChargeOn::HitsAndWeakpoints => weighted,
            };
            // A FULL GAUGE ARMS THE TRANSFORM; the cadence below still
            // runs. A `continue` here would skip the completing shot's OWN
            // interval and let the next shot fire at the same instant,
            // making the transform a free extra shot. The moment is the end
            // of the shot that filled the gauge, which is the start of the
            // next one.
            //
            // The gauge also OVERSHOOTS and that is not a rounding: a
            // 7-pellet shot into a 30-charge gauge arrives at 35 on the
            // fifth shot, never at 30, so the comparison is `>=` and the
            // shot that crosses it is fired in the BASE form.
            let remains = ability_remains(params, *t);
            // The completing shot has paid its ammunition. Select the next
            // input here; the top of the loop prices the selected form and
            // decides any reload before it fires.
            let decision = incarnon.now(params, ammo, 0.0, *t, tennokai, &remains, None);
            let has_guard = cy.base_form.bespoke.as_ref().is_some_and(|b| b.aimed_guard.is_some());
            let action = apl.pick(&decision);
            if has_guard && action == Action::AttemptAltFire && decision.gauge_pct < 1.0 {
                incarnon.charges = 0;
                bespoke.shield_fractional_charge = 0.0;
                record_weapon(params, rec, ammo, incarnon);
                return;
            }
            if action == Action::TransformIn || (cy.ends == Ends::SingleShot && (action == Action::AltFire || (has_guard && action == Action::AttemptAltFire))) {
                if cy.ends == Ends::SingleShot {
                    incarnon.frozen_beam.swap(beam, target_ramps, *t, *t);
                    incarnon.in_base_form = false;
                    incarnon.charges = 0;
                    ammo.loaded = incarnon.base_magazine;
                    ammo.cap = cy.base_form.magazine_size;
                    r.transforms += 1;
                    record_weapon(params, rec, ammo, incarnon);
                    return;
                }
                let suspend_at = *t;
                if cy.base_form.beam_ramp.is_some_and(|s| s.reset_on_release) {
                    *beam = BeamRamp::default();
                }
                // BOTH DIRECTIONS TAKE IT. The wiki says Ready
                // Retaliation "can affect transition INTO Incarnon form
                // with a well-timed manual reload" and not the way back;
                // the second half is wrong, and transforming with an EMPTY
                // magazine is the proof — the animation is faster, so the
                // buff was there before any reload began.
                //
                // WAS THE BASE MAGAZINE ACTUALLY EMPTY? Read BEFORE the
                // refill below, because that is the question the card asks:
                // "Switching to Incarnon Form from empty will also trigger
                // the buff" (wiki, Soma's Fresh Havoc). Transforming with
                // rounds still in the magazine reloads it and earns nothing,
                // which is the one place `ReloadFromEmpty` and
                // `ReloadComplete` are different events.
                let transformed_from_empty = !can_fire(incarnon.base_magazine, 1.0);
                let spent = rescale_reload(cy.transmute_seconds, cy.reload_bucket,
                    live_reload_speed(&cy.base_form, &cy.base_form, *rs_armed, buff_stacks, *t)
                        + super::reload::arcane_reload_speed(params, arc, *t));
                rec.push(*t, None, crate::record::Kind::TransformStart {
                    seconds: spent,
                    into_transmuted: true,
                });
                r.downtime_seconds += spent;
                *t += spent;
                magazine_refilled(&cy.base_form, ammo, r, buff_stacks, rs_armed, opening_closed, true, Some(transformed_from_empty));
                if transformed_from_empty {
                    super::run::grow_base_magazine(&cy.base_form, ammo);
                    bump_on_trigger(&cy.base_form, buff_stacks, crate::model::BuffTrigger::ReloadFromEmpty, *t, &mut d.spine);
                }
                r.transforms += 1;
                incarnon.in_base_form = false;
                incarnon.frozen_beam.swap(beam, target_ramps, suspend_at, *t);
                incarnon.power_shot_armed = false;
                incarnon.power_shot_hit_mark = r.hits;
                double_tap.swap(*t);
                ammo.loaded = ammo.cap;
                // WeaponEx::UpdateModeSwitchState calls ReloadClip() before SwitchBehavior:
                // per-shell shotguns (Beh[0].AmmoTakenPerReload = 1) draw at most 1 shell on
                // Enter (and bulk-load the rest on Exit); magazine Incarnons (AmmoTakenPerReload = -1)
                // bulk-load all missing rounds on Enter. Primary Plated Round polls the base
                // clip delta live (no clear on transform; full mag or 0 reserve leaves the
                // active buff and timer untouched).
                let base_cap = ammo.base_cap(&cy.base_form);
                let want = if cy.base_form.by_round_reload.is_some() {
                    reload_draw(base_cap, incarnon.base_magazine).min(1.0)
                } else {
                    reload_draw(base_cap, incarnon.base_magazine)
                };
                let loaded = draw_from(&mut ammo.reserve, params.infinite_reserve, want);
                incarnon.base_magazine += loaded;
                if cy.base_form.battery.is_none() && loaded > 0.0 {
                    arc.note_plated_round(&params.arcane, loaded, base_cap, *t);
                }
                record_weapon(params, rec, ammo, incarnon);
                rec.push(*t, None, crate::record::Kind::TransformEnd { transmuted: true });
                let shells = loaded.round().max(0.0) as u32;
                if shells > 0 {
                    bump_shells(&cy.base_form, buff_stacks, 1, *t, rng);
                    ammo.owed_shells = if cy.base_form.by_round_reload.is_some() { 0 } else { shells - 1 };
                }
                                                       // Frenzy persists across the transform.
            }
        }
}
