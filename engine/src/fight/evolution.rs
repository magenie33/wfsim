// SPDX-License-Identifier: AGPL-3.0-or-later
//! Weapon events shared by both forms of the acting seat. See docs/INCARNON.md.
use super::*;
use crate::data::casting::FrameRuntime;
use crate::rules::math::Portable;

#[derive(Default)]
pub(super) struct EvolutionState {
    pub(super) efficiency: f64,
    pub(super) finisher_damage: f64,
    pub(super) prompt_chance: f64,
    pub(super) pickups: u32,
    reserve_rolls: u32,
    weapon_hits: u32,
    energy: f64,
    energy_stacks: Option<Box<LiveStacks>>,
    shield_until: f64,
    crit_until: f64,
    block_until: f64,
    resilience: u32,
    resilience_until: f64,
}

#[wfsim_gas_macro::metered]
impl EvolutionState {
    pub(super) fn sample_crowd(&mut self, p: &FightParams, bodies: &[Body]) {
        let Some(spec) = p.bespoke.as_ref() else { return };
        let crowded = |radius: f64, count: u32| {
            let near = bodies.iter().enumerate().filter(|(i, b)| {
                !b.fallen && b.state.phase == Phase::Physical && b.state.health > 0.
                    && crate::rules::space::within(p.player_distance_m(*i, b.state.at), radius)
            }).take(count as usize).count();
            near == count as usize
        };
        if let Some((amount, radius, count)) = spec.crowd_efficiency {
            self.efficiency = if crowded(radius, count) { amount } else { 0. };
        }
        if let Some((radius, count, damage, chance)) = spec.crowd_finisher {
            (self.finisher_damage, self.prompt_chance) = if crowded(radius, count) { (damage, chance) } else { (0., 0.) };
        }
    }

    pub(super) fn credit_combo(&mut self, p: &FightParams, melee: &mut MeleeState, t: f64) {
        let packs = std::mem::take(&mut self.pickups);
        if packs == 0 || p.combo_frozen { return; }
        if let Some(points) = p.bespoke.as_ref().and_then(|b| b.pickup_combo) {
            melee.decay_at(p, t);
            melee.combo_points += f64::from(packs) * points;
            melee.combo_expiry = t + p.combo_duration_seconds;
        }
    }

    pub(super) fn credit_reserve(&mut self, p: &FightParams, ammo: &mut Ammo, rng: &mut Rng, r: &mut RunResult) {
        if self.reserve_rolls == 0 { return; }
        let base = p.cycle.as_ref().map_or(p, |c| &c.base_form);
        if let Some((chance, amount)) = base.bespoke.as_ref().and_then(|b| b.reserve_on_kill) {
            for _ in 0..std::mem::take(&mut self.reserve_rolls) {
                if rng.chance(chance) {
                    let gain = amount.min((base.reserve_ammo + ammo.reserve_bonus - ammo.reserve).max(0.));
                    ammo.reserve += gain;
                    r.picked_up_ammo += gain;
                }
            }
        }
    }

    pub(super) fn weapon_hit(&mut self, p: &FightParams) {
        if p.bespoke.as_ref().is_some_and(|b| b.next_cast_strength.is_some()) {
            self.weapon_hits += 1;
        }
    }

    pub(super) fn prepare_cast(&mut self, p: &FightParams, frame: &mut FrameRuntime) {
        if let Some((step, cap)) = p.bespoke.as_ref().and_then(|b| b.next_cast_strength) {
            frame.bank_weapon_strength(step * f64::from(std::mem::take(&mut self.weapon_hits)), cap);
        }
    }

    pub(super) fn collect_casts(&mut self, p: &FightParams, frame: &mut FrameRuntime) {
        for (at, cost) in frame.spent_energy() {
            let Some(spec) = p.bespoke.as_ref().and_then(|b| b.energy_damage) else { continue };
            self.energy += cost;
            let earned = (self.energy / spec.energy).floor() as u32;
            self.energy -= f64::from(earned) * spec.energy;
            if earned == 0 { continue; }
            let pile = self.energy_stacks.get_or_insert_with(|| Box::new(LiveStacks {
                per_stack: spec.decay == crate::model::BuffDecay::PerStackExpiry,
                all_at_once: spec.decay == crate::model::BuffDecay::AllAtOnce,
                ..Default::default()
            }));
            for _ in 0..earned.min(spec.max_stacks) {
                pile.bump(at, spec.duration, spec.max_stacks);
            }
        }
    }

    pub(super) fn crit(&self, p: &FightParams, t: f64) -> f64 {
        if t < self.crit_until { p.bespoke.as_ref().and_then(|b| b.break_crit).map_or(1., |x| x.0) } else { 1. }
    }

    pub(super) fn block_combo(&self, p: &FightParams, t: f64) -> f64 {
        if t < self.block_until { p.bespoke.as_ref().and_then(|b| b.break_block_combo).map_or(0., |x| x.0) } else { 0. }
    }

    pub(super) fn finisher(&mut self, p: &FightParams, form: &IncarnonState, t: f64) {
        if form.in_base_form || t >= form.incarnon_until { return; }
        if let Some((_, cap)) = p.bespoke.as_ref().and_then(|b| b.finisher_resilience) {
            if t >= self.resilience_until { self.resilience = 0; }
            self.resilience = (self.resilience + 1).min(cap);
            self.resilience_until = form.incarnon_until;
        }
    }
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    pub(super) fn evolution_kill(&mut self, p: &FightParams, active: &FightParams, now: f64, d: &DebuffState) {
        let Some(b) = active.bespoke.as_ref() else { return };
        if b.reserve_on_kill.is_some() && !p.infinite_reserve { self.evolution.reserve_rolls += 1; }
        if let Some((need, rate, duration)) = b.toxin_kill_regen {
            let stacks = (d.live_dot_count(DamageType::Toxin) + d.external_stacks(DamageType::Toxin)) as u32
                + u32::from(d.subtick_dot_until[2].is_some_and(|end| end > now));
            if stacks >= need {
                let dt = p.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds);
                self.wielder_at(&p.tenno, now).start_melee_regen(rate, duration, dt, 0);
            }
        }
    }

    pub(super) fn incoming_damage(&mut self, p: &FightParams, at: f64, damage: f64) -> f64 {
        let spec = p.bespoke.as_ref();
        let scale = spec.and_then(|b| b.finisher_resilience).filter(|_| at < self.evolution.resilience_until)
            .map_or(1., |(dr, _)| (1. - dr).powi_portable(self.evolution.resilience as i32));
        let (loss, shield, guard) = self.wielder_at(&p.tenno, at).incoming_damage(damage * scale);
        if let Some(b) = spec {
            if shield {
                if let Some((_, duration)) = b.shield_break_damage { self.evolution.shield_until = at + duration; }
                if let Some((_, duration)) = b.break_block_combo { self.evolution.block_until = at + duration; }
            }
            if shield || guard {
                if let Some((_, duration)) = b.break_crit { self.evolution.crit_until = at + duration; }
            }
        }
        loss
    }

    pub(super) fn evolution_damage(&mut self, p: &FightParams, at: f64) -> f64 {
        let Some(b) = p.bespoke.as_ref() else { return 0. };
        let mut flat = 0.;
        if at < self.evolution.shield_until { flat += b.shield_break_damage.map_or(0., |x| x.0); }
        if let (Some(spec), Some(pile)) = (b.energy_damage, &mut self.evolution.energy_stacks) {
            flat += spec.value * f64::from(pile.current(at, spec.duration));
        }
        if b.overshield_damage != 0. {
            if let Some(w) = &self.wielder {
                flat += b.overshield_damage * (f64::from(w.has_overshields()) - f64::from(p.tenno.state.overshields));
            }
        }
        flat * b.flat_damage_scale
    }
}
