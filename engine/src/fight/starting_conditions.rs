// SPDX-License-Identifier: AGPL-3.0-or-later
//! User-supplied target conditions at the opening of a custom fight.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct ExternalProc {
    pub ty: DamageType,
    pub stacks: usize,
    pub expiry: f64,
    pub next: f64,
    pub per_stack: f64,
}

#[wfsim_gas_macro::metered]
impl ExternalProc {
    pub(super) fn due(&self, until: f64) -> bool {
        let live = match self.ty {
            DamageType::Gas | DamageType::Electricity => self.next < self.expiry,
            _ => self.next <= self.expiry,
        };
        self.per_stack > 0. && self.next < until && live
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn spawn(foe: &Foe, at: crate::rules::space::Vec2) -> Body {
    let mut b = Body {
        irradiate: irradiate::SceneListener::default(), state: TargetState::spawn(foe, at),
        debuffs: DebuffState::default(), fallen: false,
    };
    let Some(c) = foe.starting_conditions.as_deref() else { return b };
    let d = &mut b.debuffs;
    d.fixed_types = c.fixed_types;
    d.extra_types = c.extra_types;
    d.canticle_armor_strip = c.armor_strip_pct / 100.;
    b.state.shield *= 1. - c.shield_strip_pct / 100.;
    for (name, s) in &c.statuses {
        let Some(ty) = DamageType::from_name(name) else {
            match name.as_str() {
                "lifted" if b.state.overguard <= 0. => d.lifted = Some(s.seconds),
                "knockdown" if b.state.overguard <= 0. => d.knockdown = Some(s.seconds),
                "frozen" if b.state.overguard <= 0. && !foe.cannot_be_frozen
                    && !foe.status_immunities.contains(&DamageType::Cold) => {
                    for _ in 0..TEN_STACK_CAP { d.apply_cold_to_target(&mut b.state, foe, 0., s.seconds / STATUS_DURATION); }
                    if d.frozen_until.is_some() { d.frozen_until = Some(s.seconds); }
                }
                "slowed" if b.state.overguard <= 0. && s.slow_pct > 0. => {
                    d.slow_fields.push((Seat::EXTERNAL, 0, s.seconds, 1. - s.slow_pct / 100.));
                }
                "sleep" if b.state.overguard <= 0. => {
                    d.sleep_until = s.seconds;
                    d.sleep_wake_health = Some(b.state.health * 0.5);
                }
                "stunned" if b.state.overguard <= 0. => d.stunned_until = s.seconds,
                "impaled" if b.state.overguard <= 0. => d.impaled_until = s.seconds,
                "microwave" => d.microwave_until = Some(s.seconds),
                _ => {}
            }
            continue;
        };
        if foe.status_immunities.contains(&ty) { continue }
        let general = foe.stack_caps.map_or(usize::MAX, |caps| caps.general);
        let ten = TEN_STACK_CAP.min(general);
        let n = usize::from(s.stacks);
        use super::debuffs::ProcStackKind as K;
        let (kind, cap) = match ty {
            DamageType::Viral => (K::Virus, ten),
            DamageType::Magnetic => (K::Disrupt, ten),
            DamageType::Radiation => (K::Confusion, ten),
            DamageType::Corrosive => (K::Corrosion, ten),
            DamageType::Void if foe.suppress_void_attractor => continue,
            DamageType::Void => (K::Attractor, 1),
            DamageType::Tau => (K::Tau, ten),
            DamageType::TauImpact => (K::TauImpact, ten),
            DamageType::TauPuncture => (K::TauPuncture, 8.min(general)),
            DamageType::TauSlash => (K::TauSlash, ten),
            DamageType::Impact => (K::Stagger, foe.stack_caps.map_or(STAGGER_CAP, |c| c.impact.min(STAGGER_CAP))),
            DamageType::Puncture => (K::Weakened, foe.stack_caps.map_or(WEAKENED_CAP, |c| c.puncture.min(WEAKENED_CAP))),
            DamageType::Cold => {
                for _ in 0..n.min(TEN_STACK_CAP) {
                    d.apply_cold_to_target(&mut b.state, foe, 0., s.seconds / STATUS_DURATION);
                }
                continue;
            }
            DamageType::True | DamageType::Cinematic => continue,
            _ => {
                let stacks = n.min(if matches!(ty, DamageType::Gas | DamageType::Blast) { ten } else { general });
                if stacks > 0 {
                    let next = match ty {
                        DamageType::Gas | DamageType::Electricity => 0.,
                        DamageType::Blast => s.seconds,
                        _ => 1.,
                    };
                    d.external.push(ExternalProc { ty, stacks, expiry: s.seconds, next, per_stack: s.damage_per_tick });
                }
                continue;
            }
        };
        for _ in 0..n.min(cap) { d.push_proc_stack(kind, s.seconds, cap, 0.); }
    }
    b.state.sync_shield_block(foe, 0., d);
    b
}

#[wfsim_gas_macro::metered]
impl DebuffState {
    pub(super) fn external_stacks(&self, ty: DamageType) -> usize {
        self.external.iter().find(|s| s.ty == ty && s.expiry > self.pruned_at.unwrap_or(0.)).map_or(0, |s| s.stacks)
    }

    pub(super) fn external_heat_strip(&self, now: f64) -> f64 {
        let Some(s) = self.external.iter().find(|s| s.ty == DamageType::Heat) else { return 0. };
        let ramp = [0., 0.15, 0.30, 0.40, 0.50];
        let up = (heat_strip_steps(now.min(s.expiry), 0.5) as usize).min(4);
        let down = (heat_strip_steps((now - s.expiry).max(0.), HEAT_STRIP_DECAY_INTERVAL) as usize).min(4);
        ramp[up.saturating_sub(down)]
    }
}
