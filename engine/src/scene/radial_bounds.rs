// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{Prepared, Shape, Vec3};

/// Broad phase for the ray-enabled body distance, which measures in the
/// stored inverse transform and multiplies the result by its uniform scale.
#[derive(Debug, Clone, Copy)]
pub(super) struct RadialBounds {
    low: [f64; 3],
    high: [f64; 3],
}

const COORD_LIMIT: f64 = 4096.0;
const STRETCH: f64 = 17.0 / 16.0;

#[wfsim_gas_macro::metered]
impl RadialBounds {
    pub(super) fn prepare(proxies: &[Prepared]) -> Option<Self> {
        let mut bounds = Self { low: [f64::INFINITY; 3], high: [f64::NEG_INFINITY; 3] };
        for p in proxies.iter().filter(|p| p.proxy.ray_enabled) {
            let c = &p.collider;
            let center = p.center;
            if !(0.25..=4.0).contains(&c.scale) || !center.0.iter().all(|v| v.abs() <= COORD_LIMIT) {
                return None;
            }
            let a = c.inverse.0;
            let cols = [0, 1, 2].map(|i| Vec3([a[i] * c.scale, a[4 + i] * c.scale, a[8 + i] * c.scale]));
            // Gershgorin on (scale * inverse)^T (scale * inverse): the minimum
            // eigenvalue exceeds .987, hence inverse stretch is below 17/16.
            if !cols.iter().all(|v| (0.99..=1.01).contains(&v.dot(*v)))
                || ![(0, 1), (0, 2), (1, 2)].iter().all(|&(i, j)| cols[i].dot(cols[j]).abs() <= 0.001)
                || !c.inverse.point(center).0.iter().all(|v| v.abs() <= 1e-6)
            {
                return None;
            }
            let extent = match c.shape {
                Shape::Box { half_extents: [x, y, z] } => (x + y) + z,
                shape => { let (r, half) = shape.radius_and_half_height(); r + half }
            };
            if !(0.0..=COORD_LIMIT).contains(&extent) { return None; }
            // With the checked scale, row norms, translations and query range,
            // the affine dot products round by <1e-9 per component. Include
            // the checked centre residual and outward rounding of these bounds.
            let reach = STRETCH * (c.scale * extent) + 0.001;
            for (i, v) in center.0.into_iter().enumerate() {
                bounds.low[i] = bounds.low[i].min(v - reach);
                bounds.high[i] = bounds.high[i].max(v + reach);
            }
        }
        Some(bounds)
    }

    pub(super) fn query(point: Vec3, radius: f64) -> Option<Self> {
        if !(0.0..=COORD_LIMIT).contains(&radius) || !point.0.iter().all(|v| v.abs() <= COORD_LIMIT) {
            return None;
        }
        let reach = radius * STRETCH;
        Some(Self { low: point.0.map(|v| v - reach), high: point.0.map(|v| v + reach) })
    }

    pub(super) fn overlaps(self, other: Self) -> bool {
        self.high[0] >= other.low[0] && self.low[0] <= other.high[0]
            && self.high[2] >= other.low[2] && self.low[2] <= other.high[2]
            && self.high[1] >= other.low[1] && self.low[1] <= other.high[1]
    }
}
