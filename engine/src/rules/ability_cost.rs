// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cast and channel resource getters (DATA_SOURCES, R59 player strike).
#[derive(Clone, Copy)]
pub enum ResourceCost {
    Cast,
    Channel,
}

impl ResourceCost {
    pub fn resolve(self, base: f64, efficiency: f64, duration: f64) -> f64 {
        f64::from(self.with_bounds(base as f32, efficiency as f32, duration as f32, 0.25, 1.75))
    }

    fn with_bounds(self, base: f32, efficiency: f32, duration: f32, low: f32, high: f32) -> f32 {
        let factor = 2.0 - efficiency;
        let factor = match self {
            Self::Cast => factor,
            Self::Channel => factor / duration.max(0.01),
        };
        base * factor.max(low).min(high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_all_native_cost_getter_controls_bit_for_bit() {
        // Expected columns are cast for 6, 12, 25 units, then channel for the same bases.
        let cases: &[(f32, f32, f32, f32, [u32; 6])] = &[
            (1.0, 1.0, 0.25, 1.75, [0x40c00000, 0x41400000, 0x41c80000, 0x40c00000, 0x41400000, 0x41c80000]),
            (1.3, 1.0, 0.25, 1.75, [0x40866667, 0x41066667, 0x418c0001, 0x40866667, 0x41066667, 0x418c0001]),
            (1.0, 2.0, 0.25, 1.75, [0x40c00000, 0x41400000, 0x41c80000, 0x40400000, 0x40c00000, 0x41480000]),
            (1.3, 0.5, 0.25, 1.75, [0x40866667, 0x41066667, 0x418c0001, 0x41066667, 0x41866667, 0x420c0001]),
            (2.5, 1.0, 0.25, 1.75, [0x3fc00000, 0x40400000, 0x40c80000, 0x3fc00000, 0x40400000, 0x40c80000]),
            (-4.0, 0.5, 0.25, 1.75, [0x41280000, 0x41a80000, 0x422f0000, 0x41280000, 0x41a80000, 0x422f0000]),
            (1.0, 0.0, 0.25, 1.75, [0x40c00000, 0x41400000, 0x41c80000, 0x41280000, 0x41a80000, 0x422f0000]),
            (1.0, -1.0, 0.25, 1.75, [0x40c00000, 0x41400000, 0x41c80000, 0x41280000, 0x41a80000, 0x422f0000]),
            (1.8, 1.0, 0.5, 0.75, [0x40400000, 0x40c00000, 0x41480000, 0x40400000, 0x40c00000, 0x41480000]),
        ];
        for &(eff, duration, lo, hi, expected) in cases {
            for (i, kind) in [ResourceCost::Cast, ResourceCost::Channel].into_iter().enumerate() {
                for (j, base) in [6., 12., 25.].into_iter().enumerate() {
                    assert_eq!(kind.with_bounds(base, eff, duration, lo, hi).to_bits(), expected[i * 3 + j]);
                }
            }
        }
    }
}
