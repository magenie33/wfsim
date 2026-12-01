// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kinematic flight, wave sweep growth, restitution reflection and bounce seek.

/// Linear capsule sweep growth along flight time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveResize {
    pub initial_radius_m: f32,
    pub final_radius_m: f32,
    pub resize_duration_seconds: f32,
    pub initial_height_m: f32,
    pub final_height_m: f32,
    pub box_half_extents_m: Option<[f32; 3]>,
    pub initial_life_seconds: f32,
    pub life_per_hit_seconds: f32,
}

/// Forward cone target acquisition on bounce.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BounceSeek {
    pub cone_deg: f32,
    pub range_m: f32,
}

/// Per-form kinematic flight, collision, fuse and bounce parameters.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BallisticsRuntime {
    pub infinite_puncture_depth: bool,
    pub max_life_seconds: f32,
    pub initial_speed_mps: f32,
    pub max_speed_mps: f32,
    pub min_speed_mps: f32,
    pub accel_mps2: f32,
    pub gravity_multiplier: f32,
    pub gravity_delay_seconds: f32,
    pub arming_distance_m: f32,
    pub explode_on_impact: bool,
    pub explode_on_expiry: bool,
    pub free_avatar_pierce: bool,
    pub can_bounce: bool,
    pub max_bounces: u16,
    pub restitution_normal: f32,
    pub restitution_tangent: f32,
    pub wave_resize: Option<WaveResize>,
    pub bounce_seek: Option<BounceSeek>,
}

/// Initial projectile speed with `0.1x` floor.
#[wfsim_gas_macro::metered]
pub fn spawn_speed_mps(base_speed_mps: f32, speed_multiplier: f32) -> f32 {
    (base_speed_mps * speed_multiplier).max(base_speed_mps * 0.1_f32)
}

/// Projectile-speed upgrades can increase the kinematic ceiling but cannot lower it.
pub fn modified_max_speed(base: f32, multiplier: f32) -> f32 {
    base.max(base * multiplier)
}

/// One-tick float32 kinematic integration:
/// scalar acceleration + `0.001` threshold pre-gravity 3D `MaxSpeed` sphere clamp,
/// `-9.8` world gravity after `gravity_delay_seconds` floored at `-50.0` m/s, then `p + v * frame_seconds`.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub fn step_kinematic_flight(
    pos: [f32; 3],
    vel: [f32; 3],
    frame_seconds: f32,
    accel_mps2: f32,
    velocity_acceleration: f32,
    min_speed_mps: f32,
    max_speed_mps: f32,
    gravity_enabled: bool,
    gravity_multiplier: f32,
    gravity_delay_remaining_seconds: &mut f32,
) -> ([f32; 3], [f32; 3]) {
    let (mut vx, mut vy, mut vz) = (vel[0], vel[1], vel[2]);
    let v2 = (vx * vx + vy * vy) + vz * vz;
    let speed = libm::sqrtf(v2);
    let (ux, uy, uz) = if speed > 1.0e-6_f32 {
        let inv = 1.0_f32 / speed;
        (vx * inv, vy * inv, vz * inv)
    } else {
        (1.0_f32, 0.0_f32, 0.0_f32)
    };
    let mut new_speed =
        (speed + ((speed * velocity_acceleration) + accel_mps2) * frame_seconds).max(min_speed_mps);
    if max_speed_mps > 0.0_f32 {
        new_speed = new_speed.min(max_speed_mps);
    }
    if (speed - new_speed).abs() >= 0.001_f32 && new_speed >= 0.0_f32 {
        let delta = new_speed - speed;
        vx += delta * ux;
        vy += delta * uy;
        vz += delta * uz;
    }
    if gravity_enabled {
        if *gravity_delay_remaining_seconds > 0.0_f32 {
            *gravity_delay_remaining_seconds =
                (*gravity_delay_remaining_seconds - frame_seconds).max(0.0_f32);
        }
        if *gravity_delay_remaining_seconds <= 0.0_f32 {
            let dv_y = -9.8_f32 * (frame_seconds * gravity_multiplier);
            vy = (vy + dv_y).max(-50.0_f32);
        }
    }
    let next_pos = [
        pos[0] + vx * frame_seconds,
        pos[1] + vy * frame_seconds,
        pos[2] + vz * frame_seconds,
    ];
    (next_pos, [vx, vy, vz])
}

/// Linear radius and height interpolation along flight time.
#[wfsim_gas_macro::metered]
pub fn wave_dimensions(
    resize: WaveResize,
    elapsed_seconds: f32,
    size_multiplier: f32,
) -> (f32, f32) {
    let t = if resize.resize_duration_seconds > 0.0_f32 {
        (elapsed_seconds / resize.resize_duration_seconds).clamp(0.0_f32, 1.0_f32)
    } else {
        1.0_f32
    };
    let radius = (resize.initial_radius_m + (resize.final_radius_m - resize.initial_radius_m) * t)
        * size_multiplier;
    let height = (resize.initial_height_m + (resize.final_height_m - resize.initial_height_m) * t)
        * size_multiplier;
    (radius, height)
}

/// Decomposed normal/tangent restitution reflection.
#[wfsim_gas_macro::metered]
pub fn restitution_reflect(
    vel: [f32; 3],
    normal: [f32; 3],
    restitution_normal: f32,
    restitution_tangent: f32,
    elasticity_multiplier: f32,
) -> [f32; 3] {
    let en = (restitution_normal * elasticity_multiplier).clamp(0.0_f32, 1.0_f32);
    let et = (restitution_tangent * elasticity_multiplier).clamp(0.0_f32, 1.0_f32);
    let vn = vel[0] * normal[0] + vel[1] * normal[1] + vel[2] * normal[2];
    let vt = [
        vel[0] - vn * normal[0],
        vel[1] - vn * normal[1],
        vel[2] - vn * normal[2],
    ];
    [
        vt[0] * et - vn * en * normal[0],
        vt[1] * et - vn * en * normal[1],
        vt[2] * et - vn * en * normal[2],
    ]
}

/// Cone-gated `dist / cos(theta)` bounce seek score (minimum wins).
#[wfsim_gas_macro::metered]
pub fn bounce_seek_score(
    origin: [f32; 3],
    direction: [f32; 3],
    target: [f32; 3],
    seek: BounceSeek,
) -> Option<f32> {
    let dx = target[0] - origin[0];
    let dy = target[1] - origin[1];
    let dz = target[2] - origin[2];
    let dist_sq = (dx * dx + dy * dy) + dz * dz;
    if dist_sq <= 0.0_f32 || dist_sq > seek.range_m * seek.range_m {
        return None;
    }
    let dist = libm::sqrtf(dist_sq);
    let cos_theta = (dx * direction[0] + dy * direction[1] + dz * direction[2]) / dist;
    let cos_limit = libm::cosf(seek.cone_deg.clamp(0.0_f32, 180.0_f32) * f32::from_bits(0x3c8efa35));
    if cos_theta < cos_limit {
        return None;
    }
    if cos_theta > 1.0e-4_f32 {
        Some(dist / cos_theta)
    } else {
        Some(1.0e30_f32)
    }
}

/// Scalar flight under the kinematic speed update. Distance inside one
/// physics frame uses the velocity after that frame's acceleration/clamp.
#[derive(Clone, Copy)]
pub struct StraightFlight {
    initial: f32,
    minimum: f32,
    maximum: f32,
    acceleration: f32,
    frame: f64,
}

impl StraightFlight {
    pub fn from_profile(profile: &BallisticsRuntime, launch: f64, frame: f64) -> Option<Self> {
        if profile.initial_speed_mps <= 0.0 || launch <= 0.0 || frame <= 0.0 {
            return None;
        }
        let initial = launch as f32;
        let maximum = modified_max_speed(profile.max_speed_mps, initial / profile.initial_speed_mps);
        let flight = Self {
            initial,
            minimum: profile.min_speed_mps,
            maximum,
            acceleration: profile.accel_mps2,
            frame,
        };
        (flight.next(initial, frame) != initial).then_some(flight)
    }

    fn next(self, speed: f32, dt: f64) -> f32 {
        let v = (speed + self.acceleration * dt as f32).max(self.minimum);
        let v = if self.maximum > 0.0 {
            v.min(self.maximum)
        } else {
            v
        };
        if (v - speed).abs() < 0.001 {
            speed
        } else {
            v
        }
    }

    fn advance(self, end: f64, distance_limit: f64) -> (f64, f64) {
        let (mut t, mut distance, mut speed) = (0.0, 0.0, self.initial);
        while t < end && distance < distance_limit {
            let dt = self.frame.min(end - t);
            let next = self.next(speed, dt);
            let interval = if next == speed { end - t } else { dt };
            if next <= 0.0 {
                return (end, distance);
            }
            let elapsed = interval.min((distance_limit - distance) / f64::from(next));
            distance += f64::from(next) * elapsed;
            t += elapsed;
            if elapsed < interval {
                break;
            }
            speed = next;
        }
        (t, distance)
    }

    pub fn distance(self, time: f64) -> f64 {
        self.advance(time, f64::INFINITY).1
    }
    pub fn arrival(self, distance: f64, horizon: f64) -> f64 {
        self.advance(horizon, distance).0
    }
}

#[cfg(test)]
mod straight_tests {
    use super::*;

    #[test]
    fn arrival_uses_post_upgrade_launch_and_ceiling_with_native_minimum_and_acceleration() {
        let p = BallisticsRuntime {
            initial_speed_mps: 20.,
            min_speed_mps: 20.,
            max_speed_mps: 80.,
            accel_mps2: 20.,
            ..Default::default()
        };
        for (launch, start) in [(20., 20.), (32., 32.), (2., 19.6666667)] {
            let m = StraightFlight::from_profile(&p, launch, 1. / 60.).unwrap();
            let distance = m.distance(1.);
            assert!((distance - (start + 10.1666667)).abs() < 1e-4);
            assert!((m.arrival(distance, 5.) - 1.).abs() < 1e-7);
        }
        assert_eq!(modified_max_speed(80., 0.1), 80.);
        assert_eq!(modified_max_speed(80., 1.6), 128.);
    }
}
