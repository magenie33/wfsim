// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// POINTS ON THE MELEE COMBO COUNTER PER TIER above the first.
///
/// The wiki publishes the ladder rather than the formula — 2x at 20 hits, 3x at
/// 40, one more every 20 up to 12x at 220 — and this is that ladder as
/// arithmetic. Venka Prime's 13x and Dex Nikana's shortened 110 are the two
/// exceptions the page names and neither is in the roster; when one arrives it
/// states its own numbers rather than bending this.
pub(super) const MELEE_COMBO_POINTS_PER_TIER: f64 = 20.0;

/// The cap. *"you will also increment a Melee Combo Multiplier from 2x to 12x"*.
pub(super) const MELEE_COMBO_MAX: f64 = 12.0;

/// TENNOKAI'S BASE CHANCE, per landed direct hit.
///
/// *"Landing direct melee hits ... have a 15% chance of flashing a sword icon
/// resembling the Skana Prime on the reticle for 2 seconds"* (wiki, Melee).
pub(super) const TENNOKAI_BASE_CHANCE: f64 = 0.15;

/// …AND HOW LONG THE FLASH LASTS, from the same sentence. Opportunity's Reach
/// replaces it with 4.0.
pub(super) const TENNOKAI_WINDOW_SECONDS: f64 = 2.0;

/// POINTS A HEAVY ATTACK'S FLOOR REFILLS AT, per second.
///
/// *"Heavy attacks spend initial combo, which regenerates at a rate of 40 combo
/// points per second"* (wiki, Melee Combo). It is what makes a pure-heavy build
/// work at all: a Magistar in Incarnon Form carries +30, which is back inside
/// 0.75 s against a 1.07 s cycle, so every heavy lands at 2x rather than 1x.
pub(super) const INITIAL_COMBO_REGEN_PER_SECOND: f64 = 40.0;

/// THE MULTIPLIER THE COUNTER IS WORTH RIGHT NOW.
///
/// `1 + floor(points / 20)`, capped at 12. One at 0..19 points, which is the
/// wiki's own table read as a step function — and 1x is a real state rather
/// than "no combo": a heavy attack at 1x deals its class multiplier and nothing
/// more.
#[cfg(test)]
#[wfsim_gas_macro::metered]
pub(super) fn melee_combo_multiplier(points: f64) -> f64 {
    melee_combo_multiplier_with(points, MELEE_COMBO_POINTS_PER_TIER, MELEE_COMBO_MAX)
}

#[wfsim_gas_macro::metered]
pub(super) fn melee_combo_multiplier_for(active: &FightParams, points: f64) -> f64 {
    let (step, max_m) = match active.bespoke.as_deref() {
        Some(b) => (
            if b.combo_points_per_tier > 0.0 { b.combo_points_per_tier } else { MELEE_COMBO_POINTS_PER_TIER },
            if b.combo_max_multiplier > 0.0 { b.combo_max_multiplier } else { MELEE_COMBO_MAX },
        ),
        None => (MELEE_COMBO_POINTS_PER_TIER, MELEE_COMBO_MAX),
    };
    melee_combo_multiplier_with(points, step, max_m)
}

#[wfsim_gas_macro::metered]
fn melee_combo_multiplier_with(points: f64, step: f64, max_m: f64) -> f64 {
    (1.0 + (points / step.max(1e-9)).floor()).clamp(1.0, max_m.max(1.0))
}

/// THE COUNTER AS THIS SWING SEES IT: what was earned, or the floor, whichever
/// is higher.
///
/// The floor is `initial_combo` filling at 40 points a second since the last
/// heavy attack emptied the counter — so it is a FLOOR rather than a second
/// pool, which is what makes "spend it and it comes back" and "build on top of
/// it" the same number.
#[wfsim_gas_macro::metered]
pub(super) fn melee_combo_points(held: f64, initial: f64, since_spend_seconds: f64) -> f64 {
    // IT REGENERATES FROM WHAT IS THERE, not from zero: *"Heavy attacks spend
    // initial combo, which REGENERATES at a rate of 40 combo points per
    // second"*. Heavy Attack Efficiency is what makes the difference visible —
    // it leaves points behind, and 40 a second climbs from those toward the
    // floor rather than racing them from nothing.
    //
    // ABOVE THE FLOOR IT ONLY WAITS. Points earned past the initial-combo value
    // are not regeneration's business; they stand until the counter's own clock
    // takes them.
    let regen = since_spend_seconds.max(0.0) * INITIAL_COMBO_REGEN_PER_SECOND;
    held.max(initial.min(held + regen))
}

/// A FLOOR THAT STEPS DOWN LEAVES THE COUNTER WHERE IT WAS, on the combo clock.
///
/// Measured (M125): four Galvanized Reflex stacks hold the counter at 81; when
/// one falls the counter keeps 81, the combo timer runs a full combo duration,
/// and it then settles at the three-stack 61. So the points the old floor made
/// become points earned at that instant: what the counter read just before the
/// drop is kept on a fresh clock, and the clock's own expiry takes it down to
/// the new floor. Replayed drop by drop, oldest first, since each one is its
/// own moment for the clock and the 40-a-second refill.
#[wfsim_gas_macro::metered]
pub(super) fn floor_steps_down(active: &FightParams, buff_stacks: &mut [LiveStacks], melee: &mut MeleeState, floor_now: f64) {
    let mut drops: Vec<(f64, f64)> = Vec::new();
    for (i, b) in active.stacking_buffs.iter().enumerate() {
        if b.grant == crate::model::BuffGrant::InitialCombo {
            drops.extend(buff_stacks[i].take_shed().into_iter().map(|(at, n)| (at, b.per_stack * f64::from(n))));
        }
    }
    if drops.is_empty() || active.combo_frozen {
        return;
    }
    drops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut floor = floor_now + drops.iter().map(|d| d.1).sum::<f64>();
    for (at, fell) in drops {
        melee.decay_at(active, at);
        let held = melee.points_at(active, floor, at);
        floor -= fell;
        if held > floor {
            melee.combo_points = held;
            melee.combo_expiry = at + active.combo_duration_seconds;
        }
    }
}

/// KILLING BLOW'S BRACKET — what a `+X% Melee Damage on Heavy Attack` card is
/// worth, as a term in the BASE-DAMAGE bucket.
///
/// *"Damage bonus is additive to mods such as Pressure Point"* (wiki, Killing
/// Blow), so it is diluted by everything else in that bucket rather than
/// multiplying the finished swing. SEISMIC WAVE IS THE CONTRAST and the reason
/// the two cannot share a line: *"Slam damage bonus is multiplicative to base
/// damage (e.g. Pressure Point)"* (wiki, Seismic Wave). Both cards read "+X%
/// Melee Damage on <kind of attack>" and they land in different places.
///
/// Zero on every swing that is not a heavy attack: a mode that spends the
/// counter, or a TENNOKAI heavy on a light one — the same bucket either way,
/// so Condition Overload and Rage dilute it as they dilute Pressure Point.
#[wfsim_gas_macro::metered]
pub(super) fn heavy_attack_base_damage(active: &FightParams, tennokai_heavy: bool, arc: &ArcRuntime, at: f64) -> f64 {
    if active.bespoke.as_ref().is_some_and(|b| b.heavy_damage_window.is_some()) && at >= arc.heavy_damage_until {
        return 0.;
    }
    if active.heavy_damage_mods_apply && active.melee_damage_mods_apply && (active.spends_combo || tennokai_heavy) { active.heavy_attack_damage } else { 0.0 }
}

/// HOW OFTEN A HEAVY MODE SWINGS, in seconds — and it is not always as soon as
/// it can.
///
/// A HEAVY ATTACK SPENDS THE COUNTER, so the swing is worth waiting for when
/// the counter is about to be worth more. The counter climbs in STEPS
/// (`1 + floor(points / 20)`, refilling at 40 a second), so the candidates are
/// the animation's own floor and each rung the initial-combo floor can still
/// reach — and waiting PAST a rung buys nothing, which is why "wait for the
/// full refill" is the intuitive rule and the wrong one.
///
/// IT IS DERIVED FROM SPENDING THE COUNTER, not from the mode: a heavy slam
/// pays nothing for the wait because its climb was free time anyway, and a
/// standing heavy pays it as idle seconds. Both are the same decision.
///
/// MULTIPLIER PER SECOND IS THE PROXY, and it UNDER-states a wait: Blood Rush
/// reads the same counter and is not in it.
#[cfg(test)]
#[wfsim_gas_macro::metered]
pub(super) fn heavy_cycle_seconds(floor_seconds: f64, earned: f64, initial: f64) -> f64 {
    heavy_cycle_seconds_with(floor_seconds, earned, initial, MELEE_COMBO_POINTS_PER_TIER, MELEE_COMBO_MAX)
}

#[wfsim_gas_macro::metered]
pub(super) fn heavy_cycle_seconds_for(active: &FightParams, floor_seconds: f64, earned: f64, initial: f64) -> f64 {
    let (step, max_m) = match active.bespoke.as_deref() {
        Some(b) => (
            if b.combo_points_per_tier > 0.0 { b.combo_points_per_tier } else { MELEE_COMBO_POINTS_PER_TIER },
            if b.combo_max_multiplier > 0.0 { b.combo_max_multiplier } else { MELEE_COMBO_MAX },
        ),
        None => (MELEE_COMBO_POINTS_PER_TIER, MELEE_COMBO_MAX),
    };
    heavy_cycle_seconds_with(floor_seconds, earned, initial, step, max_m)
}

#[wfsim_gas_macro::metered]
fn heavy_cycle_seconds_with(floor_seconds: f64, earned: f64, initial: f64, step: f64, max_m: f64) -> f64 {
    let per_second = |t: f64| melee_combo_multiplier_with(melee_combo_points(earned, initial, t), step, max_m) / t;
    let mut best = floor_seconds.max(1e-6);
    let mut best_rate = per_second(best);
    let rungs = (initial / step.max(1e-9)).floor().max(0.0) as u32;
    for k in 1..=rungs {
        let t = f64::from(k) * step / INITIAL_COMBO_REGEN_PER_SECOND;
        if t > best && per_second(t) > best_rate {
            best_rate = per_second(t);
            best = t;
        }
    }
    best
}

/// THE CHANCE A LANDED HIT OPENS THE WINDOW: 15% base, and a card MULTIPLIES
/// it — *"Tennokai opportunity chance is a multiplicative bonus, at max rank the
/// chance to proc Tennokai is increased to 22.5%"* (wiki, Dreamer's Wrath).
#[wfsim_gas_macro::metered]
pub(super) fn tennokai_open_chance(t: &crate::model::Tennokai) -> f64 {
    TENNOKAI_BASE_CHANCE * (1.0 + t.chance)
}

/// HOW MANY TIMES ONE SWING LANDS — the stance row's count, or ONE where the
/// Tennokai window has replaced the swing with a heavy attack.
///
/// *"Performing a Heavy Attack or Heavy Slam during this flash"* is what the
/// window buys, so the light swing does not happen: a heavy attack's multiplier
/// is the CLASS's whole total, and multiplying it by a stance row's hit count
/// would pay the same swing five times over on a Rogue Edict spin.
#[wfsim_gas_macro::metered]
pub(super) fn swing_instances(hits: u32, tennokai_heavy: bool) -> u32 {
    if tennokai_heavy {
        1
    } else {
        hits.max(1)
    }
}

/// WHAT ONE INSTANCE LEFT ON A BODY, for the one mechanism that has to know.
///
/// Melee Influence spreads from every body a SWING struck rather than from the
/// aimed one alone, so a Follow Through instance has to report what it applied
/// and what it was worth. Blast recipients also report plain hits for per-instance buffs.
#[derive(Debug, Default, Clone)]
pub(super) struct Landed {
    pub(super) plain_blast: bool,
    pub(super) procs: Vec<DamageType>,
    /// The instance's own damage before mitigation — what a share of it is
    /// taken from.
    pub(super) raw: f64,
    /// Each source body's own composition, retained when Influence copies it.
    pub(super) shares: TypeShares,
    /// The source body's live ModifiedBase (with its own CO bucket and share),
    /// carried so Influence's copied statuses burn off the struck body's base.
    pub(super) mb_live: f64,
    pub(super) killed: bool,
}

/// WHAT ONE HIT EARNS THE COUNTER (MEASUREMENTS M96, M97). `points` is what the
/// row shows and `base` how many of them are base points, the unit every chance
/// acts on; `chance` is Additional Combo Count Chance and `gain` is Chance to Gain
/// Combo Count (0, or a malus). Each base point, carrying its share of `points`:
/// - survives the gain roll (`1 + gain`), or is lost with its share;
/// - pays its share once more per whole 100% of `chance`;
/// - and rolls what is left of `chance` for one more point.
///
/// NO ROLL IS SPENT where neither chance is set, so a build without them draws
/// the same random stream it always did.
#[wfsim_gas_macro::metered]
pub(super) fn swing_combo_gain(points: f64, base: f64, chance: f64, gain: f64, roll: &mut impl FnMut(f64) -> bool) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    let share = points / base;
    let chance = chance.max(0.0);
    let whole = chance.floor();
    let rest = chance - whole;
    let keep = (1.0 + gain).clamp(0.0, 1.0);
    let mut out = 0.0;
    for _ in 0..(base.round() as u32) {
        if keep < 1.0 && !roll(keep) {
            continue;
        }
        out += share * (1.0 + whole);
        if rest > 0.0 && roll(rest) {
            out += 1.0;
        }
    }
    out
}

/// A HIT HOLDS THE COUNTER ONLY IF IT EARNED SOMETHING: one that came to 0 points
/// leaves the combo timer running down (MEASUREMENTS M97). Asked of a swing that
/// earns at all; a heavy attack keeps the refresh it had.
#[wfsim_gas_macro::metered]
pub(super) fn refreshes_combo_timer(landed: f64, earns: bool, gained: f64) -> bool {
    landed > 0.0 && (!earns || gained > 0.0)
}

/// THE FILL RULE for a row's `combo_points`, and only that: the fight reads each
/// row's own number (see notes: combo_points_from_multiplier). The multiplier
/// ROUNDED UP, once per instance — *"100% = 1 point"* (wiki, Melee Combo), and a
/// swing under 100% still earns one: Rogue Edict opens `200%` then `5x 50%` and
/// the counter shows SEVEN, against 4.5 proportional and 6 flat. Rounded rather
/// than floored at one: the two agree wherever this roster can tell them apart.
#[cfg(test)]
#[wfsim_gas_macro::metered]
pub(super) fn combo_points_for(multiplier: f64, instances: f64) -> f64 {
    multiplier.ceil().max(1.0) * instances
}

/// THE MELEE COMBO COUNTER AND TENNOKAI — what one fight carries from swing to
/// swing. A gun never reads it.
pub(super) struct MeleeState {
    pub(super) last_contact_target: Option<(usize, u32)>,
    pub(super) deployed_until: f64,
    pub(super) impale_bonus_until: f64,
    pub(super) slow_field_id: u64,
    pub(super) slide_slash_until: f64,
    pub(super) finisher_bonus_until: f64,
    pub(super) finisher_combo_until: f64,
    pub(super) slide_kill_bonus_until: f64,
    pub(super) windup_bonus_until: f64,
    pub(super) planar_position: Option<crate::rules::space::Vec2>,
    /// POINTS, not tiers. *"Stance attacks add combo points, scaling with the
    /// attack's stance damage multiplier (100% stance damage multiplier = 1
    /// point)"*, and the tier is `1 + floor(points / 20)` capped at 12 — see
    /// `melee_combo_multiplier`.
    /// ONE COUNTER, TWO READERS THAT WANT OPPOSITE THINGS. A heavy swing SPENDS
    /// it as a damage multiplier; Blood Rush and Weeping Wounds read it as a
    /// bracket term and never touch it. That is the whole reason the seven melee
    /// forms are seven builds.
    pub(super) combo_points: f64,
    /// THE KILL COUNT AT THE LAST SWING, so the kills since are what Rage is paid.
    pub(super) rage_kill_mark: u32,
    /// WHEN THE COUNTER DIES with nothing added to it. Refreshed by any landed
    /// swing; five seconds on almost every weapon.
    pub(super) combo_expiry: f64,
    /// WHEN THE COUNTER WAS LAST EMPTIED BY A HEAVY ATTACK, which is what the
    /// initial-combo floor regenerates from.
    /// THE FIGHT OPENS WITH THE FLOOR FULL: *"Initial Combo grants a minimum
    /// value of combo points when IDLE or after a combo reset. Heavy attacks
    /// spend initial combo, which regenerates at a rate of 40 combo points per
    /// second"* (wiki, Melee Combo). The 40 a second is what a heavy attack owes
    /// back, not what a player walks in owing — so a build carrying +30 opens
    /// its first heavy at 2x rather than reaching it 0.75 s in.
    pub(super) combo_spent_t: f64,
    /// WHICH SWING OF THE SCRIPT IS NEXT. A gun leaves the script empty and
    /// never reads this.
    pub(super) swing_idx: usize,
    pub(super) heavy_idx: usize,
    pub(super) downed_idx: Option<(usize, u32)>,
    pub(super) input: Option<MeleeInputState>,
    /// A window a landed hit opens, in which a HEAVY attack costs no combo. The
    /// owner settled what to do with it in one clause — use it the moment it
    /// fires — so the loop takes the very next swing rather than inventing a
    /// policy.
    /// TWO NUMBERS AND NOTHING ELSE: when the window closes, and how many hits
    /// have landed since the last one opened (Discipline's Merit replaces the
    /// roll with "every 4 hits", which is the one card that makes the count
    /// load-bearing).
    pub(super) tennokai_until: f64,
    /// WAS THIS WINDOW OPENED BY A TENNOKAI KILL? Truth's Flame pays its damage
    /// only in one that was: *"the damage bonus is only active following the
    /// first kill"*, so the swing that earns the chain does not carry it.
    pub(super) tennokai_chained: bool,
    pub(super) tennokai_hits: u32,
    /// Has the INPUT under way landed? Tennokai counts inputs, not strikes.
    pub(super) tennokai_input_landed: bool,
    /// MELEE ANIMOSITY'S PILE, and whether the input under way has landed yet:
    /// *"Only provides 1 stack per melee input, regardless of how many enemies
    /// are hit"* (wiki), so a stack is paid when an input ENDS, not per hit.
    pub(super) animosity_stacks: u32,
    pub(super) animosity_input_landed: bool,
    /// IS THE GLAIVE IN THE AIR GOING TO BE DETONATED? Decided when it is
    /// thrown (`swing_this_shot`), because the next throw's timing depends on
    /// it. The explosion is read where it lands, where the explosion SPENDS the counter as a heavy attack does.
    pub(super) detonating: bool,
    pub(super) consecutive_throws: u32,
    pub(super) recalling: bool,
    pub(super) locomotion_3d: Option<crate::scene::Melee3dLocomotion>,
}

#[wfsim_gas_macro::metered]
impl MeleeState {
    fn maintained_points(active: &FightParams) -> f64 {
        if active.melee_combo_held { f64::from(active.melee_combo_initial) } else { 0.0 }
    }

    pub(super) fn heavy_efficiency(&self, active: &FightParams, t: f64) -> f64 {
        let perks = active.melee_perks;
        let finisher = perks.finisher_efficiency.filter(|_| t < self.finisher_bonus_until).map_or(0.0, |(v, _)| v);
        let slide = perks.slide_kill_efficiency.filter(|_| t < self.slide_kill_bonus_until).map_or(0.0, |(v, _)| v);
        let impale = perks.impale_efficiency.filter(|_| t < self.impale_bonus_until).map_or(0.0, |(v, _, _)| v);
        (active.heavy_attack_efficiency + finisher + slide + impale).min(0.9)
    }

    pub(super) fn decay_at(&mut self, active: &FightParams, t: f64) {
        if active.combo_frozen {
            self.combo_points = 0.0;
            self.combo_expiry = f64::NEG_INFINITY;
            return;
        }
        if t <= self.combo_expiry {
            return;
        }
        match active.power_spike_decay {
            Some(decay) if self.combo_points > 0.0 && active.combo_duration_seconds > 0.0 => {
                let d = active.combo_duration_seconds;
                let steps = ((t - self.combo_expiry) / d).floor() + 1.0;
                self.combo_points = (self.combo_points - decay * steps).max(0.0);
                self.combo_expiry = if self.combo_points > 0.0 {
                    self.combo_expiry + steps * d
                } else {
                    f64::NEG_INFINITY
                };
            }
            _ => {
                self.combo_points = 0.0;
            }
        }
    }

    pub(super) fn points_at(&self, active: &FightParams, initial: f64, t: f64) -> f64 {
        let held = if active.combo_frozen {
            0.0
        } else if t > self.combo_expiry {
            match active.power_spike_decay {
                Some(decay) if self.combo_points > 0.0 && active.combo_duration_seconds > 0.0 => {
                    let steps = ((t - self.combo_expiry) / active.combo_duration_seconds).floor() + 1.0;
                    (self.combo_points - decay * steps).max(0.0)
                }
                _ => 0.0,
            }
        } else {
            self.combo_points
        };
        melee_combo_points(held, initial, t - self.combo_spent_t).max(Self::maintained_points(active))
    }
}

/// One committed input, held across its separately resolved attack events.
pub(super) struct MeleeInputState {
    pub(super) ready: bool,
    pub(super) tennokai: bool,
    pub(super) converted: bool,
    pub(super) chained: bool,
    pub(super) kill_mark: u32,
    pub(super) combo_now: Option<f64>,
}

#[wfsim_gas_macro::metered]
pub(super) fn melee_profile<'a>(active: &'a FightParams, melee: &MeleeState) -> &'a FightParams {
    if melee.input.as_ref().is_some_and(|i| i.converted) {
        active.melee_heavy.as_deref().unwrap_or(active)
    } else { active }
}

#[wfsim_gas_macro::metered]
pub(super) fn current_melee_event<'a>(active: &'a FightParams, melee: &MeleeState) -> Option<&'a crate::model::ComboHit> {
    if let Some((i, _)) = melee.downed_idx { return active.downed_script.get(i); }
    let (script, index) = if melee.input.as_ref().is_some_and(|i| i.converted) {
        (&active.heavy_script, melee.heavy_idx)
    } else { (&active.combo_script, melee.swing_idx) };
    script.get(index % script.len().max(1))
}

/// Commit at an input boundary; resolve damage only when its event is due.
#[wfsim_gas_macro::metered]
pub(super) fn prepare_melee_event(active: &FightParams, apl: &crate::data::apl::Apl, t: f64, rate: f64, kills: u32, melee: &mut MeleeState) -> Option<f64> {
    current_melee_event(active, melee)?.event_timing?;
    if melee.input.is_none() {
        let flash = active.tennokai.enabled && t < melee.tennokai_until;
        let converts = flash && melee.downed_idx.is_none() && !active.spends_combo && !active.heavy_script.is_empty()
            && apl.pick_rule(&crate::data::apl::Now {
                can_fire: true, can_alt_fire: false, gauge_pct: 0.0, magazine_pct: 1.0, tennokai: true,
                battery_would_empty: false, switch_to: None, glaive_in_flight: false,
                in_base_form: true, can_perfect_reload: false, beacon_needed: false, beacon_sent: false,
                detonate_ready: false, orb_needed: false, orb_active: false, paired_charges: [0; 2], remaining: &|_| 0.0,
            }).is_some_and(|r| r.action == crate::data::apl::Action::Heavy && r.when == crate::data::apl::When::Tennokai);
        let tennokai = flash && (converts || active.spends_combo);
        melee.input = Some(MeleeInputState {
            ready: false, tennokai, converted: converts,
            chained: tennokai && melee.tennokai_chained, kill_mark: kills, combo_now: None,
        });
        if tennokai {
            melee.tennokai_until = f64::NEG_INFINITY;
            melee.tennokai_chained = false;
        }
    }
    if melee.input.as_ref().unwrap().ready { return None; }
    let h = current_melee_event(active, melee).unwrap();
    let charge = if melee.input.as_ref().unwrap().tennokai { 0.0 } else { h.windup_seconds };
    let windup_buff = active.melee_perks.heavy_kill_windup.filter(|_| t < melee.windup_bonus_until).map_or(0.0, |(v, _)| v);
    let charge = charge * (1.0 + active.windup_bonus) / (1.0 + active.windup_bonus + windup_buff).max(1e-9);
    let delay = charge + h.hit_delay_seconds.unwrap_or(0.0) / rate.max(1e-9);
    melee.input.as_mut().unwrap().ready = true;
    Some(delay)
}

/// MELEE ANIMOSITY'S BONUS on this swing: the pile, on a heavy attack only.
#[wfsim_gas_macro::metered]
pub(super) fn animosity_crit(params: &FightParams, melee: &MeleeState, heavy: bool) -> f64 {
    if heavy {
        params.arcane.heavy_crit_per_input * f64::from(melee.animosity_stacks)
    } else {
        0.0
    }
}

#[wfsim_gas_macro::metered]
fn slam_reached_bodies(
    params: &FightParams,
    melee: &MeleeState,
    bodies: &[Body],
    at: Option<crate::rules::space::Vec2>,
    radius_m: f64,
) -> u32 {
    let origin = at.unwrap_or_else(|| {
        melee.locomotion_3d.as_ref().map_or(params.player_at, |loc| {
            crate::rules::space::Vec2::new(loc.pos.0[0], loc.pos.0[2])
        })
    });
    let det = crate::rules::space::Detonation { at: origin, height_m: 0.0 };
    (0..bodies.len())
        .filter(|&b| {
            params.body(b).is_some_and(|spec| {
                bodies[b].state.health > 0.0
                    && params.scene_3d.as_ref().map_or_else(
                        || crate::rules::space::caught_by_blast(det.distance_to(spec.at), radius_m),
                        |scene| crate::rules::space::within(scene.melee_blast_distance(det, b), radius_m),
                    )
            })
        })
        .count() as u32
}

/// WHAT THIS SWING DID TO THE COMBO COUNTER, and what the counter did back.
///
/// GAIN FIRST, THEN SPEND, and the order is the game's: a heavy attack pays
/// the multiplier that was standing when it went down, lands, and then empties
/// the counter. A melee Incarnon arms here too — its way in is a swing rather
/// than a gauge.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn after_swing(
    h: &crate::model::ComboHit,
    active: &FightParams,
    params: &FightParams,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    combo_now: f64,
    combo_multiplier: f64,
    combo_spent_at_release: bool,
    tennokai: bool,
    tennokai_kill_mark: u32,
    tennokai_heavy: bool,
    pellets_before: u32,
    enemies_hit: u32,
    t: f64,
    r: &mut RunResult,
    melee: &mut MeleeState,
    incarnon: &mut IncarnonState,
    ammo: &Ammo,
    arc: &mut ArcRuntime,
    windows: &mut CardWindows,
    bespoke: &mut BespokeState,
    bodies: &mut [Body],
) {
        let landed = (r.pellets - pellets_before) as f64;
        let input_ends = if h.event_timing.is_some() { h.ends_input() } else { active.spends_combo || tennokai_heavy || h.ends_input() };
        if input_ends && !h.event_timing.is_some_and(|e| e.ground_finisher) {
            arc.melee_specials(active, bodies, h, combo_multiplier, t);
        }
        // RAGE BUILDS ON EVERY BODY A HIT LANDED ON AND EVERY KILL SINCE THE
        // LAST SWING — a status kill "still counts as a melee kill". The kill
        // is paid at this swing rather than at the death.
        if let Some(g) = arc.rage.as_mut() {
            let s = g.spec();
            g.build(t, landed * s.per_hit + f64::from(r.kills - melee.rage_kill_mark) * s.per_kill);
        }
        melee.rage_kill_mark = r.kills;
        // MELEE ANIMOSITY: a light input that lands adds a stack when it ends
        // (a stance puts an input's time on its last row, so a row with a
        // delay closes one); *"Slams and heavy attacks do not"*. A heavy that
        // CONNECTS spends the pile — *"Whiffing a heavy attack will preserve
        // the critical chance bonus"*.
        if params.arcane.heavy_crit_per_input > 0.0 && !active.form.is_throw() {
            if active.spends_combo || tennokai_heavy {
                if landed > 0.0 {
                    melee.animosity_stacks = 0;
                }
            } else if h.slam_multiplier.is_none() || h.multiplier > 0.0 {
                melee.animosity_input_landed |= landed > 0.0;
                if h.ends_input() && std::mem::take(&mut melee.animosity_input_landed) {
                    melee.animosity_stacks =
                        (melee.animosity_stacks + 1).min(params.arcane.heavy_crit_max_stacks);
                }
            }
        }
        // …AND A LANDED HIT MAY OPEN THE TENNOKAI WINDOW.
        //
        // *"Triggering Tennokai requires directly striking an enemy ...
        // striking multiple enemies from a single hit and multi-strike
        // attacks do not count as hits"* — ONE per INPUT that landed:
        // Discipline's Merit counts *"4 melee inputs that hit an enemy"*, and
        // a stance input of four strikes is one (a row with a delay closes
        // an input). Its count skips heavies — *"Heavy attacks do not count
        // as a hit"* — and only advances while the window is SHUT.
        // TRUTH'S FLAME'S TWO TERMS, settled before the ordinary roll
        // because a chain replaces it: a Tennokai KILL re-opens the window
        // with no hit in between, which is the only way in this mechanic to
        // swing it twice in a row.
        if input_ends && tennokai && active.tennokai.chain_seconds > 0.0 && r.kills > tennokai_kill_mark {
            melee.tennokai_until = t + active.tennokai.chain_seconds;
            melee.tennokai_chained = true;
            melee.tennokai_hits = 0;
        }
        // …AND THE CURSE, which is the whole cost of the card: a Tennokai
        // attack that FAILS to kill empties the counter. Status immunity
        // does not save it — *"your combo will still be reset"* — so it is
        // unconditional here, and the Heat is COUNTED rather than applied
        // because nothing in this arena damages the Tenno.
        if input_ends && tennokai && active.tennokai.curse_resets_combo && r.kills == tennokai_kill_mark {
            melee.combo_points = 0.0;
            r.self_damage.add(
                DamageType::Heat,
                active.tennokai.curse_heat_per_second * active.tennokai.curse_seconds,
            );
        }
        let heavy = active.spends_combo || tennokai_heavy || melee.detonating;
        melee.tennokai_input_landed |= landed > 0.0;
        if active.tennokai.enabled
            && input_ends
            && std::mem::take(&mut melee.tennokai_input_landed)
            && t >= melee.tennokai_until
        {
            let opens = if active.tennokai.every_n_hits > 0 {
                if !heavy {
                    melee.tennokai_hits += 1;
                }
                !heavy && melee.tennokai_hits.is_multiple_of(active.tennokai.every_n_hits)
            } else {
                d.spine.chance(tennokai_open_chance(&active.tennokai))
            };
            if opens {
                let w = if active.tennokai.window_seconds > 0.0 {
                    active.tennokai.window_seconds
                } else {
                    TENNOKAI_WINDOW_SECONDS
                };
                melee.tennokai_until = t + w;
                melee.tennokai_hits = 0;
            }
        }
        // A HEAVY ATTACK EARNS NOTHING. *"connecting with a heavy attack
        // does not add to the combo counter"* (wiki, Melee), and it is the
        // swing's KIND that says so rather than the form: a Tennokai heavy
        // on a light combo is one too. On a spending form it is visible
        // only through Melee Combo Efficiency, which is the share of the
        // counter the swing does NOT empty.
        let earns = !(active.spends_combo || tennokai_heavy || melee.detonating);
        let mut gained = 0.0;
        let sig_chance = active
            .bespoke
            .as_ref()
            .and_then(|b| b.signature.as_ref())
            .filter(|s| s.matches(&params.tenno.id))
            .map_or(0.0, |s| s.extra_combo_point_chance);
        let perks = active.melee_perks;
        if landed > 0.0 && h.event_timing.is_some_and(|e| e.ground_finisher) && input_ends {
            if perks.finisher_combo > 0.0 {
                melee.combo_points += perks.finisher_combo;
                melee.combo_expiry = t + active.combo_duration_seconds;
            }
            if let Some((_, duration)) = perks.finisher_efficiency { melee.finisher_bonus_until = t + duration; }
            if let Some((_, duration)) = perks.finisher_combo_chance { melee.finisher_combo_until = t + duration; }
        }
        if r.kills > tennokai_kill_mark && (active.spends_combo || tennokai_heavy) {
            if let Some((_, duration)) = perks.heavy_kill_windup { melee.windup_bonus_until = t + duration; }
            if let Some(carnis) = active.carnis_set {
                bespoke.carnis_defense_until = t + carnis.duration_seconds;
            }
        }
        if active.form == crate::model::FormKind::Slide {
            if let Some((_, duration)) = perks.slide_slash.filter(|_| landed > 0.0) { melee.slide_slash_until = t + duration; }
            if landed > 0.0 && perks.slide_combo > 0.0 {
                melee.combo_points += perks.slide_combo * f64::from(enemies_hit.max(1));
                melee.combo_expiry = t + active.combo_duration_seconds;
            }
            if r.kills > tennokai_kill_mark {
                if let Some((_, duration)) = perks.slide_kill_efficiency { melee.slide_kill_bonus_until = t + duration; }
            }
        }
        let op_combo_chance = crate::data::abilities::combo_count_chance_at(&params.abilities_now(), t);
        let chance_now = active.combo_count_chance
            + op_combo_chance
            + perks.finisher_combo_chance.filter(|_| t < melee.finisher_combo_until).map_or(0.0, |(v, _)| v)
            + sig_chance
            + if bodies[0].debuffs.lifted.is_some_and(|e| e > t) {
                active.combo_count_chance_on_lifted
            } else {
                0.0
            };
        if let Some(mult) = active.combo_hits_per_enemy.filter(|_| earns) {
            if enemies_hit > 0 && h.combo_points > 0.0 {
                for _ in 0..enemies_hit {
                    gained += swing_combo_gain(
                        h.combo_points * mult,
                        h.combo_points_base * mult,
                        chance_now,
                        active.combo_gain_chance,
                        &mut |p| d.spine.chance(p),
                    );
                }
                if let Some((status, per_hit)) = active.combo_count_on_status_hit {
                    if has_status(&bodies[0].debuffs, status) {
                        gained += per_hit * f64::from(enemies_hit);
                    }
                }
                melee.combo_points += gained;
            }
            if enemies_hit > 0 && gained > 0.0 {
                melee.combo_expiry = t + active.combo_duration_seconds;
            }
        } else if earns && h.multiplier == 0.0 && h.slam_multiplier.is_some() && h.combo_points > 0.0 {
            let slam_r = active.slam.or(active.radial).map_or(0.0, |r| r.radius_m);
            let reached = if slam_r > 0.0 {
                slam_reached_bodies(params, melee, bodies, None, slam_r)
            } else {
                0
            };
            for _ in 0..reached {
                gained += swing_combo_gain(
                    h.combo_points,
                    h.combo_points_base,
                    chance_now,
                    active.combo_gain_chance,
                    &mut |p| d.spine.chance(p),
                );
            }
            melee.combo_points += gained;
            if reached > 0 && gained > 0.0 {
                melee.combo_expiry = t + active.combo_duration_seconds;
            }
        } else {
            if landed > 0.0 && earns {
                // EVERY LANDED INSTANCE IS A HIT OF ITS OWN: its base points take
                // the gain roll, Additional Combo Count Chance and what is left
                // of it — `swing_combo_gain`. ENDURING STRIKE adds to that chance
                // while the target is LIFTED, a status this engine tracks rather
                // than a state it has to assume.
                // https://wiki.warframe.com/w/Shattered_Lash_(Weapon)
                // A successful cast rolls its combo award once across all bodies.
                let awards = if active.bespoke.as_deref().is_some_and(|b| b.combo_once_per_cast) {
                    1
                } else {
                    landed as u32
                };
                for _ in 0..awards {
                    gained += swing_combo_gain(
                        h.combo_points,
                        h.combo_points_base,
                        chance_now,
                        active.combo_gain_chance,
                        &mut |p| d.spine.chance(p),
                    );
                }
                // SEEING RED — *"5 additional Combos on targets affected by Slash
                // Status"*, per hit that lands while the aimed body carries a
                // bleed. A flat grant: the card names no roll for it to take.
                if let Some((status, per_hit)) = active.combo_count_on_status_hit {
                    if has_status(&bodies[0].debuffs, status) {
                        gained += per_hit * landed;
                    }
                }
                melee.combo_points += gained;
            }
            if refreshes_combo_timer(landed, earns, gained) {
                melee.combo_expiry = t + active.combo_duration_seconds;
            }
        }
        // …AND A HEAVY SWING EMPTIES IT. `heavy_attack_efficiency` is the
        // share NOT spent — *"40% heavy attack efficiency will change the
        // amount spent to 60% combo points"* — already clamped to the
        // game's 90% cap where it was resolved.
        //
        // IT SPENDS WHETHER OR NOT IT LANDED, because the counter is paid
        // at the swing rather than at the hit, and it restarts the
        // initial-combo floor's clock either way.
        // A TENNOKAI HEAVY SPENDS NOTHING — *"does not consume Combo
        // Counter"* — which is the difference that makes it worth having
        // at all: the counter it read is still there for the next one.
        // …AND A TENNOKAI SWING SPENDS NOTHING — *"does not consume Combo
        // Counter"* — which on a HEAVY mode is the whole of what the window
        // buys, and on a light one is what makes a free 12x heavy free.
        let spends_here = h.event_timing.is_none_or(|e| e.starts_input);
        if (active.spends_combo || melee.detonating) && !tennokai && spends_here && !combo_spent_at_release {
            // …AND IT SPENDS WHAT THE SWING READ, floor included. The
            // counter is ONE number: *"40% heavy attack efficiency will
            // change the amount spent to 60% combo points"*, and the points
            // an initial-combo floor put there are points like any other.
            // Spending only the EARNED half left a heavy mode at zero after
            // every swing — it earns none — so efficiency bought nothing at
            // all in the one family of modes whose cards sell it.
            melee.combo_points = combo_now * melee.heavy_efficiency(active, t);
            melee.combo_spent_t = t;
        }
        // …AND A HEAVY SWING IS WHAT ARMS A MELEE INCARNON.
        //
        // *"Reach 6x Combo and then Heavy Attack to activate Incarnon Form
        // for 180 seconds"* — so the number read is the multiplier the
        // swing WENT DOWN with, which is the one it was paid at, taken
        // before the spend above emptied the counter. A Tennokai heavy is a
        // heavy attack and arms it too.
        //
        // IT IS A BUFF AND NOT A TRANSFORM, so nothing is announced and
        // nothing is counted: a melee Incarnon changes numbers rather than
        // attacks, there is no animation to play and none to bill, and the
        // reader sees it where the other windows are — the `melee_incarnon`
        // series in the buff roster. `transforms` counts transmutes into a
        // second WEAPON, which this is not.
        //
        // A TENNOKAI HEAVY ARMS IT TOO: the heavy attack is the
        // condition, and a Tennokai swing is a heavy attack — which is what
        // gives a light combo mode any way in at all, since its loop
        // performs no heavy of its own.
        let mut stun_radius = if h.event_timing.is_some_and(|e| e.ground_finisher) && input_ends && landed > 0.0 {
            arc.evolution.finisher(params, incarnon, t);
            active.melee_perks.finisher_stun_radius.max(active.bespoke.as_ref().and_then(|b| b.finisher_stun).unwrap_or(0.))
        } else { 0.0 };
        if let Some(cy) = &params.cycle {
            if let (Arms::HeavyAtCombo { at, slam_arms }, Ends::After(window)) = (cy.arms, cy.ends) {
                let is_slam = h.slam_multiplier.is_some()
                    || active.radial.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Slam);
                if incarnon.in_base_form
                    && (active.spends_combo || tennokai_heavy || (slam_arms && is_slam))
                    && combo_multiplier >= at
                {
                    incarnon.in_base_form = false;
                    incarnon.incarnon_until = t + window;
                    if let Some((sprint, parkour)) = params.melee_perks.incarnon_mobility {
                        arc.wielder_at(&params.tenno, t).start_incarnon_motion(sprint, parkour, t + window);
                    }
                    stun_radius = params.melee_perks.finisher_stun_radius;
                    record_weapon(params, rec, ammo, incarnon);
                }
            }
        }
        // SHOCKWAVE SYNERGY — THE ONE THING THAT EARNS COMBO ON A HEAVY
        // MODE, and it is AFTER the spend on purpose: the heavy attack
        // empties the counter and the slam lands after it, so a grant
        // written above would be overwritten and the perk would be worth
        // exactly nothing on the mode it is bought for.
        //
        // *"For each enemy hit by Slam radius, gain 4 Combo Count"*, scaled
        // by combo count chance: *"True Punishment affects Shockwave
        // Synergy, effectively doubling the Combo Count gain from 4 to 8"*
        // (wiki, Praedos). A crowd is what pays it, which is why the count
        // is over the bodies the sphere actually reached.
        //
        // …AND A HEAVY SLAM EARNS NOTHING FROM IT. The
        // same rule the stance points above obey — a swing that SPENDS the
        // counter adds nothing to it — read off the same flag, so the perk
        // and every other earner cannot disagree about what a heavy is.
        if let Some((radius, seconds, per_combo)) = perks.impale.filter(|_| active.form == crate::model::FormKind::HeavySlam && input_ends) {
            let duration = seconds + per_combo * (melee_combo_multiplier_for(active, combo_now) - 1.0);
            let mut count = 0;
            for (i, body) in bodies.iter_mut().enumerate() {
                let Some(spec) = params.body(i) else { continue };
                if body.fallen || body.state.phase != Phase::Physical || body.state.overguard > 0.0
                    || params.player_distance_m(i, body.state.at) > radius
                    || params.scene_3d.as_ref().is_some_and(|scene| !scene.can_apply_lifted(i)) { continue; }
                body.debuffs.impaled_until = t + duration;
                body.debuffs.impale_vulnerability = perks.impale_vulnerability;
                if !spec.params.status_immunities.contains(&DamageType::Puncture) {
                    let cap = spec.params.stack_caps.as_ref().map_or(WEAKENED_CAP, |c| c.puncture.min(WEAKENED_CAP));
                    for _ in 0..perks.impale_puncture.min(cap) {
                        body.debuffs.push_proc_stack(super::debuffs::ProcStackKind::Weakened, t + duration, cap, t);
                    }
                }
                count += 1;
            }
            if let Some((_, duration, _)) = perks.impale_efficiency.filter(|(_, _, n)| count >= *n) { melee.impale_bonus_until = t + duration; }
        }
        if active.evolution_field.is_some() && active.form == crate::model::FormKind::HeavySlam && input_ends {
            let pos = melee.locomotion_3d.as_ref().map_or_else(|| params.scene_3d.as_ref().map_or(
                crate::rules::geometry::Vec3([params.player_at.x, 0.0, params.player_at.y]),
                |s| s.input().player.world.point(crate::rules::geometry::Vec3([0.0; 3]))), |l| l.pos);
            arc.queue_evolution_field(arc.owner_seat, active, true, pos, t);
        }
        if (params.arcane.slam_pull_radius_m > 0.0 || active.slam_pull_radius_m > 0.0)
            && input_ends
            && (h.slam_multiplier.is_some() || active.radial.is_some_and(|rad| rad.blast_kind == crate::model::BlastKind::Slam))
        {
            let arc_pulled = params.arcane.slam_pull_radius_m > 0.0
                && d.extra.chance(params.arcane.slam_pull_chance);
            let mut pull_radius_m = active.slam_pull_radius_m;
            let mut pull_duration_seconds: f64 = if pull_radius_m > 0.0 { 1.0 } else { 0.0 };
            if arc_pulled {
                pull_radius_m = pull_radius_m.max(params.arcane.slam_pull_radius_m);
                pull_duration_seconds = pull_duration_seconds.max(params.arcane.slam_pull_duration_seconds);
            }
            if pull_radius_m > 0.0 {
                let pos = melee.locomotion_3d.as_ref().map_or_else(|| params.scene_3d.as_ref().map_or(
                    crate::rules::geometry::Vec3([params.player_at.x, 0.0, params.player_at.y]),
                    |s| s.input().player.world.point(crate::rules::geometry::Vec3([0.0; 3]))), |l| l.pos);
                super::displacement::apply_pull_trigger(
                    bodies,
                    params.scene_3d.as_deref(),
                    pos,
                    pull_radius_m,
                    pull_duration_seconds,
                    None,
                    t,
                );
            }
        }
        if let Some(jug) = active.jugulus_set {
            let is_slam = h.slam_multiplier.is_some()
                || active.radial.is_some_and(|rad| rad.blast_kind == crate::model::BlastKind::Slam);
            if input_ends && is_slam && t >= bespoke.jugulus_cooldown_until {
                bespoke.jugulus_cooldown_until = t + jug.cooldown_seconds;
                let tentacles = (((combo_multiplier - 1.0).ceil().max(0.0) as u32) + 1).min(12);
                let roar = params.roar_factor_at(t);
                let dmg_raw = jug.puncture_damage * roar;
                let stun_dur = 3.0 + jug.stun_extension_seconds * active.status_duration_multiplier;
                let mut hit_count = 0u32;
                for (i, body) in bodies.iter_mut().enumerate() {
                    if hit_count >= tentacles {
                        break;
                    }
                    let Some(spec) = params.body(i) else { continue };
                    if body.fallen || body.state.phase != Phase::Physical
                        || params.player_distance_m(i, body.state.at) > jug.spawn_radius_m
                    {
                        continue;
                    }
                    hit_count += 1;
                    let mit = body.debuffs.mitigation(
                        t,
                        params.status_duration_multiplier,
                        params.armor_strip_per_puncture,
                        params.squad.enemy_armor_multiplier,
                    );
                    let mut breakdown = watching(rec);
                    let settled = body.state.apply(
                        dmg_raw,
                        TypeShares::single(DamageType::Puncture),
                        false,
                        t,
                        spec.params,
                        false,
                        &mit,
                        WeaponDamageRules { kind: super::target_state::HitKind::Melee, owner: arc.owner_seat, strip_armor: 0.0, ..params.weapon_damage_rules() },
                        breakdown.as_mut(),
                    );
                    r.sources.direct += settled.effective;
                    r.sources.direct_by_type[DamageType::Puncture as usize] += settled.effective;
                    ledger::settle(
                        r,
                        rec,
                        t,
                        arc.owner_seat,
                        i,
                        || DamageType::Puncture,
                        PopKind::Direct,
                        breakdown.as_ref(),
                        settled,
                        Some(&body.debuffs),
                        ledger::Clock::Hit,
                        || Instance {
                            origin: crate::record::Origin::Splash,
                            base: jug.puncture_damage,
                            ..Instance::default()
                        },
                    );
                    if settled.killed {
                        body.fallen = true;
                        let in_reach = params.drop_is_in_reach(body.state.at);
                        r.note_kills(1, t, in_reach);
                        body.debuffs.on_death(t, arc.owner_seat, None, spec.params);
                    } else if body.state.overguard <= 0.0 {
                        body.debuffs.stunned_until = body.debuffs.stunned_until.max(t + stun_dur);
                    }
                }
            }
        }
        if stun_radius > 0.0 {
            for (i, body) in bodies.iter_mut().enumerate() {
                if !body.fallen && body.state.phase == Phase::Physical && body.state.overguard <= 0.0
                    && params.player_distance_m(i, body.state.at) <= stun_radius {
                    body.debuffs.stunned_until = t + 3.0;
                }
            }
        }
        if let Some((radius, duration, speed)) = perks.slam_slow.filter(|_| active.form == crate::model::FormKind::HeavySlam && input_ends) {
            melee.slow_field_id += 1;
            let id = melee.slow_field_id;
            for (i, body) in bodies.iter_mut().enumerate() {
                body.debuffs.slow_fields.retain(|f| f.2 > t && (f.0 != arc.owner_seat || id - f.1 < 3));
                if params.player_distance_m(i, body.state.at) <= radius {
                    body.debuffs.slow_fields.push((arc.owner_seat, id, t + duration, speed));
                }
            }
        }
        let slam_hit_spec = active.bespoke.as_deref().and_then(|b| b.slam_hit_buff);
        let earns_slam_combo = active.combo_count_on_slam_hit > 0.0 && !(active.spends_combo || tennokai_heavy);
        if earns_slam_combo || slam_hit_spec.is_some() {
            let slam_rad = match (h.slam_multiplier, active.slam) {
                (Some(_), Some(s)) => Some(s),
                _ => active.radial.filter(|r| {
                    r.blast_kind == crate::model::BlastKind::Slam
                }),
            };
            if let Some(rad) = slam_rad {
                let reached = slam_reached_bodies(params, melee, bodies, None, rad.radius_m);
                if reached > 0 {
                    if earns_slam_combo {
                        melee.combo_points += active.combo_count_on_slam_hit
                            * f64::from(reached)
                            * (1.0 + active.combo_count_chance + op_combo_chance);
                        melee.combo_expiry = t + active.combo_duration_seconds;
                    }
                    if let Some(sh) = slam_hit_spec {
                        if t >= bespoke.slam_hit_until {
                            bespoke.slam_hit_stacks = 0;
                        }
                        bespoke.slam_hit_stacks = (bespoke.slam_hit_stacks + reached).min(sh.max_stacks);
                        bespoke.slam_hit_until = t + sh.duration_seconds;
                    }
                }
            }
        }
        if earns {
            if let Some(sw) = active.shockwave.filter(|sw| sw.combo_per_hit > 0.0) {
                let fires_sw = if h.slam_multiplier.is_some() {
                    h.sends_shockwave || sw.all_slams
                } else {
                    active.radial.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Slam)
                };
                if fires_sw {
                    let origin = melee.locomotion_3d.as_ref().map_or(params.player_at, |loc| {
                        crate::rules::space::Vec2::new(loc.pos.0[0], loc.pos.0[2])
                    });
                    let mut sw_hits = 0u32;
                    for ep in sw.epicentres(origin, params.aim_point()) {
                        sw_hits += slam_reached_bodies(params, melee, bodies, Some(ep), sw.width_m / 2.0);
                    }
                    if sw_hits > 0 {
                        melee.combo_points += sw.combo_per_hit
                            * f64::from(sw_hits)
                            * (1.0 + active.combo_count_chance + op_combo_chance);
                        melee.combo_expiry = t + active.combo_duration_seconds;
                    }
                }
            }
        }
        if let Some(cth) = active.bespoke.as_deref().and_then(|b| b.combo_tier_heat) {
            let final_points = melee.points_at(active, active.initial_combo, t);
            let final_tier = melee_combo_multiplier_for(active, final_points).round().max(1.0) as u32;
            let curse_reset = input_ends && tennokai && active.tennokai.curse_resets_combo && r.kills == tennokai_kill_mark;
            let heavy_spent = (active.spends_combo || melee.detonating) && !tennokai && final_points < 1e-9;
            if curse_reset || heavy_spent {
                windows.combo_heat_stacks = 0;
                windows.combo_heat_until = f64::NEG_INFINITY;
                bespoke.last_combo_tier = final_tier;
            } else {
                let prev_tier = bespoke.last_combo_tier.max(1);
                if final_tier > prev_tier {
                    if t >= windows.combo_heat_until {
                        windows.combo_heat_stacks = 0;
                    }
                    windows.combo_heat_stacks = (windows.combo_heat_stacks + (final_tier - prev_tier)).min(cth.max_stacks);
                    windows.combo_heat_until = t + cth.duration_seconds;
                }
                bespoke.last_combo_tier = final_tier;
            }
        }
}

/// Contact on the animation clock, after a separately paced charge.
#[wfsim_gas_macro::metered]
pub(super) fn swing_contact_delay(active: &FightParams, swing: Option<&crate::model::ComboHit>, rate: f64, tennokai: bool, tennokai_heavy: bool) -> f64 {
    if swing.is_some_and(|h| h.event_timing.is_some()) { return 0.0; }
    let Some(h) = swing.filter(|_| !tennokai_heavy) else { return 0.0 };
    let Some(at) = h.hit_delay_seconds else { return 0.0 };
    let charge = if tennokai && active.spends_combo { active.tennokai.windup_seconds } else { h.windup_seconds };
    charge + at / rate.max(1e-9)
}

/// HOW LONG UNTIL THE NEXT SHOT — a draw, a swing's animation, or the fire
/// rate's own interval, whichever this form pays.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn seconds_to_next_shot(
    active: &FightParams,
    now: f64,
    rate: f64,
    raw_rate: f64,
    initial_now: f64,
    swing: Option<crate::model::ComboHit>,
    tennokai: bool,
    tennokai_heavy: bool,
    ammo: &Ammo,
    incarnon: &IncarnonState,
    melee: &mut MeleeState,
) -> f64 {
    if let Some(assumed) = active.refire.assumed_interval() {
        return assumed;
    }
    let rate = active.refire.clock_rate(rate);
    if let Some(h) = swing.as_ref().filter(|h| h.event_timing.is_some()) {
        let converted = melee.input.as_ref().is_some_and(|i| i.converted);
        let mut recovery = (h.delay_seconds - h.hit_delay_seconds.unwrap_or(0.0)).max(0.0) / rate.max(1e-9);
        if active.form.is_throw() && h.ends_input() {
            let gap = if melee.detonating || melee.recalling { active.gap() } else { active.throw_turn_m() };
            recovery = recovery.max(2.0 * active.flight_seconds(gap));
        }
        if let Some((i, generation)) = melee.downed_idx {
            melee.downed_idx = (!h.ends_input()).then_some((i + 1, generation));
        } else if converted {
            melee.heavy_idx = h.next_swing_index.unwrap_or(melee.heavy_idx + 1);
            if h.ends_input() { melee.swing_idx = 0; }
        } else {
            melee.swing_idx = h.next_swing_index.unwrap_or(melee.swing_idx + 1);
        }
        if h.ends_input() {
            if active.wait_for_lingering && !converted {
                recovery = recovery.max(melee.deployed_until - now);
            }
            if active.spends_combo && !tennokai {
                let next = current_melee_event(active, melee).unwrap();
                let lead = next.windup_seconds + next.hit_delay_seconds.unwrap_or(0.0) / rate.max(1e-9);
                let between_contacts = now + recovery + lead - melee.combo_spent_t;
                recovery += heavy_cycle_seconds_for(active, between_contacts, melee.combo_points.max(MeleeState::maintained_points(active)), initial_now) - between_contacts;
            }
            melee.input = None;
        }
        else if let Some(i) = melee.input.as_mut() { i.ready = false; }
        return recovery;
    }
    match active.charge_seconds {
        Some(_) => {
            let mut draw = charge_span_at_rate(active, raw_rate, rate);
            if active.bespoke.as_ref().is_some_and(|b| b.charge_volley) && active.ammo_cost > 0.0 {
                // The release can fall between rocket thresholds. Only a short
                // magazine caps the requested draw (MECHANICS, charged volleys).
                let release = active.tenno.state.charge_release_ratio.unwrap_or(1.);
                let requested = (active.magazine_size * release).max(1.);
                draw *= (ammo.volley_rounds / requested).min(1.);
            }
            match active.charge_cadence {
                // A bow's draw IS the cycle (wiki's bow formula).
                crate::model::ChargeCadence::DrawOnly => draw,
                // Everything else pays the draw AND the listed rate's
                // interval: "1 / (Modded Charge Time + 1 / Modded Fire
                // Rate)". The rate is what happens after the charge.
                crate::model::ChargeCadence::DrawThenRate => draw + 1.0 / rate,
            }
        }
        // A BURST pull fires `count` rounds and then waits; the listed
        // rate is BURSTS per second. PLAYED ROUND BY ROUND, not averaged:
        // inside a pull the next round waits the burst delay, and the
        // pull's LAST round waits `1 / rate`. A pull the magazine cannot
        // finish ends early — an Akarius with one rocket left fires it
        // and reloads — so a lone round pays the full wait.
        //
        // `b.delay_seconds` arrives already shortened by the mod layer
        // (the wiki's net-negative exception); the LIVE buff factor is
        // `rate / active.fire_rate`, clamped so a penalty does not stretch it.
        // A MELEE SWING HAS ITS OWN LENGTH. A stance publishes a
        // sequence and a per-combo damage-per-second, so the combo lasts
        // `sum of multipliers / that rate` and the swings share it EVENLY —
        // the script's one approximation, declared on every melee entry,
        // since nothing published states a swing's animation length.
        //
        // DIVIDED BY THE LIVE ATTACK SPEED: the script is published at
        // 1.0x, so Fury is an ordinary fire-rate mod here and an on-kill
        // speed buff shortens a swing without knowing melee exists.
        None if !active.combo_script.is_empty() => {
            // TWO CLOCKS, and only one of them is attack speed's.
            //
            // *"Increasing melee attack speed does not reduce the wind-up
            // time; rather, it reduces the interval between heavy
            // attacks"* (wiki, Melee) — so the charge before a heavy swing
            // is divided by its OWN bucket, already applied where the
            // script was resolved, and the animation after it is divided by
            // the live attack speed here. A light swing carries no wind-up
            // and is unaffected by the split.
            let (mut w, d) = swing
                .as_ref()
                .map_or((0.0, 0.0), |h| (h.windup_seconds, h.delay_seconds));
            // …AND A TENNOKAI ATTACK CHARGES AT ITS OWN SPEED, which is the
            // class's divided by the window's bonus and by nothing else:
            // *"the Wind-Up Speed of Tennokai attacks is not affected by
            // Wind-Up Speed bonuses from other sources"*. On a LIGHT form
            // it is a charge the swing did not have; on a HEAVY one it
            // REPLACES the build's, which a heavy build stacking wind-up
            // cards feels as a swing that is slower than its ordinary one.
            if tennokai && (tennokai_heavy || active.spends_combo) {
                w = active.tennokai.windup_seconds;
            }
            // …AND A CONVERTED SWING PLAYS THE HEAVY'S ANIMATION, not the
            // light row's: a row inside one input carries no delay of its
            // own, so a Parting Knee converted on its opener cost nothing and
            // the restarted chain never reached the row that pays 0.91 s.
            let d = match (tennokai_heavy, active.heavy) {
                (true, Some(h)) if !active.spends_combo => h.swing_seconds,
                _ => d,
            };
            // A HEAVY ATTACK BREAKS THE CHAIN, so the next light swing
            // starts the combo over (owner — the wiki says
            // nothing about a stance chain's position, so this is his
            // answer and not a derivation).
            //
            // IT IS THE HALF THAT DECIDES WHICH SWINGS EVER HAPPEN. Raging
            // Whirlwind is `400 / 200 / 300 / 500`, and a build whose chain
            // restarts fires the opener over and over and reaches the 500%
            // finisher only when the window does not. With Discipline's
            // Merit — every four hits — it would reach it never, which is
            // the sharpest case and the reason this could not be left to a
            // default: `swing_idx += 1` was the whole difference.
            if tennokai {
                melee.swing_idx = 0;
            } else {
                melee.swing_idx = swing.as_ref().and_then(|h| h.next_swing_index)
                    .unwrap_or(melee.swing_idx + 1);
            }
            let animation = d / rate.max(1e-9);
            let motion = (w + animation).max(1e-6);
            let cycle = if active.form.is_throw() {
                let gap = if melee.detonating || melee.recalling { active.gap() } else { active.throw_turn_m() };
                let hover = active.embed.and_then(|e| e.hover_seconds)
                    .filter(|_| !melee.recalling && !melee.detonating && active.gap() <= active.range_m);
                let round_trip = hover.map_or_else(|| 2.0 * active.flight_seconds(gap),
                    |duration| 2.0 * active.flight_seconds(active.gap()) + duration);
                match swing.as_ref().and_then(|h| h.hit_delay_seconds) {
                    // Release, flight and recovery share a timeline: flight
                    // starts at release rather than after the animation ends.
                    Some(at) => motion.max(w + at / rate.max(1e-9) + round_trip),
                    None => motion + round_trip,
                }
            } else { motion };
            // …AND A HEAVY MODE SWINGS WHEN THE COUNTER IS WORTH SPENDING,
            // which is not always as soon as the animation allows — see
            // `heavy_cycle_seconds`. Derived from the swing SPENDING the
            // counter rather than from the mode, so a standing heavy and a
            // heavy slam make the same decision and the next weapon needs
            // no field.
            if (active.spends_combo || melee.detonating) && !tennokai {
                heavy_cycle_seconds_for(active, cycle, melee.combo_points.max(MeleeState::maintained_points(active)), initial_now)
            } else {
                cycle
            }
        }
        None => match active.burst {
            Some(b) if b.count > 1 => {
                let fixed_delay = active.bespoke.as_ref().is_some_and(|bs| bs.fixed_burst_delay);
                let live = if fixed_delay || raw_rate == active.fire_rate { 1.0 } else {
                    let base = active.unmodded_fire_rate.max(1e-9);
                    (raw_rate / base).max(1.0) / (active.fire_rate / base).max(1.0)
                };
                let mag_now = if incarnon.in_base_form { incarnon.base_magazine } else { ammo.loaded };
                let pull_goes_on =
                    !ammo.rounds_this_mag.is_multiple_of(b.count) && can_fire(mag_now, 1.0);
                if pull_goes_on {
                    b.delay_seconds / live
                } else {
                    active.refire.interval(rate, active.ammo_cost > 0.0 && !can_fire(mag_now, active.ammo_cost))
                }
            }
            _ => active.refire.interval(rate, active.ammo_cost > 0.0 && !can_fire(ammo.loaded, active.ammo_cost)),
        },
    }
}

/// WHAT THIS SWING IS — everything a melee attack settles before its first
/// instance lands, and a no-op on a gun, whose combo script is empty.
pub(super) struct Swung {
    pub(super) swing: Option<crate::model::ComboHit>,
    pub(super) initial_now: f64,
    pub(super) combo_now: f64,
    pub(super) combo_multiplier: f64,
    pub(super) tennokai: bool,
    pub(super) tennokai_heavy: bool,
    pub(super) tennokai_chained: bool,
    pub(super) tennokai_kill_mark: u32,
    pub(super) swing_mult: f64,
    pub(super) melee_struck: Vec<usize>,
    pub(super) swing_forced_types: Vec<DamageType>,
    pub(super) swing_forced_independent: Vec<&'static str>,
    pub(super) qvec: DamageVector,
    pub(super) modded_base: f64,
    pub(super) direct_pre_snap: DamageVector,
    pub(super) co_base: crate::model::CoBase,
    /// Is this throw going to be detonated — see `MeleeState::detonating`.
    pub(super) detonates: bool,
    pub(super) recalls: bool,
}

/// Read the stance's next swing, spend what it spends, and fold it into the
/// vector the instances are dealt from.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn swing_this_shot(
    apl: &crate::data::apl::Apl,
    active: &FightParams,
    t: f64,
    qvec: &DamageVector,
    pre_quantization: &DamageVector,
    modded_base: f64,
    buff_stacks: &mut [LiveStacks],
    melee: &mut MeleeState,
    dice_face: u8,
    pulled_bodies_mask: u64,
    r: &RunResult,
    bodies: &[Body],
) -> Swung {
    // ---- THE MELEE SWING THIS SHOT IS -------------------------------
    //
    // A gun's script is empty and every line below is a no-op for it: the
    // swing is `None`, the multiplier is 1.0, and the counter never moves.
    let swing = current_melee_event(active, melee).cloned();
    // THE COUNTER, BEFORE THIS SWING. A heavy attack reads it and then
    // empties it, so the multiplier it pays is the one that was standing
    // when the trigger went down — the same rule the game states by
    // spending "all or part of the combo counter" as part of the attack.
    // …OR THE CLOCK RAN OUT ZERO. *"A zero or negative combo duration
    // prevents increasing the combo counter"* — so the counter is cleared
    // HERE, upstream of the one place it is read, rather than by each of
    // the four swings that earn into it remembering to ask.
    // …AND THE FLOOR IS LIVE. Galvanized Reflex earns +20.46 initial combo per
    // melee kill to four stacks, so the number the counter returns to moves
    // during the fight — read here rather than at resolve, which is where
    // it was a static build-time value and the card's whole second half
    // went unpaid. Read FIRST: it settles every stack due by now, and the
    // drops are what the next lines replay.
    let initial_now =
        active.initial_combo + buff_total(active, crate::model::BuffGrant::InitialCombo, buff_stacks, t);
    floor_steps_down(active, buff_stacks, melee, initial_now);
    melee.decay_at(active, t);
    let mut combo_now = melee.points_at(active, initial_now, t);
    let input_heavy = active.spends_combo || melee.input.as_ref().is_some_and(|i| i.converted);
    if let Some(i) = melee.input.as_mut().filter(|_| input_heavy) {
        combo_now = *i.combo_now.get_or_insert(combo_now);
    }
    let combo_multiplier = melee_combo_multiplier_for(active, combo_now);
    // THE STANCE MULTIPLIER SCALES THE SWING'S OWN DAMAGE, and a HEAVY form
    // takes the combo multiplier on top of it.
    //
    // IT IS FOLDED INTO THE BASE rather than applied to the finished
    // instance, and the difference is the QUANTIZATION GRID — the snap is
    // per component against `ModdedBase / 32`. Folding is the reading with
    // an argument behind it (DE publishes a damage figure per combo attack,
    // so the swing IS the attack's damage) and the harmless one, since
    // quantizing `kX` against `ks` is `k` times quantizing `X` against `s`.
    // UNMEASURED either way, and flagged as such.
    // ---- IS THIS SWING A TENNOKAI HEAVY? --------------------------
    // Only on a form that is not ALREADY heavy: the window makes a heavy
    // attack free and a mode whose every swing is one has nothing to
    // convert. `heavy` is the CLASS's multiplier and wind-up.
    // THE WINDOW IS OPEN, and what it BUYS depends on the mode. On a LIGHT
    // form the swing becomes a heavy attack — the class's multiplier in
    // place of the stance's, times a combo multiplier it does not spend. On
    // an already-heavy form the other half pays: the swing costs no combo,
    // so the counter it read is there for the next one. ONE WINDOW, ONE
    // SWING either way — the flash goes out with it.
    let flash = melee.input.as_ref().map_or_else(
        || active.tennokai.enabled && t < melee.tennokai_until, |i| i.tennokai);
    // **THE LIST DECIDES WHETHER THE SWING CONVERTS**, by the RULE it picks and
    // not by its action: `heavy,if=tennokai` on a light combo is a converted
    // swing, while the `heavy` a heavy-attack build presses all engagement is
    // the mode's own press and converts nothing. Two lines, one action, and
    // only the condition tells them apart.
    let tennokai_heavy = melee.input.as_ref().map_or_else(|| apl
        .pick_rule(&crate::data::apl::Now {
            can_fire: true,
            can_alt_fire: false,
            gauge_pct: 0.0,
            magazine_pct: 1.0,
            tennokai: flash,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: false,
            in_base_form: true,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false, paired_charges: [0; 2],
            remaining: &|_| 0.0,
        })
        .is_some_and(|r| {
            r.action == crate::data::apl::Action::Heavy && r.when == crate::data::apl::When::Tennokai
        }), |i| i.converted);
    // **THE LIST DECIDES WHETHER A THROW IS DETONATED** — `detonate` is the
    // heavy press while the glaive flies, so it is asked as of that instant.
    // Only a throw whose entry carries the in-flight explosion has one to set off.
    let in_flight_action = active.form.is_throw().then(|| apl.pick(&crate::data::apl::Now {
            can_fire: true,
            can_alt_fire: false,
            gauge_pct: 0.0,
            magazine_pct: 1.0,
            tennokai: flash,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: true,
            in_base_form: true,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false,
            paired_charges: [0; 2],
            remaining: &|_| 0.0,
        }));
    let detonates = active.form.is_throw()
        && active.radial.as_ref().is_some_and(|r| r.blast_kind == crate::model::BlastKind::InFlight)
        && in_flight_action == Some(crate::data::apl::Action::Detonate);
    let recalls = active.form.is_throw() && in_flight_action == Some(crate::data::apl::Action::Recall);
    melee.detonating = detonates;
    melee.recalling = recalls;
    // On a thrown glaive, only the heavy detonation spends the Tennokai window;
    // an undetonated throw pauses the countdown while the glaive is in flight.
    let tennokai = if active.form.is_throw() { flash && detonates } else { flash };
    // …AND WHETHER THE ONE BEING SPENT WAS CHAINED, kept because spending
    // it clears the flag and the damage is decided after.
    let tennokai_was_chained = melee.input.as_ref().map_or(tennokai && melee.tennokai_chained, |i| i.chained);
    // WHAT THE COUNT WAS BEFORE IT, so "did this swing kill" is a
    // subtraction rather than a flag every path would have to set.
    let tennokai_kill_mark = melee.input.as_ref().map_or(r.kills, |i| i.kill_mark);
    if tennokai && melee.input.is_none() {
        melee.tennokai_until = f64::NEG_INFINITY;
        melee.tennokai_chained = false;
    } else if flash && active.form.is_throw() && !detonates && melee.input.is_none() {
        let gap = if recalls { active.gap() } else { active.throw_turn_m() };
        melee.tennokai_until += 2.0 * active.flight_seconds(gap);
    }
    // Channel 335 (WEAPON_MELEE_SLAM_DAMAGE_BONUS — Seismic Wave and the Nira set)
    // applies solely to ground-slam radial shockwaves in `pellet.rs`, never to direct hits.
    let is_slam = active
        .radial
        .as_ref()
        .is_some_and(|r| r.blast_kind == crate::model::BlastKind::Slam);
    // …AND WHAT THE SWING IS WORTH.
    //
    // A TENNOKAI SWING IS A HEAVY ATTACK: the class multiplier in place of
    // the stance's, times the combo multiplier it READS AND DOES NOT SPEND
    // — which is the whole of the mechanic. A light build that has climbed
    // to 12x fires free 12x heavy attacks between its swings.
    //
    // Killing Blow's `on Heavy Attack` bonus rides it too, because this IS
    // one — in the base-damage bucket (`heavy_attack_base_damage`), never
    // here: a ratio over the panel's bucket multiplied it past Condition
    // Overload, which the game adds. Master's Edge and Truth's Flame are the
    // window's own.
    let swing_mult = if tennokai_heavy {
        (if swing.as_ref().is_some_and(|h| h.event_timing.is_some()) {
            swing.as_ref().unwrap().multiplier
        } else { active.heavy.map_or(1.0, |h| h.multiplier) })
            * if active.combo_damage_applies { combo_multiplier } else { 1.0 }
            // …AND ONLY WHERE THE CARD PAYS IT. Truth's Flame's bonus is
            // the CHAINED window's; every other card's is unconditional.
            * (1.0
                + if active.tennokai.damage_needs_chain && !tennokai_was_chained {
                    0.0
                } else {
                    active.tennokai.damage
                })
    } else {
        swing.as_ref().map_or(1.0, |h| h.multiplier)
            * if active.combo_damage_applies && (active.spends_combo || active.combo_multiplies_damage) { combo_multiplier } else { 1.0 }
    };
    // WHO THIS SWING REACHES. A `360deg` swing is a spin and takes
    // everything within the weapon's range; an ordinary one sweeps in
    // front. Empty for a gun, which never asks.
    let dice_range = match active.bespoke.as_deref().and_then(|b| b.dice_roll.as_ref()).map(|dr| (dr, dice_face)) {
        Some((dr, 4 | 6)) => dr.melee_range_m,
        _ => 0.0,
    };
    if active.heavy_teleport_range > 0.0 && (active.spends_combo || tennokai_heavy)
        && !is_slam && swing.as_ref().is_some_and(|h| h.event_timing.is_none_or(|e| e.starts_input))
        && bodies[0].state.phase == Phase::Physical && active.aim_at.is_none_or(|at| at.distance(active.target_at) <= crate::rules::space::BODY_RADIUS_M) {
        // MeleeChargeTeleport first tries one metre back along the approach direction.
        if let Some(scene) = &active.scene_3d {
            let loc = melee.locomotion_3d.get_or_insert_with(|| scene.init_melee_locomotion());
            scene.teleport_to_melee_target(loc, active.heavy_teleport_range);
        } else {
            let from = melee.planar_position.unwrap_or(active.player_at);
            let to = bodies[0].state.at;
            let distance = from.distance(to);
            if distance > 1.0 && distance <= active.heavy_teleport_range {
                melee.planar_position = Some(crate::rules::space::Vec2::new(
                    to.x + (from.x - to.x) / distance, to.y + (from.y - to.y) / distance));
            }
        }
    }
    let slide_reach = active.melee_perks.slide_slash.filter(|_| t < melee.slide_slash_until).map_or(0.0, |(r, _)| r);
    let live_melee_range = slide_reach + buff_total(active, crate::model::BuffGrant::MeleeRange, buff_stacks, t)
        + dice_range + if tennokai { active.tennokai.range_m } else { 0.0 };
    let mut melee_struck = match &swing {
        _ if melee.downed_idx.is_some() => vec![0],
        _ if active.target_preference.is_some() => super::targeting::contact_targets(
            active, bodies, &mut melee.last_contact_target,
            live_melee_range),
        _ if active.melee_radius.is_some() => active.melee_radius_struck(
            live_melee_range),
        Some(h) if active.follow_through.is_some() => active
            .melee_struck_from(h.all_around, live_melee_range, melee.planar_position.unwrap_or(active.player_at)),
        _ => Vec::new(),
    };
    if pulled_bodies_mask != 0 && active.follow_through.is_some() {
        for (bi, body) in bodies.iter().enumerate().skip(1).take(63) {
            if (pulled_bodies_mask & (1u64 << bi)) != 0
                && body.state.health > 0.0
                && !melee_struck.contains(&bi)
            {
                melee_struck.push(bi);
            }
        }
    }
    // WHAT THIS SWING FORCES, split into the two machines that carry it —
    // damage types compete for the proc roll, independent procs never do.
    // Resolved once per swing rather than per pellet: a melee swing is one
    // instance, and the split is a string comparison over a list of at most
    // two.
    let (mut swing_forced_types, swing_forced_independent) =
        swing.as_ref().map_or_else(|| (Vec::new(), Vec::new()), |h| h.split_forced());
    if t < melee.slide_slash_until && !swing_forced_types.contains(&DamageType::Slash) {
        swing_forced_types.push(DamageType::Slash);
    }
    // …AND THE PHYSICAL BONUS SOME SWINGS CARRY. `ImpactMultiplier = { 1.5 }`
    // on three of Crushing Ruin's swings, `SlashMultiplier = { 1.25 }` on one
    // of Sovereign Outcast's — the wiki's own module, and a different thing
    // from the forced proc several of the same swings ALSO carry.
    //
    // SCALING THE FINISHED VECTOR IS EXACT here, not an approximation:
    // neither type enters the elemental hierarchy, so nothing can have
    // consumed it on the way and `Base x 1.5` on the component is the same
    // number as `Base x 1.5` before the mods that multiply the whole thing.
    let physical_bonus = [
        (DamageType::Impact, swing.as_ref().map_or(1.0, |h| h.impact_multiplier)),
        (DamageType::Puncture, swing.as_ref().map_or(1.0, |h| h.puncture_multiplier)),
        (DamageType::Slash, swing.as_ref().map_or(1.0, |h| h.slash_multiplier)),
    ];
    let extra_bonus = swing.iter().flat_map(|h| h.damage_type_multipliers.iter()).map(|(name, value)| {
            let ty = DamageType::from_name(name).unwrap_or_else(|| panic!("unknown melee damage type {name}"));
            (ty, *value)
        });
    let physical_bonus = physical_bonus.into_iter().chain(extra_bonus);
    let any_physical = physical_bonus.clone().any(|(_, b)| (b - 1.0).abs() > 1e-12);
    // A contact scales weapon base before ADD_BASE; the heavy combo scales both.
    // R67 melee packet controls separate the channel weights from the status base.
    let unswung = active.unswung_fraction.clamp(0.0, 1.0);
    let flat_scale = if active.combo_damage_applies && (tennokai_heavy || active.spends_combo) {
        combo_multiplier
    } else {
        1.0
    };
    let swing_eff = (1.0 - unswung) * swing_mult + unswung * flat_scale;
    let channels = swing.as_ref().and_then(|h| h.channel_damage.as_deref());
    let qvec = channels.unwrap_or(qvec);
    let mut direct_pre_snap = channels.unwrap_or(pre_quantization).scale(swing_eff);
    let swung;
    let (qvec, modded_base) = if swing_eff != 1.0 || any_physical {
        let mut vector = qvec.scale(swing_eff);
        for (ty, scale) in physical_bonus {
            vector.add(ty, vector.get(ty) * (scale - 1.0));
            direct_pre_snap.add(ty, direct_pre_snap.get(ty) * (scale - 1.0));
        }
        swung = vector;
        (&swung, modded_base * swing_eff)
    } else {
        (qvec, modded_base)
    };
    let co_base = if swing_eff > 0.0 && swing_mult > 0.0 {
        active.co_base.against(active.co_base.of() * swing_eff / swing_mult)
    } else {
        active.co_base
    };
    // Apply the contact's measured ratio after the weapon and evolution base split.
    // A 1.25x contact can read a 1.5x reference, so the result can exceed unity.
    let co_scale = swing.as_ref().and_then(|h| h.event_timing).map_or(1.0, |e| e.additive_co_scale);
    let co_base = if co_scale != 1.0 && active.co_behavior == crate::model::CoBehavior::AdditiveWithBaseDamage {
        crate::model::CoBase::unclamped(co_base.of() * co_base.fraction() * co_scale, co_base.of(), co_base.stage())
    } else { co_base };
    let qvec = *qvec;
    Swung {
        swing,
        initial_now,
        combo_now,
        combo_multiplier,
        tennokai,
        tennokai_heavy,
        tennokai_chained: tennokai_was_chained,
        tennokai_kill_mark,
        swing_mult,
        melee_struck,
        swing_forced_types,
        swing_forced_independent,
        qvec,
        modded_base,
        direct_pre_snap,
        co_base,
        detonates,
        recalls,
    }
}
