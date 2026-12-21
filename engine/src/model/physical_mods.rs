use serde::Deserialize;
use crate::rules::damage::DamageType;

/// Stat brackets granted by the dominant modded physical damage type.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct PhysicalModBonus {
    #[serde(default)]
    pub fire_rate_bonus: f64,
    #[serde(default)]
    pub range_m: f64,
    #[serde(default)]
    pub status_chance_bonus: f64,
}

/// Physical MOD potency and the weapon's three physical-type stat grants.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PhysicalModSpec {
    pub multiplier: f64,
    #[serde(default)]
    pub impact: PhysicalModBonus,
    #[serde(default)]
    pub puncture: PhysicalModBonus,
    #[serde(default)]
    pub slash: PhysicalModBonus,
}

#[derive(Debug, Clone)]
pub struct PhysicalModBase {
    pub spec: PhysicalModSpec,
    /// Normal attack IPS fractions including innate valence, shared across forms.
    pub shares: [f32; 3],
}

#[wfsim_gas_macro::metered]
impl PhysicalModBase {
    /// InfLichMeleeHammer.lua PROTO 0 compares unquantized GetDamagePct values.
    pub fn bonus(&self, physical: &[(DamageType, f64)]) -> PhysicalModBonus {
        let mut channels = self.shares;
        for (value, ty) in channels.iter_mut().zip([DamageType::Impact, DamageType::Puncture, DamageType::Slash]) {
            let bonus = physical.iter().find(|(t, _)| *t == ty).map_or(0.0, |(_, v)| *v as f32);
            *value *= (1.0 + bonus).max(0.0);
        }
        let [impact, puncture, slash] = channels;
        if impact <= slash && puncture <= slash {
            self.spec.slash
        } else if slash < impact && puncture < impact {
            self.spec.impact
        } else {
            self.spec.puncture
        }
    }
}
