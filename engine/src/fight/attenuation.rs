// SPDX-License-Identifier: AGPL-3.0-or-later
//! Post-critical pool attenuation. Controls A1–A9 and S3, ACOLYTE-ATTENUATION-01.
use crate::data::enemies::FixedAttenuation;

#[derive(Clone)]
pub(super) struct PoolHistory {
    buckets: [f32; 64],
    cursor: usize,
    frame: u64,
    sum: f32,
    pending: f32,
    smooth: f32,
    velocity: f32,
}

#[wfsim_gas_macro::metered]
impl Default for PoolHistory {
    fn default() -> Self {
        Self {
            buckets: [0.; 64],
            cursor: 0,
            frame: 0,
            sum: 0.,
            pending: 0.,
            smooth: 0.,
            velocity: 0.,
        }
    }
}

#[wfsim_gas_macro::metered]
impl PoolHistory {
    fn advance(&mut self, frame: u64, dt: f32) {
        if self.pending == 0. && self.sum == 0. && self.smooth == 0. && self.velocity == 0. {
            self.frame = frame;
            self.cursor = ((frame as f64 * f64::from(dt) * 64.).floor() as u64 % 64) as usize;
        }
        while self.frame < frame {
            self.frame += 1;
            let bucket = ((self.frame as f64 * f64::from(dt) * 64.).floor() as u64 % 64) as usize;
            while self.cursor != bucket {
                self.cursor = (self.cursor + 1) % 64;
                self.sum -= self.buckets[self.cursor];
                self.buckets[self.cursor] = 0.;
            }
            self.buckets[self.cursor] += self.pending;
            self.sum = (self.sum + self.pending).max(0.);
            self.pending = 0.;
            // Critically damped response with a two-second smoothing time.
            if self.sum > self.smooth {
                self.smooth = self.sum;
                self.velocity = 0.;
            }
            let decay = 1. / (1. + dt * (1. + dt * (0.48 + dt * 0.235)));
            let change = self.smooth - self.sum;
            let step = (self.velocity + change) * dt;
            self.velocity = (self.velocity - step) * decay;
            self.smooth = self.sum + (change + step) * decay;
        }
    }

    pub(super) fn damage(
        &mut self,
        raw: f64,
        now: f64,
        rules: super::WeaponDamageRules,
        profile: FixedAttenuation,
        level: u32,
        health: f64,
    ) -> f64 {
        if raw <= 0. {
            return 0.;
        }
        let dt = rules.frame_seconds;
        self.advance((now / dt + 1e-7).floor() as u64, dt as f32);
        let t = (level as f32 / profile.upper_level as f32).clamp(0., 1.);
        let dps = (health as f32 * (profile.dps_low + t * (profile.dps_high - profile.dps_low)))
            .max(1000.);
        let rate = rules.rate.max(1.)
            * if rules.native_multishot {
                profile.native_pellet_factor
            } else {
                1.
            };
        let knee = (health as f32 * profile.peak_fraction).max(1000.) / rate;
        let ratio = raw as f32 / knee;
        let peak = ratio / (1. + ratio) * knee;
        let incoming = peak.round();
        let prev = self.pending;
        self.pending += incoming;
        let mut scale = 1.0f32;
        if (prev + incoming) / dt as f32 > dps {
            scale = scale.min(dps / self.sum.max(self.smooth));
            if prev > 0. {
                scale = scale.min(dps / (self.sum + prev));
            }
        }
        f64::from(peak * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> FixedAttenuation {
        FixedAttenuation {
            peak_fraction: 10.,
            dps_low: 1.,
            dps_high: 0.3,
            upper_level: 100,
            native_pellet_factor: 0.25,
        }
    }
    #[test]
    fn simultaneous_pellets_and_post_burst_decay_match_client_controls() {
        let mut pool = PoolHistory::default();
        let rules = super::super::WeaponDamageRules {
            rate: 2.,
            ..1.0.into()
        };
        for expected in [9091., 6000., 3000., 2000.] {
            assert_eq!(
                pool.damage(10000., 0., rules, profile(), 100, 20000.)
                    .round(),
                expected
            );
        }
        for (time, expected) in [
            (0.5, 818.),
            (0.95, 818.),
            (1.05, 819.),
            (1.5, 899.),
            (2., 1112.),
            (3., 2014.),
            (4.5, 6015.),
        ] {
            let mut pool = PoolHistory::default();
            pool.damage(50000., 0., 1.0.into(), profile(), 100, 10000.);
            let observed = pool.damage(10000., time, 1.0.into(), profile(), 100, 10000.);
            assert_eq!(observed.round(), expected, "probe at {time}");
        }
    }
}
