// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT THIS SHOT IS, before any of it has left the barrel: the live bar read
//! once, the crit and status chances it fires at, how many pellets it throws
//! and what the round costs the magazine.
//!
//! ONCE PER TRIGGER PULL. Every number here is the same for every pellet of
//! this shot, so resolving it per pellet would be both slower and wrong — a
//! multishot roll or a last-round bonus is a property of the PULL.

use super::*;

/// The shot's own numbers, as the pellet loop reads them.
pub(super) struct Resolved {
    pub(super) flat_crit: f64,
    pub(super) crit_chance_relative: f64,
    pub(super) effective_cc: f64,
    pub(super) direct_flat_crit: f64,
    pub(super) undamaged: bool,
    pub(super) weakpoint_cd: f64,
    pub(super) weakpoint_sc: f64,
    pub(super) sc_arc_shot: f64,
    pub(super) live_rate: f64,
    pub(super) bd_reload_add: f64,
    pub(super) bd_eximus_add: f64,
    pub(super) rolled: u32,
    pub(super) sc_mult: f64,
    pub(super) cc_mult: f64,
    pub(super) dt_mult: f64,
    pub(super) ms_damage: f64,
    pub(super) n_pellets: u32,
    pub(super) beam_merge: f64,
    /// THE STACKS A BLOB WEAPON'S SHOT LAYS — `floor` of the live multishot,
    /// the count the Grimoire's multishot buys (M63), applied as M109 proposes.
    pub(super) blob_stacks: u32,
    /// How the instances fall into the weapon's own rounds — see [`Rounds`].
    pub(super) rounds: Rounds,
    pub(super) pellet_spool_sc_scale: f64,
    pub(super) spend_this_shot: f64,
}

/// THE WEAPON'S OWN ROUNDS, AND THE INSTANCES EACH CARRIES (M119).
/// A shot's physical pattern is the weapon's own — one round for a rifle, a
/// shotgun's base pellet count for a shotgun — and multishot adds no round: it
/// adds INSTANCES to one, each its own number with its own crit and status
/// roll, landing where that round lands and nowhere else. Each round rolls its
/// own share of the multishot, so a 7-pellet shotgun at x1.9 is seven draws of
/// 1 or 2, never one draw of 13 or 14.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rounds {
    n: usize,
    /// The multishot each round carries — what it rolls again at every body
    /// it punches through to.
    each: f64,
    copies: [u16; Rounds::MAX],
}

pub(super) struct FollowsIter<'a> {
    per_round: &'a [u16],
    round_idx: usize,
    in_round: u16,
    fallback_left: u32,
}

#[wfsim_gas_macro::metered]
impl Iterator for FollowsIter<'_> {
    type Item = bool;
    #[inline]
    fn next(&mut self) -> Option<bool> {
        while self.round_idx < self.per_round.len() {
            let c = self.per_round[self.round_idx];
            if self.in_round < c {
                let follows = self.in_round > 0;
                self.in_round += 1;
                return Some(follows);
            }
            self.round_idx += 1;
            self.in_round = 0;
        }
        if self.fallback_left > 0 {
            self.fallback_left -= 1;
            Some(false)
        } else {
            None
        }
    }
}

#[wfsim_gas_macro::metered]
impl Rounds {
    pub(super) fn groups(&self, instances: u32) -> Vec<u32> {
        if self.total() == instances { self.copies[..self.n].iter().map(|v|u32::from(*v)).collect() }
        else { vec![1; instances as usize] }
    }

    pub(super) fn single(instances: u32, multishot: f64) -> Self {
        let mut copies=[0;Self::MAX]; copies[0]=instances.min(u32::from(u16::MAX)) as u16;
        Self{n:1,each:multishot,copies}
    }
    /// More rounds than any weapon has (the roster's most is 28).
    pub(super) const MAX: usize = 32;

    /// `rounds` rounds sharing `multishot` between them, each rolling its own.
    pub(super) fn roll(rounds: u32, multishot: f64, rng: &mut crate::rules::rng::Rng) -> Self {
        let n = (rounds.max(1) as usize).min(Self::MAX);
        let each = multishot / n as f64;
        let mut copies = [0u16; Self::MAX];
        for c in copies.iter_mut().take(n) {
            *c = (each.floor() as u32 + rng.chance(each.fract()) as u32).min(u32::from(u16::MAX)) as u16;
        }
        Self { n, each, copies }
    }

    #[inline]
    pub(super) fn total(&self) -> u32 {
        let mut sum = 0u32;
        for &c in &self.copies[..self.n] {
            sum += u32::from(c);
        }
        sum
    }

    /// THE FIRST `keep` INSTANCES, in firing order — what a starved magazine
    /// can still afford.
    pub(super) fn truncate(&mut self, mut keep: u32) {
        for c in self.copies[..self.n].iter_mut() {
            let k = u32::from(*c).min(keep);
            *c = k as u16;
            keep -= k;
        }
    }

    /// The multishot a round carries, or 1 where the layout no longer adds up
    /// to the shot and every instance is its own round.
    #[inline]
    pub(super) fn per_round(&self, instances: u32) -> f64 {
        if self.total() == instances { self.each } else { 1.0 }
    }

    pub(super) fn has_additional(&self, instances: u32) -> bool {
        self.total() == instances && self.copies[..self.n].iter().any(|&c| c > 1)
    }

    /// Native resource selection emits the ordinary iterations before the extras.
    /// A copy still uses its underlying round aim.
    pub(super) fn ordinary_first(&self) -> impl Iterator<Item = (usize, bool)> + '_ {
        let copies = &self.copies[..self.n];
        let ordinary = copies.iter().enumerate().filter(|&(_, &c)| c != 0)
            .map(|(round, _)| (round, false));
        let additional = copies.iter().enumerate().flat_map(|(round, &c)| {
            (1..c).map(move |_| (round, true))
        });
        ordinary.chain(additional)
    }

    /// For each instance in firing order: does it ride the round before it?
    /// `instances` is the shot's final count; a layout that no longer adds up
    /// to it (a swing landing twice) falls back to one round an instance.
    #[inline]
    pub(super) fn follows(&self, instances: u32) -> FollowsIter<'_> {
        let laid = self.total() == instances;
        FollowsIter {
            per_round: if laid { &self.copies[..self.n] } else { &[] },
            round_idx: 0,
            in_round: 0,
            fallback_left: if laid { 0 } else { instances },
        }
    }
}

/// Read the live bar, roll the multishot, and spend the round.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn resolve_the_shot(
    params: &FightParams,
    active: &FightParams,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    combo_multiplier: f64,
    melee_combo: f64,
    bar: &mut BuffBar,
    arc: &mut ArcRuntime,
    gal: &mut GalStacks,
    buff_stacks: &mut [LiveStacks],
    rec_roster: &[BuffSeries],
    rec_buff_index: &[Option<usize>],
    windows: &mut CardWindows,
    tendril: &Tendrils,
    crit_per_hit: &CritPerHit,
    sniper_combo: &SniperComboCount,
    combo_spec: Option<crate::model::SniperCombo>,
    influence_until: f64,
    incarnon: &mut IncarnonState,
    ammo: &mut Ammo,
    // THE BODY THIS SHOT IS AIMED AT. Its pools and the statuses on them are
    // one thing, so they arrive as one.
    body: &mut Body,
    weakpoint_pile: &mut LiveStacks,
    double_tap: &mut DoubleTap,
    spool: &Spool,
    bespoke: &mut BespokeState,
    // MELEE ANIMOSITY'S PILE when this swing is a heavy attack, else zero.
    heavy_crit_relative: f64,
) -> Resolved {
    let Body { state: target, debuffs, .. } = body;
        // Timed buffs (Frenzy) lapse before this shot reads the bar;
        // Permanent locks re-assert — only in phases where the perk exists
        // (Frenzy belongs to the base form).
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

        // Crit chance: base + Enervate stacks (attacker BuffBar) + Weakened
        // stacks (target DebuffBar: flat crit chance received, weapon direct
        // damage only — which our shots are).
        let contribs = bar.total_contributions();
        // Ammo: consume (1 - efficiency) per shot; Frenzy's +100% efficiency
        // zeroes consumption (unless this magazine is charge-backed).
        // Efficiency is a DIVIDED COST, not a chance to save a round: the cost
        // is `1 x (1 - efficiency)` and the magazine keeps the fraction (wiki
        // Energized Munitions: "dividing the ammo cost … and keeps track of the
        // fractions as well"). A partial round still fires — the Exergis's
        // 1-round magazine takes four 0.25 shots — which is why the gate above
        // is "anything left" rather than "a whole round left".
        //
        // A lapsing buff does NOT strand the remainder — ✅ measured
        // (MEASUREMENTS M14): the shot fires at full cost off whatever is left,
        // the counter goes NEGATIVE, and the reload carries that debt into the
        // fresh magazine (see the `+=` above).
        // Static arcane (Akimbo Slip Strike, assumed-max) + live arcane stacks
        // (Primary Crux) + card buffs, summed and capped by `ammo_efficiency`,
        // which is also what `next_cost` above reads — one definition, so the
        // two cannot drift apart. INFINITE AMMO beside them: Frenzy on the
        // bar, Death Knell's stacks (on a one-round magazine, the reload not
        // happening), and a card's chance-for-infinite window.
        let (abil_add_eff, abil_mult_eff) = {
            let abils = params.abilities_now();
            (
                crate::data::abilities::additive_ammo_efficiency_at(&abils, t),
                crate::data::abilities::ammo_efficiency_at(&abils, t),
            )
        };
        let efficiency = ammo_efficiency(
            active.ammo_efficiency_applies,
            contribs.ammo_efficiency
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
        // The cost of one round, the expression the spend below pays — one
        // spelling, so the last-round gate and the payment cannot drift.
        let shots_now = spool_after_pause(active, spool, t);
        let base_cost = if active.charges_from_magazine {
            let available = ammo.available(params, incarnon);
            (active.ammo_cost * ammo.cap / available.max(1.0)).round().min(available)
        } else if active.bespoke.as_ref().is_some_and(|b| b.magazine_fraction_damage) {
            ammo.available(params, incarnon).max(0.0)
        } else {
            active.bespoke.as_ref().and_then(|b| b.pellet_spool)
                .map_or(active.ammo_cost, |spool| spool.ammo_cost_at(shots_now))
        };
        if active.bespoke.as_ref().is_some_and(|b| b.precision_on_headshot > 0) {
            bespoke.ferocity = bespoke.ferocity.saturating_sub(1);
        }
        let mut round_cost = base_cost * (1.0 - efficiency);
        if active.bespoke.as_ref().is_some_and(|b| b.clip_explosion_bonus_per_round > 0.0) {
            bespoke.clip_rounds_consumed = ammo.loaded.max(0.0);
            round_cost = ammo.loaded.max(0.);
            bespoke.dry_throw_ready = false;
        } else {
            bespoke.clip_rounds_consumed = 0.0;
        }
        if let Some(td) = active.bespoke.as_ref().and_then(|b| b.turret_disc) {
            let rounds_used = ammo.loaded.max(0.0);
            let field = active.lingering.as_ref().expect("disc field");
            bespoke.turret_rounds = rounds_used as u32;
            // The hover ends three frames before the first volley at 60 Hz.
            let duration = rounds_used / ((6.0 + td.end_rate) * 0.5);
            bespoke.turret_duration_seconds = (duration + field.first_tick_delay_seconds - 0.05)
                .min(td.max_duration_seconds - active.flight_seconds(params.gap())).max(0.0);
            round_cost = rounds_used;
        }
        bespoke.vendetta_spent_this_shot = false;
        // THE FINAL BURST (Final Fusillade and Forceful Finality), read BEFORE the round is spent: this pull is in the magazine's
        // last BURST if the rest of its burst EMPTIES the magazine, at what each
        // round really costs. Measured (M116): every round of a Burston's final
        // burst pays, two of them when only two are left — and under ammo
        // efficiency only the burst that forces the reload, not every burst once
        // the counter reads three. A free round (cost 0) never empties anything.
        let burst_len = active.burst.map_or(1, |b| b.count.max(1));
        let rounds_left_in_burst = burst_len - ammo.rounds_this_mag % burst_len;
        // …AND THE WINDOW IS THE ACTIVE MAGAZINE'S, whichever that is.
        // `in_base_form` is only ever true inside an Incarnon CYCLE, so this
        // branch must not read "the cycle's base phase" against "everything
        // else": everything else includes a plain base-form run, which is how a
        // `base`-mode board row is played and how anyone measures the weapon on
        // its own. A burst window written for the cycle silently becomes one
        // round outside it — 5 pellets a magazine instead of 15 on a Burston.
        let mag_left = if incarnon.in_base_form { incarnon.base_magazine } else { ammo.loaded };
        let last_round = !active.uses_reserve_arrows()
            && round_cost > 0.0 && mag_left <= f64::from(rounds_left_in_burst) * round_cost + 1e-9;
        // THE CHAMBER FAMILY'S GATE, and it is READ AFTER THE ROUND IS PAID
        // FOR. Both cards say "+X% Damage on first shot in Magazine" and both
        // pages say what that really means: the bonus lands *"as long as the
        // magazine counter is at Max Magazine - 1 AFTER a shot is fired"*, and
        // *"the buff doesn't apply on a completely full one"*.
        //
        // On an ordinary weapon that is exactly the first shot out of a fresh
        // magazine — full goes to full-1 — so the plain case needs no thought.
        // It is AMMO EFFICIENCY that makes the wording load-bearing: a free
        // shot leaves the counter where it was, so a FULL magazine pays
        // nothing however often you fire it and one sitting at max-1 pays
        // every single shot. That is the wiki's Vulkar example, and it is the
        // reason this cannot be `mag_left == mag_max` at the top of the pull.
        //
        // THE COUNTER IS THE ONE THE HUD DRAWS, a fraction rounded up. Measured
        // (M117): a Vectis Prime under Energized Munitions (a round costs 0.25)
        // pays rounds 4 to 7 — 1.0, 0.75, 0.5, 0.25 left all read 1 — and not
        // round 8, which empties it.
        //
        // The cost is `round_cost`, the one the spend below pays.
        let mag_max = if incarnon.in_base_form {
            params.cycle.as_ref().map_or(0.0, |c| c.base_form.magazine_size)
        } else {
            ammo.cap
        };
        let first_round = !active.uses_reserve_arrows() && active.first_round_damage > 0.0
            && ((mag_left - round_cost - 1e-9).ceil() - (mag_max - 1.0)).abs() < 1e-9;
        // The round itself is spent BELOW, once the multishot roll is known:
        // Plentiful Mayhem makes the extra projectiles cost ammo too, so the
        // draw cannot be settled before the roll.

        // CRIT SOURCES SPLIT BY KIND, because an attack part has its OWN base
        // crit stats (§7 Radial): a RELATIVE bonus joins the crit bucket and
        // therefore scales each part's own base, while an ABSOLUTE add (a
        // target-side debuff, a flat grant) lands the same on every part. Both
        // reach the explosion — the crit things a radial loses are the
        // body-part/headshot layer, which it has no hit location for, and
        // Puncture's Weakened, which the wiki excludes from AoE by name.
        //
        // Absolute, shared by every stage:
        // …AND A WARFRAME'S. Wrathful Advance is *"a flat value applied AFTER
        // mods"*, which is this bucket exactly: it lands on every attack part
        // and is never multiplied by a crit-chance card.
        let bespoke_flat_crit = active.bespoke.as_deref().map_or(0.0, |b| {
            let beacon = if b.beacon_crit_chance_bonus > 0.0 && t < bespoke.beacon_until {
                b.beacon_crit_chance_bonus
            } else {
                0.0
            };
            let dice = match (&b.dice_roll, bespoke.dice_face) {
                (Some(dr), 1 | 6) => dr.crit_chance_bonus,
                _ => 0.0,
            };
            beacon + dice
        });
        let flat_crit = contribs.flat_crit_chance
            + crate::data::abilities::flat_crit_at(&params.abilities_now(), t)
            + buff_total(active, crate::model::BuffGrant::FlatCritChance, buff_stacks, t)
            + bespoke_flat_crit;
        let weakened_cc = WEAKENED_FLAT_CC_PER_STACK * debuffs.weakened_active(t) as f64;
        // Relative, shared by every stage: Crosshairs' on-headshot buff and
        // its per-stack-expiry kill stacks (assumes constant aiming), plus the
        // arcane's assumed-max conditionals (Overcharge).
        let cc_headshot = match params.crit_chance_on_headshot {
            Some(b) if t < windows.crit_on_headshot => b.value,
            _ => 0.0,
        };
        let cc_stack = match &params.crit_chance_stack {
            Some(s) => {
                crate::fight::debuffs::retain_gt(&mut windows.crit_on_headshot_stacks, t);
                s.per_stack * windows.crit_on_headshot_stacks.len() as f64
            }
            None => 0.0,
        };
        let cc_per_hit = match params.crit_chance_per_hit {
            Some(c) => c.bonus(crit_per_hit.stacks),
            None => 0.0,
        };
        let crit_chance_relative = cc_headshot + bespoke.discharge_live_bonus + bespoke.reload_critical + bespoke.burst_critical
            + cc_stack
            + params.arcane.crit_chance_relative
            // JadePassive.lua selects one long-gun or sidearm upgrade per weapon.
            + if active.ammo_class.is_some() { arc.confusion_crit.unwrap_or(0.0) } else { 0.0 }
            + if t < arc.darkshot_until { params.arcane.darkshot_crit_chance } else { 0.0 }
            // SECONDARY OUTBURST's stacks, in the bracket its card names.
            + arc.total(&params.arcane.buffs, ArcGrant::CritChance, t)
            // CRITICAL MUTATION: "additive with mods such as Pistol Gambit", a
            // global buff the beam takes as well as the grenade (M107).
            + gal.mutation.bonus
            // SENTIENT SURGE: "Additive to other crit chance and status chance
            // mods", so it belongs in the RELATIVE bucket beside Pistol
            // Gambit's — multiplying the unmodded base, not the modded one.
            + params.crit_chance_per_tendril * f64::from(tendril.count)
            // HATA-SATYA: "additive with similar mods. For example, a max rank,
            // max bonus Hata-Satya and Point Strike will have a 30% × (1 + 500%
            // + 150%) critical chance" — the wiki does the bracket for us, and
            // it is the same one Point Strike is in.
            + cc_per_hit
            // BLOOD RUSH. `Crit Chance = Weapon Crit Chance x [1 + Mod Crit
            // Bonus + Blood Rush Bonus x (Combo Multi - 1)] + Static Crit
            // Bonus` (wiki, verbatim) — so it belongs in this bracket beside
            // Point Strike's, multiplying the UNMODDED base, and nowhere else.
            //
            // IT READS THE COUNTER AND NEVER SPENDS IT, which is why it is
            // worth everything in the four combo modes and nothing in the two
            // heavy ones: there the counter is emptied by the swing that reads
            // it, so it is standing at the floor when the next one starts.
            + active.crit_chance_per_combo * (combo_multiplier - 1.0)
            + crate::data::abilities::modded_crit_at(&params.abilities_now(), t)
            // …AND EVERY STACKING GRANT OF IT, the bracket Prolific
            // Perforation's card puts itself in by naming Pistol Gambit.
            + buff_total(active, crate::model::BuffGrant::CritChance, buff_stacks, t)
            // MELEE ANIMOSITY: *"Critical Chance bonus is additive to mods like
            // True Steel"* — this bracket, on the heavy attack that spends it.
            + heavy_crit_relative
            + active
                .bespoke
                .as_deref()
                .and_then(|b| b.slam_hit_buff)
                .filter(|sh| sh.grant == crate::model::WeaponBuffGrant::CritChance && t < bespoke.slam_hit_until)
                .map_or(0.0, |sh| sh.per_stack * f64::from(bespoke.slam_hit_stacks));
        // VICIOUS PROMISE, both halves of it. VERBATIM (wiki, Paris Incarnon
        // Genesis): "Enemies are undamaged as long as their health and shield
        // have not been damaged. Damaging Overguard is not taken into account."
        // So OVERGUARD IS EXCLUDED from the test — a target being chewed
        // through its overguard is still undamaged, and reading all three pools
        // would have switched this off on the first shot of every Eximus fight.
        //
        // Read per SHOT beside `effective_cc`, which is where the weapon's crit
        // chance is decided; the grants are already converted by `resolve` into
        // the post-mod numbers the card's "Base" wording earns.
        let undamaged = (active.crit_chance_on_undamaged > 0.0 || active.crit_damage_on_undamaged > 0.0)
            && target_undamaged(target, &params.foe, t);
        // THE ARCANE'S STATUS BONUS, hoisted to SHOT level so a derived stat can
        // read the live status chance the same way it reads the live crit one.
        // The pellet loop below re-reads it for its own roll; this is the same
        // number, one scope out.
        // DEATH KNELL'S TWO NUMBERS, read once per SHOT — every stacking buff
        // in this loop follows that rule. Both add to the FINISHED value.
        let bespoke_flat_sc = active.bespoke.as_deref().map_or(0.0, |b| {
            let frenzy = b.status_frenzy.filter(|_| t < bespoke.status_frenzy_until).map_or(0.0, |sf| sf.flat_status_chance);
            let vendetta = b.vendetta.filter(|_| bespoke.vendetta_attacks_left > 0).map_or(0.0, |v| v.flat_status_chance);
            let heavy_hit = if b.heavy_hit_flat_status_chance > 0.0 && t < bespoke.heavy_hit_status_until {
                b.heavy_hit_flat_status_chance
            } else {
                0.0
            };
            let dice = match (&b.dice_roll, bespoke.dice_face) {
                (Some(dr), 2 | 6) => dr.status_chance_bonus,
                _ => 0.0,
            };
            frenzy + vendetta + heavy_hit + dice
        });
        let (weakpoint_cd, mut weakpoint_sc) = match params.weakpoint_stacks {
            Some(w) => {
                let n = f64::from(weakpoint_pile.current(t, w.duration_seconds));
                (w.crit_multiplier * n, w.status_chance * n)
            }
            None => (0.0, 0.0),
        };
        weakpoint_sc += bespoke_flat_sc
            + buff_total(active, crate::model::BuffGrant::FlatStatusChance, buff_stacks, t);
        let flux = active.bespoke.as_ref().and_then(|b| b.flux_status_range).map_or(0., |(low, high)| {
            if t >= bespoke.flux_next_roll {
                bespoke.flux_multiplier = 1. + d.extra.next_f64() * (high - low);
                bespoke.flux_next_roll = t + 1.;
            }
            low
        });
    let boon_status = if t < bespoke.elemental_boon_until {
        active.bespoke.as_ref().map_or(0., |b| b.weakpoint_element_window)
    } else {
        0.
    };
    let sc_arc_shot = boon_status + flux + arc.total(&params.arcane.buffs, ArcGrant::StatusChance, t)
            + params.sc_per_tendril * f64::from(tendril.count)
            // WEEPING WOUNDS, the same sentence on the status side: `Status
            // Chance = Weapon Status Chance x [1 + Mod Status Bonus + Weeping
            // Wounds Bonus x (Combo Multi - 1)]`. It rides `sc_arc_shot`
            // because that is this loop's name for "relative status the panel
            // could not fold in", which is exactly what a live counter is.
            + active.status_chance_per_combo * (combo_multiplier - 1.0)
            // ENDURING AFFLICTION, whose gate is a status the engine tracks:
            // every heavy slam forces `Lifted`, so from the second slam on the
            // target is carrying it and the card pays.
            + if debuffs.lifted.is_some_and(|e| e > t) { active.status_chance_on_lifted } else { 0.0 }
            // …AND AN ON-KILL STATUS BUFF (Galvanized Elementalist), which is
            // relative like every other card in this bracket.
            + buff_total(active, crate::model::BuffGrant::StatusChance, buff_stacks, t)
            + crate::data::abilities::modded_status_at(&params.abilities_now(), t)
            // …AND LEADED GAS' half of one window, relative like the rest of
            // this bracket. Its other half is an ELEMENT and is added to the
            // vector, not here.
            + if t < windows.weakpoint_buff {
                active.on_weakpoint.map_or(0.0, |b| b.bonus)
            } else {
                0.0
            }
            + active
                .bespoke
                .as_deref()
                .and_then(|b| b.slam_hit_buff)
                .filter(|sh| sh.grant == crate::model::WeaponBuffGrant::StatusChance && t < bespoke.slam_hit_until)
                .map_or(0.0, |sh| sh.per_stack * f64::from(bespoke.slam_hit_stacks));
        // HIGH GROUND, LIVE: "+25% of CURRENT Status Chance". The panel folded
        // in what it could see; this takes that back and pays what the shot
        // actually has, which is the panel's status plus whatever the arcanes
        // are adding right now.
        let derived_cc = match active.derived_crit_from_status {
            Some((rate, cap, folded)) => {
                let live_sc = active.status_chance + active.base_status_chance * sc_arc_shot;
                (rate * live_sc).min(cap) - folded
            }
            None => 0.0,
        };
        let direct_flat_crit = flat_crit + weakened_cc + derived_cc
            + if undamaged { active.crit_chance_on_undamaged } else { 0.0 };
        let effective_cc = active.direct_crit_chance(crit_chance_relative, direct_flat_crit);

        // Live fire rate (base + Pressurized Magazine's on-reload buff, ×
        // the BuffBar multiplier) — schedules shots below and gates
        // Hemorrhage's below-2.5 doubled chance.
        let fr_reload_add = match active.fire_rate_on_reload {
            Some(b) if t < windows.fire_rate_after_reload => b.value,
            _ => 0.0,
        };
        let fr_overdrive_add = active
            .bespoke
            .as_deref()
            .and_then(|b| b.overdrive_on_weakpoint_kill)
            .filter(|_| t < bespoke.overdrive_until)
            .map_or(0.0, |od| od.fire_rate_bonus * active.unmodded_fire_rate);
        // A LOCKED fire rate is the weapon's default and nothing else: not
        // Pressurized Magazine's on-reload add, not Frenzy's x2.5 in the bar.
        let fr_ability_add = crate::data::abilities::fire_rate_at(&params.abilities_now(), t) * active.unmodded_fire_rate;
        let live_rate = active.refire.weapon_rate(if params.locks("fire_rate") {
            active.fire_rate
        } else {
            (active.fire_rate + fr_reload_add + fr_overdrive_add + fr_ability_add) * contribs.fire_rate_multiplier
        }, active.unmodded_fire_rate);
        let (bd_reload_add, bd_eximus_add) = windows.base_damage_additions(active, t);

        // Multishot: pellets this pull = floor + fractional chance; every
        // pellet is an independent damage instance. Earned Galvanized
        // stacks and arcane multishot stacks (Conjunction Voltage: a
        // RELATIVE bonus × base pellets) add live.
        // ...unless MULTISHOT IS LOCKED, in which case the weapon fires its
        // default pellet count and nothing adds to it — an Acuity's sentence is
        // "set to its default ignoring other bonuses", and an arcane's stacks
        // are other bonuses. `resolve` has already emptied the panel's own
        // buckets; this is the live half it cannot reach.
        let ms_locked = active.locks("multishot");
        let fixed_central = if active.has_central_beam && active.base_multishot > 1.0 { 1.0 } else { 0.0 };
        let scaled_ms_base = (active.base_multishot - fixed_central).max(0.0);
        let ms_bucket_ratio = (active.multishot - fixed_central) / scaled_ms_base.max(1e-9);
        let ms_eff = active.multishot
            + if !ms_locked && t < arc.multishot_aura.1 { scaled_ms_base * arc.multishot_aura.0 } else { 0. }
            + if !ms_locked && t < bespoke.mercy_boon_until { scaled_ms_base } else { 0. }
            + params
                .multishot_stack
                .as_ref()
                .map_or(0.0, |s| s.per_stack * gal.multishot.current(t, s.duration) as f64)
            + if ms_locked {
                0.0
            } else {
                scaled_ms_base
                    * (arc.total(&params.arcane.buffs, ArcGrant::Multishot, t)
                        + crate::data::abilities::multishot_for_weapon_at(
                            &params.abilities_now(),
                            t,
                            active.summoned_by,
                        ))
            }
            // Final Fusillade: a FLAT add on the magazine's last round. It
            // joins `ms_eff` rather than the multishot BUCKET because the
            // evolution grants multishot outright ("+3 Multishot"), not a
            // percentage of the weapon's base.
            + if last_round { active.multishot_on_last_round } else { 0.0 }
            // FORCEFUL FINALITY IS THE OTHER BRACKET, and the card says which:
            // "+5 BASE Multishot on final magazine burst", with the wiki noting
            // on that same row that it is "added before mods, and is thus
            // multiplied by multishot bonuses". So for that burst the weapon's
            // base pellet count IS higher, and everything relative reads the
            // raised number — the mod bucket AND the live grants below it.
            //
            // The bucket is recovered from the resolved panel ratio rather than
            // carried a second time so the two copies cannot disagree.
            + if last_round && active.base_multishot_on_last_round > 0.0 && !ms_locked {
                active.base_multishot_on_last_round
                    * (ms_bucket_ratio
                        + arc.total(&params.arcane.buffs, ArcGrant::Multishot, t)
                        + crate::data::abilities::multishot_for_weapon_at(
                            &params.abilities_now(),
                            t,
                            active.summoned_by,
                        ))
            } else {
                0.0
            }
            // Stormburst: "+0.4 Multishot", flat — same reason Final Fusillade
            // sits here rather than in the bucket above.
            + buff_total(active, crate::model::BuffGrant::FlatMultishot, buff_stacks, t)
            // BLAZING BARREL, both of its shapes, and they are two brackets.
            //
            // "+0.05 BASE Multishot" is added before mods and is therefore
            // MULTIPLIED by them — the bucket recovered from the resolved panel,
            // exactly as Forceful Finality does two arms up and for the same
            // quoted reason. "+5% Multishot" is what a multishot MOD grants, so
            // it is a share of the weapon's scaled base.
            //
            // Both are silenced by an Acuity lock, like every other live
            // multishot grant here.
            + if ms_locked {
                0.0
            } else {
                buff_total(active, crate::model::BuffGrant::BaseMultishot, buff_stacks, t)
                    * ms_bucket_ratio
                    + buff_total(active, crate::model::BuffGrant::Multishot, buff_stacks, t)
                        * scaled_ms_base
            };
        let ms_eff = if ms_locked { active.multishot } else { ms_eff };
        let (roll_base_pellets, ms_eff) = match active.bespoke.as_ref().and_then(|b| b.pellet_spool) {
            Some(ps) if !ms_locked => {
                let spooled = ps.pellets_at(shots_now);
                let ratio = ms_eff / active.base_multishot.max(1.0);
                (spooled.max(1), f64::from(spooled) * ratio)
            }
            Some(ps) => {
                let spooled = ps.pellets_at(shots_now);
                (spooled.max(1), f64::from(spooled))
            }
            None => (active.base_multishot.round().max(1.0) as u32, ms_eff),
        };
        let pellet_spool_sc_scale = active
            .bespoke
            .as_ref()
            .and_then(|b| b.pellet_spool)
            .map_or(1.0, |ps| {
                f64::from(ps.max_pellets) / f64::from(ps.pellets_at(shots_now).max(1))
            });
        let rounds = Rounds::roll(roll_base_pellets, ms_eff, &mut d.spine);
        let rolled = rounds.total();
        // DOUBLE TAP, computed ONCE for the whole pull and applied to every
        // pellet of it. VERBATIM: "the bonus is applied on hit to all pellets as
        // damage * 20% * (hits - 1)", worked through on the card as "with a
        // modded multishot of 3, the first trigger pull would do +40% bonus
        // damage, the second +100%, the third +160%" — so the count INCLUDES
        // this pull's own hits, and one is taken off, which is why an unmodded
        // weapon gets nothing from its first shot.
        //
        // Every pellet reaching the one target IS a hit here ("additional hits
        // caused by punch through or Multishot will allow each bullet to
        // trigger multiple stacks"), so the pull's hits are its pellets.
        // Synth Charge reads the clip after consumption, once per emission.
        let sc_mult = if !active.uses_reserve_arrows() && mag_left - round_cost <= 1e-9 {
            1.0 + active.last_round_damage
        } else { 1.0 };
        // THE CHAMBERS' multiplier, on the magazine's FIRST round only. The two
        // cards are already summed into one number by `resolve` — "stacks
        // additively … for up to 140% bonus damage" — so this is one factor
        // beside Synth Charge's rather than a second bracket.
        let cc_mult = if first_round { 1.0 + active.first_round_damage } else { 1.0 };
        let dt_mult = match active.consecutive_hit_damage.filter(|_| params.scene_3d.is_none()) {
            Some((per_stack, max_stacks, duration)) => {
                if t >= double_tap.expiry {
                    double_tap.hits = 0;
                }
                // AN EXPLODING PROJECTILE IS TWO HITS where the weapon says so
                // — its collision and its explosion, +40% a projectile at rank
                // 3 (M102). Only the aimed landing counts; a bounce adds none.
                let per_projectile = if active.consecutive_hit_radial_only && active.radial.is_some() { 2 } else { 1 };
                let hits = double_tap.hits + rolled * per_projectile;
                double_tap.hits = hits;
                double_tap.expiry = t + duration;
                1.0 + per_stack * f64::from(hits.saturating_sub(1).min(max_stacks))
            }
            None => 1.0,
        };
        // CONTINUOUS weapons MERGE. VERBATIM (wiki Multishot §Continuous
        // Weapons): "additional beams that hit the same target instead merge
        // into a singular damage tick. This combined tick has damage AND Status
        // Chance equal to the SUM of the individual beams, but the Critical
        // Chance is still equal to that of a single beam."
        //
        // The multiplier is the ROLLED count, not the fractional average, so
        // damaging statuses are "affected TWICE by multishot" while forced
        // procs are "applied after the damage instances are merged", one per
        // tick.
        //
        // PLENTIFUL MAYHEM, continuous branch: "In the Incarnon form, instead
        // of increasing the damage of additional projectiles created by
        // multishot, all multishot bonuses are increased by 60%." A merged beam
        // has no separable generated projectile, so the perk scales the
        // multishot BONUS — and the two readings agree in expectation:
        //   base form   1 + (1+v)(M-1)     [1 original + (M-1) generated]
        //   Incarnon    1 + (1+v)(M-1)     [merged, so damage ∝ multishot]
        // The identity needs base multishot = 1; both Torid forms are.
        let merge_bonus = if active.multishot_ammo_bonus > 0.0 {
            let base_ms = active.base_multishot.max(1.0);
            base_ms + (rolled.max(1) as f64 - base_ms) * (1.0 + active.multishot_ammo_bonus)
        } else {
            rolled.max(1) as f64
        };
        // MULTISHOT THAT IS NOT MORE PROJECTILES. VERBATIM (wiki `Arbucep`):
        // "Multishot increases weapon damage instead of creating additional
        // projectiles. Damage bonus is multiplicative to other sources of
        // damage." So the COUNT stays the weapon's own — which is what keeps
        // its six elements six — and the bucket becomes a factor instead.
        //
        // The factor is the rolled count over the weapon's own, so an unmodded
        // weapon pays 1.0 and every multishot source scales it from there. It
        // is applied as its own multiplier and never joins a bucket, which is
        // what "multiplicative to other sources of damage" says.
        let own_pellets = active.base_multishot.max(1.0);
        let ms_damage = if active.multishot_adds_damage {
            (ms_eff / own_pellets).max(1.0)
        } else {
            1.0
        };
        let (n_pellets, beam_merge) = if active.continuous {
            (1, merge_bonus)
        } else if active.multishot_adds_damage || active.blob.is_some() {
            // A BLOB WEAPON'S MULTISHOT IS STACKS, not blobs — `blob_stacks`.
            (own_pellets.round() as u32, 1.0)
        } else {
            (rolled, 1.0)
        };
        // Ammo, settled now that the roll is known.
        //
        // The ROUND itself always comes from the magazine and always takes ammo
        // efficiency — that path is unchanged by any perk.
        //
        // PLENTIFUL MAYHEM bills the EXTRA projectiles on top, one round
        // each, and the draw follows the RAW rolled count rather than the
        // 60%-scaled one: the bonus is paid in damage, not billed twice. Ammo
        // efficiency does NOT reach the surcharge (measured), so the magazine
        // round keeps its discount, every generated projectile pays full price,
        // and a 100% efficiency source does not make multishot free.
        //
        // AMMO STARVATION IS REAL, and is why this is a loop rather than one
        // subtraction: the projectiles are produced in order, each paying as it
        // goes, and one that cannot pay IS NOT FIRED. A 4-multishot pull
        // against 3 charges fires three pellets and lands on empty.
        // `ammo_cost` scales the whole spend: efficiency is a DISCOUNT on the
        // cost, not a separate round. A beam paying 0.5 with 20% efficiency
        // spends 0.4, which is what "0.5 ammo per trace" plus an efficiency
        // mod has to mean.
        let spend = round_cost;
        if active.uses_reserve_arrows() {
            if !params.infinite_reserve { ammo.reserve -= spend; }
        } else if incarnon.in_base_form {
            incarnon.base_magazine -= spend;
        } else {
            ammo.loaded -= spend;
        }
        ammo.rounds_this_mag += 1;
        if matches!(active.reload_return, Some(crate::build::loadout::ResolvedReloadReturn::ReturningBlades { .. })) {
            bespoke.lodged_rounds = bespoke.lodged_rounds.saturating_add(n_pellets);
        }
        // THE TRIGGER PULL ITSELF — the row every pellet, every explosion and
        // every status this shot goes on to cause points back at
        // (`record::Event::cause`). It is also where the weapon's state is
        // stamped, so a row four seconds later still says which form fired it
        // and what was left in the magazine at the time.
        if rec.is_on() {
            record_weapon(params, rec, ammo, incarnon);
            // …AND WHAT THE SHOOTER HAS UP. Sampled at the SHOT, which is the
            // one place in this loop that holds every local the sampler reads —
            // the same reason `weapon_now!` is a macro. A row between two shots
            // carries the count as of the shot before it, which is exact for
            // everything a shot changes and up to one shot stale for a buff
            // that expires on a clock of its own.
            let stacks = sample_stacks(
                params, rec_roster, t, arc, gal, buff_stacks,
                &windows.crit_on_headshot_stacks, windows.crit_on_headshot, windows.weakpoint_buff,
                windows.fire_rate_after_reload,
                windows.base_damage_after_reload, windows.base_damage_eximus,
                windows.streak, tendril.count, crit_per_hit.stacks, bar,
                combo_at(combo_spec, params.combo_held, sniper_combo.count, sniper_combo.last_hit, t),
                melee_combo,
                incarnon.incarnon_until,
                influence_until,
            );
            rec.set_stacks(stacks);
            rec.begin_shot(t, n_pellets);
        }
        // BLAZING BARREL: the round is SPENT, so it was fired. Here and not in
        // the pellet loop — one shot is one stack however many pellets it threw
        // — and after `ms_eff` was rolled, so the shot that earns the stack does
        // not carry it.
        bump_buffs!(params, buff_stacks, rec_buff_index, rec, crate::model::BuffTrigger::Firing, t, d.spine);
    Resolved {
        flat_crit,
        crit_chance_relative,
        effective_cc,
        direct_flat_crit,
        undamaged,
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
        beam_merge,
        blob_stacks: rolled.max(1),
        rounds,
        pellet_spool_sc_scale,
        spend_this_shot: spend,
    }
}
