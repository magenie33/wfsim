// SPDX-License-Identifier: AGPL-3.0-or-later
//! WeaponChargedStateBehavior at neutral ammunition efficiency (PHANTASMA-CLUSTER-01).
#[derive(Clone, Copy)]
pub struct ClipCharge {
    pub seconds: f32,
    pub minimum_fraction: f32,
    pub minimum_multiplier: f32,
    pub maximum_multiplier: f32,
    pub clock_per_round: bool,
    pub debit_while_charging: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ChargeSample {
    pub earliest_release: f32,
    pub full_time: f32,
    pub elapsed: f32,
    pub spent: u32,
    pub multiplier: f32,
}

#[wfsim_gas_macro::metered]
impl ClipCharge {
    pub fn sample(self, capacity: u32, start: u32, rate: f32, elapsed: f32) -> ChargeSample {
        self.sample_with_entry(capacity, start, rate, elapsed, true)
    }

    pub fn sample_with_entry(self, capacity: u32, start: u32, rate: f32, elapsed: f32, debit_entry: bool) -> ChargeSample {
        assert!(start > 0 && start <= capacity && rate > 0.0);
        let capped = |n: u32| if self.maximum_multiplier > 0.0 {
            (n as f32).min(self.maximum_multiplier)
        } else { n as f32 };
        let rounds = capped(start);
        let full_time = self.seconds * if self.clock_per_round { rounds } else { 1.0 } / rate;
        let elapsed = elapsed.clamp(0.0, full_time);
        let maximum = if self.maximum_multiplier > 0.0 { self.maximum_multiplier } else { rounds };
        let multiplier = rounds.min(self.minimum_multiplier
            + (maximum - self.minimum_multiplier) * (elapsed / full_time));
        let spent = if self.debit_while_charging {
            let rounds_per_second = 1.0 / (full_time / capped(capacity));
            ((rounds_per_second * elapsed).ceil() as u32).max(1)
                .saturating_sub(u32::from(!debit_entry)).min(start)
        } else { 0 };
        ChargeSample { earliest_release: self.seconds * self.minimum_fraction / rate,
            full_time, elapsed, spent, multiplier }
    }

    pub fn per_round(seconds: f32) -> Self {
        Self { seconds, minimum_fraction: 1.0, minimum_multiplier: 1.0,
            maximum_multiplier: 0.0, clock_per_round: true, debit_while_charging: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_short_holds_spend_faster_as_the_clip_empties() {
        for (capacity, sequence) in [
            (11, &[2, 2, 3, 4][..]), (15, &[2, 2, 3, 3, 5]), (22, &[2, 2, 2, 3, 3, 4, 6]),
        ] {
            let charge = ClipCharge::per_round(0.0909);
            let elapsed = (0..8).fold(0.0_f32, |t, _| t + 1.0 / 60.0);
            let mut rounds = capacity;
            for &expected in sequence {
                let sample = charge.sample(capacity, rounds, 1.0, elapsed);
                assert_eq!(sample.spent, expected);
                assert!(sample.earliest_release <= sample.elapsed && sample.elapsed <= sample.full_time);
                rounds -= sample.spent;
            }
            assert_eq!(rounds, 0);
        }
    }

    #[test]
    fn zero_entry_cost_keeps_later_charge_debits_and_can_empty_the_clip() {
        let charge=ClipCharge::per_round(0.0909);
        for (capacity, costs) in [(11,&[1,1,1,2,2,4][..]),(22,&[1,1,1,1,1,1,2,2,2,3,4,3])] {
            let mut rounds=capacity;
            for &cost in costs {
                let sample=charge.sample_with_entry(capacity,rounds,1.,8./60.,false);
                assert_eq!(sample.spent,cost);
                rounds-=cost;
            }
            assert_eq!(rounds,0);
        }
    }

    #[test]
    fn equal_debits_can_produce_different_parent_damage() {
        let charge = ClipCharge::per_round(0.0909);
        for (rounds, expected_direct) in [(22, 36.0021_f32), (20, 35.90209)] {
            let sample = charge.sample(22, rounds, 1.0, 8.0 / 60.0);
            assert_eq!(sample.spent, 2);
            assert!((15.0 * sample.multiplier - expected_direct).abs() < 0.00001);
        }
    }
}
