// SPDX-License-Identifier: AGPL-3.0-or-later
//! 3D spherical bullet attractors (`RadiantBulletAttractor` for Void status and
//! `TnPriestSpearBulletAttractor` for Scourge): trace capture and secondary ray
//! reissue, plus tick-stepped physical projectile steering and contact memory.
use super::{BodyHit, Flight, Impact, Ray, Scene, SurfaceBend, Vec3};
use crate::model::{BallisticsRuntime, Ricochet};

/// Native `AutoTargetPart` enum (`0x27a1620`) carried by `ProjectileAttractor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttractorPart {
    Torso,
    Head,
    #[default]
    AnyPart,
}

/// Live 3D spherical bullet attractor attached to an enemy body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveAttractor {
    pub body: usize,
    pub radius_m: f64,
    pub strength: f64,
    pub part: AttractorPart,
    pub enforce_min_speed: bool,
    pub lifespan_remaining: f64,
}

/// Near-then-far ray-sphere intersection (`0x14c0aa0`) for a unit direction.
#[wfsim_gas_macro::metered]
pub(crate) fn ray_sphere_near_far(origin_relative: Vec3, dir: Vec3, radius: f64) -> Option<f64> {
    if radius <= 0.0 {
        return None;
    }
    let b = origin_relative.dot(dir);
    let c = origin_relative.dot(origin_relative) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = libm::sqrt(disc);
    let near = -b - s;
    if near >= 0.0 {
        Some(near)
    } else {
        let far = -b + s;
        (far >= 0.0).then_some(far)
    }
}

/// Moving-sphere entry test (`0xbbd9e0`): returns `Some(0.0)` when starting
/// inside the sphere with a forward exit, or `Some(t)` with `0 <= t <= step`.
#[wfsim_gas_macro::metered]
pub(crate) fn moving_sphere_entry(
    origin_relative: Vec3,
    dir: Vec3,
    step: f64,
    radius: f64,
) -> Option<f64> {
    if radius <= 0.0 || step < 0.0 {
        return None;
    }
    let r_sq = radius * radius;
    let b = origin_relative.dot(dir);
    let c = origin_relative.dot(origin_relative) - r_sq;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = libm::sqrt(disc);
    let near = -b - s;
    let far = -b + s;
    if c <= 0.0 {
        (far >= 0.0).then_some(0.0)
    } else if near >= 0.0 && near <= step {
        Some(near)
    } else {
        None
    }
}

/// Spherical trace capture (`0x9e71c0`): returns `(capture_point, travel)` when
/// the ray starts inside the sphere or crosses it at `0 <= t < length`.
#[wfsim_gas_macro::metered]
pub(crate) fn trace_capture_point(
    origin: Vec3,
    dir: Vec3,
    length: f64,
    center: Vec3,
    radius: f64,
) -> Option<(Vec3, f64)> {
    if radius <= 0.0 || length <= 0.0 {
        return None;
    }
    let relative = origin.minus(center);
    let inside = relative.dot(relative) <= radius * radius;
    let root = ray_sphere_near_far(relative, dir, radius);
    let valid = root.filter(|&t| t >= 0.0 && t < length);
    if !inside && valid.is_none() {
        return None;
    }
    if !inside {
        let t = valid.unwrap();
        Some((origin.along(dir, t), t))
    } else {
        let exit_t = valid.unwrap_or(length);
        let mid_t = exit_t * 0.5;
        Some((origin.along(dir, mid_t), mid_t))
    }
}

/// Rotate unit direction `dir` toward `target_dir` by angle `angle` radians in
/// the shortest-arc plane.
#[wfsim_gas_macro::metered]
fn rotate_toward(dir: Vec3, target_dir: Vec3, angle: f64) -> Vec3 {
    let cosine = dir.dot(target_dir).clamp(-1.0, 1.0);
    let full_angle = libm::acos(cosine);
    if full_angle <= 1e-12 || angle <= 0.0 {
        return dir;
    }
    if angle >= full_angle - 1e-12 {
        return target_dir;
    }
    let tangent = target_dir
        .along(dir, -cosine)
        .normalized()
        .unwrap_or_else(|| {
            let axis = if dir.0[1].abs() < 0.9 {
                Vec3([0.0, 1.0, 0.0])
            } else {
                Vec3([1.0, 0.0, 0.0])
            };
            axis.along(dir, -axis.dot(dir)).normalized().unwrap_or(dir)
        });
    let c = libm::cos(angle);
    let s = libm::sin(angle);
    Vec3(dir.0.map(|v| v * c))
        .along(tangent, s)
        .normalized()
        .unwrap_or(target_dir)
}

/// Secondary trace direction (`0x10bd200`): shortest-arc interpolation between
/// incoming unit `dir` and `normalize(target - start)` by `clamp(strength, 0, 1)`.
#[wfsim_gas_macro::metered]
pub(crate) fn redirect_direction(dir: Vec3, start: Vec3, target: Vec3, strength: f64) -> Vec3 {
    let Some(target_dir) = target.minus(start).normalized() else {
        return dir;
    };
    let s = strength.clamp(0.0, 1.0);
    if s >= 1.0 {
        return target_dir;
    }
    if s <= 0.0 {
        return dir;
    }
    let angle = libm::acos(dir.dot(target_dir).clamp(-1.0, 1.0));
    rotate_toward(dir, target_dir, angle * s)
}

/// One-tick projectile steering (`0xc96b80` + `0xf14630`) toward `target`.
#[wfsim_gas_macro::metered]
pub(crate) fn steer_projectile_velocity(
    pos: Vec3,
    vel: Vec3,
    target: Vec3,
    weight: f64,
    instant_turn: bool,
    enforce_min_speed: bool,
    min_speed_floor: f64,
) -> Vec3 {
    let speed = vel.length();
    if speed <= 1e-6 || weight <= 0.0 {
        return vel;
    }
    let to_target = target.minus(pos);
    let r = to_target.length();
    if r <= 1e-6 {
        return vel;
    }
    let dir = Vec3(vel.0.map(|v| v / speed));
    let target_dir = Vec3(to_target.0.map(|v| v / r));
    let mut out_vel = if instant_turn {
        Vec3(target_dir.0.map(|v| v * speed))
    } else {
        let c = dir.dot(target_dir).clamp(-1.0, 1.0);
        let g = (1.0 - r.clamp(0.0, 4.0) * 0.25 + c).clamp(0.0, 1.0);
        let limit = (std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_4 * g) * weight;
        let relative_angle = libm::acos(c);
        let turn = relative_angle.clamp(-limit, limit);
        let steered_dir = rotate_toward(dir, target_dir, turn);
        let new_speed = speed * (1.0 - (0.5 - 0.5 * c).clamp(0.0, 0.5) * weight);
        Vec3(steered_dir.0.map(|v| v * new_speed))
    };
    if enforce_min_speed && min_speed_floor > 0.0 {
        let cur = out_vel.length();
        if cur > 1e-6 && cur < min_speed_floor {
            let scale = min_speed_floor / cur;
            out_vel = Vec3(out_vel.0.map(|v| v * scale));
        }
    }
    out_vel
}

#[wfsim_gas_macro::metered]
impl Scene {
    /// Capture sphere center (`attractor[+0x70]`) and aim target
    /// (`ProjectileAttractor::GetAimPoint`, `0x00a64ea0`) resolved by
    /// `AutoTargetPart` (`0x27a1620`). Bone-attached `Head`/`Torso` attractors
    /// center and aim at the matching proxy; `AnyPart` or a missing matching
    /// proxy leaves contact token `[pkt + 0x170] == 0`, attaching the sphere to
    /// victim root (`owner[+0xd0]`) while `GetAimPoint` falls back to `bounds_mid`.
    pub(crate) fn attractor_points(&self, body: usize, part: AttractorPart) -> Option<(Vec3, Vec3)> {
        let b = self.bodies.get(body)?;
        let bounds_mid = Vec3([
            (b.low.0[0] + b.high.0[0]) * 0.5,
            (b.low.0[1] + b.high.0[1]) * 0.5,
            (b.low.0[2] + b.high.0[2]) * 0.5,
        ]);
        let want = match part {
            AttractorPart::Head => Some(1u8),
            AttractorPart::Torso => Some(0u8),
            AttractorPart::AnyPart => None,
        };
        if let Some(part_id) = want {
            if let Some(p) = b
                .proxies
                .iter()
                .find(|p| p.proxy.ray_enabled && p.proxy.part == part_id)
            {
                return Some((p.center, p.center));
            }
        }
        Some((b.root, bounds_mid))
    }

    /// Apply active 3D spherical attractors to a trace, beam, or physical projectile.
    /// Returns `true` if a physical projectile entered an attractor sphere and was
    /// integrated through tick-stepped steering (including bounces).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_attractors(
        &self,
        flight: &mut Flight,
        phys_origin: Vec3,
        speed: Option<f64>,
        width: f64,
        max_distance: f64,
        pierce: f64,
        every_body: bool,
        eligible: &[bool],
        ballistics: Option<&BallisticsRuntime>,
        ricochet: Option<Ricochet>,
        attractors: &[ActiveAttractor],
    ) -> bool {
        if attractors.is_empty() {
            return false;
        }
        if let Some(initial_speed) = speed {
            if ballistics.is_some_and(|b| b.attractor_immune) {
                return false;
            }
            self.apply_projectile_attractors(
                flight,
                phys_origin,
                initial_speed,
                width,
                max_distance,
                pierce,
                every_body,
                eligible,
                ballistics,
                ricochet,
                attractors,
            )
        } else {
            self.apply_trace_attractors(
                flight,
                phys_origin,
                width,
                max_distance,
                pierce,
                every_body,
                eligible,
                attractors,
            );
            false
        }
    }

    /// Hitscan and continuous-beam spherical capture (`0x9e71c0`) and single-reissue
    /// secondary trace (`0x10bd200`, `+0xa2` prevents second recapture).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_trace_attractors(
        &self,
        flight: &mut Flight,
        phys_origin: Vec3,
        width: f64,
        max_distance: f64,
        pierce: f64,
        every_body: bool,
        eligible: &[bool],
        attractors: &[ActiveAttractor],
    ) {
        if attractors.is_empty() {
            return;
        }
        let Some(line) = flight.direction.normalized() else {
            return;
        };
        let wall_stop = self
            .wall_contact(phys_origin, line)
            .filter(|_| pierce < crate::rules::space::INFINITE_PUNCH_THROUGH_M)
            .map_or(max_distance, |(d, _)| d.min(max_distance));
        let primary_len = if !every_body {
            if let Some(stop) = flight.stopped_at {
                let stop_d = stop.minus(phys_origin).length();
                // Blocking contact strictly outside an attractor stops the ray before it;
                // use the full segment when stopped on an enemy inside an attractor so
                // `0x9e71c0` captures on entry before downstream hit handling.
                if flight.impacts.last().is_some_and(|imp| {
                    attractors.iter().any(|a| a.body == imp.body)
                }) {
                    wall_stop
                } else {
                    wall_stop.min(stop_d)
                }
            } else {
                wall_stop
            }
        } else {
            wall_stop
        };
        if primary_len <= 0.0 {
            return;
        }
        let mut selected: Option<(ActiveAttractor, Vec3, Vec3, f64)> = None;
        for &a in attractors {
            let Some((sphere_center, aim_point)) = self.attractor_points(a.body, a.part) else {
                continue;
            };
            if let Some((capture_point, capture_travel)) =
                trace_capture_point(phys_origin, line, primary_len, sphere_center, a.radius_m)
            {
                selected = Some((a, aim_point, capture_point, capture_travel));
                break;
            }
        }
        let Some((attractor, target_point, capture_point, capture_travel)) = selected else {
            return;
        };
        let secondary_dir = redirect_direction(line, capture_point, target_point, attractor.strength);
        let reissue_range = max_distance.min(10_000.0);

        // Keep only impacts strictly before sphere capture and carry their remaining budget.
        flight.impacts.retain(|imp| imp.travel < capture_travel);
        let mut already_hit = vec![false; self.bodies.len()];
        for imp in &flight.impacts {
            if imp.body < already_hit.len() {
                already_hit[imp.body] = true;
            }
        }
        let maximum = pierce.max(0.0) as f32;
        let mut accumulated = flight
            .impacts
            .last()
            .map_or(0.0_f32, |h| (maximum - h.remaining).max(0.0));

        let wall = self
            .wall_contact(capture_point, secondary_dir)
            .filter(|_| pierce < crate::rules::space::INFINITE_PUNCH_THROUGH_M)
            .filter(|(d, _)| *d <= reissue_range);
        let floor_d = super::projectiles::floor_distance(
            capture_point,
            secondary_dir,
            self.room_origin.0[1],
        );
        let mut sec_limit = reissue_range;
        let mut surface_stop = None;
        if let Some((wd, _)) = wall {
            sec_limit = wd;
            surface_stop = Some(capture_point.along(secondary_dir, wd));
        }
        if floor_d < sec_limit {
            sec_limit = floor_d;
            surface_stop = Some(capture_point.along(secondary_dir, floor_d));
        }

        flight.bends.push(SurfaceBend {
            point: capture_point,
            normal: secondary_dir,
            direction: secondary_dir,
            travel: capture_travel,
        });
        flight.stopped_at = None;

        let ray = Ray::plain(capture_point, secondary_dir, sec_limit, width * 0.5);
        let mut hits = Self::hits(&self.bodies, &self.bounds, Some(&self.soa), ray);
        hits.sort_by(BodyHit::cmp_entry);
        for hit in hits {
            if eligible.get(hit.body) != Some(&true) || already_hit[hit.body] {
                continue;
            }
            let point = capture_point.along(secondary_dir, hit.enter);
            let exit = capture_point.along(secondary_dir, hit.exit);
            let (remaining, continues) =
                Self::direct_crossing(hit.body, point, exit, maximum, &mut accumulated, every_body);
            let mut impact = self.direct_impact(hit, point, exit, 0.0, remaining);
            impact.travel = capture_travel + hit.enter;
            flight.impacts.push(impact);
            already_hit[hit.body] = true;
            if !continues {
                flight.stopped_at = Some(point);
                break;
            }
        }
        if flight.stopped_at.is_none() {
            flight.stopped_at = surface_stop;
        }
    }

    /// Tick-stepped physical projectile attraction (`0x9142a0` + `0xc96b80` +
    /// `0xf14630`), base (`+0xbb8`/`+0xbc0`) and wave (`+0x18b0`) contact memory,
    /// and `ClearHitEntitesOnContact` bounce resets.
    #[allow(clippy::too_many_arguments)]
    fn apply_projectile_attractors(
        &self,
        flight: &mut Flight,
        phys_origin: Vec3,
        initial_speed: f64,
        width: f64,
        max_distance: f64,
        pierce: f64,
        every_body: bool,
        eligible: &[bool],
        ballistics: Option<&BallisticsRuntime>,
        ricochet: Option<Ricochet>,
        attractors: &[ActiveAttractor],
    ) -> bool {
        let Some(line) = flight.direction.normalized() else {
            return false;
        };
        if initial_speed <= 1e-6 {
            return false;
        }
        let has_gravity = ballistics.is_some_and(|b| b.gravity_multiplier > 0.0);
        // Fast bail-out: if straight ballistic flight never touches any attractor sphere
        // before its stop/range, leave the precomputed straight trace untouched.
        if !has_gravity {
            let check_len = flight
                .stopped_at
                .map_or(max_distance, |p| p.minus(phys_origin).length().min(max_distance));
            let touches_any = attractors.iter().any(|a| {
                self.attractor_points(a.body, a.part).is_some_and(|(center, _)| {
                    moving_sphere_entry(phys_origin.minus(center), line, check_len, a.radius_m)
                        .is_some()
                })
            });
            if !touches_any {
                return false;
            }
        }

        let profile = ballistics.copied().unwrap_or_default();
        let wave_resize = profile.wave_resize;
        let instant_turn = profile.instant_turn;
        let is_wave = profile.is_wave_projectile || wave_resize.is_some();
        let clear_on_bounce = profile.clear_hit_entities_on_contact;
        let ricochet_walls = ricochet.filter(|r| r.reflects_from_surfaces);
        let mut bounces_left = usize::from(profile.max_bounces)
            .max(ricochet_walls.map_or(0, |r| r.bounces as usize));
        let max_flight_s = {
            let range_s = if max_distance.is_finite() {
                max_distance / initial_speed
            } else {
                self.input.maximum_flight_seconds
            };
            let life_s = if profile.max_life_seconds > 0.0 {
                f64::from(profile.max_life_seconds)
            } else {
                self.input.maximum_flight_seconds
            };
            range_s.min(life_s).min(self.input.maximum_flight_seconds)
        };
        let mut live_life = wave_resize
            .filter(|w| w.initial_life_seconds > 0.0)
            .map_or(max_flight_s, |w| f64::from(w.initial_life_seconds).min(max_flight_s));

        let mut pos = phys_origin;
        let mut vel = Vec3(line.0.map(|v| v * initial_speed));
        let mut gravity_delay = profile.gravity_delay_seconds;
        let mut time = 0.0;
        let mut travel = 0.0;
        let mut captured_by: Option<usize> = None;
        let mut ever_captured = false;
        let maximum = pierce.max(0.0) as f32;
        let mut accumulated = 0.0_f32;
        let n_bodies = self.bodies.len();
        let mut primary_hit_body: Option<usize> = None;
        let mut extra_hit_bodies = vec![false; n_bodies];
        let mut wave_hit_bodies = vec![false; n_bodies];

        let mut new_impacts: Vec<Impact> = Vec::new();
        let mut new_bends: Vec<SurfaceBend> = Vec::new();
        let mut stopped_at: Option<Vec3> = None;

        let frame_dt = self.input.frame_seconds.max(1.0 / 240.0);
        while time < live_life && travel < max_distance {
            let dt = frame_dt.min(live_life - time);
            let speed_now = vel.length();
            if speed_now <= 1e-4 {
                stopped_at = Some(pos);
                break;
            }
            let dir_now = Vec3(vel.0.map(|v| v / speed_now));
            let step_est = speed_now * dt;

            // Release capture when projectile leaves its current sphere.
            if let Some(idx) = captured_by {
                let a = attractors[idx];
                let still_in = self.attractor_points(a.body, a.part).is_some_and(|(c, _)| {
                    pos.minus(c).length() <= a.radius_m
                });
                if !still_in {
                    captured_by = None;
                }
            }
            // Acquire first eligible attractor intersected along this step (`0x16eb490`).
            if captured_by.is_none() {
                for (idx, a) in attractors.iter().enumerate() {
                    let Some((center, _)) = self.attractor_points(a.body, a.part) else {
                        continue;
                    };
                    if moving_sphere_entry(pos.minus(center), dir_now, step_est, a.radius_m)
                        .is_some()
                    {
                        captured_by = Some(idx);
                        if ever_captured {
                            // `0x14b7400`: re-capture clears `+0xbc0` extra list, keeps `+0xbb8` primary.
                            extra_hit_bodies.fill(false);
                        }
                        ever_captured = true;
                        break;
                    }
                }
            }
            // Steer captured projectile (`0xc96b80` + `0xf14630`).
            if let Some(idx) = captured_by {
                let a = attractors[idx];
                if let Some((_, target)) = self.attractor_points(a.body, a.part) {
                    let rem = (a.lifespan_remaining - time).max(0.0);
                    let scale = if a.lifespan_remaining > 0.0 {
                        (0.75 * rem).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let weight = (2.0 * dt * scale * a.strength * speed_now).min(1.0);
                    vel = steer_projectile_velocity(
                        pos,
                        vel,
                        target,
                        weight,
                        instant_turn,
                        a.enforce_min_speed,
                        initial_speed,
                    );
                }
            }
            // Apply kinematic acceleration and gravity after steering.
            if profile.accel_mps2 != 0.0
                || profile.velocity_acceleration != 0.0
                || profile.gravity_multiplier > 0.0
                || profile.min_speed_mps > 0.0
                || profile.max_speed_mps > 0.0
            {
                let v_f32 = vel.0.map(|v| v as f32);
                let (_, next_v) = crate::rules::geometry::ballistics::step_kinematic_flight(
                    [0.0; 3],
                    v_f32,
                    dt as f32,
                    profile.accel_mps2,
                    profile.velocity_acceleration,
                    profile.min_speed_mps,
                    profile.max_speed_mps,
                    profile.gravity_multiplier > 0.0,
                    profile.gravity_multiplier,
                    &mut gravity_delay,
                );
                vel = Vec3(next_v.map(f64::from));
            }

            let step_speed = vel.length();
            let Some(step_dir) = vel.normalized() else {
                stopped_at = Some(pos);
                break;
            };
            let step_len = (step_speed * dt).min(max_distance - travel);
            let (surface_d, surface_normal) = self.projectile_surface(pos, step_dir);
            let sweep_len = step_len.min(surface_d);
            let sweep_radius = if let Some(w) = wave_resize {
                let (r, _) =
                    crate::rules::geometry::ballistics::wave_dimensions(w, time as f32, 1.0);
                f64::from(r).max(width * 0.5)
            } else {
                width * 0.5
            };

            let ray = Ray::plain(pos, step_dir, sweep_len, sweep_radius);
            let mut hits = Self::hits(&self.bodies, &self.bounds, Some(&self.soa), ray);
            hits.sort_by(BodyHit::cmp_entry);
            let mut body_stopped = false;
            for hit in hits {
                if eligible.get(hit.body) != Some(&true) {
                    continue;
                }
                let suppressed = if is_wave {
                    wave_hit_bodies[hit.body]
                } else {
                    primary_hit_body == Some(hit.body) || extra_hit_bodies[hit.body]
                };
                if suppressed {
                    continue;
                }
                let point = pos.along(step_dir, hit.enter);
                let exit = pos.along(step_dir, hit.exit);
                let (remaining, continues) = Self::direct_crossing(
                    hit.body,
                    point,
                    exit,
                    maximum,
                    &mut accumulated,
                    every_body,
                );
                let hit_time = time + hit.enter / step_speed;
                let mut impact = self.direct_impact(hit, point, exit, hit_time, remaining);
                impact.travel = travel + hit.enter;
                new_impacts.push(impact);
                if is_wave {
                    wave_hit_bodies[hit.body] = true;
                } else if primary_hit_body.is_none() {
                    primary_hit_body = Some(hit.body);
                } else {
                    extra_hit_bodies[hit.body] = true;
                }
                if let Some(w) = wave_resize.filter(|w| w.life_per_hit_seconds > 0.0) {
                    live_life = (live_life + f64::from(w.life_per_hit_seconds)).min(max_flight_s);
                }
                if !continues {
                    // Blocking avatar bounce only when non-walls-only ricochet is configured.
                    if let Some(ric) = ricochet_walls.filter(|r| !r.walls_only && bounces_left > 0) {
                        let _ = ric;
                        if let Some(n) = self.surface_normal(impact) {
                            bounces_left -= 1;
                            travel += hit.enter;
                            time = hit_time;
                            let reflected = step_dir.along(n, -2.0 * step_dir.dot(n));
                            vel = Vec3(reflected.0.map(|v| v * step_speed));
                            new_bends.push(SurfaceBend {
                                point,
                                normal: n,
                                direction: reflected,
                                travel,
                            });
                            if clear_on_bounce {
                                primary_hit_body = None;
                                extra_hit_bodies.fill(false);
                                wave_hit_bodies.fill(false);
                            }
                            pos = point.along(reflected, 1e-5);
                            body_stopped = true;
                            break;
                        }
                    }
                    stopped_at = Some(point);
                    body_stopped = true;
                    break;
                }
            }
            if stopped_at.is_some() {
                break;
            }
            if body_stopped {
                // Reflected off a blocking body; proceed to next tick.
                continue;
            }
            if surface_d <= step_len {
                let hit_pos = pos.along(step_dir, surface_d);
                travel += surface_d;
                time += surface_d / step_speed;
                if bounces_left > 0 {
                    bounces_left -= 1;
                    let reflected_vel = if profile.can_bounce {
                        let next = crate::rules::geometry::ballistics::restitution_reflect(
                            vel.0.map(|v| v as f32),
                            surface_normal.0.map(|v| v as f32),
                            profile.restitution_normal,
                            profile.restitution_tangent,
                            1.0,
                        );
                        Vec3(next.map(f64::from))
                    } else {
                        let d = step_dir.along(surface_normal, -2.0 * step_dir.dot(surface_normal));
                        Vec3(d.0.map(|v| v * step_speed))
                    };
                    let reflected_dir = reflected_vel.normalized().unwrap_or(surface_normal);
                    vel = reflected_vel;
                    new_bends.push(SurfaceBend {
                        point: hit_pos,
                        normal: surface_normal,
                        direction: reflected_dir,
                        travel,
                    });
                    // `0xc3eee0`: `ClearHitEntitesOnContact` or wall-ricochet clears hit history.
                    if clear_on_bounce || ricochet_walls.is_some_and(|r| r.walls_only) {
                        primary_hit_body = None;
                        extra_hit_bodies.fill(false);
                        wave_hit_bodies.fill(false);
                    }
                    pos = hit_pos.along(reflected_dir, 1e-5);
                    continue;
                }
                stopped_at = Some(hit_pos);
                break;
            }
            pos = pos.along(step_dir, step_len);
            travel += step_len;
            time += dt;
        }
        if !ever_captured {
            return false;
        }
        flight.impacts = new_impacts;
        flight.bends = new_bends;
        flight.stopped_at = stopped_at.or(Some(pos));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_vec3_close(actual: Vec3, expected: [f64; 3], tol: f64) {
        for (i, &exp) in expected.iter().enumerate() {
            assert!(
                (actual.0[i] - exp).abs() <= tol,
                "axis {i}: got {}, expected {} (diff {})",
                actual.0[i],
                exp,
                (actual.0[i] - exp).abs(),
            );
        }
    }

    #[test]
    fn native_control_prime_boar_and_prime_burston_trace_capture() {
        let center = Vec3([0.0, 1.0, 10.0]);
        let dir = Vec3([0.0, 0.0, 1.0]);
        // PrimeBoar: 8 parallel rays at y=1 and y=2 into a 2 m ANY_PART sphere at (0, 1, 10).
        let x_offsets = [-1.5, -1.0, -0.5, 0.0, 0.25, 0.5, 1.0, 1.5];
        for &y in &[1.0, 2.0] {
            for &x in &x_offsets {
                let origin = Vec3([x, y, 0.0]);
                let (start, _) = trace_capture_point(origin, dir, 300.0, center, 2.0)
                    .expect("ray within 2 m sphere must be captured");
                let sec = redirect_direction(dir, start, center, 1.0);
                // Reissued ray must pass directly through (0, 1, 10) at distance 2.0 m.
                assert_vec3_close(start.along(sec, 2.0), center.0, 1e-6);
            }
        }
        // PrimeBurston control: y=2 ray hits sphere at z=8.2679491043, end at 300 m is (0, -148, 268.075592).
        let (start, _) = trace_capture_point(Vec3([0.0, 2.0, 0.0]), dir, 300.0, center, 2.0).unwrap();
        assert_vec3_close(start, [0.0, 2.0, 8.2679491043], 1e-6);
        let sec = redirect_direction(dir, start, center, 1.0);
        assert_vec3_close(sec, [0.0, -0.5, 0.8660254038], 1e-6);
        // Native Unicorn control uses float32 (`268.075592`), f64 gives `268.075570`.
        assert_vec3_close(start.along(sec, 300.0), [0.0, -148.0, 268.075592], 1e-4);
    }

    #[test]
    fn native_control_omicrus_instant_vs_zariman_gradual_steering() {
        let pos = Vec3([-1.0, 1.0, 10.0]);
        let target = Vec3([0.0, 1.0, 10.0]);
        let vel = Vec3([0.0, 0.0, 30.0]);
        // Omicrus (Nataruk) InstantTurn=true: snaps directly to +X at 30 m/s.
        let instant = steer_projectile_velocity(pos, vel, target, 1.0, true, false, 30.0);
        assert_vec3_close(instant, [30.0, 0.0, 0.0], 1e-6);
        // ZarimanPumpShotgun (Felarx) InstantTurn=false: matches (14.7117796, 0, 2.92635345).
        let gradual = steer_projectile_velocity(pos, vel, target, 1.0, false, false, 30.0);
        assert_vec3_close(gradual, [14.7117796, 0.0, 2.92635345], 1e-5);
        // EnforceMinSpeed=true (Scourge): restores floor speed 30 m/s while preserving direction.
        let floored = steer_projectile_velocity(pos, vel, target, 1.0, false, true, 30.0);
        assert!((floored.length() - 30.0).abs() < 1e-6);
        assert_vec3_close(
            floored.normalized().unwrap(),
            gradual.normalized().unwrap().0,
            1e-6,
        );
    }

    #[test]
    fn native_control_scourge_vs_radiant_radius_and_moving_sphere_tangency() {
        let origin = Vec3([0.0, 2.0, 0.0]);
        let dir = Vec3([0.0, 0.0, 1.0]);
        let head = Vec3([0.0, 2.0, 10.0]);
        let torso = Vec3([0.0, 1.0, 10.0]);
        // Scourge (1 m, HEAD): entry at z=9.0.
        let (scourge_start, _) = trace_capture_point(origin, dir, 20.0, head, 1.0).unwrap();
        assert_vec3_close(scourge_start, [0.0, 2.0, 9.0], 1e-6);
        // Radiant unresolved ANY_PART (2 m, torso): entry at z=8.267949.
        let (any_start, _) = trace_capture_point(origin, dir, 20.0, torso, 2.0).unwrap();
        assert_vec3_close(any_start, [0.0, 2.0, 8.2679491043], 1e-6);
        // Radiant resolved HEAD (2 m, head): entry at z=8.0.
        let (head_start, _) = trace_capture_point(origin, dir, 20.0, head, 2.0).unwrap();
        assert_vec3_close(head_start, [0.0, 2.0, 8.0], 1e-6);
        // Moving sphere (`0xbbd9e0`) tangency: (2, 0, -10) -> 10.0, (2.01, 0, -10) -> None, inside -> 0.0.
        assert_eq!(moving_sphere_entry(Vec3([2.0, 0.0, -10.0]), dir, 20.0, 2.0), Some(10.0));
        assert_eq!(moving_sphere_entry(Vec3([2.01, 0.0, -10.0]), dir, 20.0, 2.0), None);
        assert_eq!(moving_sphere_entry(Vec3([0.0, 0.0, 0.5]), dir, 20.0, 2.0), Some(0.0));
    }

    #[test]
    fn native_control_5x5_ordered_capture_selects_first_matching_attractor() {
        let dir = Vec3([0.0, 0.0, 1.0]);
        let origin = Vec3([0.0, 1.0, 0.0]);
        let forward = [Vec3([-2.0, 1.0, 10.0]), Vec3([2.0, 1.0, 14.0])];
        let first_fwd = forward
            .iter()
            .find_map(|&c| trace_capture_point(origin, dir, 37.0, c, 2.0).map(|(p, _)| (c, p)))
            .unwrap();
        assert_vec3_close(first_fwd.0, [-2.0, 1.0, 10.0], 1e-6);
        assert_vec3_close(first_fwd.1, [0.0, 1.0, 10.0], 1e-6);

        let reversed = [Vec3([2.0, 1.0, 14.0]), Vec3([-2.0, 1.0, 10.0])];
        let first_rev = reversed
            .iter()
            .find_map(|&c| trace_capture_point(origin, dir, 37.0, c, 2.0).map(|(p, _)| (c, p)))
            .unwrap();
        assert_vec3_close(first_rev.0, [2.0, 1.0, 14.0], 1e-6);
        assert_vec3_close(first_rev.1, [0.0, 1.0, 14.0], 1e-6);
    }
}
