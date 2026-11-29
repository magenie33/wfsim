// SPDX-License-Identifier: AGPL-3.0-or-later
//! Continuous fire-rate spooling rules, separate from projectile emission.

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(from = "SustainedFireRateSerde")]
pub enum SustainedFireRate {
    Native(NativeContinuousRate),
    Assumed { start: f64, end: f64, over_shots: f64 },
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum SustainedFireRateSerde {
    Native(NativeContinuousRate),
    Curved {
        start: f64,
        end: f64,
        over_shots: f64,
        curve: ContinuousConsumer,
    },
    Assumed {
        start: f64,
        end: f64,
        over_shots: f64,
    },
}

#[wfsim_gas_macro::metered]
impl From<SustainedFireRateSerde> for SustainedFireRate {
    fn from(raw: SustainedFireRateSerde) -> Self {
        match raw {
            SustainedFireRateSerde::Native(s) => Self::Native(s),
            SustainedFireRateSerde::Curved { start, end, over_shots, curve } => {
                Self::Native(NativeContinuousRate {
                    native_consumer: curve,
                    ContinuousFireRateAtten: [start as f32, end as f32],
                    ContinuousMaxShots: over_shots.round().max(1.0) as u32,
                })
            }
            SustainedFireRateSerde::Assumed { start, end, over_shots } => {
                Self::Assumed { start, end, over_shots }
            }
        }
    }
}

#[allow(non_snake_case)]
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeContinuousRate {
    pub native_consumer: ContinuousConsumer,
    pub ContinuousFireRateAtten: [f32; 2],
    pub ContinuousMaxShots: u32,
}

/// Spool progression route for continuous fire-rate ramping.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinuousConsumer { AutomaticZeroDurationRefire }

#[wfsim_gas_macro::metered]
impl NativeContinuousRate {
    /// Linearly interpolates fire rate between start and end attenuation across shots.
    pub fn rate(self, modified_rps: f32, counter: u32) -> f32 {
        let progress = counter.min(self.ContinuousMaxShots) as f32 / self.ContinuousMaxShots.max(1) as f32;
        let [start, end] = self.ContinuousFireRateAtten;
        let span = end - start;
        let ramp = span * progress;
        modified_rps * (start + ramp)
    }

    pub fn entry_counter(self, prior_cycles: f64) -> u32 {
        match self.native_consumer {
            ContinuousConsumer::AutomaticZeroDurationRefire => (prior_cycles as u32).saturating_mul(2).min(self.ContinuousMaxShots),
        }
    }

    /// Advances the spool counter for the refire interval following two fire updates.
    pub fn refire_counter(self, prior_cycles: f64) -> u32 { self.entry_counter(prior_cycles).saturating_add(2).min(self.ContinuousMaxShots) }
}

#[wfsim_gas_macro::metered]
impl SustainedFireRate {
    pub fn entry_factor(self, prior_cycles: f64) -> f64 {
        match self {
            Self::Native(s) => s.rate(1.0, s.entry_counter(prior_cycles)) as f64,
            Self::Assumed { start, end, over_shots } if over_shots > 0.0 => start + (end - start) * (prior_cycles / over_shots).min(1.0),
            _ => 1.0,
        }
    }

    pub fn refire_rate(self, modified_rps: f64, prior_cycles: f64) -> f64 {
        match self {
            Self::Native(s) => s.rate(modified_rps as f32, s.refire_counter(prior_cycles)) as f64,
            _ => modified_rps * self.entry_factor(prior_cycles),
        }
    }

    pub fn display_span(self) -> (f64, f64, f64) {
        match self {
            Self::Native(s) => (s.ContinuousFireRateAtten[0] as f64, s.ContinuousFireRateAtten[1] as f64, s.ContinuousMaxShots as f64 / 2.0),
            Self::Assumed { start, end, over_shots } => (start, end, over_shots),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[wfsim_gas_macro::metered]
    fn continuous_spool_ramps_rate_monotonically_to_ceiling() {
        let spool = NativeContinuousRate { native_consumer: ContinuousConsumer::AutomaticZeroDurationRefire,
            ContinuousFireRateAtten: [0.3, 1.0], ContinuousMaxShots: 12 };
        let rps = 320.0_f32 * (1.0_f32 / 60.0_f32);
        let first = spool.rate(rps, 0);
        let mid = spool.rate(rps, 6);
        let full = spool.rate(rps, 12);
        let beyond = spool.rate(rps, 20);
        assert!((first - rps * 0.3_f32).abs() < 1e-5);
        assert!(mid > first && mid < full);
        assert!((full - rps).abs() < 1e-5);
        assert_eq!(full.to_bits(), beyond.to_bits());
        assert_eq!(spool.entry_counter(0.0), 0);
        assert_eq!(spool.refire_counter(0.0), 2);
        assert!(spool.refire_counter(5.0) > spool.entry_counter(5.0));
    }
}
