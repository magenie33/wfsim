// SPDX-License-Identifier: AGPL-3.0-or-later
//! SentientDamageController pool deductions and threshold history (TAU-HOKRA-01, controls 2–5).
use super::*;
use crate::data::enemies::SentientThresholdSpec;

const TRACKED_MASK: u32 = 0x0003_dfff;
const CHANNELS: usize = 23;

#[wfsim_gas_macro::metered]
fn native_id(ty: DamageType) -> usize {
    match ty {
        DamageType::True => 21,
        DamageType::Cinematic => 22,
        _ => crate::model::ProcType::from_damage_type(ty).unwrap().index(),
    }
}

#[derive(Clone)]
pub(crate) struct SentientAdaptationState {
    adapted_order: [u8; 4],
    adapted_len: u8,
    resistance_mults: [f32; CHANNELS],
    recent_damage: [f32; CHANNELS],
    threshold_index: u8,
}

#[wfsim_gas_macro::metered]
impl Default for SentientAdaptationState {
    fn default() -> Self {
        Self {
            adapted_order: [0; 4],
            adapted_len: 0,
            resistance_mults: [1.; CHANNELS],
            recent_damage: [0.; CHANNELS],
            threshold_index: 0,
        }
    }
}

#[wfsim_gas_macro::metered]
impl SentientAdaptationState {
    fn multiplier(&self, id: usize) -> f32 {
        self.resistance_mults[id]
    }

    fn accumulate(&mut self, id: usize, amount: f32) {
        if TRACKED_MASK & (1 << id) != 0 {
            self.recent_damage[id] += amount;
        }
    }

    fn clamp_health_deduction(&self, hp: f64, max_hp: f64, deduction: f64, thresholds: &[SentientThresholdSpec]) -> f64 {
        let Some(th) = thresholds.get(self.threshold_index as usize) else { return deduction };
        let gate = (max_hp as f32 * th.health_pct + 0.5).floor();
        deduction.min((hp - f64::from(gate) + 1.).max(0.))
    }

    pub(super) fn clear_adapted_resistances(&mut self) {
        self.adapted_len = 0;
        self.resistance_mults.fill(1.);
        self.recent_damage.fill(0.);
    }

    pub(super) fn on_damaged(&mut self, hp: f64, max_hp: f64, reset: bool, thresholds: &[SentientThresholdSpec]) {
        if reset { self.clear_adapted_resistances(); }
        let Some(th) = thresholds.get(self.threshold_index as usize) else { return };
        if max_hp <= 0. || hp as f32 / max_hp as f32 >= th.health_pct { return; }
        self.threshold_index += 1;
        let mut best = 0.;
        let mut winner = 0;
        for (id, &amount) in self.recent_damage.iter().enumerate() {
            if amount > best {
                best = amount;
                winner = id as u8;
            }
        }
        if best == 0. { return; }
        // A duplicate consumes a chronological slot but keeps the damage history.
        let len = self.adapted_len as usize;
        let new = !self.adapted_order[..len].contains(&winner);
        if len < self.adapted_order.len() {
            self.adapted_order[len] = winner;
            self.adapted_len += 1;
        }
        if new {
            for (&id, th) in self.adapted_order[..self.adapted_len as usize].iter().zip(thresholds) {
                self.resistance_mults[id as usize] = 1. - th.damage_resistance;
            }
            self.recent_damage.fill(0.);
        }
    }
}

/// Each pool rounds once. Its recorded type weights retain the unrounded channel ratios.
#[derive(Default)]
struct Channels {
    values: [f32; CHANNELS],
    base: f64,
    share: f64,
    total: f32,
    before_armor: f32,
    after_armor: f32,
    dominant: usize,
}

#[wfsim_gas_macro::metered]
impl Channels {
    fn add(&mut self, ty: DamageType, share: f64, base: f64, adapted: f32, armored: f32, value: f32) {
        self.share += share;
        self.base += base;
        self.before_armor += adapted;
        self.after_armor += armored;
        self.total += value;
        self.values[ty as usize] = value;
        if value > self.values[self.dominant] { self.dominant = ty as usize; }
    }

    fn record(&self, mut part: Portion, raw: f64, by_type: Option<&mut DamageVector>) -> Portion {
        if self.total > 0. {
            if let Some(out) = by_type {
                let weight = self.values.iter().map(|&v| f64::from(v)).sum::<f64>();
                for ty in DamageType::ALL {
                    out.add(ty, part.effective * f64::from(self.values[ty as usize]) / weight);
                }
            }
            part.dtype = DamageType::ALL[self.dominant];
            part.share = self.share;
            part.column = self.base / (raw * self.share);
            part.armor = f64::from(self.after_armor / self.before_armor);
            part.attenuation = part.effective / (self.base * part.guardian * part.armor * part.virus_amp
                * part.disrupt_amp * part.pool_remaining);
        }
        part
    }
}

#[wfsim_gas_macro::metered]
impl TargetState {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sentient_pools(&mut self, p: &Foe, adapt: &SentientAdaptation, raw: f64, passed: f64,
        guardian: f64, shares: TypeShares, armor: f64, ignores_armor: bool, mit: &Mitigation, gate: f64,
        drain: f64, mut by_type: Option<&mut DamageVector>) -> (Portion, Portion, f64) {
        let mut shield = Channels::default();
        let mut health = Channels::default();
        let armor_mult = if ignores_armor { 1. } else { 1. - scaling::armor_damage_reduction(armor) as f32 };
        let persistent = if p.persistent_spawn_squad.is_some() { 0.25 } else { 1. };
        let carried = passed / (raw * guardian);
        let bypass = |ty| matches!(ty, DamageType::Toxin | DamageType::True);
        let base = |ty| if shares.shaped() { p.type_mods.faction.get(ty) } else { 1. };
        let shares = if shares.shaped() { shares } else { TypeShares::single(DamageType::Impact) };
        let mut shield_accum = [0.0_f32; CHANNELS];
        if self.shield > 0. {
            for ty in shares.positive_types().filter(|&ty| !bypass(ty)) {
                let id = native_id(ty);
                let share = shares.share(ty);
                let mut value = (passed * share) as f32 * base(ty) as f32;
                if !adapt.health_only { value *= self.sentient.multiplier(id); }
                shield_accum[id] += value;
                shield.add(ty, carried * share, raw * carried * share * base(ty), value, value,
                    value * persistent * mit.disrupt_amp as f32);
            }
        }
        let to_shield = f64::from((shield.total + 0.5).floor());
        let taken = to_shield.min(self.shield);
        let cap = if to_shield > 0. { taken / to_shield } else { 1. };
        if cap > 0. {
            for (id, &value) in shield_accum.iter().enumerate() {
                if value > 0. { self.sentient.accumulate(id, value * cap as f32); }
            }
        }
        let overflow = if self.shield > 0. { (1. - cap) * gate } else { 1. };
        for ty in shares.positive_types() {
            let id = native_id(ty);
            let share = shares.share(ty) * drain * if bypass(ty) { 1. } else { overflow };
            if share <= 0. { continue; }
            let adapted = (passed * share) as f32 * base(ty) as f32 * self.sentient.multiplier(id);
            self.sentient.accumulate(id, adapted);
            let armored = if matches!(ty, DamageType::True | DamageType::Cinematic) { adapted } else { adapted * armor_mult };
            let resisted = if ty == DamageType::True { armored } else { armored * persistent };
            health.add(ty, carried * share, raw * carried * share * base(ty), adapted, armored, resisted * mit.virus_amp as f32);
        }
        let mut deduction = f64::from((health.total + 0.5).floor());
        if p.mode != TargetMode::InfiniteHealth {
            deduction = self.sentient.clamp_health_deduction(self.health, self.max_health, deduction, &adapt.thresholds);
        }
        let sh = shield.record(Portion {
            pool: Pool::Shield, guardian, disrupt_amp: mit.disrupt_amp, pool_remaining: cap,
            effective: taken, ..Default::default()
        }, raw, by_type.as_deref_mut());
        let hp = health.record(Portion {
            pool: Pool::Health, guardian, virus_amp: mit.virus_amp, effective: deduction, ..Default::default()
        }, raw, by_type);
        (sh, hp, to_shield)
    }
}
