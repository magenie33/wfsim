use super::*;

/// JadePassive.lua counts each RadiationDamageProc owner once inside Affinity
/// Range (wiki Affinity, 50 m). Upgrade 244 uses STACKING_MULTIPLY.
#[wfsim_gas_macro::metered]
pub(super) fn confusion_crit_bonus(params: &FightParams, bodies: &[Body], sample: f64) -> f64 {
    let mut bonus = 0.0_f32;
    for (index, body) in bodies.iter().enumerate() {
        if body.state.phase == Phase::Physical
            && body.debuffs.confusion.iter().any(|&end| end > sample)
            && crate::rules::space::within(params.player_distance_m(index, body.state.at), 50.0)
        {
            bonus += 0.4;
            if bonus >= 2.0 { return 2.0; }
        }
    }
    f64::from(bonus)
}

/// THE SHOT COMBO COUNTER as it stands at `t`, given the count as of the last
/// landing hit. Decay is computed rather than ticked because this loop has no
/// clock of its own: it advances shot to shot, and a counter that lost one per
/// elapsed period is exactly what *"reduced by 1 after a short period of time
/// that no successful hits have been made"* describes.
///
/// A MISS never happens here. The wiki's other decay trigger — *"or if the
/// player misses a shot"* — needs an accuracy model this arena does not have
/// (docs/UNMODELLED.md: no distance), so every shot lands and the counter only
/// ever decays through time. It is recorded on the weapon's card as the one
/// way this runs generous.
#[wfsim_gas_macro::metered]
pub(super) fn combo_at(
    spec: Option<crate::model::SniperCombo>,
    held: bool,
    count: u32,
    last_hit: f64,
    t: f64,
) -> u32 {
    combo_at_with_reset(spec, held, false, count, last_hit, t)
}

#[wfsim_gas_macro::metered]
pub(super) fn combo_at_with_reset(
    spec: Option<crate::model::SniperCombo>,
    held: bool,
    resets_completely: bool,
    count: u32,
    last_hit: f64,
    t: f64,
) -> u32 {
    let Some(c) = spec else { return 0 };
    if held || c.seconds <= 0.0 {
        return count;
    }
    if resets_completely {
        return if t - last_hit >= c.seconds { 0 } else { count };
    }
    let lost = ((t - last_hit) / c.seconds).floor();
    if lost <= 0.0 {
        count
    } else if lost >= f64::from(u32::MAX) {
        0
    } else {
        count.saturating_sub(lost as u32)
    }
}

/// A stacking spec's decay period, or 0 when the spec is absent.
/// PYRANA PRIME'S STREAK, as the bar holds it: `stacks` kills on one clock.
#[wfsim_gas_macro::metered]
pub(super) fn kill_streak(s: crate::model::KillStreakSummonSpec, stacks: u32, t: f64) -> crate::rules::buffs::Buff {
    crate::rules::buffs::Buff {
        id: crate::model::KillStreakSummonSpec::STREAK_BUFF_ID.into(),
        scope: crate::rules::buffs::BuffScope::Weapon,
        stacks,
        expiry_seconds: Some(t + s.kill_window_seconds),
        contributions: crate::rules::buffs::Contributions::default(),
    }
}

/// PYRANA PRIME'S SECOND GUN, as the bar holds it: the fire-rate half is a
/// bar multiplier like Frenzy's, and the magazine half reads whether it is up.
#[wfsim_gas_macro::metered]
pub(super) fn summoned_gun(s: crate::model::KillStreakSummonSpec, t: f64) -> crate::rules::buffs::Buff {
    crate::rules::buffs::Buff {
        id: crate::model::KillStreakSummonSpec::BUFF_ID.into(),
        scope: crate::rules::buffs::BuffScope::Weapon,
        stacks: 1,
        expiry_seconds: Some(t + s.duration_seconds),
        contributions: crate::rules::buffs::Contributions {
            fire_rate_multiplier: s.fire_rate_multiplier,
            ..Default::default()
        },
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn dur(spec: &Option<crate::model::StackSpec>) -> f64 {
    spec.as_ref().map_or(0.0, |s| s.duration)
}

#[wfsim_gas_macro::metered]
pub fn run_once(params: &FightParams, rng: &mut Rng) -> RunResult {
    run_once_traced(params, rng, None, &mut crate::record::Record::off())
}

/// WHAT THE STACKING BUFFS OF ONE GRANT ARE WORTH at `t`, summed over the
/// cards that grant it, with the live stacks the run holds.
///
/// IT TAKES THE PANEL EXPLICITLY, and that is not a style choice: in a CYCLE
/// the two forms resolve the same buff against different base rates (the
/// Furis Incarnon's 12 ticks/s against the base form's 10), so a FireRate
/// buff's absolute `per_stack` differs per form. Reading the outer `params`
/// instead of the ACTIVE form handed the base form the Incarnon form's rate.
/// The STACKS stay shared (one buff, one count, across the whole engagement);
/// only the conversion is per form.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn buff_total(from: &FightParams, grant: crate::model::BuffGrant, stacks: &mut [LiveStacks], t: f64) -> f64 {
    if from.stacking_buffs.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for (i, b) in from.stacking_buffs.iter().enumerate() {
        let matches_grant = match grant {
            crate::model::BuffGrant::BaseDamage =>
                (b.grant == grant && from.universal_damage_mods_apply)
                || (b.grant == crate::model::BuffGrant::MeleeDamage && from.melee_damage_mods_apply),
            _ => b.grant == grant,
        };
        if matches_grant {
            sum += b.per_stack * stacks[i].current(t, b.duration) as f64;
        }
    }
    sum
}





/// Native camera rotation spring update (`0x6f8440`), sub-stepped at `<= 1/60 s`.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn step_recoil_spring(
    px: &mut f64,
    vx: &mut f64,
    py: &mut f64,
    vy: &mut f64,
    ix: &mut f64,
    iy: &mut f64,
    frame_seconds: f64,
    stiffness: f64,
    dampening: f64,
) {
    if frame_seconds <= 0.0 {
        return;
    }
    let max_h = (1.0 / 60.0_f64).min(if dampening > 50.0 { 0.5 / dampening } else { 1.0 / 60.0 });
    let mut rem = frame_seconds;
    while rem > 1e-12 {
        let h = rem.min(max_h);
        let wx = *vx - (stiffness * *px * h + *ix);
        *px += wx * h;
        *vx = wx * (1.0 - dampening * h);
        *ix = 0.0;
        let wy = *vy - (stiffness * *py * h + *iy);
        *py += wy * h;
        *vy = wy * (1.0 - dampening * h);
        *iy = 0.0;
        rem -= h;
    }
}

/// …AND A BUMP THAT COUNTS SHELLS. `bump_buffs!` grants a whole magazine
/// per trigger, which is what an ordinary reload loads; the Incarnon route
/// loads a KNOWN number of shells and splits them across two moments, so it
/// needs to say how many. Reload-counting buffs are left out — they are
/// waiting for the reload to finish, and it has not.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn bump_shells(params: &FightParams, stacks: &mut [LiveStacks], n: u32, t: f64, rng: &mut Rng) {
    for (i, b) in params.stacking_buffs.iter().enumerate() {
        if b.per_stack == 0.0 { continue; }
        if b.per_shell
            && b.trigger == crate::model::BuffTrigger::ReloadComplete
            && (b.chance >= 1.0 || rng.chance(b.chance))
        {
            for _ in 0..n {
                stacks[i].bump(t, b.duration, b.max_stacks);
            }
        }
    }
}

/// THE MAGAZINE IS FULL AGAIN — a reload that COMPLETED, or either Incarnon
/// transform completing, since swapping either way fully reloads the base
/// form's magazine (wiki).
///
/// One function rather than the same three lines at four sites: everything that
/// a refill ends, ends here. Ready Retaliation is armed or dropped, Reaver's
/// Rapture is reset, and the burst count restarts. THE MOMENT IS THE COMPLETION — a
/// reload that has begun has refilled nothing.
///
/// `also_a_reload` is false where the event refills without being a reload:
/// swapping OUT of the Incarnon form refills the base magazine. Strun's Blazing
/// Barrel survives it; Stug's clears on either transform (M126).
///
/// `from_empty` is `Some` where the refill ENDS a reload (a transform into the
/// Incarnon form is one) and says whether it began empty: Ready Retaliation is
/// up after one that did — see `ResolvedPanel::rs_on_reload`. `None` leaves it.
#[inline]
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn magazine_refilled(
    params: &FightParams,
    ammo: &mut Ammo,
    r: &mut RunResult,
    stacks: &mut [LiveStacks],
    rs_armed: &mut bool,
    opening_closed: &mut bool,
    also_a_reload: bool,
    from_empty: Option<bool>,
) {
    if let Some(empty) = from_empty {
        *rs_armed = empty;
    }
    ammo.rounds_this_mag = 0;
    ammo.battery_credit = 0.0;
    ammo.battery_synced_at = f64::NEG_INFINITY;
    // HOW MANY TIMES THE MAGAZINE HAS BEEN FULL AGAIN. Counted here
    // rather than derived from `r.reloads` and `r.transforms`, because
    // those two miss the fourth site: the Incarnon EXIT refills the
    // base magazine and increments neither.
    ammo.refills += 1;
    if !*opening_closed {
        *opening_closed = true;
        r.first_magazine_damage = r.effective_damage();
    }
    for (i, b) in params.stacking_buffs.iter().enumerate() {
        if b.per_stack == 0.0 { continue; }
        let cleared = match b.cleared_by {
            crate::model::ClearedBy::MagazineRefilled => true,
            crate::model::ClearedBy::Reload => also_a_reload,
            _ => false,
        };
        if cleared {
            stacks[i] = LiveStacks::seed(0, b.max_stacks, b.duration);
        }
        // SobekNightwaveOnReloadSubMod replaces the previous magazine's bonus.
        if also_a_reload && b.per_landed_shot && b.trigger == crate::model::BuffTrigger::ReloadComplete {
            let count = (ammo.landed_shots_this_magazine.len() as u32).min(b.max_stacks);
            stacks[i] = LiveStacks::seed(count, b.max_stacks, b.duration);
        }
    }
    ammo.landed_shots_this_magazine.clear();
}

/// THE WEAPON AS IT STANDS, stamped onto the combat record.
///
/// CALLED WHERE STATE CHANGES, and those are six
/// places that each own a different set of locals: the shot that spends a
/// round, the two ends of a reload, and the two ends of each transform. It
/// Written at every EVENT and not at the shot only: otherwise every event
/// between two shots carries the previous shot's weapon, and a
/// `transform_end` that has just put 216 charges in an Incarnon magazine
/// reports `base 0/12` — the one row a reader opens the record to see.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn record_weapon(
    params: &FightParams,
    rec: &mut crate::record::Record,
    ammo: &Ammo,
    incarnon: &IncarnonState,
) {
    if rec.is_on() {
        rec.set_weapon(crate::record::WeaponAt {
            transmuted: !incarnon.in_base_form,
            magazine: (if incarnon.in_base_form { incarnon.base_magazine } else { ammo.loaded }).max(0.0) as u32,
            magazine_max: params
                .cycle
                .as_ref()
                .filter(|_| incarnon.in_base_form)
                .map_or(ammo.cap, |cy| ammo.base_cap(&cy.base_form))
                as u32,
            // THE FORM THAT IS NOT FIRING, so the free reload a
            // transmute performs on the base magazine is visible rather
            // than inferred.
            idle_magazine: params.cycle.as_ref().map(|cy| {
                if incarnon.in_base_form {
                    // THE CHARGES ARE THE GAUGE IN ANOTHER UNIT. A Laetum's 216 charges over a
                    // 12-unit gauge is 18 a unit exactly, and the row
                    // must not print `216 / 216` from the moment the
                    // fight opens — a full Incarnon magazine on a
                    // weapon that has not earned a single unit of it is
                    // the one column a reader opens this panel to
                    // check. The gauge decides it; `charges` can run
                    // past the fill mark, so the share is clamped.
                    let to_fill = match cy.arms {
                        Arms::Gauge { charges_to_fill, .. } => charges_to_fill,
                        // A melee Incarnon has no gauge, and this
                        // column is never drawn for one: melee has no
                        // magazine either.
                        Arms::HeavyAtCombo { .. } => 0,
                    };
                    let share = if to_fill > 0 {
                        (f64::from(incarnon.charges) / f64::from(to_fill)).min(1.0)
                    } else {
                        0.0
                    };
                    ((share * ammo.cap).round().max(0.0) as u32, ammo.cap as u32)
                } else {
                    (incarnon.base_magazine.max(0.0) as u32, ammo.base_cap(&cy.base_form) as u32)
                }
            }),
            // THE GAUGE, and it starts EMPTY — which is the model's own
            // rule and was nowhere on screen.
            // INFINITE IS `None` rather than a very large number: a
            // ruler grants it, and a column reading "1e9" is a column a
            // reader has to decode.
            reserve: (!params.infinite_reserve).then_some(ammo.reserve),
            // …AND ONLY A GAUGE IS DRAWN AS ONE. A melee Incarnon's
            // way in is a swing, so there is no bar to fill and the
            // column is absent rather than pinned at zero.
            gauge: params.cycle.as_ref().and_then(|cy| match cy.arms {
                Arms::Gauge { charges_to_fill, .. } => Some((incarnon.charges, charges_to_fill)),
                Arms::HeavyAtCombo { .. } => None,
            }),
        });
    }
}

/// SAMPLING HAPPENS TWICE — once before each turn and once over the tail —
/// and it takes the whole cast because a frame is the whole fight at an
/// instant: every seat's buffs and every followed body's debuffs, not the
/// acting seat's alone.
///
/// It takes the run's state by reference rather than closing over it: the body
/// mutably borrows the seats, `bodies`, `r` and `trace` at once, which a
/// closure cannot hold together.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn sample_frames_up_to(
    until: f64,
    params: &FightParams,
    trace: &mut Option<&mut Replay>,
    next_frame: &mut f64,
    frame_seconds: f64,
    seats: &mut [Combatant],
    r: &RunResult,
    bodies: &[Body],
) {
    if let Some(rep) = trace.as_deref_mut() {
        while *next_frame <= until && *next_frame < params.duration_seconds {
            // ONE SERIES SET PER SEAT, each read off ITS OWN build and its own
            // pile. Sampling only whoever was about to act spliced every
            // seat's state into one curve that belonged to none of them.
            let stacks: Vec<Vec<u16>> = seats
                .iter_mut()
                .enumerate()
                .map(|(si, me)| {
                    let roster = rep.buffs.get(si).map_or(&[][..], Vec::as_slice);
                    let active = match &me.params.cycle {
                        Some(c) if me.incarnon.in_base_form => &c.base_form,
                        _ => me.params,
                    };
                    let initial = active.initial_combo + buff_total(active, crate::model::BuffGrant::InitialCombo, &mut me.buff_stacks, *next_frame);
                    floor_steps_down(active, &mut me.buff_stacks, &mut me.melee, initial);
                    let melee_combo = me.melee.points_at(active, initial, *next_frame);
                    sample_stacks(
                        me.params, roster, *next_frame, &mut me.arc, &mut me.gal,
                        &mut me.buff_stacks,
                        &me.windows.crit_on_headshot_stacks, me.windows.crit_on_headshot,
                        me.windows.weakpoint_buff, me.windows.fire_rate_after_reload,
                        me.windows.base_damage_after_reload, me.windows.base_damage_eximus,
                        me.windows.streak, me.tendril.count, me.crit_per_hit.stacks, &me.bar,
                        combo_at(me.fixed.combo_spec, me.params.combo_held,
                            me.sniper_combo.count, me.sniper_combo.last_hit, *next_frame),
                        melee_combo,
                        me.incarnon.incarnon_until,
                        me.influence_until,
                    )
                    .iter()
                    .map(|(n, _)| *n)
                    .collect()
                })
                .collect();
            rep.frames.push(Frame {
                t: *next_frame,
                // ONE SET PER FOLLOWED BODY, in the same order and from the
                // same list as the debuffs below.
                pools: rep
                    .follow
                    .iter()
                    .map(|&bi| Pools {
                        overguard: bodies[bi].state.overguard,
                        shield: bodies[bi].state.shield_at(params.body(bi).expect("tracked body").params, *next_frame),
                        health: bodies[bi].state.health,
                    })
                    .collect(),
                damage: r.effective_damage(),
                kills: r.kills,
                // AS THEY STAND, SEAT BY SEAT. `RunResult::per_seat` is a
                // running total credited turn by turn, so a frame is a read of
                // it rather than a second place counters are kept.
                per_seat: r.per_seat[..seats.len()].to_vec(),
                field_ticks: r.field_ticks,
                sources: r.sources,
                dealt: *r.dealt.by_combatant(),
                stacks,
                // ONE SERIES PER FOLLOWED BODY, in `Replay::tracked`'s
                // order — the aimed one first.
                debuffs: rep
                    .follow
                    .iter()
                    .map(|&bi| {
                        // THE CURVES WANT COUNTS. The expiry beside
                        // each one is the RECORD's — a chart of a
                        // stack count has no use for it.
                        bodies[bi]
                            .debuffs
                            .sample(*next_frame)
                            .into_iter()
                            .map(|(n, _)| n)
                            .collect::<Vec<u16>>()
                    })
                    .collect(),
            });
            *next_frame += frame_seconds;
        }
    }
}

/// ONE TRIGGER'S BUFFS, bumped. The per-shell family is the other arm
/// (`bump_shells`); this one is every buff a single event grants.
#[wfsim_gas_macro::metered]
pub(super) fn bump_on_trigger(
    params: &FightParams,
    stacks: &mut [LiveStacks],
    want: crate::model::BuffTrigger,
    t: f64,
    rng: &mut Rng,
) {
    for (i, b) in params.stacking_buffs.iter().enumerate() {
        if b.per_stack == 0.0 { continue; }
        if !b.per_shell && !b.per_landed_shot && b.trigger == want && (b.chance >= 1.0 || rng.chance(b.chance)) {
            for _ in 0..b.stacks_per_trigger.max(1) {
                stacks[i].bump(t, b.duration, b.max_stacks);
            }
        }
    }
}

/// A RELOAD FROM EMPTY, and what rides on it: the trigger's own buffs, and
/// Resonant Restore, which is not a `StackingGrant` because what it grants is
/// the capacity every other line of the loop reads.
#[wfsim_gas_macro::metered]
pub(super) fn bump_reload_from_empty(
    params: &FightParams,
    stacks: &mut [LiveStacks],
    ammo: &mut Ammo,
    t: f64,
    rng: &mut Rng,
) {
    bump_on_trigger(params, stacks, crate::model::BuffTrigger::ReloadFromEmpty, t, rng);
    ammo.cap += grow_base_magazine(params, ammo) * ammo.summon_multiplier;
}

/// The cycle reads growth through Ammo::base_cap and keeps ammo.cap for charges.
#[wfsim_gas_macro::metered]
pub(super) fn grow_base_magazine(base: &FightParams, ammo: &mut Ammo) -> f64 {
    if let Some((per, _)) = base.magazine_growth_on_empty_reload.filter(|&(_, max)| ammo.growth_stacks < max) {
        ammo.growth_stacks += 1;
        return per;
    }
    0.
}

/// Credit the completed turn and use the same reading to open the next one.
#[wfsim_gas_macro::metered]
fn begin_counter_turn(r: &mut RunResult, turn: &mut Option<(usize, SeatCounters)>, seat: usize) {
    let current = SeatCounters::of(r);
    if let Some((previous, before)) = turn.replace((seat, current)) {
        r.per_seat[previous].add(current.since(before));
    }
}

/// One engagement, optionally SAMPLED into a [`Replay`].
///
/// `trace` is `Some` for exactly one run per `monte_carlo` — the median one,
/// replayed afterwards from its recorded RNG state. Threading an `Option`
/// through rather than duplicating the loop is the point: a traced run and a
/// scored run must be the same code, or the replay shows a fight that did not
/// happen.
#[wfsim_gas_macro::metered]
pub fn run_once_traced(
    params: &FightParams,
    rng: &mut Rng,
    mut trace: Option<&mut Replay>,
    // THE COMBAT RECORD — see [`crate::record`]. `Record::off()` for every run
    // nobody is reading, which is 999 of a thousand: it allocates nothing and
    // costs one branch per event.
    rec: &mut crate::record::Record,
) -> RunResult {
    // A FRAME THAT CASTS WRITES ITS WINDOWS AS THE RUN GOES, so the run takes a
    // copy of the params with windows of its own: runs never share them, and
    // the params a caller holds are never written.
    let owned;
    let params = match &params.frame {
        Some(spec) => {
            let mut p = params.clone();
            p.abilities_live = Some(std::sync::Arc::new(std::sync::Mutex::new(spec.opening())));
            owned = p;
            &owned
        }
        None => params,
    };
    // THE ENGAGEMENT AS IT OPENS — see [`open`]. Destructured by value, so
    // every name below is the one the setup gave it.
    let native_seed = rng.state();
    let (fight, mut me) = open(params, Seat::WIELDER, rng, rec, &trace);
    // …AND THE OTHER MODE, opened the same way on a stream of its own that is
    // thrown away, so holding it moves no draw of the fight's. Only what it
    // READS is kept; what it would carry is the one weapon's and stays here.
    if let Some(tg) = &params.toggle {
        let (_, o) = open(&tg.other, Seat::WIELDER, &mut Rng::new(rng.state()), rec, &None);
        me.other = Some(super::open::OtherMode {
            params: o.params,
            fixed: o.fixed,
            apl: o.apl,
            seconds: tg.switch_seconds,
            bucket: tg.reload_bucket,
            frozen_beam: FrozenBeam::default(),
        });
    }
    // FLATTENED BACK INTO LOCALS, deliberately. The loop names these thirty-eight
    // pieces directly on the hottest path this engine has, and `open`'s own note
    // measures 2.7% a shot for handing them over any other way. What the split
    // buys is not how the loop reads it — it is that "what does a second
    // combatant share with you" now has an answer a type gives.
    let Fight {
        mut next_frame,
        mut bodies,
        mut r,
        mut entities,
        mut ghost_pile,
        body_at,
        area_near,
        bounce_bodies,
        frame_seconds,
    } = fight;
    let mut area_procs = AreaProcs::new(area_near);
    let pending_events = PendingEvents::bind(&mut bodies);
    // NOT FLATTENED. The loop named this seat's thirty-eight pieces as locals,
    // which is the one shape that cannot hold a SECOND seat: you cannot flatten
    // two magazines into one `ammo`. They are read off the combatant now, and
    // what that costs is measured rather than assumed — `one_fight`.
    // THE SEATS. One today, and the loop below no longer knows that: it takes
    // whichever is due next, which is the whole difference between a fight
    // with a combatant in it and a fight built around one.
    let mut seats: Vec<Combatant> = vec![me];
    // …AND ONE PER BUILD BESIDE IT. Each opens exactly the way the first did,
    // so a second seat is not a second code path — it is the same setup run
    // again for another build against the same arena. The world it opens is
    // thrown away: there is one fight and the first seat's copy is it.
    //
    // ITS OWN `Draws` COMES WITH IT. `open` derives the streams from the seed
    // it advances, so two seats do not share a stream and neither re-rolls the
    // other's crits — which is the property that keeps every measured number
    // where it was when a seat is added.
    for (i, also) in params.also_acting.iter().enumerate() {
        if seats.len() >= crate::fight::MAX_COMBATANTS {
            break;
        }
        let (_, other) = open(also, Seat(i + 1), rng, rec, &None);
        seats.push(other);
    }
    if seats.iter().any(|s| s.params.syndicate_radial.is_some()) {
        for (i, body) in bodies.iter_mut().enumerate() {
            let foe = params.body(i).expect("roster body").params;
            body.debuffs.affinity_award =
                (foe.base_affinity * scaling::affinity_multiplier(foe.level, foe.eximus)).floor();
        }
        for seat in &seats {
            if seat.params.syndicate_radial.is_some() {
                let state = &seat.params.tenno.state;
                let equipped = if state.solo_weapon {
                    1.
                } else if state.melee_equipped {
                    3.
                } else {
                    2.
                };
                r.syndicate_accounts[seat.seat.0].shared_fraction = 0.75 / equipped;
            }
        }
    }
    if seats.iter().any(|s| s.params.melee_perks.shard_proxy.is_some()
        || s.other.as_ref().is_some_and(|o| o.params.melee_perks.shard_proxy.is_some())) {
        for seat in &mut seats { seat.shard_scene = Some(Default::default()); }
    }
    r.gore_rng = Rng::new(native_seed ^ 0x9fb543e89e24fb1d);
    for seat in &seats { r.gore_by_seat[seat.seat.0] = seat.params.gore_chance; }
    if seats.iter().any(|s| s.params.combo_chance_on_bleed > 0.0 || s.params.melee_perks.undamaged_combo > 0.0 || s.params.melee_perks.combo_on_shard > 0.0) {
        let credits = std::rc::Rc::new(std::cell::RefCell::new(seats.iter().map(|s| BleedCombo {
            chance: s.params.combo_chance_on_bleed, ..Default::default()
        }).collect()));
        for s in &mut seats { s.arc.bleed_combo = Some(std::rc::Rc::clone(&credits)); }
    }
    // A charged SingleShot can abort a turn after counters have advanced.
    // Either mode can do so, even when the fight opens in the other one.
    let can_abort_turn = |p: &FightParams| p.cycle.as_ref().is_some_and(|c| c.ends == Ends::SingleShot);
    let track_counter_turns = trace.is_some()
        || seats.len() != 1
        || can_abort_turn(params)
        || params.toggle.as_ref().is_some_and(|toggle| can_abort_turn(&toggle.other));
    let mut counter_turn = None;

    // Scene adapter: shared status RNG stream, seeded from the replay state.
    if seats.iter().any(|seat| seat.params.arcane.encumber_chance > 0.0
        || seat.params.arcane.debilitate_chance > 0.0)
    {
        let stream = std::rc::Rc::new(std::cell::RefCell::new(crate::rules::rng::NativeRng::new(native_seed)));
        for seat in &mut seats { seat.arc.shared_native_random = Some(stream.clone()); }
    }

    fn apply_operator_events(
        events: Vec<crate::data::casting::OperatorEvent>,
        bodies: &mut [Body],
        aim_at: crate::rules::space::Vec2,
        bespoke: &mut BespokeState,
    ) {
        use crate::data::casting::OperatorEvent;
        for ev in events {
            match ev {
                OperatorEvent::ArmorStrip { fraction, radius } => {
                    for b in bodies.iter_mut().filter(|b| !b.fallen) {
                        if b.state.at.distance(aim_at) <= radius + 1e-9 {
                            b.debuffs.canticle_armor_strip =
                                (1.0 - (1.0 - b.debuffs.canticle_armor_strip) * (1.0 - fraction)).min(1.0);
                        }
                    }
                }
                OperatorEvent::ShieldStrip { radius } => {
                    for b in bodies.iter_mut().filter(|b| !b.fallen) {
                        if b.state.at.distance(aim_at) <= radius + 1e-9 && b.state.overguard <= 0.0 {
                            b.state.shield = 0.0;
                        }
                    }
                }
                OperatorEvent::OverguardStrip { current_fraction } => {
                    if let Some(b) = bodies.iter_mut().find(|b| !b.fallen) {
                        if b.state.overguard > 0.0 {
                            b.state.overguard = (b.state.overguard * (1.0 - current_fraction)).max(0.0);
                        }
                    }
                }
                OperatorEvent::Cloak { until } => {
                    bespoke.invisible_until = bespoke.invisible_until.max(until);
                }
                OperatorEvent::Poise { until } => {
                    bespoke.poise_until = bespoke.poise_until.max(until);
                }
            }
        }
    }
    for seat in &mut seats {
        if let Some(ev) = seat.spool.frame.as_mut().map(crate::data::casting::FrameRuntime::take_operator_events) {
            apply_operator_events(ev, &mut bodies, seat.params.aim_point(), &mut seat.bespoke);
        }
    }

    /// WHO ACTS NEXT — the earliest `next_t`, and a TIE GOES TO THE LOWER
    /// SEAT. Ties are not rare: two weapons on the same cadence share every
    /// instant, and without a stated order the replay would settle them in
    /// whatever order the scheduler happened to visit, which is a different
    /// fight each run.
    ///
    /// A seat that is finished parks at infinity and is never picked again.
    fn next_seat(seats: &[Combatant], end: f64) -> Option<usize> {
        let mut best_i = 0usize;
        let mut best_t = f64::INFINITY;
        let mut found = false;
        for (i, c) in seats.iter().enumerate() {
            if c.next_t.is_finite() && c.next_t < end && (!found || c.next_t < best_t) {
                best_i = i;
                best_t = c.next_t;
                found = true;
            }
        }
        if found { Some(best_i) } else { None }
    }

    // …AND ITS CONSTANTS STAY ON IT TOO. Binding them as locals would hold a
    // shared borrow of the whole combatant for the length of the loop, which is
    // the one thing that stops the mutable halves being reached at all.

    // **THE LIST THIS RUN EXECUTES**, composed once rather than per decision:
    // it is the same list for the whole engagement, and building it inside the
    // loop would allocate on every shot.
    let has_orbs = params
        .scene_3d
        .as_ref()
        .is_some_and(|s| !s.input().health_orbs.is_empty());
    let has_arc_traps = seats
        .iter()
        .any(|s| s.params.bespoke.as_ref().is_some_and(|b| b.airborne_trap_seconds > 0.));
    let has_kill_aura = seats.iter().any(|s| s.params.bespoke.as_ref().is_some_and(|b| b.kill_multishot_aura.is_some()));
    let has_support_field = seats.iter().any(|s| {
        [Some(s.params), s.other.as_ref().map(|o| o.params)]
            .into_iter()
            .flatten()
            .any(|p| p.bespoke.as_ref().is_some_and(|b| b.support_spear_radius > 0.))
    });
    let weapon_kill_entities = seats.iter().any(|s| s.params.kill_entities());
    let mut residual_slots = [0.; 2];
    let has_pending_fields = weapon_kill_entities || seats.iter().any(|s| s.params.bespoke.as_ref().is_some_and(|b| b.discharge_bank.is_some())) || seats.iter().any(|s| s.params.melee_fields() || s.params.evolution_field.is_some() || s.params.melee_perks.shard_echo.is_some() || s.params.shockwave.is_some_and(|wave| wave.shatters_glass));
    let has_scheduled_entities = seats.iter().any(|s| {
        s.params.reload_grenade.is_some() || s.params.embed.is_some_and(|e| e.hover_seconds.is_some() || e.spores.is_some()) || s.params.melee_perks.rapiers.is_some() || s.params.heavy_shock_fraction > 0.0 || s.params.blob.is_some()
            || s.params.bespoke.as_ref().is_some_and(|b| b.attraction_field.is_some() || b.harpoon.is_some() || b.mite_launcher.is_some())
            || s.params.reload_return.is_some()
            || s.params.bespoke.as_ref().is_some_and(|b| b.turret_disc.is_some())
            || s.params.pins_corpses
            || s.params.wait_for_lingering
            || s.params.cycle.as_ref().is_some_and(|c| c.base_form.blob.is_some())
            || s.other.as_ref().is_some_and(|o| {
                o.params.blob.is_some()
                    || o.params.bespoke.as_ref().is_some_and(|b| b.turret_disc.is_some())
                    || o.params.wait_for_lingering
                    || o.params.cycle.as_ref().is_some_and(|c| c.base_form.blob.is_some())
            })
    });
    let mut t;
    // WHOSE TURN, AND WHEN. The fight's clock is whatever the next seat is due
    // at; the body then reads `t` as "now" exactly as it did when there was
    // only ever one seat to be due. It ends when every seat has parked.
    let mut incoming: Vec<_> = seats.iter().enumerate().flat_map(|(seat, s)|
        s.params.tenno.incoming_hits.iter().copied().map(move |hit| incoming::IncomingAttack::new(seat, hit))).collect();
    let mut draws = Vec::new();
    for (seat, actor) in seats.iter().enumerate() {
        for &[start, end] in &actor.params.tenno.melee_holsters {
            draws.extend([(start, seat, Some(end)), (end, seat, None)]);
        }
    }
    draws.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut draws = draws.into_iter().peekable();
    let mut ink_hits = params.scene_3d.as_ref().into_iter().flat_map(|scene| &scene.input().inkblot_hits).peekable();
    let mut hounds: Vec<_> = seats.iter().filter_map(|s| takedown::Hound::open(s, native_seed)).collect();
    let has_hounds = !hounds.is_empty();
    rec.damage_callbacks = has_hounds.then(Vec::new);
    let mut confusion_poll = seats.iter().any(|s| s.arc.confusion_crit.is_some()).then_some(0.0);
    let mut turns_until_beat = 128u8;
    let mut last_advanced_until = f64::NEG_INFINITY;
    let solo_counters_before = (!track_counter_turns).then(|| SeatCounters::of(&r));
    loop {
        // Count completed turns, including landings and waits that `continue`.
        if turns_until_beat == 0 {
            crate::alive::beat();
            turns_until_beat = 128;
        }
        turns_until_beat -= 1;
        if has_arc_traps {
            if let Some(scene) = params.scene_3d.as_ref() {
                for (index, b) in bodies.iter_mut().enumerate() {
                    for (source, duration) in b.debuffs.pending_traps.drain(..) {
                        let at = b.state.last_death_at.unwrap_or(0.);
                        let mut center = scene.root(index);
                        center.0[1] = scene.player_origin().0[1];
                        entities.push(Entity::ArcTrap(super::ground_grenades::ArcTrap {
                            owner: source,
                            center,
                            at,
                            end: at + duration,
                        }));
                    }
                }
            }
        }
        if has_pending_fields {
            for s in &mut seats {
                for f in s.arc.pending_fields.drain(..) {
                    if modular::admit(&mut residual_slots, &f, &mut s.d.extra) {
                        modular::enqueue(f, &mut entities, &mut s.d.extra);
                    }
                }
                entities.extend(s.arc.shard_hits.drain(..).map(Entity::ShardHit));
            }
        }
        for actor in &mut seats {
            if actor.bespoke.stagger_events.is_empty() { continue; }
            let before = actor.next_t;
            displacement::settle_self_stagger(actor);
            r.downtime_seconds +=
                actor.next_t.min(params.duration_seconds) - before.min(params.duration_seconds);
        }
        let due = next_seat(&seats, params.duration_seconds);
        // A SHOT ARRIVING NO LATER THAN THE NEXT TURN LANDS FIRST, at its own
        // time (`fight::flight`). One that would arrive after the engagement
        // never does. A weapon whose shot does not fly never has one.
        #[allow(clippy::manual_map)]
        let by = match due {
            Some(s) => Some(seats[s].next_t),
            None => None,
        };
        let landing = next_landing(&seats, by, params.duration_seconds);
        let next_action = match landing {
            Some((s, k)) => seats[s].in_flight.time_at(k),
            None => by.unwrap_or(f64::INFINITY),
        };
        // Persistent melee fields act while their owner waits for deployment expiry.
        let mut entity_due: Option<(usize, f64)> = None;
        if (seats.len() > 1 || has_hounds || has_scheduled_entities || has_pending_fields || has_arc_traps || has_orbs) && !entities.is_empty() {
            for e in &entities {
                let cand = match e {
                    Entity::Volley(_) | Entity::ReloadGrenade(_) | Entity::EmbedSpores(_) => e.due().map(|at| (e.owner().0, at)),
                    Entity::Embed(orb) if orb.part.hover_seconds.is_some() || orb.part.spores.is_some() => e.due().map(|at| (e.owner().0, at)),
                    Entity::HeavyShock(s) => Some((s.owner.0, s.at)),
                    Entity::ShardHit(h) => Some((h.owner.0, h.at)),
                    Entity::Rapier(h) => Some((h.owner.0, h.at)),
                    Entity::Mite(h) => Some((h.owner.0, h.at)),
                    Entity::Recall(hit) => Some((hit.owner.0, hit.at)),
                    Entity::HealthOrb { owner, at, .. } => Some((owner.0, *at)),
                    Entity::ArcTrap(h) => Some((h.owner.0, h.at)),
                    Entity::Corpse(h) => Some((h.owner.0, h.at)),
                    Entity::Pile(p) => e.due().map(|at| (p.owner.0, at)),
                    Entity::Cloud(f)
                        if f.evolution || f.disc.is_some()
                            || f.attraction.is_some()
                            || f.attached_host.is_some()
                            || f.part.melee_scaling.is_some() =>
                    {
                        e.due().map(|at| (f.owner.0, at))
                    }
                    // A refresh at the shot time replaces the old field before
                    // it can tick. Only earlier events preempt that shot.
                    _ if seats.len() > 1 || has_hounds => e.due().filter(|&t| t < next_action).map(|t| (e.owner().0, t)),
                    _ => None,
                };
                if let Some((seat_idx, at)) = cand {
                    if at <= next_action && at < params.duration_seconds {
                        let take = match entity_due {
                            None => true,
                            Some((_, bt)) => at.total_cmp(&bt).is_lt(),
                        };
                        if take {
                            entity_due = Some((seat_idx, at));
                        }
                    }
                }
            }
        }
        // Reload animation events can land before the seat can act again.
        for (si, actor) in seats.iter().enumerate() {
            if let Some(at) = actor.arc.ready_echoes.first().map(|e| e.due) {
                if at < params.duration_seconds && at <= next_action && entity_due.is_none_or(|(_, due)| at < due) {
                    entity_due = Some((si, at));
                }
            }
            if let Some(at) = actor.bespoke.empty_reload_burst_at {
                if at < params.duration_seconds && at <= next_action && entity_due.is_none_or(|(_, due)| at < due) {
                    entity_due = Some((si, at));
                }
            }
        }
        let mut hound_due = None;
        if let Some(hits) = &mut rec.damage_callbacks {
            for (i, hound) in hounds.iter_mut().enumerate() {
                if let Some((caster, at)) = hound.schedule(&seats, &bodies, hits) {
                    if at < params.duration_seconds && at <= next_action && entity_due.is_none_or(|(_, due)| at < due) {
                        entity_due = Some((caster, at));
                        hound_due = Some(i);
                    }
                }
            }
            hits.clear();
        }
        if !incoming.is_empty() || confusion_poll.is_some() {
            let before = entity_due.map_or(next_action, |(_, at)| at);
            let before = ink_hits.peek().map_or(before, |hit| before.min(hit.at));
            let before = draws.peek().map_or(before, |draw| before.min(draw.0));
            let attack = incoming::next(&mut incoming, &bodies, before, params.duration_seconds);
            if let Some(next) = &mut confusion_poll {
                // JadePassive.lua AddUpgrades samples every half second. Read the last
                // boundary before this event mutates the shared enemy roster.
                const PERIOD: f64 = 0.5;
                let at = attack.as_ref().map_or(before, |(_, hit)| hit.at);
                if at >= *next && at < params.duration_seconds {
                    let sample = (at / PERIOD).floor() * PERIOD;
                    for actor in &mut seats {
                        if let Some(bonus) = &mut actor.arc.confusion_crit {
                            *bonus = confusion_crit_bonus(actor.params, &bodies, sample);
                        }
                    }
                    *next = sample + PERIOD;
                }
            }
            if let Some((seat, hit)) = attack {
                if hit.source_body.and_then(|index| bodies.get(index)).is_some_and(|source|
                    source.state.phase != Phase::Physical || source.state.glass.as_ref().is_some_and(|g| g.expires > hit.at) || source.debuffs.sleep_until > hit.at || source.debuffs.stunned_until > hit.at || source.debuffs.suspended_until > hit.at
                    || source.debuffs.impaled_until > hit.at || source.debuffs.frozen_until.is_some_and(|end| end > hit.at)) {
                    continue;
                }
                let me = &mut seats[seat];
                if hit.projectile && (hit.at < me.bespoke.invisible_until ||
                    hit.source_body.is_some_and(|i|bodies[i].debuffs.disarmed)) {continue;}
                let active = me.params.cycle.as_ref().filter(|_| me.incarnon.in_base_form)
                    .map_or(me.params, |cy| &cy.base_form);
                if let Some(guard) = active.bespoke.as_ref().and_then(|b| b.aimed_guard)
                    .filter(|_| hit.projectile && hit.ally_distance_m.is_none() && me.params.tenno.state.aiming
                        && hit.at >= me.bespoke.shield_closed_until && !me.incarnon.power_shot_armed) {
                    let frontal = hit.source_body.and_then(|i| bodies.get(i)).is_none_or(|source|
                        crate::rules::space::off_axis_deg(me.params.player_at, me.params.aim_point(), source.state.at) <= 90.0);
                    if frontal {
                        me.bespoke.advance_guard(me.params, &mut me.incarnon, hit.at);
                        me.bespoke.shield_update = hit.at;
                        me.bespoke.shield_fill_until = hit.at + guard.fill_seconds;
                        if hit.damage >= guard.break_damage {
                            me.bespoke.shield_closed_until = hit.at + guard.recharge_seconds;
                        }
                        r.incoming.blocked += hit.damage;
                        continue;
                    }
                }
                let guard = me.params.tenno.state.melee_equipped && hit.blocking;
                match hit.ally_distance_m {
                    Some(distance) => {
                        let share = if guard && distance <= me.params.ally_transfer_radius { me.params.blocking_ally_transfer } else { 0.0 };
                        r.incoming.health_damage += me.arc.incoming_damage(me.params, hit.at, hit.damage * share);
                        r.incoming.wielder += hit.damage * share;
                        r.incoming.ally += hit.damage * (1.0 - share);
                    }
                    None if guard => {
                        r.incoming.blocked += hit.damage;
                        if hit.damage > 0.0 && me.params.form.is_melee() && !me.params.combo_frozen {
                            let chance = me.params.combo_count_chance
                                + crate::data::abilities::combo_count_chance_at(&me.params.abilities_now(), hit.at)
                                + me.arc.evolution.block_combo(me.params, hit.at)
                                + me.params.melee_perks.block_combo_chance
                                + me.params.tenno.carried_block_combo;
                            let gained = swing_combo_gain(1.0, 1.0, chance, me.params.combo_gain_chance, &mut |p| me.d.spine.chance(p));
                            me.melee.decay_at(me.params, hit.at);
                            me.melee.combo_points += gained;
                            if gained > 0.0 { me.melee.combo_expiry = hit.at + me.params.combo_duration_seconds; }
                        }
                        me.blocked_damage_bank += hit.damage * me.params.blocked_damage_storage;
                    }
                    None => {
                        // TauPuncture DamageLink: redirects 15% + 5%*(s-1) per linked
                        // enemy (capped at 80% total across all linked enemies) onto linked targets.
                        let mut shares: Vec<(usize, f32)> = Vec::new();
                        let mut total_share = 0.0_f32;
                        for (bi, b) in bodies.iter().enumerate() {
                            if b.state.phase == Phase::Physical {
                                let s = b.debuffs.tau_puncture.iter().filter(|&&e| e > hit.at).count();
                                if s > 0 {
                                    let max_s = params.body(bi).and_then(|sp| sp.params.stack_caps).map_or(8, |c| c.general.min(8));
                                    let sh = 0.10 + 0.05 * (s.min(max_s) as f32);
                                    total_share += sh;
                                    shares.push((bi, sh));
                                }
                            }
                        }
                        let channels = hit.damage_types.as_ref().map_or_else(
                            || TypeShares::single(DamageType::TauPuncture), TypeShares::of,
                        );
                        let player_taken = hit.damage * f64::from(1.0 - total_share.min(0.80));
                        r.incoming.health_damage += me.arc.incoming_damage(me.params, hit.at, player_taken);
                        r.incoming.wielder += player_taken;
                        for (bi, sh) in shares {
                            let Some(spec) = params.body(bi) else { continue; };
                            let share = if total_share > 0.80 { sh / total_share * 0.80 } else { sh };
                            let base = hit.damage * f64::from(share);
                            let roar = me.params.roar_factor_at(hit.at);
                            let raw = base * roar;
                            let mit = bodies[bi].debuffs.mitigation(
                                hit.at,
                                me.params.status_duration_multiplier,
                                me.params.armor_strip_per_puncture,
                                me.params.squad.enemy_armor_multiplier,
                            );
                            let mut breakdown = watching(rec);
                            let mut types = DamageVector::new();
                            let dmg = bodies[bi].state.apply_link(
                                raw, channels, hit.at, spec.params, &mit, Seat(seat),
                                breakdown.as_mut(), &mut types,
                            );
                            r.sources.extra_hit += dmg.effective;
                            for ty in channels.positive_types() {
                                r.sources.extra_hit_by_type[ty as usize] += types.get(ty);
                            }
                            ledger::settle(
                                &mut r,
                                rec,
                                hit.at,
                                Seat(seat),
                                bi,
                                || channels.dominant(),
                                PopKind::Extra,
                                breakdown.as_ref(),
                                dmg,
                                Some(&bodies[bi].debuffs),
                                ledger::Clock::Hit,
                                || Instance {
                                    origin: crate::record::Origin::DamageLink,
                                    base,
                                    layers: mul_layers(base, &[(crate::record::Factor::Faction, roar)]),
                                    ..Instance::default()
                                },
                            );
                            r.note_kills(u32::from(dmg.killed), hit.at, me.params.drop_is_in_reach(spec.at));
                            if dmg.killed {
                                bodies[bi].debuffs.on_death(hit.at, Seat(seat), None, spec.params);
                            }
                        }
                    }
                }
                continue;
            }
        }
        if let Some(&(at, seat, away_until)) = draws.peek() {
            if at < params.duration_seconds && at <= entity_due.map_or(next_action, |(_, due)| due)
                && ink_hits.peek().is_none_or(|hit| at <= hit.at) {
                draws.next();
                if trace.is_some() {
                    sample_frames_up_to(at, params, &mut trace, &mut next_frame, frame_seconds, &mut seats, &r, &bodies);
                }
                let actor = &mut seats[seat];
                if let Some(end) = away_until {
                    actor.melee.input = None;
                    actor.melee.downed_idx = None;
                    actor.melee.swing_idx = 0;
                    actor.melee.heavy_idx = 0;
                    actor.melee.tennokai_input_landed = false;
                    actor.melee.animosity_input_landed = false;
                    actor.next_t = actor.next_t.max(end);
                    for (buff, stack) in actor.current_form().stacking_buffs.iter().zip(&mut actor.buff_stacks) {
                        if buff.per_stack != 0.0 && buff.trigger == crate::model::BuffTrigger::Equip {
                            stack.stacks = 0;
                            stack.each.clear();
                            stack.expiry = at;
                        }
                    }
                } else {
                    bump_on_trigger(actor.current_form(), &mut actor.buff_stacks, crate::model::BuffTrigger::Equip, at, &mut actor.d.spine);
                }
                continue;
            }
        }
        if ink_hits.peek().is_some_and(|hit| {
            hit.at < params.duration_seconds && hit.at <= entity_due.map_or(next_action, |(_, at)| at)
        }) {
            let hit = ink_hits.next().expect("scheduled ability contact");
            let body = &mut bodies[hit.body];
            if body.state.phase == Phase::Physical {
                body.debuffs.inkblot_until = hit.at + 10.;
            }
            continue;
        }
        // A hit must see the generation left by earlier ticks on every
        // body, including targets reachable only by a chain or splash.
        let before = entity_due.map_or(next_action, |(_, at)| at);
        // A lethal tick can schedule bolts or a field before the next shot,
        // including during the last reload. Deliver that timestamp first.
        if weapon_kill_entities {
            let until = before.min(params.duration_seconds);
            if seats.len() > 1 || until > last_advanced_until {
                let at = timeline::next_status_at(&bodies, until);
                if at < until {
                    let step = at.next_up();
                    timeline::advance_status(&mut seats, &mut bodies, &mut area_procs, step, &mut r, rec);
                    if seats.len() == 1 {
                        last_advanced_until = last_advanced_until.max(step);
                    }
                    continue;
                }
            }
        }
        if before.is_finite() && (bodies.len() > 1 || seats.len() > 1 || has_hounds) {
            let until = if seats.len() > 1 { before.next_up() } else { before };
            if seats.len() > 1 || until > last_advanced_until {
                timeline::advance_status(&mut seats, &mut bodies, &mut area_procs, until, &mut r, rec);
                if seats.len() == 1 {
                    last_advanced_until = until;
                }
            }
        }
        if let Some((si, at)) = entity_due {
            for b in &mut bodies {
                if let Phase::Respawning { until } = b.state.phase {
                    if at >= until { b.state.phase = Phase::Physical; }
                }
            }
            if track_counter_turns {
                begin_counter_turn(&mut r, &mut counter_turn, si);
                if trace.is_some() {
                    sample_frames_up_to(at, params, &mut trace, &mut next_frame, frame_seconds,
                        &mut seats, &r, &bodies);
                }
            }
            let me = &mut seats[si];
            if let Some(i) = hound_due {
                hounds[i].step(me, &mut bodies, at, &mut r, rec);
                continue;
            }
            let active = me.current_form();
            if !me.arc.ready_echoes.is_empty() {
                irradiate::drain_echoes(me.seat, &mut me.windows, &mut bodies, me.params, active,
                    &me.fixed.spread_geometry, &mut me.gal, &mut me.arc, &mut r, rec, &mut me.d, at);
            }
            process_entities(&mut entities, at + 1e-9, &mut turn!(me, active, &mut me.d),
                &mut r, rec, &mut bodies);
            if me.bespoke.empty_reload_burst_at == Some(at) {
                me.bespoke.empty_reload_burst_at = None;
                let burst_at = at;
                if let Some(rad) = active.empty_reload_radial.or(me.params.empty_reload_radial) {
                    let shares = TypeShares::of(&rad.damage);
                    let total = rad.damage.total();
                    let mut forced_buf = [DamageType::Impact; DamageType::ALL.len()];
                    let forced_n = rad.forced_procs.fill(&mut forced_buf);
                    let forced = &forced_buf[..forced_n];
                    for (bi, body) in bodies.iter_mut().enumerate() {
                        let Some(spec) = me.params.body(bi) else { continue };
                        let dist = spec.at.distance(me.params.player_at);
                        if !crate::rules::space::caught_by_blast(dist, rad.radius_m) || body.state.phase != Phase::Physical {
                            continue;
                        }
                        let falloff = rad.falloff_at(dist);
                        let mit = body.debuffs.amps(burst_at, me.fixed.status_damage, active.armor_strip_per_puncture, me.params.squad.enemy_armor_multiplier);
                        let col = body.state.incoming_column(spec.params);
                        let settled = body.state.apply(total * falloff, shares, false, burst_at, spec.params, false, &mit, WeaponDamageRules { owner: me.seat, strip_armor: 0., ..me.params.weapon_damage_rules() }, None);
                        r.sources.radial += settled.effective;
                        add_by_type(&mut r.sources.radial_by_type, shares, settled.effective, &col);
                        r.note_kills(settled.killed as u32, burst_at, me.params.drop_is_in_reach(body.state.at));
                        if !settled.killed {
                            let procs = status::procs_for_hit(forced, rad.status_chance, &rad.damage, body.state.proc_handlers, &mut me.d.status);
                            for p in procs {
                                if spec.params.status_immunities.contains(&p) { continue; }
                                r.procs += 1;
                                if p == DamageType::Impact {
                                    body.debuffs.push_proc_stack(super::debuffs::ProcStackKind::Stagger, burst_at + STAGGER_DURATION, STAGGER_CAP, burst_at);
                                } else if p == DamageType::Electricity {
                                    me.arc.bump_trigger(&me.params.arcane.buffs, ArcTrigger::ElectricityStatus, burst_at);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(cy) = me.params.cycle.as_ref().filter(|_| me.incarnon.in_base_form) {
                if let Arms::Gauge { charge_on, charges_to_fill } = cy.arms {
                    if me.incarnon.charges >= charges_to_fill {
                        let mut now = at;
                        charge_the_gauge(me.params, &me.apl, false, rec, rng, &mut me.d, cy,
                            charge_on, true, r.pellets, r.weakpoint_hits + r.headshots_on_others,
                            &mut now, &mut r, &mut me.ammo, &mut me.incarnon, &mut me.double_tap,
                            &mut me.buff_stacks, &mut me.rs_armed, &mut me.opening_closed,
                            &mut me.beam, &mut me.target_ramps, &mut me.bespoke, &mut me.arc);
                        if !me.incarnon.in_base_form { me.next_t = now; }
                    }
                }
            }
            continue;
        }
        if let Some((si, k)) = landing {
            use super::landing_queue::Arrival;
            let mut l = seats[si].in_flight.remove(k).expect("selected landing");
            let arrival_t = l.time();
            for b in &mut bodies {
                if let Phase::Respawning { until } = b.state.phase {
                    if arrival_t >= until { b.state.phase = Phase::Physical; }
                }
            }
            if track_counter_turns {
                begin_counter_turn(&mut r, &mut counter_turn, si);
                if trace.is_some() {
                    sample_frames_up_to(
                        arrival_t, params, &mut trace, &mut next_frame, frame_seconds,
                        &mut seats, &r, &bodies,
                    );
                }
            }
            let me = &mut seats[si];
            if let Arrival::Spatial(arrival) = &mut l {
                if arrival.was_blocked() {
                    if !arrival.spatial.last {
                        continue;
                    }
                    arrival.spatial.miss = true;
                } else if let Some(contact) = arrival.spatial.bubble {
                    let body = &mut bodies[arrival.spatial.impact.body];
                    let radius = body.state.projector.radius(contact.max_radius, arrival_t);
                    let next = contact.entry(radius);
                    if let Some(when) = next.filter(|n| *n > arrival_t + 1e-7) {
                        arrival.t = when;
                        me.in_flight.extend_sorted_iter(when, when, std::iter::once(l));
                        continue;
                    }
                    if next.is_some() {
                        let shot = arrival.shot();
                        let active = shot.active(shot.params_for(me.params, &me.other));
                        let chance = active.bespoke.as_ref().map_or(0., |b| b.destroy_shield_projector);
                        let broken = chance > 0. && me.d.extra.chance(chance);
                        body.state.projector.strike(
                            arrival_t,
                            shot.qvec.total(),
                            shot.qvec.get(DamageType::Magnetic) > 0.,
                            broken,
                        );
                        arrival.block_ray();
                        if !broken {
                            if let Some(scene) = active.scene_3d.as_ref() {
                                arrival.deflect(scene, active, &bodies, arrival_t, &mut me.in_flight, rec);
                            }
                        }
                        if active.consecutive_hit_damage.is_some() {
                            me.double_tap.hits = 0;
                            me.double_tap.expiry = arrival_t;
                        }
                        rec.push(
                            arrival_t,
                            Some(arrival.spatial.impact.body as u16),
                            crate::record::Kind::Miss {
                                reason: if broken {
                                    "Nullifier projector destroyed"
                                } else {
                                    "Nullifier bubble blocked the projectile"
                                },
                            },
                        );
                    }
                    continue;
                }
            }
            let shot = l.shot();
            let active = shot.active(shot.params_for(me.params, &me.other));
            // What is due before the hit settles first, as it does before a pull.
            process_ticks(
                &mut me.windows, &mut bodies[0], &mut me.gal, &mut me.arc, arrival_t + 1e-9,
                me.params, active, &mut r, rec, &mut me.d.status, &me.params.foe, 0,
            );
            let mut area_pending = bodies[0].debuffs.has_area_pending(arrival_t);
            let spatial_body = match &l {
                Arrival::Shot(_) => None,
                Arrival::Spatial(arrival) => Some(arrival.spatial.impact.body),
            };
            if let Some(b) = spatial_body.filter(|&b| b > 0 && !bodies[b].debuffs.idle()) {
                if let Some(spec) = me.params.body(b) {
                    process_ticks(
                        &mut me.windows, &mut bodies[b], &mut me.gal, &mut me.arc, arrival_t + 1e-9,
                        me.params, active, &mut r, rec, &mut me.d.status, spec.params, b,
                    );
                    area_pending |= bodies[b].debuffs.has_area_pending(arrival_t);
                }
            }
            if bodies.len() > 1 && area_pending {
                drain_area_procs(
                    &mut me.windows, &mut bodies, me.params, active, &mut area_procs,
                    &mut me.gal, &mut me.arc, &mut r, rec, arrival_t,
                    &mut me.d.status,
                );
            }
            // …AND EVERY ENTITY OF THIS SEAT DUE BEFORE IT: a pile whose fuse ran
            // out goes off before the round that would have fed it lands.
            process_entities(&mut entities, arrival_t, &mut turn!(me, active, &mut me.d), &mut r, rec, &mut bodies);
            tick_interactive_orbs(
                arrival_t,
                me.seat,
                &mut me.bespoke,
                &mut me.windows,
                &me.field_ctx,
                &mut me.bar,
                &mut me.enervate,
                &mut me.gal,
                &mut me.arc,
                me.params,
                active,
                &mut r,
                rec,
                &mut me.d,
                &mut bodies,
            );
            if let Arrival::Spatial(arrival) = &mut l {
                if !arrival.radial_only && !arrival.spatial.miss {
                    if let Some(ray) = arrival.spatial.in_flight_ray {
                        let target_idx = arrival.spatial.impact.body;
                        let moved = super::displacement::live_offset(&bodies[target_idx], arrival_t)
                            != ray.launched_offset
                            || super::displacement::active_pose(&bodies[target_idx], arrival_t)
                                != ray.launched_pose;
                        if moved {
                            if let Some(base_scene) = me.params.scene_3d.as_ref().cloned() {
                                let live_scene = super::displacement::posed_reusing(
                                    base_scene,
                                    &bodies,
                                    arrival_t,
                                    &mut me.bespoke.moved_scene,
                                    &mut me.aimed_scene_cache,
                                );
                                let eligible: Vec<_> = bodies
                                    .iter()
                                    .map(|b| b.state.phase == Phase::Physical)
                                    .collect();
                                let prev_seconds = arrival.spatial.impact.seconds;
                                let old_body = target_idx;
                                let old_contact = arrival.spatial.contact;
                                let new_det = if let Some(mut new_hit) = live_scene.contact_impact(
                                    ray.muzzle,
                                    ray.direction,
                                    ray.range_m,
                                    ray.width_m * 0.5,
                                    &eligible,
                                ) {
                                    new_hit.seconds = prev_seconds;
                                    let pt = new_hit.point;
                                    let tr = new_hit.travel;
                                    let bd = new_hit.body;
                                    arrival.spatial.impact = new_hit;
                                    Some((pt, Some(bd), tr))
                                } else {
                                    arrival.spatial.miss = true;
                                    live_scene
                                        .floor_contact(ray.muzzle, ray.direction, None, ray.range_m)
                                        .map(|(pt, tr, _)| (pt, None, tr))
                                };
                                if arrival.spatial.planted_contact && arrival.spatial.miss {
                                    if let Some((point, _, travel)) = new_det {
                                        arrival.spatial.impact.point = point;
                                        arrival.spatial.impact.travel = travel;
                                    } else {
                                        arrival.spatial.planted_contact = false;
                                    }
                                }
                                let inst = arrival.spatial.instance;
                                let hit_changed = new_det.and_then(|(_, b, _)| b) != Some(old_body);
                                let mut seen_rad: Vec<usize> = Vec::new();
                                let mut seen_pulse: Vec<usize> = Vec::new();
                                let mut rad_t: Option<f64> = None;
                                let mut pulse_t: Option<f64> = None;
                                for queued in me.in_flight.iter_mut() {
                                    if let Arrival::Spatial(other) = queued {
                                        if other.spatial.child.is_some()
                                            || !other.same_shot(arrival)
                                            || other.spatial.instance != inst
                                            || other.spatial.ray != arrival.spatial.ray
                                        {
                                            continue;
                                        }
                                        if hit_changed && other.spatial.contact > old_contact {
                                            other.spatial.miss = true;
                                            other.spatial.requeried = true;
                                            continue;
                                        }
                                        if !other.radial_only || other.spatial.contact != old_contact {
                                            continue;
                                        }
                                        let ob = other.spatial.impact.body;
                                        let blast_spec = if other.spatial.impact_pulse {
                                            seen_pulse.push(ob);
                                            pulse_t.get_or_insert(other.t);
                                            active.impact_radial
                                        } else {
                                            seen_rad.push(ob);
                                            rad_t.get_or_insert(other.t);
                                            active.radial
                                        };
                                        if let (Some((det_pt, hit_body, det_tr)), Some(rad)) = (new_det, blast_spec) {
                                            other.spatial.impact.point = det_pt;
                                            other.spatial.impact.exit = det_pt;
                                            other.spatial.impact.travel = det_tr;
                                            let dist = live_scene.distance_to_body(det_pt, ob);
                                            if dist <= rad.radius_m && rad.falloff_at(dist) > 0.0 {
                                                let (proxy, part) = live_scene.nearest_proxy_to(det_pt, ob);
                                                other.spatial.miss = false;
                                                other.spatial.impact.radial_distance = dist;
                                                other.spatial.impact.proxy = proxy;
                                                other.spatial.impact.part = part;
                                                other.spatial.splash = hit_body != Some(ob);
                                                other.spatial.launched_offset =
                                                    super::displacement::live_offset(&bodies[ob], arrival_t);
                                                other.spatial.launched_pose =
                                                    super::displacement::active_pose(&bodies[ob], arrival_t);
                                            } else {
                                                other.spatial.miss = true;
                                            }
                                        } else {
                                            other.spatial.miss = true;
                                            other.spatial.requeried = true;
                                        }
                                    }
                                }
                                let mut extra_radials = Vec::new();
                                if let Some((det_pt, hit_body, det_tr)) = new_det {
                                    if let Some(rad) = active.radial.filter(|r| active.max_live_projectiles.is_none() && (r.on_direct_hit || hit_body.is_none())) {
                                        let at_t = rad_t.unwrap_or(arrival_t + rad.delay_seconds);
                                        for (ob, dist) in live_scene.radial_distances(det_pt, rad.radius_m, &eligible) {
                                            if rad.falloff_at(dist) > 0.0 && !seen_rad.contains(&ob) {
                                                let (proxy, part) = live_scene.nearest_proxy_to(det_pt, ob);
                                                let impact = crate::scene::Impact {
                                                    body: ob,
                                                    proxy,
                                                    part,
                                                    point: det_pt,
                                                    exit: det_pt,
                                                    seconds: prev_seconds,
                                                    travel: det_tr,
                                                    material: 0.0,
                                                    remaining: 0.0,
                                                    radial: true,
                                                    radial_distance: dist,
                                                };
                                                let lo = super::displacement::live_offset(&bodies[ob], arrival_t);
                                                let lp = super::displacement::active_pose(&bodies[ob], arrival_t);
                                                extra_radials.push(arrival.spawn_radial(
                                                    at_t,
                                                    impact,
                                                    hit_body != Some(ob),
                                                    false,
                                                    lo,
                                                    lp,
                                                ));
                                            }
                                        }
                                    }
                                    if let Some(pulse) = active
                                        .impact_radial
                                        .filter(|r| r.takes_multishot || !arrival.spatial.follows)
                                    {
                                        let at_t = pulse_t.unwrap_or(arrival_t);
                                        for (ob, dist) in live_scene.radial_distances(det_pt, pulse.radius_m, &eligible) {
                                            if pulse.falloff_at(dist) > 0.0 && !seen_pulse.contains(&ob) {
                                                let (proxy, part) = live_scene.nearest_proxy_to(det_pt, ob);
                                                let impact = crate::scene::Impact {
                                                    body: ob,
                                                    proxy,
                                                    part,
                                                    point: det_pt,
                                                    exit: det_pt,
                                                    seconds: prev_seconds,
                                                    travel: det_tr,
                                                    material: 0.0,
                                                    remaining: 0.0,
                                                    radial: true,
                                                    radial_distance: dist,
                                                };
                                                let lo = super::displacement::live_offset(&bodies[ob], arrival_t);
                                                let lp = super::displacement::active_pose(&bodies[ob], arrival_t);
                                                extra_radials.push(arrival.spawn_radial(
                                                    at_t,
                                                    impact,
                                                    hit_body != Some(ob),
                                                    true,
                                                    lo,
                                                    lp,
                                                ));
                                            }
                                        }
                                    }
                                }
                                if !extra_radials.is_empty() {
                                    if arrival.spatial.last {
                                        arrival.spatial.last = false;
                                        if let Some(last) = extra_radials.last_mut() {
                                            last.spatial.last = true;
                                        }
                                    }
                                    for ev in extra_radials {
                                        me.in_flight.push_spatial(ev);
                                    }
                                }
                            }
                        }
                    }
                } else if arrival.radial_only {
                    let blast_spec = if arrival.spatial.impact_pulse {
                        active.impact_radial
                    } else if matches!(arrival.spatial.child, Some(super::spatial::ChildPacket::Blast)) {
                        active.cluster.map(|c| c.blast)
                    } else {
                        active.radial
                    };
                    let was_miss = arrival.spatial.miss;
                    if !was_miss {
                        let h = &mut arrival.spatial.impact;
                        let b = &bodies[h.body];
                        let off = super::displacement::live_offset(b, arrival_t);
                        let pose = super::displacement::active_pose(b, arrival_t);
                        if off != arrival.spatial.launched_offset || pose != arrival.spatial.launched_pose {
                            if let Some(base_scene) = me.params.scene_3d.as_deref() {
                                let (dist, proxy, part) = base_scene
                                    .distance_and_nearest_proxy_posed(h.point, h.body, off, pose);
                                if blast_spec.is_some_and(|rad| dist >= rad.radius_m || rad.falloff_at(dist) <= 0.0) {
                                    arrival.spatial.miss = true;
                                } else {
                                    h.radial_distance = dist;
                                    h.proxy = proxy;
                                    h.part = part;
                                }
                            }
                        }
                    }
                    if !arrival.spatial.requeried
                        && !arrival.spatial.impact_pulse
                        && arrival.spatial.child.is_none()
                        && arrival.spatial.dissolving_blast.is_none()
                        && !arrival.spatial.lightning
                        && !arrival.spatial.remote_detonation
                    {
                        if let (Some(rad), Some(base_scene)) = (
                            blast_spec.filter(|r| {
                                r.delay_seconds > 0.0
                                    || r.delay_max_seconds.is_some_and(|d| d > 0.0)
                                    || active.sticky_grenade_chance > 0.0
                            }),
                            me.params.scene_3d.as_deref(),
                        ) {
                            arrival.spatial.requeried = true;
                            let det_pt = arrival.spatial.impact.point;
                            let det_tr = arrival.spatial.impact.travel;
                            let det_sec = arrival.spatial.impact.seconds;
                            let inst = arrival.spatial.instance;
                            let cont = arrival.spatial.contact;
                            let mut seen = vec![false; bodies.len()];
                            if !was_miss {
                                seen[arrival.spatial.impact.body] = true;
                            }
                            for queued in me.in_flight.iter_mut() {
                                if let Arrival::Spatial(other) = queued {
                                    if other.radial_only
                                        && !other.spatial.impact_pulse
                                        && other.spatial.child.is_none()
                                        && other.same_shot(arrival)
                                        && other.spatial.instance == inst
                                        && other.spatial.contact == cont
                                        && other.spatial.ray == arrival.spatial.ray
                                    {
                                        other.spatial.requeried = true;
                                        if !other.spatial.miss {
                                            seen[other.spatial.impact.body] = true;
                                        }
                                    }
                                }
                            }
                            let mut extra_radials = Vec::new();
                            for (ob, body) in bodies.iter().enumerate() {
                                if seen[ob]
                                    || body.fallen
                                    || body.state.phase != crate::fight::target_state::Phase::Physical
                                    || base_scene
                                        .input()
                                        .ballistic_target_velocities_mps
                                        .get(ob)
                                        .is_some_and(|v| v.0[0] != 0.0 || v.0[1] != 0.0 || v.0[2] != 0.0)
                                {
                                    continue;
                                }
                                let o_off = super::displacement::live_offset(body, arrival_t);
                                let o_pose = super::displacement::active_pose(body, arrival_t);
                                let (dist, proxy, part) =
                                    base_scene.distance_and_nearest_proxy_posed(det_pt, ob, o_off, o_pose);
                                if dist < rad.radius_m && rad.falloff_at(dist) > 0.0 {
                                    let impact = crate::scene::Impact {
                                        body: ob,
                                        proxy,
                                        part,
                                        point: det_pt,
                                        exit: det_pt,
                                        seconds: det_sec,
                                        travel: det_tr,
                                        material: 0.0,
                                        remaining: 0.0,
                                        radial: true,
                                        radial_distance: dist,
                                    };
                                    extra_radials.push(arrival.spawn_radial(
                                        arrival_t,
                                        impact,
                                        true,
                                        false,
                                        o_off,
                                        o_pose,
                                    ));
                                }
                            }
                            if !extra_radials.is_empty() {
                                if arrival.spatial.last {
                                    arrival.spatial.last = false;
                                    if let Some(last) = extra_radials.last_mut() {
                                        last.spatial.last = true;
                                    }
                                }
                                for ev in extra_radials {
                                    me.in_flight.push_spatial(ev);
                                }
                            }
                        }
                    }
                }
            }
            if let Arrival::Spatial(arrival) = &mut l {
                if arrival.spatial.refresh_orb_gen.is_some_and(|g| g != me.bespoke.refresh_orb_seq) {
                    arrival.spatial.miss = true;
                }
                if let Some(contact) = &arrival.spatial.sweep {
                    let body = &bodies[arrival.spatial.impact.body];
                    arrival.spatial.miss |= body.fallen || body.state.phase != Phase::Physical
                        || body.state.generation != contact.generation;
                }
                if !arrival.radial_only && !arrival.spatial.miss && arrival.spatial.contact == 0 {
                    if let Some((rule, parts)) = active.bespoke.as_ref().and_then(|b| b.cluster_flight).zip(active.cluster) {
                        if let Some(base) = me.params.scene_3d.clone() {
                            let scene = super::displacement::posed_reusing(base, &bodies, arrival_t,
                                &mut me.bespoke.moved_scene, &mut me.aimed_scene_cache);
                            arrival.release_cluster(&scene, rule, parts, &bodies, &mut me.d.blast_dir,
                                &mut me.in_flight, rec);
                        }
                    }
                }
                if !arrival.radial_only && arrival.spatial.returning_bounce.is_some() {
                    let target_bi = arrival.spatial.impact.body;
                    if bodies[target_bi].state.phase != Phase::Physical {
                        arrival.spatial.miss = true;
                    } else if let Some(base_scene) = me.params.scene_3d.as_deref() {
                        let off = super::displacement::live_offset(&bodies[target_bi], arrival_t);
                        let pose = super::displacement::active_pose(&bodies[target_bi], arrival_t);
                        if off != arrival.spatial.launched_offset || pose != arrival.spatial.launched_pose {
                            arrival.spatial.impact.point =
                                base_scene.body_aabb_center_posed(target_bi, off, pose);
                            arrival.spatial.impact.exit = arrival.spatial.impact.point;
                        }
                        arrival.spawn_returning_radial(
                            arrival_t,
                            base_scene,
                            active,
                            &bodies,
                            &mut me.d.extra,
                            &mut me.in_flight,
                        );
                    }
                }
                if !arrival.radial_only && arrival.spatial.homing_pass.is_some() {
                    let target_bi = arrival.spatial.impact.body;
                    if bodies[target_bi].state.phase != Phase::Physical {
                        arrival.spatial.miss = true;
                    } else if let Some(base_scene) = me.params.scene_3d.as_deref() {
                        let off = super::displacement::live_offset(&bodies[target_bi], arrival_t);
                        let pose = super::displacement::active_pose(&bodies[target_bi], arrival_t);
                        if arrival.spatial.contact > 0
                            || off != arrival.spatial.launched_offset
                            || pose != arrival.spatial.launched_pose
                        {
                            arrival.spatial.impact.point =
                                base_scene.body_aabb_center_posed(target_bi, off, pose);
                            arrival.spatial.impact.exit = arrival.spatial.impact.point;
                        }
                        if let Some(pass) = &arrival.spatial.homing_pass {
                            arrival.spatial.impact.travel =
                                arrival.spatial.impact.point.minus(pass.spawn_origin).length();
                        }
                        if arrival.spatial.contact > 0 {
                            arrival.spatial.impact.part = 0;
                            arrival.spatial.impact.proxy = base_scene.torso_proxy(target_bi);
                        }
                    }
                }
            }
            let (shot, spatial_arrival) = match &mut l {
                Arrival::Shot(shot) => {
                    shot.pellets_before = r.pellets;
                    shot.headshots_before = r.weakpoint_hits + r.headshots_on_others;
                    (&*shot, None)
                }
                Arrival::Spatial(arrival) => (arrival.shot(), Some(&*arrival)),
            };
            if !spatial_arrival.map_or(shot.radial_only, |a| a.radial_only) && shot.marked_body.is_some_and(|(i, generation)| {
                let b = &bodies[i];
                b.fallen || b.state.phase != Phase::Physical || b.state.generation != generation
            }) { continue; }
            // WHAT IT DEALS POINTS BACK AT THE PULL THAT FIRED IT, not at
            // whichever pull is the latest.
            let corpse_probe = spatial_arrival
                .filter(|a| a.spatial.rebound_leg.is_some() && !a.radial_only && a.spatial.impact.part == 1)
                .map(|a| (a.spatial.impact.body, bodies[a.spatial.impact.body].state.generation));
            let aimed_was_alive = bodies[me.aimed_body].state.phase == Phase::Physical;
            let latest = rec.attribute_to(shot.shot);
            let after = land_the_shot(
                shot,
                spatial_arrival,
                me,
                &mut Ground {
                    r: &mut r,
                    rec,
                    rng,
                    bodies: &mut bodies,
                    entities: &mut entities,
                    body_at: &body_at,
                    bounce_bodies: &bounce_bodies,
                    area_procs: &mut area_procs,
                },
            );
            if let Some(((index, before), arrival)) = corpse_probe.zip(spatial_arrival) {
                if bodies[index].state.generation != before {
                    if let Some(scene) = &active.scene_3d {
                        arrival.reflect_from_corpse(arrival_t, scene, active, &bodies, &mut me.in_flight, rec);
                    }
                }
            }
            if let Arrival::Spatial(arrival) = &mut l {
                if !arrival.radial_only && arrival.spatial.returning_bounce.is_some() {
                    if let Some(base_scene) = me.params.scene_3d.as_deref() {
                        if let Some(wake_t) = arrival.advance_returning_bounce(
                            arrival_t,
                            base_scene,
                            &bodies,
                            &mut me.bespoke,
                            &mut me.d.spine,
                            &mut me.in_flight,
                        ) {
                            if me.next_t.is_infinite() {
                                me.next_t = wake_t;
                            } else {
                                me.next_t = me.next_t.max(wake_t);
                            }
                        }
                    }
                }
                if !arrival.radial_only && arrival.spatial.homing_pass.is_some() {
                    if let Some(base_scene) = me.params.scene_3d.as_deref() {
                        arrival.advance_homing_pass(
                            arrival_t,
                            base_scene,
                            &bodies,
                            &mut me.in_flight,
                        );
                    }
                }
            }
            rec.attribute_to(latest);
            // A TRANSFORM THE HIT'S GAUGE STARTED holds the next pull.
            me.next_t = me.next_t.max(after);
            if me.params.retarget_delay_seconds > 0.0
                && aimed_was_alive
                && bodies[me.aimed_body].state.phase != Phase::Physical
            {
                me.next_t = me.next_t.max(arrival_t + me.params.retarget_delay_seconds);
            }
            me.windows.sync_frenzy(&me.bar);
            continue;
        }
        let Some(seat_index) = due else { break };
        t = seats[seat_index].next_t;
        for b in &mut bodies {
            if let Phase::Respawning { until } = b.state.phase {
                if t >= until { b.state.phase = Phase::Physical; }
            }
        }
        // SAMPLE first, so a frame shows the fight as it stood BEFORE the shot
        // at `t` — the same convention the timeline buckets use. Sampling here
        // rather than on a fixed clock is deliberate: this loop is the only
        // place that advances time, and a buff can only change on an event it
        // drives. A gap between shots emits repeated frames, which is exactly
        // what a fight with nothing happening in it looks like.
        //
        // AND BEFORE THE ACTING SEAT IS TAKEN, because a frame carries every
        // seat's buffs and the borrow below would leave it holding one.
        if track_counter_turns {
            begin_counter_turn(&mut r, &mut counter_turn, seat_index);
            if trace.is_some() {
                sample_frames_up_to(
                    t, params, &mut trace, &mut next_frame, frame_seconds,
                    &mut seats, &r, &bodies,
                );
            }
        }
        if has_kill_aura {
            distribute_kill_auras(&mut seats);
        }
        if has_support_field {
            super::support_spear::sample(&mut seats, seat_index, t);
        }
        let me = &mut seats[seat_index];
        if me.arc.banked_damage > 0. {
            if let Some(cast) = me.arc.discharge(me.params, &bodies, me.aimed_body, t) {
                me.next_t = t + cast;
                continue;
            }
        }
        if me.params.respawn_cooldown_seconds > 0.0 {
            let player_at = me.params.player_at;
            let eff_active = me.current_form();
            let pending_kills = r.kills.saturating_sub(me.kill_buff_mark);
            let live_range_add = if eff_active.unmodded_range_m.is_finite() {
                let mut pct = buff_total(
                    eff_active,
                    crate::model::BuffGrant::BeamRangePercent,
                    &mut me.buff_stacks,
                    t,
                );
                if pending_kills > 0 {
                    for (i, b) in eff_active.stacking_buffs.iter().enumerate() {
                        if b.grant == crate::model::BuffGrant::BeamRangePercent
                            && b.trigger == crate::model::BuffTrigger::Kill
                            && b.chance >= 1.0
                        {
                            let cur = me.buff_stacks.get_mut(i).map_or(0, |s| s.current(t, b.duration));
                            let next = cur
                                .saturating_add(pending_kills.saturating_mul(b.stacks_per_trigger))
                                .min(b.max_stacks);
                            pct += b.per_stack * f64::from(next.saturating_sub(cur));
                        }
                    }
                }
                eff_active.unmodded_range_m * pct
            } else {
                0.0
            };
            let eff_range = eff_active.range_m + live_range_add;
            let max_root_dist = if eff_range.is_finite() {
                (eff_range - 0.15).max(0.5)
            } else {
                f64::INFINITY
            };
            let cur_alive = bodies[me.aimed_body].state.phase == Phase::Physical;
            let cur_dist = bodies[me.aimed_body].state.at.distance(player_at);
            let cur_in_range = cur_dist <= max_root_dist;
            if !cur_alive && me.params.retarget_delay_seconds > 0.0 {
                if let Some(died_at) = bodies[me.aimed_body].state.last_death_at {
                    let ready_at = died_at + me.params.retarget_delay_seconds;
                    if t < ready_at - 1e-12 {
                        me.next_t = ready_at;
                        continue;
                    }
                }
            }
            let next_in_range = bodies
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    b.state.phase == Phase::Physical
                        && b.state.at.distance(player_at) <= max_root_dist
                })
                .min_by(|(ia, a), (ib, b)| {
                    a.state
                        .at
                        .distance(player_at)
                        .total_cmp(&b.state.at.distance(player_at))
                        .then_with(|| ia.cmp(ib))
                })
                .map(|(i, _)| i);
            if let Some(idx) = next_in_range {
                if !cur_alive
                    || !cur_in_range
                    || bodies[idx].state.at.distance(player_at) + 1e-6 < cur_dist
                {
                    me.aimed_body = idx;
                }
            } else {
                let min_until = bodies
                    .iter()
                    .filter(|b| b.state.at.distance(player_at) <= max_root_dist)
                    .filter_map(|b| match b.state.phase {
                        Phase::Respawning { until } => Some(until),
                        _ => None,
                    })
                    .fold(f64::INFINITY, f64::min);
                if min_until.is_finite() && min_until > t {
                    me.next_t = min_until;
                    continue;
                }
            }
        }
        // The streams are threaded on as `&mut` from here: every function this
        // turn calls rolls off the ACTING SEAT'S own `Draws`, which is what
        // keeps a second combatant from re-rolling the first one's crits.
        let d = &mut me.d;
        me.arc.evolution.credit_reserve(me.params, &mut me.ammo, &mut d.extra, &mut r);
        // THE FLASH, READ ONCE FOR THIS SCAN. Melee state, and the one fact in
        // `Now` no other part of the fight can answer.
        let flash = me.params.tennokai.enabled && t < me.melee.tennokai_until;
        let before_action = t;
        let flow = if me.melee.input.is_some() { Flow::Go } else { before_the_shot(
            me.params,
            &me.apl,
            flash,
            rec,
            rng,
            d,
            &mut t,
            &mut me.arc,
            &mut me.gal,
            &mut me.buff_stacks,
            &mut me.bar,
            &mut me.windows,
            &mut me.tendril,
            &mut me.crit_per_hit,
            &mut me.incarnon,
            &mut r,
            &mut bodies,
            &mut me.ammo,
            me.last_shot_t,
            &mut me.weakpoint_pile,
            &mut me.kill_buff_mark,
            &mut ghost_pile,
            &mut me.double_tap,
            &mut me.rs_armed,
            &mut me.opening_closed,
            &mut me.field_duration_boost,
            &mut me.beam,
            &mut me.target_ramps,
            &me.spool,
            &mut me.bespoke,
            me.in_flight.len(),
            me.other.as_ref().map(|o| super::cycle::SwitchTo { form: o.params.form.id(), seconds: o.seconds, bucket: o.bucket }),
        ) };
        if let Some(at) = me.bespoke.pending_reload_return.take() {
            me.bespoke.recalled_keys.clear();
            for round in me.bespoke.lodged_rounds.drain(..) {
                me.bespoke.recalled_keys.push((round.shot_seq, round.instance));
                recall(me.params, me.seat, at, round, &bodies, &mut entities);
            }
        }
        if t > before_action || matches!(flow, Flow::Switch) {
            me.melee.consecutive_throws = 0;
        }
        match flow {
            // A SEAT THAT CANNOT ACT AGAIN IS DONE, and the FIGHT is not:
            // your magazine running out at second 40 does not stop a companion
            // that fires until 180. It parks, and the loop ends when every
            // seat has.
            Flow::Break => {
                me.next_t = f64::INFINITY;
                continue;
            }
            // …AND ONE THAT IS WAITING GIVES THE TURN BACK. `before_the_shot`
            // has already moved `t` to whenever it can act next, so writing it
            // down and re-picking is what lets another seat fire during a
            // reload rather than after it.
            Flow::Continue => {
                me.next_t = t;
                continue;
            }
            // THE OTHER MODE, TAKEN UP: its params, what it reads and its list,
            // and the one magazine held to what this mode holds.
            Flow::Switch => {
                let was_paired_rifle = me.params.bespoke.as_ref().is_some_and(|b| b.precision_on_headshot > 0);
                if me.params.bespoke.as_ref().is_some_and(|b| b.paired_charge_cap > 0) {
                    me.bespoke.paired_swap_pending = true;
                }
                if was_paired_rifle {
                    me.bespoke.rifle_magazine = Some(me.ammo.loaded);
                }
                me.bespoke.deployment_refill = None;
                if let Some(o) = me.other.as_mut() {
                    if me.params.beam_ramp.is_some_and(|s| s.reset_on_release) {
                        me.beam = BeamRamp::default();
                    }
                    o.frozen_beam.swap(&mut me.beam, &mut me.target_ramps, me.next_t, t);
                    if o.params
                        .bespoke
                        .as_ref()
                        .is_some_and(|b| b.clip_explosion_bonus_per_round > 0.)
                    {
                        me.bespoke.dry_throw_ready = me.ammo.loaded <= 0.;
                    }
                    std::mem::swap(&mut me.params, &mut o.params);
                    std::mem::swap(&mut me.fixed, &mut o.fixed);
                    std::mem::swap(&mut me.apl, &mut o.apl);
                }
                me.ammo.cap = me.params.magazine_size;
                if !was_paired_rifle && me.params.bespoke.as_ref().is_some_and(|b| b.precision_on_headshot > 0) {
                    me.ammo.loaded = me.bespoke.rifle_magazine.take().unwrap_or(me.ammo.cap);
                } else {
                    me.ammo.loaded = me.ammo.loaded.min(me.ammo.cap);
                }
                me.next_t = t;
                continue;
            }
            Flow::DetonateAltFire => {
                if let Some(arrive_t) = me
                    .in_flight
                    .iter()
                    .filter(|l| !l.radial_only() && l.time() < me.params.duration_seconds)
                    .map(|l| l.time())
                    .reduce(f64::max)
                    .filter(|&at| at > t)
                {
                    me.next_t = arrive_t + 1e-6;
                    continue;
                }
                let active: &FightParams = match &me.params.cycle {
                    Some(cy) if me.incarnon.in_base_form => &cy.base_form,
                    _ => me.params,
                };
                let (bd_reload_add, bd_eximus_add) = me.windows.base_damage_additions(active, t);
                me.field_ctx.base_damage_add_mods = bd_reload_add
                    + bd_eximus_add
                    + active.compression_base_damage
                    + buff_total(active, crate::model::BuffGrant::BaseDamage, &mut me.buff_stacks, t)
                    + buff_total(active, crate::model::BuffGrant::FlatBaseDamage, &mut me.buff_stacks, t);
                me.field_ctx.crit_damage_relative_mods =
                    buff_total(active, crate::model::BuffGrant::CritDamage, &mut me.buff_stacks, t);
                tick_interactive_orbs(
                    t,
                    me.seat,
                    &mut me.bespoke,
                    &mut me.windows,
                    &me.field_ctx,
                    &mut me.bar,
                    &mut me.enervate,
                    &mut me.gal,
                    &mut me.arc,
                    me.params,
                    active,
                    &mut r,
                    rec,
                    &mut *d,
                    &mut bodies,
                );
                detonate_manual_alt_fire(
                    t,
                    me.seat,
                    &mut me.bespoke,
                    &mut me.windows,
                    &me.field_ctx,
                    &mut me.bar,
                    &mut me.enervate,
                    &mut me.gal,
                    &mut me.arc,
                    me.params,
                    active,
                    &mut r,
                    rec,
                    &mut *d,
                    &mut bodies,
                );
                t += 0.05;
                me.next_t = t;
                continue;
            }
            Flow::Go => {}
        }

        // Active-phase view: the base form's panel during the rebuild
        // phase, the outer me.params otherwise. Target/aim/locks are shared
        // from the outer me.params.
        let active: &FightParams = match &me.params.cycle {
            Some(cy) if me.incarnon.in_base_form => &cy.base_form,
            _ => me.params,
        };
        if me.melee.downed_idx.is_some_and(|(_, generation)| generation != bodies[0].state.generation) {
            me.melee.downed_idx = None;
            me.melee.input = None;
        }
        if me.params.tenno.state.ground_finishers && me.melee.input.is_none()
            && me.melee.downed_idx.is_none() && !active.downed_script.is_empty() && !active.spends_combo
            && !active.form.is_throw() && (bodies[0].debuffs.knockdown.is_some_and(|e| e > t) || bodies[0].debuffs.finisher_until > t)
            && active.player_distance_m(0, bodies[0].state.at) <= active.range_m {
            bodies[0].debuffs.finisher_until = 0.;
            me.melee.downed_idx = Some((0, bodies[0].state.generation));
        }
        me.arc.collect_bleed_combo(me.seat, active, &mut me.melee, t);
        let active = melee_profile(active, &me.melee);
        if active.recoil_mode == crate::model::RecoilMode::AimedPart {
            if let Some(scene) = me.params.scene_3d.as_ref() {
                let spool_frac = active.sustained_fire_rate.map_or(0.0, |s| {
                    super::after::spool_after_pause(active, &me.spool, me.ammo.refills, t) / s.display_span().2.max(1.0)
                });
                if let Some((sp, _)) = active
                    .recoil_runtime
                    .and_then(|rt| rt.spring_for(active.tenno.state.aiming, spool_frac))
                {
                    let dt_now = (t - me.bespoke.spring_last_t).max(0.0);
                    step_recoil_spring(
                        &mut me.bespoke.spring_px,
                        &mut me.bespoke.spring_vx,
                        &mut me.bespoke.spring_py,
                        &mut me.bespoke.spring_vy,
                        &mut me.bespoke.spring_ix,
                        &mut me.bespoke.spring_iy,
                        dt_now,
                        sp.stiffness,
                        sp.dampening,
                    );
                    me.bespoke.spring_last_t = t;
                    let pitch_now = 5.0 * me.bespoke.spring_py;
                    let yaw_now = 5.0 * me.bespoke.spring_px;
                    if pitch_now.abs() > 1e-9 || yaw_now.abs() > 1e-9 {
                        let (aimed_scene, aimed_rebuilt) = super::displacement::posed_aimed(
                            scene.clone(),
                            &bodies,
                            t,
                            (me.params.respawn_cooldown_seconds > 0.0).then_some(me.aimed_body),
                            &mut me.bespoke.moved_scene,
                            &mut me.aimed_scene_cache,
                        );
                        if aimed_rebuilt {
                            me.ray_screen = None;
                        }
                        let charging = me.incarnon.in_base_form
                            && !me.params.gauge_charging_body_parts.is_empty();
                        let parts = if charging {
                            &me.params.gauge_charging_body_parts
                        } else {
                            &me.params.body_parts
                        };
                        let head_w: f64 = parts.iter().filter(|p| p.is_head).map(|p| p.aim_weight).sum();
                        let all_w: f64 = parts.iter().map(|p| p.aim_weight).sum();
                        let wp_aim = if charging {
                            1.0
                        } else {
                            aimed_scene
                                .weakpoint_aim
                                .unwrap_or(head_w / all_w.max(1e-20))
                        };
                        let (check_head, req_part) = if wp_aim >= 1.0 - 1e-9 {
                            (true, Some(1u8))
                        } else if wp_aim <= 1e-9 {
                            (false, Some(0u8))
                        } else {
                            (false, None)
                        };
                        let eligible: Vec<_> = bodies
                            .iter()
                            .map(|b| b.state.phase == Phase::Physical)
                            .collect();
                        let form_id = Some(active.form.id());
                        let target_idx = me.aimed_body;
                        let baseline_hits = aimed_scene.recoil_hits_aimed_part(
                            form_id,
                            target_idx,
                            check_head,
                            req_part,
                            (0.0, 0.0),
                            &eligible,
                        );
                        let hits_part = |px: f64, py: f64| {
                            let pitch = (5.0 * py).clamp(-85.0, 85.0);
                            let yaw = (5.0 * px).clamp(-85.0, 85.0);
                            (pitch.abs() <= 1e-9 && yaw.abs() <= 1e-9)
                                || aimed_scene.recoil_hits_aimed_part(
                                    form_id,
                                    target_idx,
                                    check_head,
                                    req_part,
                                    (pitch, yaw),
                                    &eligible,
                                )
                        };
                        if baseline_hits
                            && !hits_part(me.bespoke.spring_px, me.bespoke.spring_py)
                        {
                            let (mut px, mut vx, mut py, mut vy, mut ix, mut iy) = (
                                me.bespoke.spring_px,
                                me.bespoke.spring_vx,
                                me.bespoke.spring_py,
                                me.bespoke.spring_vy,
                                me.bespoke.spring_ix,
                                me.bespoke.spring_iy,
                            );
                            let mut waited = 0.0;
                            let h = 1.0 / 60.0;
                            while waited < 2.0 && !hits_part(px, py) {
                                step_recoil_spring(
                                    &mut px,
                                    &mut vx,
                                    &mut py,
                                    &mut vy,
                                    &mut ix,
                                    &mut iy,
                                    h,
                                    sp.stiffness,
                                    sp.dampening,
                                );
                                waited += h;
                            }
                            if waited > 0.0 {
                                me.next_t = t + waited;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        if active.bespoke.as_deref().is_some_and(|b| b.detonates_live_cubes) {
            if let Some(arrive_t) = me
                .in_flight
                .iter()
                .filter(|l| !l.radial_only() && l.time() < me.params.duration_seconds)
                .map(|l| l.time())
                .reduce(f64::max)
                .filter(|&at| at > t)
            {
                me.next_t = arrive_t + 1e-6;
                continue;
            }
        }
        if let Some(ss) = active.bespoke.as_deref().and_then(|b| b.soul_swarm.as_ref()) {
            let new_kills = r.kills.saturating_sub(me.bespoke.soul_kill_mark);
            me.bespoke.soul_kill_mark = r.kills;
            me.bespoke.soul_charges =
                (me.bespoke.soul_charges + new_kills).min(ss.cap_for(&me.params.tenno.id));
        }
        let deploying_disc = if me.bespoke.deploying_disc {
            me.bespoke.deploying_disc = false;
            true
        } else if !active.spends_combo
            && me.melee.input.is_none()
            && t >= me.melee.deployed_until
            && active.bespoke.as_deref().is_some_and(|b| b.deployed_fire_rate_bonus > 0.0)
            && active.melee_profiles.contains_key("disc")
        {
            me.bespoke.deploying_disc = true;
            let raw_r = raw_cadence_rate_with_bespoke(
                me.params, active, t, &mut me.bar, &mut me.buff_stacks,
                &me.windows, me.melee.deployed_until, &mut me.bespoke,
            );
            let ev_r = active.refire.weapon_rate(raw_r, active.unmodded_fire_rate).max(1e-9);
            me.next_t = t + 0.7 + 0.103825385246 / ev_r;
            continue;
        } else {
            false
        };
        if active.bow_cycle.is_some() {
            let draw = charged_shot_span(me.params, active, &me.windows, &me.bar, &mut me.buff_stacks, t);
            if let Some(wait) = me.bow.before_release(active.form, draw) {
                me.next_t = t + wait;
                continue;
            }
        }
        if me.melee.input.is_none() {
            me.bespoke.heavy_status_spent = false;
        }
        if !deploying_disc && current_melee_event(active, &me.melee).is_some_and(|h| h.event_timing.is_some()) {
            let raw_event_rate = raw_cadence_rate_with_bespoke(me.params, active, t, &mut me.bar, &mut me.buff_stacks, &me.windows, me.melee.deployed_until, &mut me.bespoke);
            let event_rate = active.refire.weapon_rate(raw_event_rate, active.unmodded_fire_rate);
            let new_input = me.melee.input.is_none();
            if let Some(wait) = prepare_melee_event(active, &me.apl, t, event_rate, r.kills, &mut me.melee) {
                // A projectile can land during the following input's windup.
                let profile = melee_profile(active, &me.melee);
                if let Some(window) = profile.bespoke.as_ref().and_then(|b| b.heavy_damage_window) {
                    let h = current_melee_event(active, &me.melee).unwrap();
                    let release = t + (wait - h.hit_delay_seconds.unwrap_or(0.) / event_rate.max(1e-9)).max(0.);
                    me.arc.heavy_damage_until = match window {
                        crate::model::HeavyDamageWindow::Windup => release,
                        crate::model::HeavyDamageWindow::HeavyAttack => release + h.delay_seconds / event_rate.max(1e-9),
                    };
                }
                if new_input && active.melee_perks.rapiers.is_some() && (active.spends_combo || me.melee.input.as_ref().is_some_and(|i| i.converted)) {
                    let h = current_melee_event(active, &me.melee).unwrap();
                    let release = t + (wait - h.hit_delay_seconds.unwrap_or(0.0) / event_rate.max(1e-9)).max(0.0);
                    let puncture = active.melee_perks.heavy_kill_puncture.map_or(0.0, |(v, _)| v * me.arc.heavy_puncture_stacks as f64);
                    rapiers::schedule(me.seat, active, &me.melee, release, &bodies, &mut entities, puncture);
                }
                if new_input && active.heavy_shock_fraction > 0.0 {
                    if active.spends_combo || me.melee.input.as_ref().is_some_and(|i| i.converted) {
                        heavy_shock::schedule_shocks(&mut entities, me.seat, active, &me.melee, t, event_rate,
                            me.bespoke.second_shock, params.duration_seconds, &mut d.extra);
                        me.bespoke.second_shock = !me.bespoke.second_shock;
                    } else { me.bespoke.second_shock = false; }
                }
                if wait > 0.0 {
                    me.next_t = t + wait;
                    continue;
                }
            }
            process_ticks(&mut me.windows, &mut bodies[0], &mut me.gal, &mut me.arc, t + 1e-9,
                me.params, active, &mut r, rec, &mut d.status, &me.params.foe, 0);
            if bodies.len() > 1 && pending_events.area_due(&bodies, t) {
                drain_area_procs(
                    &mut me.windows, &mut bodies, me.params, active, &mut area_procs,
                    &mut me.gal, &mut me.arc, &mut r, rec, t,
                    &mut d.status,
                );
            }
            process_entities(&mut entities, t, &mut turn!(me, active, &mut *d), &mut r, rec, &mut bodies);
            if let Some(h) = current_melee_event(active, &me.melee)
                .filter(|h| h.event_timing.is_some_and(|e| matches!(e.kind, crate::model::MeleeEventKind::Idle))
                    || (h.incarnon_only && (me.incarnon.in_base_form
                        || !me.params.cycle.as_ref().is_some_and(|c| matches!(c.ends, Ends::After(_)))))).cloned() {
                let i = me.melee.input.as_ref().unwrap();
                let (tennokai, converted, mark) = (i.tennokai, i.converted, i.kill_mark);
                let initial = active.initial_combo;
                let combo = me.melee.points_at(active, initial, t);
                after_swing(&h, active, me.params, rec, d, combo, melee_combo_multiplier_for(active, combo), false,
                    tennokai, mark, converted, r.pellets, 0, t, &mut r, &mut me.melee,
                    &mut me.incarnon, &me.ammo, &mut me.arc, &mut me.windows, &mut me.bespoke, &mut bodies);
                me.next_t = t + seconds_to_next_shot(active, t, event_rate, raw_event_rate, initial, Some(h),
                    tennokai, converted, &me.ammo, &me.incarnon, &mut me.melee);
                continue;
            }
        }
        let parent_active = melee_profile(active, &me.melee);
        let slide_starts = !deploying_disc
            && parent_active.form == crate::model::FormKind::Slide
            && current_melee_event(parent_active, &me.melee)
                .is_some_and(|h| h.event_timing.is_none_or(|e| e.starts_input));
        if slide_starts {
            if let Some(sp) = parent_active.bespoke.as_deref().and_then(|b| b.stormpath) {
                apply_stormpath_slide(sp, me.params, parent_active, &me.melee, &mut me.bespoke, &mut bodies, t);
            }
        }
        let soul_volley = if slide_starts
            && me.bespoke.soul_charges > 0
            && parent_active.bespoke.as_deref().is_some_and(|b| b.soul_swarm.is_some())
        {
            std::mem::take(&mut me.bespoke.soul_charges)
        } else {
            0
        };
        let firing_power_shot = std::mem::take(&mut me.incarnon.power_shot_armed);
        let event_profile = if deploying_disc {
            Some("disc".to_string())
        } else if firing_power_shot {
            Some("power_shot".to_string())
        } else {
            current_melee_event(parent_active, &me.melee)
                .and_then(|h| h.profile.clone())
                .or_else(|| {
                    (!parent_active.spends_combo
                        && t < me.melee.deployed_until
                        && parent_active.melee_profiles.contains_key("disc_deployed_blade"))
                    .then(|| "disc_deployed_blade".to_string())
                })
        };
        let active = event_profile.as_ref().map_or(parent_active, |name| parent_active.melee_profiles.get(name)
            .unwrap_or_else(|| panic!("missing melee attack profile: {name}")));
        if active.bow_cycle.is_none() && me.params.cycle.as_ref().is_some_and(|c| c.ends == Ends::SingleShot) {
            t += charged_shot_span(me.params, active, &me.windows, &me.bar, &mut me.buff_stacks, t);
            if t >= me.params.duration_seconds {
                counter_turn = None;
                break;
            }
        }
        // The instance total and its SHAPE (Toxin's shield bypass, the
        // vulnerability column) are derived PER STAGE now — each attack part
        // has its own vector — so only the vector and ModifiedBase survive at
        // pellet scope.
        let heavy_pre = if me.incarnon.in_base_form { &me.fixed.base_heavy_pre } else { &me.fixed.heavy_pre };
        let profile_pre = event_profile.as_ref().map(|_| {
            let mb = active.dot_modified_base.unwrap_or_else(|| active.damage.total());
            (active.damage.quantized_against(mb), mb)
        });
        let (qvec, modded_base) = if let Some((q, mb)) = profile_pre.as_ref() { (q, *mb) }
        else if let Some(p) = heavy_pre.as_ref().filter(|_| me.melee.input.as_ref().is_some_and(|i| i.converted)) {
            (&p.0, p.2)
        } else if me.incarnon.in_base_form {
            let p = me.fixed.base_pre.as_ref().expect("cycle state needs base pre");
            (&p.0, p.2)
        } else {
            (&me.fixed.main_pre.0, me.fixed.main_pre.2)
        };
        // FRENZY'S TOXIN IS A BUFF'S, so it is on this shot only while the
        // buff is: read before the bar lapses it, which is what lets the
        // ticks settled below see the exact moment it ran out.
        me.windows.sync_frenzy(&me.bar);
        let resting =
            if me.incarnon.in_base_form { &me.fixed.base_resting } else { &me.fixed.main_resting };
        let frenzy_down = t >= me.windows.frenzy;
        let (qvec, pre_quantization) = match resting {
            Some(down) if frenzy_down => (
                down,
                &active.resting.as_ref().expect("resting vector needs resting panel").damage,
            ),
            _ => (qvec, &active.damage),
        };
        // …AND A COMPANION'S PILE, settled on the hits landed so far and read
        // for this shot: the vector its count resolved to. No robotic weapon
        // has Frenzy, so the two never meet.
        let piled_q;
        let (qvec, pre_quantization, piled_element_count) = match &active.per_hit_element {
            Some(p) => {
                me.windows.element_pile.settle(&p.spec, r.pellets, me.last_shot_t);
                match me.windows.element_pile.stacks_at(&p.spec, t) {
                    0 => (qvec, pre_quantization, 0),
                    k => {
                        piled_q = p.damage[k as usize - 1].quantized_against(modded_base);
                        (&piled_q, &p.damage[k as usize - 1], k)
                    }
                }
            }
            None => (qvec, pre_quantization, 0),
        };
        let combo_heat_q;
        let (qvec, pre_quantization) = match &active.combo_tier_heat {
            Some(cth) => {
                me.melee.decay_at(active, t);
                if (me.melee.combo_points <= 0.0 || active.combo_frozen) && me.windows.combo_heat_stacks > 0 {
                    me.windows.combo_heat_stacks = 0;
                    me.windows.combo_heat_until = f64::NEG_INFINITY;
                    me.bespoke.last_combo_tier = melee_combo_multiplier_for(active, active.initial_combo).round().max(1.0) as u32;
                } else if t >= me.windows.combo_heat_until {
                    me.windows.combo_heat_stacks = 0;
                }
                if me.windows.combo_heat_stacks > 0 && t < me.windows.combo_heat_until {
                    let k = (me.windows.combo_heat_stacks as usize).min(cth.damage.len());
                    combo_heat_q = cth.damage[k - 1].quantized_against(modded_base);
                    (&combo_heat_q, &cth.damage[k - 1])
                } else {
                    (qvec, pre_quantization)
                }
            }
            None => (qvec, pre_quantization),
        };
        let puncture_vectors;
        let (qvec, pre_quantization) = if let Some((v, _)) = active.melee_perks.heavy_kill_puncture.filter(|_| me.arc.heavy_puncture_stacks > 0) {
            let mut vector = *pre_quantization;
            vector.add(DamageType::Puncture, active.unmodded_puncture * me.arc.heavy_puncture_stacks as f64 * v);
            puncture_vectors = (vector.quantized_against(modded_base), vector);
            (&puncture_vectors.0, &puncture_vectors.1)
        } else { (qvec, pre_quantization) };
        if me.incarnon.in_base_form { me.arc.heavy_puncture_stacks = 0; }
        // ---- THE MELEE SWING THIS SHOT IS — see [`swing_this_shot`] ------
        let Swung {
            swing,
            initial_now,
            combo_now,
            combo_multiplier,
            tennokai,
            tennokai_heavy,
            tennokai_chained,
            tennokai_kill_mark,
            swing_mult,
            melee_struck,
            swing_forced_types,
            swing_forced_independent,
            mut qvec,
            mut modded_base,
            mut direct_pre_snap,
            co_base,
            detonates,
            recalls,
        } = swing_this_shot(
            &me.apl,
            active,
            t,
            qvec,
            pre_quantization,
            modded_base,
            &mut me.buff_stacks,
            &mut me.melee,
            me.bespoke.dice_face,
            me.bespoke.pulled_bodies_mask,
            &r,
            &bodies,
        );

        // Power Throw counts released inputs. Contacts and detonations share the release snapshot.
        // https://wiki.warframe.com/w/Power_Throw
        let throw_factor = if let Some((per_stack, cap)) = active.consecutive_throw_damage {
            let factor = 1.0 + per_stack * f64::from(me.melee.consecutive_throws.min(cap));
            me.melee.consecutive_throws = me.melee.consecutive_throws.saturating_add(1).min(cap);
            factor
        } else {
            me.melee.consecutive_throws = 0;
            1.0
        };
        if throw_factor != 1.0 {
            qvec = qvec.scale(throw_factor);
            direct_pre_snap = direct_pre_snap.scale(throw_factor);
            modded_base *= throw_factor;
        }
        if t < me.bespoke.elemental_boon_until {
            if let Some(rule) = active.bespoke.as_ref().filter(|b| b.weakpoint_element_window > 0.) {
                for ty in [DamageType::Viral, DamageType::Magnetic] {
                    direct_pre_snap.add(ty, modded_base * rule.weakpoint_element_window);
                }
                qvec = direct_pre_snap.quantized_against(modded_base);
            }
        }
        // Avenging Truth adds stored damage after modded base damage and before elements.
        // Source: https://wiki.warframe.com/w/Avenging_Truth
        if me.blocked_damage_bank > 0.0 && (active.spends_combo || tennokai_heavy) && modded_base > 0.0 {
            let extra = std::mem::take(&mut me.blocked_damage_bank) * combo_multiplier;
            let factor = 1.0 + extra / modded_base;
            modded_base += extra;
            direct_pre_snap = direct_pre_snap.scale(factor);
            qvec = direct_pre_snap.quantized_against(modded_base);
        }
        advance_mod_set_timers(
            t,
            me.seat,
            &mut me.bespoke,
            me.params,
            active,
            &mut r,
            rec,
            &mut bodies,
        );
        // Status events scheduled before this shot land first.
        process_ticks(
            &mut me.windows,
            &mut bodies[0],
            &mut me.gal,
            &mut me.arc,
            t + 1e-9,
            me.params,
            active,
            &mut r,
            rec,
            &mut d.status,
            &me.params.foe,
            0,
        );
        if bodies.len() > 1 && pending_events.area_due(&bodies, t) {
            drain_area_procs(
                &mut me.windows,
                &mut bodies,
                me.params,
                active,
                &mut area_procs,
                &mut me.gal,
                &mut me.arc,
                &mut r,
                rec,
                t,
                &mut d.status,
            );
        }

        let power_shot_crit_bonus = if firing_power_shot {
            active.power_shot_crit_per_hit.map_or(0.0, |(per_stack, max_stacks)| {
                let stacks = r.hits.saturating_sub(me.incarnon.power_shot_hit_mark).min(max_stacks);
                per_stack * f64::from(stacks)
            })
        } else {
            0.0
        };

        let discharge = active.form == crate::model::FormKind::Charged
            && active.bespoke.as_ref().is_some_and(|b| b.recharge_critical > 0.);
        me.bespoke.discharge_live_bonus = if discharge && std::mem::take(&mut me.bespoke.recharge_armed) {
            active.bespoke.as_ref().unwrap().recharge_critical
        } else {
            0.
        };
        let loaded = me.ammo.available(me.params, &me.incarnon);
        let magazine_damage = if active.charges_from_magazine {
            let cost = (active.ammo_cost * me.ammo.cap / loaded.max(1.0)).round().min(loaded);
            let wasted = (cost - active.ammo_cost).max(0.0);
            Some((loaded / active.ammo_cost.max(1.0)).min(1.0)
                * (1.0 - wasted / modded_base.max(1.0)).max(0.0))
        } else {
            active.bespoke.as_ref().filter(|b| b.magazine_fraction_damage)
                .map(|_| (loaded / me.ammo.cap.max(1.0)).clamp(0.0, 1.0))
        };
        let Resolved {
            mut flat_crit,
            crit_chance_relative,
            weakpoint_cd,
            weakpoint_sc,
            sc_arc_shot,
            live_rate,
            bd_reload_add,
            bd_eximus_add,
            rolled,
            sc_mult,
            cc_mult,
            dt_mult,
            ms_damage,
            n_pellets,
            mut beam_merge,
            blob_stacks, link_cap,
            mut rounds,
            pellet_spool_sc_scale,
            spend_this_shot,
        } = resolve_the_shot(
            me.params,
            active,
            rec,
            d,
            t,
            combo_multiplier,
            combo_now,
            &mut me.bar,
            &mut me.arc,
            &mut me.gal,
            &mut me.buff_stacks,
            &me.fixed.rec_roster,
            &me.fixed.rec_buff_index,
            &mut me.windows,
            &me.tendril,
            &me.crit_per_hit,
            &me.sniper_combo,
            me.fixed.combo_spec,
            me.influence_until,
            &mut me.incarnon,
            &mut me.ammo,
            &mut me.weakpoint_pile,
            &mut me.double_tap,
            &me.spool,
            &mut me.bespoke,
            super::melee::animosity_crit(
                me.params,
                &me.melee,
                active.spends_combo || tennokai_heavy || active.form.is_throw(),
            ) + power_shot_crit_bonus,
        );
        let shot_start_t = t;
        let shot_aimed_idx = me.aimed_body;
        me.bespoke.shot_aimed_generation = bodies[shot_aimed_idx].state.generation;
        // AN ORB ATTACK FIRES NO PELLETS — when the TRIGGER is what deploys it.
        // The shot settles no collision and no explosion, because everything it
        // deals is delivered later by the orb from wherever the orb is.
        //
        // A METER MOVES THE THROW OFF THE TRIGGER, and then the trigger goes
        // back to doing what it does: in a Tome's CYCLE the weapon is firing
        // its primary the whole time and the orb goes out on the clock, so the
        // pellets are the primary's and this must not touch them. Zeroing them
        // regardless was worth the whole base form — a cycle reporting 169 DPS
        // against the 1,419 its gun alone deals.
        //
        // The COUNT is zeroed rather than the loop jumped past, and that is not
        // a style choice — a `continue` here skips the rest of the shot's own
        // body, which is where the clock, the magazine and the reload live. It
        // hung the engine on the first run.
        let mut n_pellets = if active.orb.is_some() && active.meter.is_none() { 0 } else { n_pellets };
        // A SWING THAT LANDS TWICE IS TWO INSTANCES. `Hits = { 1, 2 }` in the
        // wiki's own module — Crushing Ruin's forward combo lands its second
        // 100% twice and Shattered Village lands two 50% spins per attack — and
        // each is its own crit roll, its own status roll and its own combo
        // point, which is what makes it a COUNT here rather than a multiplier
        // on the damage.
        //
        // It rides the pellet loop because that loop already means "this many
        // instances of this attack", which is the same thing multishot means.
        // Melee has no multishot mod in its pool, so the two can never compete.
        // …AND A TENNOKAI SWING LANDS ONCE — see `swing_instances`.
        if let Some(h) = &swing {
            let n = swing_instances(h.hits, tennokai_heavy && h.event_timing.is_none());
            if n > 1 {
                n_pellets = n_pellets.saturating_mul(n);
            }
        }
        let mut extra_reserve_spent = 0.0;
        if active.multishot_ammo_bonus > 0.0 && rolled > 1 {
            // `ammo_efficiency_applies == false` IS the charge-backed marker —
            // such a magazine is "outside the ammo economy entirely", so it has
            // no Capacity behind it and the surcharge comes out of the charge
            // pool itself. That is what shortens the Incarnon window.
            let charge_backed = !active.ammo_efficiency_applies;
            let mut afforded = 0u32;
            for _ in 0..rolled - 1 {
                let pool = if charge_backed {
                    if me.incarnon.in_base_form { &mut me.incarnon.base_magazine } else { &mut me.ammo.loaded }
                } else {
                    // From CAPACITY. With infinite reserves — which the Incarnon
                    // cycle's base phase always assumes — nothing can starve,
                    // which is correct rather than missing.
                    if me.params.infinite_reserve {
                        afforded += 1;
                        extra_reserve_spent += 1.0;
                        continue;
                    }
                    &mut me.ammo.reserve
                };
                if *pool < 1.0 - 1e-9 {
                    break;
                }
                *pool -= 1.0;
                afforded += 1;
                if !charge_backed {
                    extra_reserve_spent += 1.0;
                }
            }
            // A beam merges its multishot into ONE instance, so starvation
            // shows up as a smaller merge multiplier, not as fewer instances.
            if active.continuous {
                let base_ms = active.base_multishot.max(1.0);
                let live = (1 + afforded) as f64;
                beam_merge = base_ms + (live - base_ms) * (1.0 + active.multishot_ammo_bonus);
            } else {
                n_pellets = 1 + afforded;
                rounds.truncate(n_pellets);
            }
        }
        if active.spends_ammo_pool() {
            r.ammo_spent += spend_this_shot + extra_reserve_spent;
        }
        if let Some(rec_prof) = active.recoil_runtime {
            let spool_frac = active.sustained_fire_rate.map_or(0.0, |s| {
                super::after::spool_after_pause(active, &me.spool, me.ammo.refills, t) / s.display_span().2.max(1.0)
            });
            let support = if t < me.windows.support_until { -0.5 } else { 0.0 };
            let kick = rec_prof.shot_for(
                active.tenno.state.aiming,
                spool_frac,
                active.recoil_reduction
                    + support
                    + buff_total(active, crate::model::BuffGrant::Recoil, &mut me.buff_stacks, t),
            );
            r.recoil_pitch_deg += kick.pitch_deg;
            r.recoil_yaw_sum_deg += kick.yaw_deg;
            r.recoil_shots += 1;
        }
        // Fallback beam ramp when a continuous weapon opts out of per-target
        // attenuation; ordinary beams overwrite this per recipient in `flight`.
        let beam_ramp = if active.continuous {
            me.beam.tick(
                t,
                1.0 / live_rate.max(1e-9),
                active.beam_ramp_floor,
                active.beam_ramp.or_else(|| active.beam.and_then(|b| b.ramp)),
            )
        } else {
            1.0
        };
        // THE GAUGE'S OWN MARK, and it counts what the gauge counts —
        // `RunResult::weakpoint_hits`, not the reported headshot rate.
        let headshots_before = r.weakpoint_hits + r.headshots_on_others;
        let pellets_before = r.pellets;
        // THE HEADSHOT-DAMAGE BRACKETS as of this shot: the field's head ladder
        // below, and what a Tesla arc is worth on a neighbour's head.
        let (shot_hb, shot_hi) = {
            let streak = match me.params.headshot_streak {
                Some(s) if t < me.windows.streak => s.value,
                _ => 0.0,
            } + buff_total(active, crate::model::BuffGrant::HeadshotDamage, &mut me.buff_stacks, t);
            if active.headshot_bonus_multiplicative {
                (me.params.arcane.headshot_multiplier_bonus + streak, active.headshot_damage_bonus)
            } else {
                (
                    me.params.arcane.headshot_multiplier_bonus + streak + active.headshot_damage_bonus,
                    0.0,
                )
            }
        };
        let marked_head = crate::data::abilities::marked_headshot_at(&me.params.abilities_now(), t);
        let shot_head_landing = (1.0 + shot_hb) * (1.0 + shot_hi) * marked_head;
        // Field ticks due before this shot, with the buff state as of now.
        if me.fixed.uses_field_ctx
            || !entities.is_empty()
            || me.other.as_ref().is_some_and(|o| o.fixed.uses_field_ctx)
        {
            me.field_ctx = FieldCtx {
                attack: modular::Attack::Ordinary,
                direct_hit: false,
                weakpoint_direct: false,
                critical_head_direct: false,
                radial_head: false,
                radial_weakpoint: false,
                radial_non_head: false,
                flat_crit,
                crit_chance_relative_mods: crit_chance_relative - me.params.arcane.crit_chance_relative,
                crit_damage_relative_mods: buff_total(active, crate::model::BuffGrant::CritDamage, &mut me.buff_stacks, t),
                base_damage_add_mods: bd_reload_add
                    + bd_eximus_add
                    + active.compression_base_damage
                    + buff_total(active, crate::model::BuffGrant::BaseDamage, &mut me.buff_stacks, t)
                    + buff_total(active, crate::model::BuffGrant::FlatBaseDamage, &mut me.buff_stacks, t),
                // The same ladder the pellet loop builds below, on the aimed body's
                // own head — see the field's note on why it is computed twice
                // rather than shared.
                head_factor: me.fixed.head_part.map_or_else(|| active.head_value(1., 1.5),
                    |part| active.part_value_at(part, me.params, t, 0.)) * (1.0 + shot_hb) * (1.0 + shot_hi),
                head_landing: shot_head_landing,
                compounds_crit: false,
            };
        }
        settle_what_is_in_the_air(
            &mut turn!(me, active, &mut *d),
            rec,
            &mut t,
            &mut entities,
            &mut me.meter,
            &mut me.ammo,
            &mut bodies,
            &mut r,
            &mut me.strip_kills_seen,
        );
        me.arc.evolution.credit_combo(me.params, &mut me.melee, t);
        // …AND THE DAGGERS THE KILLS SINCE THE LAST SWING MADE, each at its own
        // kill's time — they fly on a clock of their own and never hold one up.
        make_daggers(
            me.seat, me.params, active, t, &mut r,
            &mut me.dagger_kill_mark, &mut me.bespoke.dagger_last_spawn_at, &bodies, &mut entities,
        );
        make_toxin_bursts(me.seat, me.params, active, t, &mut *d, &mut bodies, &mut entities);
        process_entities(&mut entities, t, &mut turn!(me, active, &mut *d), &mut r, rec, &mut bodies);
        tick_interactive_orbs(
            t,
            me.seat,
            &mut me.bespoke,
            &mut me.windows,
            &me.field_ctx,
            &mut me.bar,
            &mut me.enervate,
            &mut me.gal,
            &mut me.arc,
            me.params,
            active,
            &mut r,
            rec,
            &mut *d,
            &mut bodies,
        );
        let mut passthrough_crit_damage_multiplier = 1.0;
        if active.bespoke.as_deref().is_some_and(|b| b.mutalist_passthrough) {
            apply_mutalist_passthrough(
                t,
                n_pellets,
                &mut me.bespoke,
                &mut direct_pre_snap,
                &mut qvec,
                &mut modded_base,
                &mut flat_crit,
                &mut passthrough_crit_damage_multiplier,
            );
        }
        let drag = active.simulor_parts.as_ref()
            .filter(|_| me.params.scene_3d.is_none() || active.spontaneous_singularity.is_none())
            .map(|p| (p.spec.initial_speed_mps, p.spec.drag_per_second))
            .or_else(|| active.mutalist_parts.as_ref().map(|p| (p.spec.initial_speed_mps, p.spec.drag_per_second)));
        let (orb_pos, drag_flight_t) = if let Some((speed, drag)) = drag {
            let (pos, dt) = drag_stop_position(me.params, active, speed, drag, &bodies, &mut d.aim, (0, n_pellets), t, rec);
            (pos, Some(dt))
        } else {
            (interactive_orbs::OrbCentre::Planar(me.params.aim_point()), None)
        };
        me.bespoke.paired_swap_pending = false;
        if active.reload_grenade.as_ref().is_some_and(|g| g.crit_per_kill.is_some()) {
            me.gal.mutation.on_fire();
        }
        r.shots += 1;
        r.body_shots += bodies.len() as u32;

        // A SHOT THAT DEPLOYS RATHER THAN ARRIVES. An orb attack settles no
        // collision and no explosion here: everything it deals is delivered
        // later, by the orb, from wherever the orb is at the time. So the
        // pellet loop is skipped whole.
        //
        // ONE ORB, whatever multishot says. On this weapon multishot buys CHAIN
        // TARGETS instead (*"Number of chains is affected by Multishot"*), and
        // that is already inside `ResolvedOrb::chain_bodies` — so the count is
        // spent where the game spends it rather than on a second projectile.
        // A METER MOVES THE THROW OFF THE TRIGGER. With one, the shot loop fires
        // the weapon's ordinary attack and the orb goes out when the clock says
        // so — which is the whole weapon: you shoot, and every so often you
        // throw. Without one, the trigger deploys, which is what the form's own
        // `transformed` mode shows.
        if let Some(o) = active.orb.filter(|_| active.meter.is_none()) {
            throw_orb(o, me.seat, me.params, t, &mut entities);
        }

        // WHAT THE PULL DECIDED, owned by the hit it becomes (`fight::flight`).
        let combo_spent_at_release = active.spends_combo && !tennokai
            && swing.as_ref().is_some_and(|h| h.event_timing.is_some_and(|e| e.starts_input));
        if combo_spent_at_release {
            me.melee.combo_points = combo_now * me.melee.heavy_efficiency(active, t);
            me.melee.combo_spent_t = t;
        }
        let spread = active.spread.map(|spread| {
            let Some(scaling) = active.spread_scaling else { return spread; };
            if spread != scaling.resolved(0.0) {
                return spread;
            }
            let live = if active.live_accuracy {
                buff_total(active, crate::model::BuffGrant::Accuracy, &mut me.buff_stacks, t)
            } else {
                0.0
            };
            let resolved = if live == 0.0 { spread } else { scaling.resolved(live) };
            let mut resolved = match (n_pellets > 0, me.params.scene_3d.as_ref(), scaling.runtime.timing) {
                (true, Some(scene), Some(timing)) => me.spread_state.emit(
                    active as *const FightParams, scaling, resolved, timing, live, t, scene.input().frame_seconds,
                ),
                _ => resolved,
            };
            if let Some((id, degrees)) = scaling.runtime.stacked_spread {
                let extra = super::accuracy::stack_degrees(
                    &active.stacking_buffs, &mut me.buff_stacks, id, degrees, t,
                );
                resolved.min_deg += extra;
                resolved.max_deg += extra;
            }
            if me.params.scene_3d.is_none() {
                if let Some(scale) = scaling.runtime.charge_attenuation {
                    resolved.min_deg *= f64::from(scale);
                }
            }
            resolved
        });
        let buckshot = active.form == crate::model::FormKind::AltFire
            && me.bespoke.buckshot_ready
            && active.bespoke.as_ref().is_some_and(|b| b.buckshot_exchange.is_some());
        let spread = spread.map(|mut s| {
            if buckshot {
                s.min_deg *= 0.5;
                s.max_deg *= 0.5;
            }
            s
        });
        let live_ps_bonus = buff_total(
            active,
            crate::model::BuffGrant::ProjectileSpeed,
            &mut me.buff_stacks,
            t,
        );
        let ps_ratio = if live_ps_bonus != 0.0 {
            let static_ps = active.base_projectile_speed_scale.max(1e-9);
            ((static_ps + live_ps_bonus).max(0.0) / static_ps).max(1e-9)
        } else {
            1.0
        };
        let falloff_scale = (if buckshot {
            me.bespoke.buckshot_ready = false;
            1. + active.bespoke.as_ref().unwrap().buckshot_exchange.unwrap().0
        } else {
            1.
        }) * ps_ratio;
        if let Some(fraction) = magazine_damage {
            qvec = qvec.scale(fraction);
            direct_pre_snap = direct_pre_snap.scale(fraction);
            modded_base *= fraction;
        }
        let chamber = active.bespoke.as_ref().and_then(|b| b.reload_chamber);
        let (base_flight_speed, chamber_pierce) = match chamber {
            Some((speed, _)) if me.bespoke.speed_chamber => (1.0 + speed, 0.0),
            Some((_, pierce)) => (1.0, pierce),
            None => (1.0, 0.0),
        };
        let flight_speed_multiplier = base_flight_speed * ps_ratio;
        let mut landing = Landing {
            marked_body: None,
            shot_seq: r.shots,
            magazine: me.ammo.refills,
            sampled_sweep: None,
            falloff_scale,
            spread,
            radial_only: false,
            pellet_aims: Vec::new(),
            t,
            base_form: me.incarnon.in_base_form,
            special_heavy: heavy_pre.is_some() && me.melee.input.as_ref().is_some_and(|i| i.converted),
            profile: event_profile,
            combo_spent_at_release,
            shot: rec.shot(),
            flash,
            qvec,
            direct_pre_snap,
            modded_base,
            co_base,
            combo_now,
            combo_multiplier,
            swing,
            throw_factor,
            swing_mult: swing_mult * magazine_damage.unwrap_or(1.0),
            swing_forced_types,
            swing_forced_independent,
            tennokai,
            tennokai_heavy,
            tennokai_chained,
            tennokai_kill_mark,
            detonates,
            recalls,
            melee_struck,
            flight_speed_multiplier,
            pierce_live_m: chamber_pierce + buff_total(active, crate::model::BuffGrant::PunchThrough, &mut me.buff_stacks, t),
            frenzy_down,
            piled_element_count,
            crit_chance_relative,
            flat_crit,
            cc_mult,
            sc_mult,
            sc_arc_shot,
            weakpoint_cd,
            weakpoint_sc,
            power_shot_crit_damage: power_shot_crit_bonus,
            bd_reload_add,
            bd_eximus_add,
            dt_mult,
            ms_damage,
            live_rate,
            beam_ramp,
            next_shot_bonus: if me.weakpoint_next_shot_armed {
                me.params.arcane.weakpoint_next_shot_damage
            } else {
                0.0
            },
            n_pellets,
            beam_merge,
            blob_stacks, link_cap,
            rounds,
            shot_head_landing,
            pellets_before,
            headshots_before,
            burst_completed: None,
            burst_starts: (me.ammo.rounds_this_mag.max(1) - 1)
                .is_multiple_of(active.burst.map_or(1, |b| b.count.max(1))),
            fired_form: active.form,
            pellet_spool_sc_scale,
            passthrough_crit_damage_multiplier,
            spend_this_shot,
            orb_pos,
        };
        let single_shot = !me.incarnon.in_base_form
            && me.params.cycle.as_ref().is_some_and(|c| c.ends == Ends::SingleShot);
        if me.params.scene_3d.is_none() { lay_cold_trail(me.seat, active, t, &mut entities); }
        if soul_volley > 0 {
            if let Some((ss, proj)) = parent_active
                .bespoke
                .as_deref()
                .and_then(|b| b.soul_swarm.as_ref())
                .and_then(|ss| parent_active.melee_profiles.get(&ss.profile).map(|p| (ss, p)))
            {
                let proj_mb = proj.dot_modified_base.unwrap_or_else(|| proj.damage.total());
                let proj_qvec = proj.damage.quantized_against(proj_mb);
                let proj_spatial = me.params.scene_3d.is_some() && !proj.uses_melee_volume();
                for si_idx in 0..soul_volley {
                    let mut sl = Landing {
                        profile: Some(ss.profile.clone()),
                        qvec: proj_qvec,
                        direct_pre_snap: proj.damage,
                        modded_base: proj_mb,
                        co_base: proj.co_base,
                        swing: None,
                        swing_mult: 1.0,
                        swing_forced_types: Vec::new(),
                        swing_forced_independent: Vec::new(),
                        melee_struck: Vec::new(),
                        n_pellets: 1,
                        rounds: super::resolve::Rounds::single(1, 1.0),
                        burst_completed: Some(true),
                        burst_starts: true,
                        ..landing.clone()
                    };
                    let stagger = 0.04 * f64::from(si_idx);
                    if proj_spatial {
                        sl.t = t + stagger;
                        spatial::launch(sl, proj, me, &mut r, &bodies, rec, &mut entities);
                    } else {
                        sl.t = t + stagger + proj.flight_seconds(me.params.gap()).max(1e-4);
                        me.in_flight.push_back(sl);
                    }
                }
            }
        }
        // Contact follows charge and the animation event, then projectile
        // travel where present. The next input has its own completion clock.
        let spatial = drag_flight_t.is_none() && me.params.scene_3d.is_some() && !active.uses_melee_volume();
        if spatial && active.attractor_seconds.is_some() {
            entities.retain(|e| !matches!(e, Entity::Attractor(f) if f.owner == me.seat));
        }
        let mut sampled_flight = None;
        let sampled_delay = match (&me.params.scene_3d, active.melee_sweep, &landing.swing) {
            (Some(scene), Some(profile), Some(hit)) if hit.event_timing.is_some_and(|e| e.stationary_clock.is_some()) => {
                let scene = super::displacement::posed_reusing(
                    scene.clone(),
                    &bodies,
                    t,
                    &mut me.bespoke.moved_scene,
                    &mut me.aimed_scene_cache,
                );
                let timing = hit.event_timing.unwrap();
                let (at, duration) = timing.stationary_clock.unwrap();
                let rate = live_rate.max(1e-9);
                let start = t - at / rate;
                let eligible = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect::<Vec<_>>();
                let poses = bodies.iter().map(|b| super::displacement::active_pose(b, t)).collect::<Vec<_>>();
                let loc = me.melee.locomotion_3d.get_or_insert_with(|| scene.init_melee_locomotion());
                let outcome = scene.sweep_melee_event_with_poses(profile, timing.sweep_3d, false,
                    active.range_m + if tennokai { active.tennokai.range_m } else { 0. }, hit.all_around,
                    &eligible, Some(&poses), Some((start, duration / rate)), true, loc);
                let delay = outcome.hits.first().map_or(0., |h| {
                    (f64::from(h.time_norm) * duration / rate + start - t).max(0.)
                });
                if outcome.hits.len() > 1 {
                    let mut flight = outcome.flight;
                    for impact in &mut flight.impacts {
                        impact.seconds = (impact.seconds * duration / rate + start - t).max(0.);
                    }
                    sampled_flight = Some(flight);
                } else {
                    landing.sampled_sweep = Some(Box::new(outcome));
                }
                delay
            }
            _ => 0.,
        };
        let arrival_delay = if spatial {
            0.0
        } else if let Some(dt) = drag_flight_t {
            dt
        } else {
            active.scaled_flight_seconds(me.params.gap(), 1. / 60., flight_speed_multiplier)
                + sampled_delay + swing_contact_delay(active, landing.swing.as_ref(), live_rate, tennokai, tennokai_heavy)
        };
        let volley = active.bespoke.as_ref().and_then(|b| b.marked_volley);
        if volley.is_some() || spatial || sampled_flight.is_some() || arrival_delay > 0.0 {
            let mut volley_delay = 0.;
            let swing = landing.swing.clone();
            if let Some(flight) = sampled_flight {
                let burst = me.ammo.rounds_this_mag.is_multiple_of(active.burst.map_or(1, |b| b.count.max(1)));
                let bonus = active.bespoke.as_deref().and_then(|b| b.vendetta)
                    .filter(|_| me.bespoke.vendetta_attacks_left > 0).map_or(0., |v| v.follow_through_bonus);
                let ft = (active.follow_through.unwrap_or(1.) + bonus).clamp(0., 1.);
                spatial::enqueue_sweep(&mut me.in_flight, landing, flight, &bodies, ft, burst, rec);
            } else if let Some((speed, drag)) = drag.filter(|_| n_pellets > 1) {
                for index in 0..n_pellets {
                    let (at, dt) = if index == 0 { (orb_pos, arrival_delay) } else {
                        drag_stop_position(me.params, active, speed, drag, &bodies, &mut me.d.aim, (index, n_pellets), t, rec)
                    };
                    me.in_flight.push_back(Landing {
                        t: t + dt, n_pellets: 1, orb_pos: at, burst_completed: Some(index + 1 == n_pellets),
                        ..landing.clone()
                    });
                }
            } else if let Some(rule) = volley {
                // Client MaxTargets, LockOnAngle and MaxLockDistance select marks.
                // The ordinary burst clock supplies the rounds per mark.
                let eligible: Vec<_> = bodies.iter().map(|b| !b.fallen && b.state.phase == Phase::Physical && b.state.health > 0.).collect();
                let targets: Vec<_> = if !landing.burst_starts {
                    me.bespoke.marks.iter().filter_map(|&(i, gen_id)|
                        (eligible[i] && bodies[i].state.generation == gen_id).then_some(i)).collect()
                } else if let Some(scene) = &me.params.scene_3d {
                    let (scene, rebuilt) = displacement::posed_aimed(
                        scene.clone(), &bodies, t, Some(me.aimed_body),
                        &mut me.bespoke.moved_scene, &mut me.aimed_scene_cache,
                    );
                    if rebuilt { me.ray_screen = None; }
                    let path = scene.launch_flight(false, 0., 0., &eligible, None);
                    let line = path.aim_target.minus(path.camera).normalized().unwrap_or(path.direction);
                    scene.beam_acquire(path.muzzle, path.camera, line, rule.cone_deg, rule.range_m, &eligible)
                        .into_iter().map(|h| h.body).collect()
                } else {
                    crate::rules::chain::acquired(&body_at, me.params.player_at, me.params.aim_point(), rule.cone_deg, rule.range_m)
                        .into_iter().map(|i| i as usize).filter(|&i| eligible[i]).collect()
                };
                let burst = active.burst.map_or(1, |b| b.count.max(1));
                let complete = me.ammo.rounds_this_mag.is_multiple_of(burst);
                if landing.burst_starts { me.bespoke.marks.clear(); }
                // LotusLockOnBurstStateBehavior: negative fire rate never stretches BurstDelay.
                let interval = rule.interval_seconds / (live_rate / active.unmodded_fire_rate.max(1e-9)).max(1.);
                for (index, body) in targets.into_iter().take(rule.targets).enumerate() {
                    if index > 0 && active.ammo_cost > 0. {
                        if me.ammo.loaded + 1e-9 < spend_this_shot { break; }
                        me.ammo.loaded -= spend_this_shot;
                        if active.spends_ammo_pool() { r.ammo_spent += spend_this_shot; }
                    }
                    if landing.burst_starts { me.bespoke.marks.push((body, bodies[body].state.generation)); }
                    volley_delay = index as f64 * interval;
                    let mut shot = Landing {
                        t: t + volley_delay, marked_body: Some((body, bodies[body].state.generation)), spread: None,
                        burst_completed: Some(complete),
                        ..landing.clone()
                    };
                    if spatial {
                        spatial::launch(shot, active, me, &mut r, &bodies, rec, &mut entities);
                    } else {
                        let gap = crate::rules::space::gap(me.params.player_at, body_at[body]);
                        shot.t += active.flight_seconds(gap) / flight_speed_multiplier;
                        me.in_flight.push_back(shot);
                    }
                }
            } else if spatial {
                spatial::launch(landing, active, me, &mut r, &bodies, rec, &mut entities);
            } else {
                let burst_done = active
                    .burst
                    .is_some_and(|b| b.count >= 2 && me.ammo.rounds_this_mag.is_multiple_of(b.count));
                me.in_flight.push_back(Landing {
                    t: t + arrival_delay,
                    burst_completed: Some(burst_done),
                    ..landing
                });
            }
            if single_shot {
                me.incarnon.in_base_form = true;
                me.incarnon.base_magazine = me.ammo.loaded;
            }
            if firing_power_shot {
                me.incarnon.power_shot_hit_mark = r.hits;
            } else if active.continuous && me.beam.progress >= 1.0 - 1e-9 {
                if let Some(ps) = active.melee_profiles.get("power_shot") {
                    if can_fire(me.ammo.loaded, ps.ammo_cost) {
                        me.beam = BeamRamp::default();
                        me.incarnon.power_shot_armed = true;
                    }
                }
            }
            if deploying_disc {
                me.melee.combo_points = combo_now * me.melee.heavy_efficiency(parent_active, t);
                me.melee.combo_spent_t = t;
                t += (0.666667 - 0.103825385246) / live_rate.max(1e-9);
            } else {
                next_shot_due(
                    me.params, active, &mut t, swing, initial_now, tennokai, tennokai_heavy, &mut r,
                    &mut me.bar, &mut me.buff_stacks, &me.ammo, &me.incarnon, &mut me.melee,
                    &mut me.spool, &me.windows, &mut me.arc, me.rs_armed, &mut me.last_shot_t, &mut me.bespoke,
                );
            }
            if let Some(rule) = volley {
                if me.ammo.rounds_this_mag.is_multiple_of(active.burst.map_or(1, |b| b.count.max(1))) {
                    t = t.max(shot_start_t + rule.relock_seconds);
                }
            }
            t += volley_delay;
        } else {
            t = land_the_shot(
                &landing,
                None,
                me,
                &mut Ground {
                    r: &mut r,
                    rec,
                    rng,
                    bodies: &mut bodies,
                    entities: &mut entities,
                    body_at: &body_at,
                    bounce_bodies: &bounce_bodies,
                    area_procs: &mut area_procs,
                },
            );
            if single_shot {
                me.incarnon.in_base_form = true;
                me.incarnon.base_magazine = me.ammo.loaded;
            }
            if firing_power_shot {
                me.incarnon.power_shot_hit_mark = r.hits;
            } else if active.continuous && me.beam.progress >= 1.0 - 1e-9 {
                if let Some(ps) = active.melee_profiles.get("power_shot") {
                    if can_fire(me.ammo.loaded, ps.ammo_cost) {
                        me.beam = BeamRamp::default();
                        me.incarnon.power_shot_armed = true;
                    }
                }
            }
            if deploying_disc {
                me.melee.combo_points = combo_now * me.melee.heavy_efficiency(parent_active, t);
                me.melee.combo_spent_t = t;
                t += (0.666667 - 0.103825385246) / live_rate.max(1e-9);
            } else {
                next_shot_due(
                    me.params, active, &mut t, landing.swing, initial_now, tennokai, tennokai_heavy, &mut r,
                    &mut me.bar, &mut me.buff_stacks, &me.ammo, &me.incarnon, &mut me.melee,
                    &mut me.spool, &me.windows, &mut me.arc, me.rs_armed, &mut me.last_shot_t, &mut me.bespoke,
                );
            }
        }
        // AN ABILITY CAST THE FRAME MADE ON THIS TURN earns what a cast earns,
        // paid when the turn ends: the piles it feeds have no clock to run.
        if let Some(n) = me.spool.frame.as_mut().map(crate::data::casting::FrameRuntime::take_casts) {
            for _ in 0..n {
                bump_on_trigger(active, &mut me.buff_stacks, crate::model::BuffTrigger::AbilityCast, t, &mut me.d.spine);
            }
        }
        if let Some(ev) = me.spool.frame.as_mut().map(crate::data::casting::FrameRuntime::take_operator_events) {
            apply_operator_events(ev, &mut bodies, me.params.aim_point(), &mut me.bespoke);
        }
        if me.params.retarget_delay_seconds > 0.0
            && bodies[shot_aimed_idx].state.generation != me.bespoke.shot_aimed_generation
        {
            t = t.max(shot_start_t + me.params.retarget_delay_seconds);
        }
        if active.bespoke.as_ref().is_some_and(|b| b.returning_projectile) {
            let refire_interval = (t - shot_start_t).max(0.0);
            if !spatial {
                let ret_t = shot_start_t + 2.0 * arrival_delay;
                me.bespoke.returning_ready_at = me.bespoke.returning_ready_at.max(ret_t);
                t = t.max(me.bespoke.returning_ready_at + refire_interval);
            } else {
                me.bespoke.returning_refire_interval = refire_interval;
                if me.bespoke.returning_in_flight > 0 {
                    t = f64::INFINITY;
                } else {
                    t = t.max(me.bespoke.returning_ready_at + refire_interval);
                }
            }
        } else if active.bespoke.as_ref().is_some_and(|b| b.remote_airburst) {
            t = t.max(me.bespoke.returning_ready_at);
        }
        // WHERE THIS SEAT IS DUE NEXT. `next_shot_due` advanced `t` by this
        // weapon's cadence, which is this seat's clock and nobody else's.
        me.next_t = t;
        // …and again once the shot has refreshed it, for the ticks the
        // fight settles after its last shot.
        me.windows.sync_frenzy(&me.bar);
    }

    // The final drain can advance global counters outside any credited turn.
    // For an untraced solo fight, completed turn deltas sum to this snapshot.
    if let Some(before) = solo_counters_before {
        r.per_seat[Seat::WIELDER.0].add(SeatCounters::of(&r).since(before));
    } else if let Some((seat, before)) = counter_turn {
        r.per_seat[seat].add(SeatCounters::of(&r).since(before));
    }

    // THE METER'S LAST FILLS, after the trigger stops. A weapon that is out of
    // ammo still recharges, and an orb earned at t = 179 is an orb the fight
    // gets — so the clock is run out to the end and every throw it buys is
    // thrown, before the orbs are drained below.
    // EVERY SEAT'S METER, not one seat's. A combatant that carries a tome
    // earns its last orbs whoever else is in the fight.
    for me in seats.iter_mut() {
    let d = &mut me.d;
    let _ = &d;
    if let (Some(m), Some(o)) = (me.fixed.field_active.meter, me.fixed.field_active.orb) {
        me.meter.seconds += params.duration_seconds - me.meter.clocked;
        while me.meter.seconds >= m.seconds_to_fill {
            me.meter.seconds -= m.seconds_to_fill;
            // AT THE INSTANT IT FILLED, not at the end: the orb has a six
            // second fuse and the difference is whether its strikes land inside
            // the engagement at all.
            let at = params.duration_seconds - me.meter.seconds;
            // WHAT IS ALREADY IN THE AIR GETS TO LIVE UNTIL IT IS REPLACED.
            // Only one orb exists at a time, so throwing them all and walking
            // the list afterwards would leave the LAST one and silently drop
            // every other — which is what happened the day the replace rule
            // landed. Settling up to the throw is the same order
            // the shot loop settles them in.
            let active = me.fixed.field_active;
            process_entities(&mut entities, at, &mut turn!(me, active, &mut *d), &mut r, rec, &mut bodies);
            throw_orb(o, me.seat, params, at, &mut entities);
        }
    }
    }

    // EACH OWNER SETTLES ITS OWN, up to the end of the engagement: an entity
    // carries the seat that left it and reads that SHOOTER's live windows, so
    // draining the whole list under one seat's cards would pay a second seat's
    // leavings out of the wielder's build. What would act after the end never
    // does — a pile whose fuse outlasts it, a volley thrown too late — and the
    // clouds still burning tick with the buff snapshot of the last shot.
    let end = params.duration_seconds;
    for me in seats.iter_mut() {
        let active = me.current_form();
        // A MAGAZINE THROWN BY A RELOAD NO SHOT FOLLOWED — the engagement ended
        // inside it.
        enqueue_reload_effects(&mut me.ammo, me.seat, &mut entities);
        // THE KILLS SINCE THE LAST SWING still make their daggers, and one made
        // in time lands inside the engagement.
        make_daggers(
            me.seat, me.params, active, end, &mut r,
            &mut me.dagger_kill_mark, &mut me.bespoke.dagger_last_spawn_at, &bodies, &mut entities,
        );
        make_toxin_bursts(me.seat, me.params, active, end, &mut me.d, &mut bodies, &mut entities);
    }
    // A final reload or dagger can add an entity after the last turn.
    // Re-evaluate the earliest outstanding deadline after every delivery.
    while let Some((si, at)) = entities.iter().filter_map(|e| e.due().map(|t| (e.owner().0, t)))
        .filter(|&(_, t)| t < end)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
    {
        timeline::advance_status(&mut seats, &mut bodies, &mut area_procs, at, &mut r, rec);
        let me = &mut seats[si];
        let active = me.current_form();
        process_entities(&mut entities, at.next_up(), &mut turn!(me, active, &mut me.d), &mut r, rec, &mut bodies);
    }
    for me in seats.iter_mut() {
        let active = me.current_form();
        tick_interactive_orbs(
            end,
            me.seat,
            &mut me.bespoke,
            &mut me.windows,
            &me.field_ctx,
            &mut me.bar,
            &mut me.enervate,
            &mut me.gal,
            &mut me.arc,
            me.params,
            active,
            &mut r,
            rec,
            &mut me.d,
            &mut bodies,
        );
        advance_mod_set_timers(
            end,
            me.seat,
            &mut me.bespoke,
            me.params,
            active,
            &mut r,
            rec,
            &mut bodies,
        );
    }
    timeline::advance_status(&mut seats, &mut bodies, &mut area_procs, end, &mut r, rec);

    // THE REPLAY COVERS THE WHOLE FIGHT, INCLUDING THE PART WITH NO SHOOTING
    // IN IT. The firing loop `break`s the moment a finite reserve runs dry,
    // and the sampler must NOT go with it: a 180-second engagement that runs
    // out of ammo at 58.5 would be drawn as a 58.5-second one, and every rate
    // the replay derives would divide by that shorter clock — 378 KPM beside
    // its own `852.83 kill score in 180s`, which is 284.
    //
    // Not only the divisor: the two `process_*` calls above settle the
    // burning clouds and the remaining DoTs to the end, so KILLS land after the
    // last shot too.
    //
    // THE TAIL IS FLAT, a real limitation rather than a rounding one: the drain
    // runs to the end in one step, so every frame after it carries the settled
    // state and the DoT decline is drawn as a single step where the firing
    // stopped. Sampling INSIDE the drain would mean stepping both `process_*`
    // calls a frame at a time, which reorders how status settles — a
    // golden-value change rather than a rendering one.
    sample_frames_up_to(
        params.duration_seconds, params, &mut trace, &mut next_frame, frame_seconds,
        &mut seats, &r, &bodies,
    );

    for me in &mut *seats {
        if let Some(state) = &mut me.arc.wielder {
            state.expire(params.duration_seconds);
            state.settle_regen(&mut r.incoming);
        }
    }

    // Partial credit: the fraction of each living target's TOTAL bar already
    // depleted (overguard + shield + health + spectral share). Targets in
    // `Phase::Respawning` already credited their kill in `r.kills`.
    let mut partial = 0.0;
    for (bi, body) in bodies.iter().enumerate() {
        if matches!(body.state.phase, Phase::Respawning { .. }) {
            continue;
        }
        let Some(spec) = params.body(bi) else { continue };
        let st = &body.state;
        let spectral_health = match spec.params.spectral {
            Some(sp) => st.max_health * sp.health_share,
            None => 0.0,
        };
        let pool = st.max_overguard + st.max_shield + st.max_health + spectral_health;
        let remaining = if st.health <= 0.0 {
            0.0
        } else {
            st.overguard + st.shield_at(spec.params, params.duration_seconds) + st.health
        };
        if pool > 0.0 {
            partial += (1.0 - remaining / pool).clamp(0.0, 1.0);
        }
    }
    r.kill_progress = r.kills as f64 + partial;

    r
}

#[wfsim_gas_macro::metered]
#[allow(clippy::too_many_arguments)]
fn advance_mod_set_timers(
    until: f64,
    seat: Seat,
    bespoke: &mut BespokeState,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    if params.mecha_set.is_none() && params.tek_set.is_none() && params.strain_set.is_none() {
        return;
    }
    if let Some(m) = params.mecha_set {
        while until >= bespoke.mecha_next_mark_at && bespoke.mecha_next_mark_at < params.duration_seconds {
            let mark_at = bespoke.mecha_next_mark_at;
            bespoke.mecha_next_mark_at = mark_at + m.cooldown_seconds;
            for (bi, body) in bodies.iter_mut().enumerate() {
                if !body.fallen
                    && body.state.phase == Phase::Physical
                    && params.player_distance_m(bi, body.state.at) <= m.mark_range_m
                {
                    body.debuffs.mecha_marked_until = mark_at + m.duration_seconds;
                    break;
                }
            }
        }
    }
    if let Some(tek) = params.tek_set {
        loop {
            let open_due = bespoke.tek_next_zone_at <= until
                && bespoke.tek_next_zone_at < params.duration_seconds;
            let tick_due = bespoke.tek_next_tick_at <= until
                && bespoke.tek_next_tick_at <= params.duration_seconds;
            if !open_due && !tick_due {
                break;
            }
            if open_due && (!tick_due || bespoke.tek_next_zone_at <= bespoke.tek_next_tick_at) {
                let open_at = bespoke.tek_next_zone_at;
                bespoke.tek_zone_until = open_at + tek.duration_seconds;
                bespoke.tek_next_tick_at = open_at + 1.0;
                bespoke.tek_next_zone_at = open_at + tek.cooldown_seconds;
            } else {
                let tick_at = bespoke.tek_next_tick_at;
                if tick_at <= bespoke.tek_zone_until + 1e-9 {
                    let raw = tek.dps * params.roar_factor_at(tick_at);
                    for (bi, body) in bodies.iter_mut().enumerate() {
                        if body.fallen || body.state.phase != Phase::Physical {
                            continue;
                        }
                        let Some(spec) = params.body(bi) else { continue };
                        if params.player_distance_m(bi, body.state.at) > tek.radius_m {
                            continue;
                        }
                        let mit = body.debuffs.mitigation(
                            tick_at,
                            params.status_duration_multiplier,
                            params.armor_strip_per_puncture,
                            params.squad.enemy_armor_multiplier,
                        );
                        let mut breakdown = watching(rec);
                        let settled = body.state.apply(
                            raw,
                            TypeShares::single(DamageType::Slash),
                            false,
                            tick_at,
                            spec.params,
                            false,
                            &mit,
                            WeaponDamageRules { owner: seat, strip_armor: 0.0, ..params.weapon_damage_rules() },
                            breakdown.as_mut(),
                        );
                        r.sources.direct += settled.effective;
                        r.sources.direct_by_type[DamageType::Slash as usize] += settled.effective;
                        ledger::settle(
                            r,
                            rec,
                            tick_at,
                            seat,
                            bi,
                            || DamageType::Slash,
                            PopKind::Direct,
                            breakdown.as_ref(),
                            settled,
                            Some(&body.debuffs),
                            ledger::Clock::Dot,
                            || Instance {
                                origin: crate::record::Origin::Splash,
                                base: tek.dps,
                                ..Instance::default()
                            },
                        );
                        if settled.killed {
                            body.fallen = true;
                            let in_reach = params.drop_is_in_reach(body.state.at);
                            r.note_kills(1, tick_at, in_reach);
                            body.debuffs.on_death(tick_at, seat, None, spec.params);
                        }
                    }
                    bespoke.tek_next_tick_at = tick_at + 1.0;
                } else {
                    bespoke.tek_next_tick_at = f64::INFINITY;
                }
            }
        }
    }
    if let Some(st) = params.strain_set.filter(|s| s.eruption_health_ratio > 0.0 && s.eruption_radius_m > 0.0) {
        if !bespoke.strain_next_eruption_at.is_finite() {
            bespoke.strain_next_eruption_at = st.pop_cycle_seconds + st.maggot_duration_seconds;
        }
        while until >= bespoke.strain_next_eruption_at
            && bespoke.strain_next_eruption_at <= params.duration_seconds
        {
            let pop_at = bespoke.strain_next_eruption_at;
            bespoke.strain_next_eruption_at = pop_at + st.pop_cycle_seconds;
            let roar = params.roar_factor_at(pop_at);
            let origin = bodies.first().map_or(params.target_at, |b| b.state.at);
            let corr_dur = super::debuffs::proc_duration(
                CORROSION_DURATION,
                active.status_duration_multiplier,
            );
            for _ in 0..st.max_cysts {
                for (bi, body) in bodies.iter_mut().enumerate() {
                    if body.fallen || body.state.phase != Phase::Physical {
                        continue;
                    }
                    let Some(spec) = params.body(bi) else { continue };
                    if body.state.at.distance(origin) > st.eruption_radius_m {
                        continue;
                    }
                    let raw = body.state.health * st.eruption_health_ratio * roar;
                    if raw <= 0.0 {
                        continue;
                    }
                    let mit = body.debuffs.mitigation(
                        pop_at,
                        params.status_duration_multiplier,
                        params.armor_strip_per_puncture,
                        params.squad.enemy_armor_multiplier,
                    );
                    let mut breakdown = watching(rec);
                    let settled = body.state.apply(
                        raw,
                        TypeShares::single(DamageType::Corrosive),
                        false,
                        pop_at,
                        spec.params,
                        false,
                        &mit,
                        WeaponDamageRules { owner: seat, strip_armor: 0.0, ..params.weapon_damage_rules() },
                        breakdown.as_mut(),
                    );
                    r.sources.direct += settled.effective;
                    r.sources.direct_by_type[DamageType::Corrosive as usize] += settled.effective;
                    ledger::settle(
                        r,
                        rec,
                        pop_at,
                        seat,
                        bi,
                        || DamageType::Corrosive,
                        PopKind::Direct,
                        breakdown.as_ref(),
                        settled,
                        Some(&body.debuffs),
                        ledger::Clock::Dot,
                        || Instance {
                            origin: crate::record::Origin::Splash,
                            base: raw,
                            ..Instance::default()
                        },
                    );
                    if settled.killed {
                        body.fallen = true;
                        let in_reach = params.drop_is_in_reach(body.state.at);
                        r.note_kills(1, pop_at, in_reach);
                        body.debuffs.on_death(pop_at, seat, None, spec.params);
                    } else if !spec.params.status_immunities.contains(&DamageType::Corrosive) {
                        let cap = params.corrosion_cap(spec.params.stack_caps.map(|c| c.general));
                        body.debuffs.push_proc_stack(
                            super::debuffs::ProcStackKind::Corrosion,
                            pop_at + corr_dur,
                            cap,
                            pop_at,
                        );
                    }
                }
            }
        }
    }
}

#[wfsim_gas_macro::metered]
fn apply_stormpath_slide(
    sp: crate::model::StormpathSpec,
    params: &FightParams,
    active: &FightParams,
    melee: &MeleeState,
    bespoke: &mut BespokeState,
    bodies: &mut [Body],
    t: f64,
) {
    let origin = melee.locomotion_3d.as_ref().map_or(params.player_at, |loc| {
        crate::rules::space::Vec2::new(loc.pos.0[0], loc.pos.0[2])
    });
    let origin_3d = melee.locomotion_3d.as_ref().map_or_else(
        || {
            params.scene_3d.as_ref().map_or(
                crate::rules::geometry::Vec3([origin.x, 0.0, origin.y]),
                |s| s.player_origin(),
            )
        },
        |loc| loc.pos,
    );
    if bespoke.stormpath_stage == 1 && t <= bespoke.stormpath_until {
        for (bi, body) in bodies.iter_mut().enumerate() {
            if body.state.health <= 0.0 || body.state.phase != Phase::Physical {
                continue;
            }
            let Some(spec) = params.body(bi) else { continue };
            let in_r = params.scene_3d.as_ref().map_or_else(
                || crate::rules::space::caught_by_blast(origin.distance(super::displacement::live_floor_at(body, spec.at, t)), sp.radius_m),
                |scene| crate::rules::space::within(super::displacement::radial_distance(body, scene, bi, origin_3d, t), sp.radius_m),
            );
            if !in_r {
                continue;
            }
            let og_blocks = params.scene_3d.is_some() && body.state.overguard > 0.0;
            if !og_blocks && params.scene_3d.as_ref().is_none_or(|s| s.can_apply_lifted(bi)) {
                let dur = super::debuffs::proc_duration(LIFTED_SECONDS, active.status_duration_multiplier);
                body.debuffs.apply_lifted(t, dur, false);
                if let Some(scene) = params.scene_3d.as_deref() {
                    super::displacement::flinch_from(body, scene, bi, origin_3d, 2.5, 0.5, t);
                }
            }
        }
        bespoke.stormpath_stage = 2;
        bespoke.stormpath_until = t + sp.cooldown_seconds;
    } else if bespoke.stormpath_stage == 0
        || (bespoke.stormpath_stage == 2 && t >= bespoke.stormpath_until)
        || (bespoke.stormpath_stage == 1 && t > bespoke.stormpath_until)
    {
        let mut mask = 0u64;
        for (bi, body) in bodies.iter_mut().enumerate() {
            if body.state.health <= 0.0 || body.state.phase != Phase::Physical {
                continue;
            }
            let Some(spec) = params.body(bi) else { continue };
            let in_r = params.scene_3d.as_ref().map_or_else(
                || crate::rules::space::caught_by_blast(origin.distance(super::displacement::live_floor_at(body, spec.at, t)), sp.radius_m),
                |scene| crate::rules::space::within(super::displacement::radial_distance(body, scene, bi, origin_3d, t), sp.radius_m),
            );
            if in_r {
                if bi > 0 && bi < 64 {
                    mask |= 1u64 << bi;
                }
                if let Some(scene) = params.scene_3d.as_deref() {
                    super::displacement::apply_stormpath_pull(body, scene, bi, origin_3d, t);
                }
            }
        }
        bespoke.pulled_bodies_mask |= mask;
        bespoke.stormpath_stage = 1;
        bespoke.stormpath_until = t + sp.window_seconds;
    }
}

// ChoirSetApplicator grants the timed buff to each avatar in affinity range at the kill.
#[wfsim_gas_macro::metered]
pub(super) fn distribute_kill_auras(seats: &mut [Combatant]) {
    for index in 0..seats.len() {
        let Some((value, until, range)) = seats[index].arc.multishot_aura_event.take() else { continue };
        let source = seats[index].params;
        for recipient in seats.iter_mut() {
            let distance = match (&source.scene_3d, &recipient.params.scene_3d) {
                (Some(a), Some(b)) => a.player_origin().minus(b.player_origin()).length(),
                _ => source.player_at.distance(recipient.params.player_at),
            };
            if distance <= range && until >= recipient.arc.multishot_aura.1 {
                recipient.arc.multishot_aura = (value, until);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{alive, fight::gas::gas_now};
    use std::cell::Cell;

    thread_local! {
        static PULSES: Cell<u32> = const { Cell::new(0) };
    }

    #[test]
    fn a_single_fight_pulses_without_changing_its_result() {
        let params = FightParams {
            duration_seconds: 300.0,
            magazine_size: 512.0,
            ..FightParams::default()
        };
        let mut baseline_rng = Rng::new(42);
        let mut observed_rng = Rng::new(42);
        let start = gas_now();
        let baseline = run_once(&params, &mut baseline_rng);
        let baseline_gas = gas_now().wrapping_sub(start);

        PULSES.with(|p| p.set(0));
        alive::set(Some(|| PULSES.with(|p| p.set(p.get() + 1))));
        let start = gas_now();
        let observed = run_once(&params, &mut observed_rng);
        let observed_gas = gas_now().wrapping_sub(start);
        alive::set(None);

        assert_eq!(baseline.shots, 300);
        assert_eq!(PULSES.with(Cell::get), 2);
        assert_eq!(format!("{observed:?}"), format!("{baseline:?}"));
        assert_eq!(observed_rng.state(), baseline_rng.state());
        assert_eq!(observed_gas, baseline_gas);
    }
}
