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
    fn advance(&mut self, frame: u64, dt: f32, recovery_seconds: f32) {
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
            // Rise immediately and recover with the controller smoothing time.
            if self.sum > self.smooth {
                self.smooth = self.sum;
                self.velocity = 0.;
            }
            let omega = 2. / recovery_seconds;
            let x = omega * dt;
            let decay = 1. / (1. + x * (1. + x * (0.48 + x * 0.235)));
            let change = self.smooth - self.sum;
            let step = (self.velocity + omega * change) * dt;
            self.velocity = (self.velocity - omega * step) * decay;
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
        self.advance(
            (now / dt + 1e-7).floor() as u64,
            dt as f32,
            profile.recovery_seconds,
        );
        let t = (level as f32 / profile.upper_level as f32).clamp(0., 1.);
        let dps = (health as f32 * (profile.dps_low + t * (profile.dps_high - profile.dps_low)))
            .max(profile.dps_floor);
        let rate = rules.rate.max(1.)
            * if rules.native_multishot {
                profile.native_pellet_factor
            } else {
                1.
            };
        let peak_fraction = profile.peak_fraction
            + t * (profile.peak_high.unwrap_or(profile.peak_fraction) - profile.peak_fraction);
        let knee = (health as f32 * peak_fraction).max(profile.peak_floor) / rate;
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
        f64::from((raw as f32 * (peak / raw as f32)) * scale)
    }
}

// ScaledLotusDamageController::PoolScale 0xe28ea0 and 0xe29086.
#[wfsim_gas_macro::metered]
pub(super) fn filtered(curves: &[crate::data::enemies::FilteredTierCurve],
    kind: super::target_state::HitKind, part: i32, amount: f64) -> f64 {
    let Some(curve) = curves.iter().find(|c| c.use_as_default ||
        (c.hit_types == 0 || c.hit_types & (1 << kind as u32) != 0)
            && c.hit_part.is_none_or(|p| p == part)
            || kind == super::target_state::HitKind::Script && c.apply_to_abilities) else { return amount };
    // The last slope extends from the preceding knot through the entire tail.
    let mut lower = 0.;
    let mut total = 0.;
    for &(upper, reduction) in curve.tiers.iter().take(curve.tiers.len().saturating_sub(1)) {
        let end = upper.min(amount as f32);
        total += (end - lower) * (1. - reduction);
        if end >= amount as f32 { return total.into(); }
        lower = end;
    }
    curve.tiers.last().map_or(amount, |&(_, reduction)|
        f64::from(total + (amount as f32 - lower) * (1. - reduction)))
}

#[derive(Clone, Default)]
pub(super) struct DamperWindow {
    start: f64,
    damage: f32,
}

#[wfsim_gas_macro::metered]
impl DamperWindow {
    // GolemHeads and GolemFull SubtractPools, 0x189b8f0 and 0x73ff50.
    pub(super) fn apply(&mut self, spec: crate::data::enemies::ExcessDamperSpec, now: f64, amount: f64) -> f64 {
        if now - self.start > f64::from(spec.window_seconds) {
            self.start = now;
            self.damage = 0.;
        }
        let mut hit = amount as f32;
        if (self.damage / spec.window_seconds).floor() > spec.threshold {
            hit = (hit * spec.scale).floor();
        }
        if hit > spec.threshold {
            hit = spec.threshold + ((hit - spec.threshold) * spec.scale).floor();
        }
        self.damage += hit;
        hit.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile() -> FixedAttenuation {
        FixedAttenuation {
            peak_fraction: 10.,
            peak_high: None,
            peak_floor: 1000.,
            dps_floor: 1000.,
            recovery_seconds: 2.,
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
    #[test]
    fn distinct_controller_bindings_replay_the_same_packet_sequence() {
        use crate::data::enemies::AttenuationSpec;
        for (path, head, expected) in [
            (
                "/Lotus/Types/Enemies/Acolytes/StrikerAcolyteAvatar",
                14985.,
                [10714., 2000., 1825., 1215.],
            ),
            (
                "/Lotus/Types/Enemies/Corpus/Lawyers/LawyerAscensionAvatarA",
                90000.,
                [10553., 10553., 44366., 10067.],
            ),
            (
                "/Lotus/Types/Enemies/NewWar/Archons/ArchonAmarAvatarPNW",
                90000.,
                [2069., 1667., 1470., 726.],
            ),
        ] {
            let binding = serde_norway::from_str(&format!("fixed_post_crit: {path}")).unwrap();
            let AttenuationSpec::Fixed {
                fixed_post_crit: profile,
            } = binding
            else {
                panic!("{path}")
            };
            let mut history = PoolHistory::default();
            let rules = super::super::WeaponDamageRules {
                rate: 2.,
                ..1.0.into()
            };
            let mut hits = [0.; 5];
            for (frame, raw) in [12000., 12000., 12000., 12000., head]
                .into_iter()
                .enumerate()
            {
                hits[frame] = history
                    .damage(raw, frame as f64 / 60., rules, profile, 100, 20000.)
                    .round();
            }
            let shotgun = super::super::WeaponDamageRules {
                rate: 4.,
                native_multishot: true,
                ..rules
            };
            let fourth = history
                .damage(12000., 5. / 60., shotgun, profile, 100, 20000.)
                .round();
            assert_eq!([hits[0], hits[3], hits[4], fourth], expected, "{path}");
        }
    }

    #[test]
    fn legacyte_scales_the_peak_independently_of_the_dps_budget() {
        use crate::data::enemies::{all, AttenuationSpec};
        let unit = all()
            .into_iter()
            .find(|unit| unit.id == "legacyte")
            .unwrap();
        let Some(AttenuationSpec::Fixed {
            fixed_post_crit: profile,
        }) = unit.attenuation
        else {
            panic!("Legacyte profile")
        };
        for (level, health, knee) in [
            (1, 7500., 460000.),
            (150, 10000000., 1750000.),
            (300, 10000000., 500000.),
        ] {
            let raw = 100000.;
            let actual = PoolHistory::default().damage(raw, 0., 1.0.into(), profile, level, health);
            let expected = raw / (1. + raw / knee);
            assert_eq!(actual.round(), expected.round(), "level {level}");
        }

        let shotgun = super::super::WeaponDamageRules {
            rate: 4.,
            native_multishot: true,
            ..1.0.into()
        };
        let knee = 460000. / (4. * 0.70);
        let raw = 100000.;
        let predicted = raw / (1. + raw / knee);
        let actual = PoolHistory::default().damage(raw, 0., shotgun, profile, 65, 7500.);
        assert_eq!(actual.round(), predicted.round());
    }
    #[test]
    fn rate_ten_boundary_with_ten_thousand_exposed_health() {
        let rules = super::super::WeaponDamageRules {
            rate: 10.,
            ..1.0.into()
        };
        for (raw, expected) in [(199837712., 9999.), (199837728., 10000.)] {
            let hit = PoolHistory::default().damage(raw, 0., rules, profile(), 100, 10000.);
            assert_eq!(hit.round(), expected);
        }
    }

    #[test]
    fn ascension_sister_uses_absolute_peak_floor() {
        use crate::data::enemies::AttenuationSpec;
        let binding = serde_norway::from_str(
            "fixed_post_crit: /Lotus/Types/Enemies/Corpus/Lawyers/LawyerAscensionAvatarA",
        )
        .unwrap();
        let AttenuationSpec::Fixed {
            fixed_post_crit: profile,
        } = binding
        else {
            panic!()
        };
        let rules = super::super::WeaponDamageRules {
            rate: 2.,
            ..1.0.into()
        };
        assert_eq!(
            PoolHistory::default()
                .damage(25000., 0., rules, profile, 55, 250000.)
                .round(),
            19444.
        );
    }
}
