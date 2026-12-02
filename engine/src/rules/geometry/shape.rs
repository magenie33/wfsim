// SPDX-License-Identifier: AGPL-3.0-or-later
use super::Vec3;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Sphere {
        radius: f64,
    },
    /// Inner segment along local Y; height excludes the two spherical caps.
    Capsule {
        radius: f64,
        height: f64,
    },
    /// Centered local box with half-extents `[dx/2, dy/2, dz/2]`.
    Box {
        half_extents: [f64; 3],
    },
}

#[wfsim_gas_macro::metered]
fn roots(a: f64, b: f64, c: f64) -> Option<[f64; 2]> {
    let discriminant = b * b - 4.0 * a * c;
    // A NaN discriminant yields two NaN roots, neither of which is forward.
    if a != 0.0 && discriminant >= 0.0 {
        let root = discriminant.sqrt();
        let divisor = 2.0 * a;
        Some([(-b - root) / divisor, (-b + root) / divisor])
    } else {
        None
    }
}

#[wfsim_gas_macro::metered]
impl Shape {
    pub fn radius_and_half_height(self) -> (f64, f64) {
        match self {
            Self::Sphere { radius } => (radius, 0.0),
            Self::Capsule { radius, height } => (radius, height * 0.5),
            Self::Box { half_extents: [hx, hy, hz] } => (hx.max(hz), hy),
        }
    }

    fn box_interval(half_extents: [f64; 3], origin: Vec3, direction: Vec3) -> Option<(f64, f64)> {
        if !half_extents.iter().all(|&h| h >= 0.0 && h.is_finite())
            || !origin.0.iter().chain(&direction.0).all(|v| v.is_finite())
            || direction.dot(direction) == 0.0
        {
            return None;
        }
        let (mut t_min, mut t_max) = (f64::NEG_INFINITY, f64::INFINITY);
        for (i, &h) in half_extents.iter().enumerate() {
            let p = origin.0[i];
            let d = direction.0[i];
            if d.abs() < 1e-15 {
                if p.abs() > h {
                    return None;
                }
            } else {
                let a = (-h - p) / d;
                let b = (h - p) / d;
                t_min = t_min.max(a.min(b));
                t_max = t_max.min(a.max(b));
                if t_min > t_max {
                    return None;
                }
            }
        }
        if t_max < 0.0 {
            return None;
        }
        let enter = t_min.max(0.0);
        Some((enter, t_max.max(enter)))
    }

    /// Entry and exit of one convex primitive, in the original ray parameter.
    pub fn interval(self, origin: Vec3, direction: Vec3) -> Option<(f64, f64)> {
        if let Self::Box { half_extents } = self {
            return Self::box_interval(half_extents, origin, direction);
        }
        self.round_interval::<true>(origin, direction)
    }

    /// Analytic reference for the native sphere/capsule/box query (EGEO-01 / E3D-ROSTER-01).
    /// An origin already inside returns zero. Direction retains its ray parameter.
    pub fn intersect(self, origin: Vec3, direction: Vec3) -> Option<f64> {
        if let Self::Box { half_extents } = self {
            return Self::box_interval(half_extents, origin, direction).map(|(enter, _)| enter);
        }
        self.round_interval::<false>(origin, direction).map(|(enter, _)| enter)
    }

    fn round_interval<const EXIT: bool>(self, origin: Vec3, direction: Vec3) -> Option<(f64, f64)> {
        let (radius, half) = self.radius_and_half_height();
        let direction_sq = direction.dot(direction);
        if radius < 0.0
            || half < 0.0
            || !radius.is_finite()
            || !half.is_finite()
            || direction_sq == 0.0
        {
            return None;
        }
        let [x, y, z] = origin.0;
        let [dx, dy, dz] = direction.0;
        let closest = Vec3([x, y - y.clamp(-half, half), z]);
        let closest_sq = closest.dot(closest);
        // A finite squared norm implies finite components. The clamp bounds
        // are finite, so a nonfinite y also makes the origin norm nonfinite.
        // Finite inputs can overflow a norm, so check the components in that case.
        if (!direction_sq.is_finite() || !closest_sq.is_finite())
            && !origin.0.iter().chain(&direction.0).all(|v| v.is_finite())
        {
            return None;
        }
        let radius_sq = radius * radius;
        let inside = closest_sq <= radius_sq;
        if inside && !EXIT {
            return Some((0.0, 0.0));
        }
        let mut best = f64::INFINITY;
        let mut exit = if inside { 0.0 } else { f64::NEG_INFINITY };
        // The local Y coordinate is monotone for every forward root.
        if half > 0.0 && !(y > half && dy >= 0.0 || y < -half && dy <= 0.0) {
            if let Some(ts) = roots(
                dx * dx + dz * dz,
                2.0 * (x * dx + z * dz),
                x * x + z * z - radius_sq,
            ) {
                for t in ts {
                    if t >= 0.0 && (y + dy * t).abs() <= half {
                        best = best.min(t);
                        if EXIT {
                            exit = exit.max(t);
                        }
                    }
                }
            }
        }
        // A sphere has one centre. Preserve both signed-zero centres when y itself is zero.
        let caps = [-half, half];
        let cap_count = if half == 0.0 && y != 0.0 { 1 } else { 2 };
        for &cap in &caps[..cap_count] {
            if half > 0.0 && (cap < 0.0 && y > -half && dy >= 0.0 || cap > 0.0 && y < half && dy <= 0.0) {
                continue;
            }
            let shifted = Vec3([x, y - cap, z]);
            let Some(ts) = roots(
                direction_sq,
                2.0 * shifted.dot(direction),
                shifted.dot(shifted) - radius_sq,
            ) else {
                continue;
            };
            for t in ts {
                let py = y + dy * t;
                if t >= 0.0
                    && (half == 0.0 || (cap < 0.0 && py <= -half) || (cap >= 0.0 && py >= half))
                {
                    best = best.min(t);
                    if EXIT {
                        exit = exit.max(t);
                    }
                }
            }
        }
        if inside {
            Some((0.0, exit))
        } else {
            best.is_finite().then_some((best, exit))
        }
    }
}
