// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT HAPPENS AFTER A SHOT — everything the trigger pull owes once its last
//! pellet has settled: the counters a whole pull moves, the one `Hit` event
//! the shot is, what the swing did to the combo counter, and when the next
//! shot comes due.
//!
//! ONCE PER PULL, NOT PER PELLET, which is what each of these mechanics says
//! of itself — a card that applies "once per enemy hit" is tenfold on a
//! shotgun if it is rolled a pellet at a time.

use super::*;

/// Settle the shot that has just LANDED. `t` is the landing, and a transform
/// the gauge fills here moves it on.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn after_the_landing(
    finalizes: bool,
    base_form_at_fire: bool,
    params: &FightParams,
    apl: &crate::data::apl::Apl,
    flash: bool,
    active: &FightParams,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    d: &mut crate::rules::rng::Draws,
    t: &mut f64,
    landed_this_shot: bool,
    any_big: bool,
    any_head: bool,
    pellets_before: u32,
    headshots_before: u32,
    enemies_hit: u32,
    // DID THIS ROUND COMPLETE A BURST, read when it was FIRED. `None` reads
    // the magazine now, which is that moment only for a shot that does not fly.
    burst_completed: Option<bool>,
    swing: &Option<crate::model::ComboHit>,
    combo_now: f64,
    combo_multiplier: f64,
    combo_spent_at_release: bool,
    tennokai: bool,
    tennokai_heavy: bool,
    tennokai_kill_mark: u32,
    r: &mut RunResult,
    bar: &mut BuffBar,
    arc: &mut ArcRuntime,
    enervate: &mut Option<SecondaryEnervate>,
    frenzy: &mut Frenzy,
    buff_stacks: &mut [LiveStacks],
    rec_buff_index: &[Option<usize>],
    bodies: &mut [Body],
    ammo: &mut Ammo,
    incarnon: &mut IncarnonState,
    double_tap: &mut DoubleTap,
    melee: &mut MeleeState,
    sniper_combo: &mut SniperComboCount,
    rs_armed: &mut bool,
    opening_closed: &mut bool,
    field_duration_boost: &mut bool,
    beam: &mut BeamRamp,
    target_ramps: &mut Vec<TargetRamp>,
    windows: &mut CardWindows,
    bespoke: &mut BespokeState,) {
        if let (Seat::WIELDER, Some(motion), Some(loc)) = (arc.owner_seat, &mut rec.melee_motion, &melee.locomotion_3d) {
            motion.landed(*t, loc, bodies[0].state.at);
        }
        if !finalizes {
            if let Some((cy,charge_on))=params.cycle.as_ref().and_then(|cy|match cy.arms {
                Arms::Gauge{charge_on,..}=>Some((cy,charge_on)),_=>None,
            }) {
                charge_the_gauge(params,apl,flash,rec,rng,d,cy,charge_on,base_form_at_fire,
                    pellets_before,headshots_before,t,r,ammo,incarnon,double_tap,buff_stacks,rs_armed,opening_closed,
                    beam,target_ramps,bespoke,arc);
            }
            return;
        }
        // A SCOPED SHOT THAT HIT NOTHING TAKES ONE OFF THE SHOT COMBO COUNTER
        // (M117): by one, not to zero; the decay timer keeps its own clock; and a
        // miss from the hip takes nothing.
        //
        // PER SHOT, not per pellet: the counter counts trigger pulls that
        // connected, and a multishot pull that lands one pellet connected.
        // Nothing happens on a weapon with no combo, and nothing happens at
        // point blank — `landed_this_shot` cannot be false there.
        if active.sniper_combo.is_some() && params.combo_builds && !landed_this_shot {
            sniper_combo.count = sniper_combo.count.saturating_sub(1);
        }

        // THE SPEAR PLANTS ITS FIELD, and the shot that planted it does not
        // benefit from it — hence here, after every pellet of this throw has
        // landed. The next one is 1.6 s away against a 4.7 s field, so from
        // the second throw on it is simply up; only the opening throw is
        // affected by the ordering, and this is the ordering that claims the
        // least (the wiki has the field pulse ON impact, not before it).
        //
        // ONE FIELD, replaced rather than stacked, which is already what
        // `push_capped(.., 1, ..)` does — and it is the right shape for a
        // second reason the owner measured: a new throw destroys
        // the OLD FIELD at the moment it starts, but what that field already
        // applied to an enemy runs its own clock. A field the sim never
        // re-pulses and a debuff that survives its field are the same thing
        // from the target's side, which is the only side this arena has.
        if let Some(secs) = active.attractor_seconds.filter(|_| params.scene_3d.is_none()) {
            DebuffState::push_capped(&mut bodies[0].debuffs.attractor, *t + secs, 1, *t);
        }

        // REAVER'S RAPTURE: THE ROUND THAT COMPLETED A BURST, counted here —
        // after every pellet of it has landed, so the burst that earns the
        // stack does not carry it. The next burst does.
        //
        // "Not affected by multishot or punch through" is why this is outside
        // the pellet loop; "counts object hits" and "activates even if the
        // first hit of a burst kills the target" are both already true of this
        // arena, where one target respawns and every round reaches it. So a
        // completed burst IS a full burst hit, with nothing left to condition
        // on.
        //
        // A weapon with no burst has a count of one, and then every round
        // completes its own burst — which is what the trigger means there.
        // Full-burst triggers require an actual multi-round burst (`burst.count >= 2`)
        // whose rounds all landed a valid hit (Auto Incarnon forms never complete a burst).
        let completed = burst_completed.unwrap_or_else(|| {
            active
                .burst
                .is_some_and(|b| b.count >= 2 && ammo.rounds_this_mag.is_multiple_of(b.count))
        });
        if completed
            && active
                .burst
                .is_some_and(|b| b.count >= 2 && bespoke.burst_rounds_fired == b.count)
        {
            if bespoke.burst_all_hit {
                bump_buffs!(params, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::FullBurst, *t, rng);
            }
            if bespoke.burst_all_headshots {
                bump_buffs!(params, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::BurstHeadshot, *t, rng);
            }
        }

        // EXECUTIONER'S FORTUNE, SPENT. The roll is per pellet, the effect is
        // not: a magazine fills once however many pellets rolled it, so this is
        // a flag the pellet loop sets and the shot consumes.
        //
        // It is an INSTANT reload, so no time passes — which is the whole perk,
        // and why it is not in the reload bucket. It draws from the reserve
        // like every other refill here (a dry reserve gives nothing), and it
        // fills whole rounds to capacity the way `reload_draw` defines a
        // reload, so an overdrawn counter comes back where a real reload would
        // leave it.
        //
        // A REFILL IS NOT A RELOAD, the rule Sentient Surge established above:
        // `r.reloads` is untouched, so nothing keyed on reloads — Mounting
        // Momentum's shells, Deadly Efficiency's window, Ready Retaliation's —
        // is triggered by it. That is a reading, not a measurement: DE's own
        // text calls it a reload, and if it turns out to arm those buffs this
        // is the one line to change.
        //
        // The form was already checked at the roll — an Incarnon form never
        // sets this flag — so this only has to fill the right counter.
        if ammo.instant_reload_now {
            ammo.instant_reload(params, incarnon);
        }

        // Renewed Horror is spent by the shot that follows the reload, however
        // many grenades that shot put out.
        *field_duration_boost = false;

        // GALVANIC RELOAD: "On hitting a target affected by an Electricity
        // status, 40% chance to restore 1 round in the magazine from ammo pool."
        //
        // ONCE PER SHOT, which is the card's own qualifier — "The bonus can only
        // apply once per enemy hit" — and on a shotgun family the difference
        // between that and once per pellet is tenfold. So it is rolled HERE,
        // outside the pellet loop, beside the other per-pull events.
        //
        // "FROM AMMO POOL", so a dry reserve restores nothing: the round is
        // drawn like any other. And a restore is NOT a reload — nothing that
        // watches reloads sees it, the same rule `magazine_refill_on_kill` follows.
        if let Some((st, chance, rounds)) = active.round_restore_on_status {
            if has_status(&bodies[0].debuffs, st) && d.extra.chance(chance) {
                let room = (ammo.cap - ammo.loaded).max(0.0);
                let want = rounds.min(room);
                if want > 0.0 {
                    ammo.loaded += draw_from(&mut ammo.reserve, params.infinite_reserve, want);
                }
            }
        }

        // ONE Hit event per trigger pull (hitscan pellets are not separate
        // Hits - GLOSSARY): headshot/big-crit flags aggregate any pellet.
        let hit = Event::Hit(Hit {
            big_crit: any_big,
            headshot: any_head,
            target_alive: true,
        });
        // A BLAST THAT WENT OFF SINCE THE LAST SHOT IS A HIT TOO — one per
        // MOMENT, however many stacks shared it, which is what the pile records.
        //
        // A fuse paying out is a damage number at a moment, and that is what an
        // arcane counting hits sees: nine stacks expiring one at a time are
        // nine, ten going off together are one. AND BLAST NEVER CRITS, so a pop
        // only ever BUILDS the ramp — it can never fill the big-crit counter
        // that resets it, which is why `big_crit` is false here and not read
        // from anything.
        //
        // Fed at the pop's own time and before this shot's, because both are
        // true: the arcane is rate-limited, and the ramp this shot fires under
        // is the one the pops left behind.
        for pop in arc.blast_pops.drain(..) {
            if let Some(en) = enervate.as_mut() {
                en.on_event(
                    &Event::Hit(Hit { big_crit: false, headshot: false, target_alive: true }),
                    pop,
                    bar,
                );
            }
        }
        // A blob's creation tick already submitted the contact's damage.
        if let Some(en) = enervate.as_mut().filter(|_| active.blob.is_none()
            && active.bespoke.as_deref().is_none_or(|b| b.turret_disc.is_none())) {
            en.on_event(&hit, *t, bar);
        }
        if active.frenzy {
            frenzy.on_event(&hit, *t, bar);
        }

        // Gauge charging (base phase): every weakpoint PELLET builds one
        // charge (charge_rules); a full gauge transmutes back immediately.
        //
        // A GAUGE IS ONE OF TWO WAYS IN, so the whole block is the GUN's. A
        // melee Incarnon arms on the swing itself (`Arms::HeavyAtCombo`, below
        // beside the combo counter it reads) and skips every line of this: it
        // has no gauge to fill, no charge magazine to fill, and no transmute
        // animation to spend.
        // HOW MANY CHARGES IT TAKES IS THE GAUGE'S OWN BUSINESS NOW: the list
        // asks `gauge.pct`, and `IncarnonState::now` reads the count off the
        // form entry. What this still decides is WHETHER there is a gauge —
        // a melee Incarnon arms on the swing and skips every line of it.
        if let Some((cy, charge_on)) =
            params.cycle.as_ref().and_then(|cy| match cy.arms {
                Arms::Gauge { charge_on, .. } => Some((cy, charge_on)),
                Arms::HeavyAtCombo { .. } => None,
            })
        {
            charge_the_gauge(
                params, apl, flash, rec, rng, d, cy, charge_on, base_form_at_fire, pellets_before, headshots_before,
                t, r, ammo, incarnon, double_tap, buff_stacks,
                rs_armed, opening_closed, beam, target_ramps, bespoke, arc,
            );
        }

        // ---- WHAT THIS SWING DID TO THE COMBO COUNTER -------------------
        //
        // GAIN FIRST, THEN SPEND, and the order is the game's: a heavy attack
        // pays the multiplier that was standing when it went down (read above,
        // into `combo_multiplier`), lands, and then empties the counter.
        //
        // POINTS ARE THE STANCE MULTIPLIER. *"Stance attacks add combo points,
        // scaling with the attack's stance damage multiplier (100% stance
        // damage multiplier = 1 point)"* — one number doing two jobs, and it is
        // the same number in game. PER BODY LANDED, which is the wiki's own
        // reading of the Rauta: *"generates 2 combo points per pellet landing
        // on enemy (max 28 points across 14 pellets)"*.
        //
        // ONLY A LANDED SWING COUNTS: *"Only successful strikes against enemies
        // award points"*, so a miss neither adds nor refreshes.
        if let Some(h) = swing {
            after_swing(
                h, active, params, rec, d, combo_now, combo_multiplier, combo_spent_at_release, tennokai, tennokai_kill_mark,
                tennokai_heavy, pellets_before, enemies_hit, *t,
                r, melee, incarnon, ammo, arc, windows, bespoke, bodies,
            );
        }

}

/// …AND SET THE CLOCK TO THE NEXT SHOT. Apart from the landing because a shot
/// that flies is due again before it arrives: cadence is the TRIGGER's, read
/// at the moment it was pulled.
#[wfsim_gas_macro::metered]
pub(super) fn spool_after_pause(active: &FightParams, spool: &Spool, t: f64) -> f64 {
    if t <= spool.due + 1e-9 {
        return spool.shots;
    }
    let Some(spindown) = active
        .bespoke
        .as_ref()
        .map(|b| b.spindown_seconds)
        .filter(|&s| s > 0.0 && spool.due.is_finite())
    else {
        return 0.0;
    };
    let pause = (t - spool.due).max(0.0);
    let cap = active
        .bespoke
        .as_ref()
        .and_then(|b| b.pellet_spool)
        .map_or_else(
            || active.sustained_fire_rate.map_or(1.0, |s| (s.display_span().2 * 2.0).max(1.0)),
            |ps| f64::from(ps.max_pellets.saturating_sub(ps.initial_pellets).max(1)),
        );
    (spool.shots.min(cap) - (pause / spindown) * cap).max(0.0)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn next_shot_due(
    params: &FightParams,
    active: &FightParams,
    t: &mut f64,
    swing: Option<crate::model::ComboHit>,
    initial_now: f64,
    tennokai: bool,
    tennokai_heavy: bool,
    r: &mut RunResult,
    bar: &mut BuffBar,
    buff_stacks: &mut [LiveStacks],
    ammo: &Ammo,
    incarnon: &IncarnonState,
    melee: &mut MeleeState,
    spool: &mut Spool,
    windows: &CardWindows,
    arc: &mut ArcRuntime,
    rs_armed: bool,
    last_shot_t: &mut f64,
    bespoke: &mut BespokeState,) {
        if let Some(delay)=bespoke.dump_rate {
            *last_shot_t = *t;
            *t += delay;
            if bespoke.dump_left==0 {bespoke.dump_rate=None;}
            spool.due = *t;
            return;
        }
        // Frame actions wait for a committed melee input to finish.
        let input_continues = swing.as_ref().is_some_and(|h| h.event_timing.is_some() && !h.ends_input());
        if let Some(f) = spool.frame.as_mut().filter(|_| !input_continues) {
            arc.evolution.prepare_cast(params, f);
            let next = f.act_all(*t, r.kills);
            arc.evolution.collect_casts(params, f);
            if next > *t { melee.consecutive_throws = 0; }
            *t = next;
        }
        let raw_rate = raw_cadence_rate_with_bespoke(params, active, *t, bar, buff_stacks, windows, melee.deployed_until, bespoke);
        let rate = active.refire.weapon_rate(raw_rate, active.unmodded_fire_rate);
        spool.shots = spool_after_pause(active, spool, *t);
        *last_shot_t = *t;
        // …and then the SPOOL, which is a fraction of whatever that rate came
        // to: a fire-rate mod raises the ceiling and the floor together, so the
        // Phenmor's Incarnon form still spends most of its 408-round magazine
        // at 60% of whatever it was built to.
        let rate = active.sustained_fire_rate.map_or(rate, |s| s.refire_rate(rate, spool.shots));
        spool.shots += 1.0;
        // A bow pays its draw before the trigger; its nock is a separate action.
        if active.bow_cycle.is_some() {
            let nock = nock_span(params, active, arc, buff_stacks, rs_armed, *t);
            r.downtime_seconds += nock.min((params.duration_seconds - *t).max(0.0));
            *t += nock;
        } else {
            *t += seconds_to_next_shot(
                active, *t, rate, raw_rate, initial_now, swing, tennokai, tennokai_heavy, ammo, incarnon, melee,
            );
        }
        if active.bow_cycle.is_none() && params.cycle.as_ref().is_some_and(|c| c.ends == Ends::SingleShot) {
            // This cycle pays the selected attack's draw before its trigger.
            *t -= charge_span_at_rate(active, raw_rate, rate);
        }
        spool.due = *t;
        if active.sustained_fire_rate.is_some() && active.tenno.state.trigger_release_seconds > 0.0 {
            let released = active.tenno.state.trigger_release_seconds;
            r.downtime_seconds += released.min((params.duration_seconds - *t).max(0.0));
            *t += released;
        }
}

/// One attack-speed bucket for animation lead-in, event gaps and recovery.
#[wfsim_gas_macro::metered]
pub(super) fn cadence_rate(params: &FightParams, active: &FightParams, t: f64, bar: &mut BuffBar, buff_stacks: &mut [LiveStacks], windows: &CardWindows) -> f64 {
    active.refire.weapon_rate(raw_cadence_rate(params, active, t, bar, buff_stacks, windows), active.unmodded_fire_rate)
}

#[wfsim_gas_macro::metered]
pub(super) fn raw_cadence_rate(params: &FightParams, active: &FightParams, t: f64, bar: &mut BuffBar, buff_stacks: &mut [LiveStacks], windows: &CardWindows) -> f64 {
    bar.expire(t);
    if params.locks("fire_rate") { return active.fire_rate; }
    let reload = active.fire_rate_on_reload.filter(|_| t < windows.fire_rate_after_reload).map_or(0.0, |b| b.value);
    let stacked = buff_total(active, crate::model::BuffGrant::FireRate, buff_stacks, t);
    let field = if t < windows.support_until { 0.2 } else { 0. };
    let ability = (field + crate::data::abilities::fire_rate_at(&params.abilities_now(), t)) * active.unmodded_fire_rate;
    (active.fire_rate + reload + stacked + ability) * bar.total_contributions().fire_rate_multiplier * (1.0 + active.melee_perks.final_speed_bonus)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn raw_cadence_rate_with_bespoke(
    params: &FightParams,
    active: &FightParams,
    t: f64,
    bar: &mut BuffBar,
    buff_stacks: &mut [LiveStacks],
    windows: &CardWindows,
    deployed_until: f64,
    bespoke: &mut BespokeState,
) -> f64 {
    bar.expire(t);
    if params.locks("fire_rate") { return active.fire_rate; }
    let reload = active.fire_rate_on_reload.filter(|_| t < windows.fire_rate_after_reload).map_or(0.0, |b| b.value);
    let stacked = buff_total(active, crate::model::BuffGrant::FireRate, buff_stacks, t);
    let field = if t < windows.support_until { 0.2 } else { 0. };
    let ability =
        (field + crate::data::abilities::fire_rate_at(&params.abilities_now(), t)) * active.unmodded_fire_rate;
    let mut bespoke_add = 0.0;
    let mut bespoke_mult = 1.0;
    if let Some(b) = active.bespoke.as_deref() {
        if b.deployed_fire_rate_bonus > 0.0 && t < deployed_until {
            bespoke_add += b.deployed_fire_rate_bonus * active.unmodded_fire_rate;
        }
        if let Some(od) = b.overdrive_on_weakpoint_kill {
            if t < bespoke.overdrive_until {
                bespoke_add += od.fire_rate_bonus * active.unmodded_fire_rate;
            }
        }
        if let Some(hk) = b.heavy_kill_speed {
            bespoke.heavy_kill_expiries.retain(|&exp| exp > t);
            bespoke_add += hk.fire_rate_bonus * f64::from(bespoke.heavy_kill_expiries.len() as u32) * active.unmodded_fire_rate;
        }
        if let Some(dr) = &b.dice_roll {
            if matches!(bespoke.dice_face, 5 | 6) {
                bespoke_add += dr.fire_rate_bonus * active.unmodded_fire_rate;
            }
        }
        if let Some(sf) = b.status_frenzy {
            if t < bespoke.status_frenzy_until {
                bespoke_mult *= sf.attack_speed_multiplier;
            }
        }
    }
    (active.fire_rate + reload + stacked + ability + bespoke_add)
        * bar.total_contributions().fire_rate_multiplier
        * bespoke_mult * (1.0 + active.melee_perks.final_speed_bonus)
}

/// A selected charge attack finishes its own draw before it can fire.
#[wfsim_gas_macro::metered]
pub(super) fn charged_shot_span(params: &FightParams, active: &FightParams,
    windows: &CardWindows, bar: &BuffBar, stacks: &mut [LiveStacks], at: f64) -> f64 {
    let Some(draw) = active.charge_seconds else { return 0.0 };
    if params.locks("fire_rate") { return draw; }
    let timed = match active.fire_rate_on_reload {
        Some(b) if at < windows.fire_rate_after_reload => b.value,
        _ => 0.0,
    };
    let add = timed + buff_total(active, crate::model::BuffGrant::FireRate, stacks, at)
        + crate::data::abilities::fire_rate_at(&params.abilities_now(), at) * active.unmodded_fire_rate;
    let raw_rate = (active.fire_rate + add) * bar.total_contributions().fire_rate_multiplier;
    if active.charge_speed.is_some() {
        return charge_span_at_rate(active, raw_rate, active.refire.weapon_rate(raw_rate, active.unmodded_fire_rate));
    }
    let factor = (active.fire_rate + add) / active.fire_rate.max(1e-9)
        * bar.total_contributions().fire_rate_multiplier;
    draw / factor.max(1e-9)
}

/// The selected scalar query uses input 1, independently of absolute refire RPM.
#[wfsim_gas_macro::metered]
pub(super) fn charge_span_at_rate(active: &FightParams, raw_rate: f64, clock_rate: f64) -> f64 {
    let Some(draw) = active.charge_seconds else { return 0.0 };
    let Some(speed) = active.charge_speed else {
        return draw * active.refire.clock_rate(active.fire_rate) / active.refire.clock_rate(clock_rate);
    };
    if !speed.fire_rate || raw_rate == active.fire_rate { return draw; }
    let live = speed.multiplier + (raw_rate - active.fire_rate) / active.unmodded_fire_rate.max(1e-9);
    (draw - speed.hold_seconds) * crate::rules::sim::charge_divisor(speed.multiplier) / crate::rules::sim::charge_divisor(live) + speed.hold_seconds
}
