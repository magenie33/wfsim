// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{BodyHit, DetonationTrace, Flight, Impact, Scene, SurfaceBend, Vec3};
use crate::rules::geometry::penetration::{ReverseHit, projectile_exit, reverse_start};

#[wfsim_gas_macro::metered]
impl Scene {
    pub(crate) fn intercepted(&self, path: &Flight, at: f64, speed: f64, reach: f64, radius: f64)
        -> Option<(Vec3, f64, f64)> {
        let cap = path.impacts.first().map_or(reach, |h| reach.min(h.travel));
        let cap = self.floor_contact(path.muzzle, path.direction, Some(speed), cap).map_or(cap, |(_, d, _)| d);
        self.input.incoming_fire.iter().filter_map(|ray| {
            let seconds = ray.at - at;
            let travel = speed * seconds;
            if seconds <= 0.0 || travel >= cap { return None; }
            let point = path.muzzle.along(path.direction, travel);
            let segment = ray.to.minus(ray.from);
            let length_sq = segment.dot(segment);
            let u = if length_sq > 0.0 { point.minus(ray.from).dot(segment) / length_sq } else { 0.0 };
            let near = ray.from.along(segment, u.clamp(0.0, 1.0));
            (point.minus(near).length() <= radius + ray.radius_m).then_some((point, travel, seconds))
        }).min_by(|a, b| a.2.total_cmp(&b.2))
    }

    pub(crate) fn cover_contact(&self, from: Vec3, direction: Vec3) -> Option<(f64, Vec3)> {
        self.input
            .cover
            .iter()
            .filter_map(|wall| {
                let local = from.minus(wall.center);
                let shape = crate::rules::geometry::Shape::Box {
                    half_extents: wall.half_extents,
                };
                let (distance, exit) = shape.interval(local, direction)?;
                if exit <= 1e-8 {
                    return None;
                }
                let point = local.along(direction, distance);
                let axis = (0..3).min_by(|&a, &b| {
                    (point.0[a].abs() - wall.half_extents[a])
                        .abs()
                        .total_cmp(&(point.0[b].abs() - wall.half_extents[b]).abs())
                })?;
                let mut normal = Vec3([0.; 3]);
                normal.0[axis] = -direction.0[axis].signum();
                Some((distance, normal))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(crate) fn obstructed(&self, a: Vec3, b: Vec3) -> bool {
        let line = b.minus(a);
        line.normalized()
            .and_then(|d| self.cover_contact(a, d))
            .is_some_and(|(t, _)| t < line.length() - 1e-8)
    }

    pub(super) fn wall_contact(&self, from: Vec3, direction: Vec3) -> Option<(f64, Vec3)> {
        let cover = self.cover_contact(from, direction);
        let Some(half) = self.input.projectile_wall_half_extents_m else {
            return cover;
        };
        let root = self.room_origin.0;
        let mut nearest = cover;
        for (axis, center, extent) in [(0, root[0], half[0]), (2, root[2], half[1])] {
            let v = direction.0[axis];
            if v.abs() < 1e-12 { continue; }
            let sign = v.signum();
            let distance = (center + sign * extent - from.0[axis]) / v;
            if distance >= 0.0 && nearest.is_none_or(|(d, _)| distance < d) {
                let mut normal = Vec3([0.0; 3]);
                normal.0[axis] = -sign;
                nearest = Some((distance, normal));
            }
        }
        nearest
    }

    pub(crate) fn projectile_surface(&self, from: Vec3, direction: Vec3) -> (f64, Vec3) {
        let floor = floor_distance(from, direction, self.room_origin.0[1]);
        self.wall_contact(from, direction).filter(|(d, _)| *d < floor)
            .unwrap_or((floor, Vec3([0., 1., 0.])))
    }

    #[allow(clippy::too_many_arguments)]
    fn ballistic_contact(&self, from: Vec3, direction: Vec3, distance: f64, speed: f64,
        at: f64, radius: f64, eligible: &[bool]) -> Option<Impact> {
        if self.input.ballistic_target_velocities_mps.is_empty() {
            return self.contact_impact(from, direction, distance, radius, eligible);
        }
        let mut first: Option<Impact> = None;
        for (body, &v) in self.input.ballistic_target_velocities_mps.iter().enumerate() {
            if !eligible[body] { continue; }
            let relative_velocity = Vec3(direction.0.map(|n| n * speed)).minus(v);
            let relative_speed = relative_velocity.length();
            let Some(line) = relative_velocity.normalized() else { continue };
            let start = from.along(v, -at);
            let reach = distance / speed * relative_speed;
            let Some(h) = self.first_hit(start, line, reach, radius, |i| i == body) else { continue };
            let travel = h.enter / relative_speed * speed;
            if first.is_some_and(|prev| prev.travel <= travel) { continue; }
            first = Some(Impact {
                body, proxy: self.bodies[body].proxies[h.proxy].proxy.cache_index, part: h.part,
                point: from.along(direction, travel), exit: from.along(direction, h.exit / relative_speed * speed),
                travel, material: h.exit - h.enter, seconds: 0.0, remaining: 0.0,
                radial: false, radial_distance: 0.0,
            });
        }
        first
    }

    /// Direct projectile integration (PROJ-HITSCAN-01, GUN-3D-PHYSICS-CLOSURE-01).
    /// Return the actual terrain contact so a miss can deploy a cloud or blast.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn trace_direct_arc(
        &self, path: &mut Flight, mut pos: Vec3, profile: &crate::model::BallisticsRuntime,
        speed: f64, radius: f64, range: f64, pierce: f64, every_body: bool,
        eligible: &[bool], aimed: usize,
    ) -> Option<(Vec3, f64, f64)> {
        use crate::rules::geometry::ballistics::step_kinematic_flight;
        path.impacts.clear();
        path.stopped_at = None;
        let mut available = eligible.to_vec();
        let mut budget = pierce.max(0.) as f32;
        let mut vel = path.direction.0.map(|v| (v * speed) as f32);
        let mut delay = profile.gravity_delay_seconds;
        let mut elapsed = 0.;
        let mut travel = 0.;
        let mut lifetime = self.input.maximum_flight_seconds;
        if profile.max_life_seconds > 0. { lifetime = lifetime.min(profile.max_life_seconds.into()); }
        let scale = speed as f32 / profile.initial_speed_mps.max(1e-6);
        let mut lock = None;
        while elapsed < lifetime && travel < range {
            let dt = self.input.frame_seconds.min(lifetime - elapsed);
            if profile.head_seek_delay > 0. && elapsed + 1e-8 >= f64::from(profile.head_seek_delay) {
                let direction = Vec3(vel.map(f64::from)).normalized()?;
                let score = |i| {
                    let delta = self.target_anchor(i, true).minus(pos);
                    delta.normalized().map_or(-1., |d| d.dot(direction))
                };
                let target = *lock.get_or_insert_with(|| {
                    if available.get(aimed) == Some(&true) && score(aimed) > 0. {
                        Some(aimed)
                    } else {
                        (0..available.len()).filter(|&i| available[i] && score(i) > 0.)
                            .max_by(|&a,&b| score(a).total_cmp(&score(b)))
                    }
                });
                if let Some(i) = target {
                    path.steering_target = target;
                    let line = self.target_anchor(i, true).minus(pos).normalized()?;
                    vel = line.0.map(|v| (v * speed) as f32);
                }
            }
            (_, vel) = step_kinematic_flight(pos.0.map(|v| v as f32), vel, dt as f32,
                profile.accel_mps2, profile.velocity_acceleration, profile.min_speed_mps * scale,
                profile.max_speed_mps * scale.max(1.), profile.gravity_multiplier > 0.,
                profile.gravity_multiplier, &mut delay);
            let velocity = Vec3(vel.map(f64::from));
            let speed = velocity.length();
            let line = velocity.normalized()?;
            let step = (speed * dt).min(range - travel);
            let surface = self.projectile_surface(pos, line).0;
            while let Some(mut hit) = self.ballistic_contact(pos, line, step.min(surface), speed, elapsed, radius, &available) {
                let idx = hit.body;
                available[idx] = false;
                hit.seconds = elapsed + hit.travel / speed;
                hit.travel += travel;
                let crossed = if every_body { true } else if budget > 0. {
                    let body = &self.bodies[idx];
                    let proxy = body.proxies.iter().find(|p| p.proxy.cache_index == hit.proxy)?;
                    let collider = body.radial_proxy.as_ref().unwrap_or(&proxy.collider);
                    let anchor = hit.point.0.map(|v| v as f32);
                    let dir = line.0.map(|v| v as f32);
                    let start = Vec3(reverse_start(anchor, dir, budget).map(f64::from));
                    let delta = hit.point.minus(start);
                    let record = collider.shape.intersect(collider.inverse.point(start), collider.inverse.direction(delta))
                        .filter(|&t| t <= 1.).map(|t| ReverseHit { reference: 1, point: start.along(delta, t).0.map(|v| v as f32) });
                    if let Some(exit) = projectile_exit(anchor, dir, 1, record.as_slice(), budget) {
                        budget = exit.remaining;
                        hit.remaining = budget;
                        hit.exit = Vec3(exit.point.map(f64::from));
                        hit.material = f64::from(exit.material);
                        true
                    } else { false }
                } else { false };
                path.impacts.push(hit);
                if !crossed {
                    path.stopped_at = Some(hit.point);
                    return None;
                }
                lock = None;
            }
            if surface <= step {
                let p = pos.along(line, surface);
                path.stopped_at = Some(p);
                return Some((p, travel + surface, elapsed + surface / speed));
            }
            pos = pos.along(line, step);
            travel += step;
            elapsed += dt;
        }
        path.stopped_at = Some(pos);
        None
    }

    pub(crate) fn burst_distances<'a>(&'a self, point: Vec3, radius: f64, at: f64, eligible: &'a [bool])
        -> impl Iterator<Item = (usize, f64)> + 'a {
        let velocities = &self.input.ballistic_target_velocities_mps;
        let fixed = velocities.is_empty().then(|| self.radial_distances(point, radius, eligible));
        let moving = self.bodies.iter().zip(velocities).enumerate().filter_map(move |(i, (body, &v))| {
            if !eligible[i] { return None; }
            let distance = body.distance(point.along(v, -at));
            (distance <= radius).then_some((i, distance))
        });
        fixed.into_iter().flatten().chain(moving)
    }

    /// Integrate gravity until a contact, then resolve the remainder of the flight from that surface.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn trace_ballistic_bursts(&self, path: &mut Flight, model: crate::model::ReboundBlast,
        profile: &crate::rules::geometry::ballistics::BallisticsRuntime, speed: f64, width: f64,
        manual_after: Option<f64>, guidance: Option<crate::model::ReticleGuidance>, timed_expiry: bool,
        eligible: &[bool], attractors: &[super::ActiveAttractor]) -> usize {
        use crate::rules::geometry::ballistics::{restitution_reflect, step_kinematic_flight};
        let mut pos = path.muzzle;
        let mut vel = path.direction.0.map(|v| (v * speed) as f32);
        let mut delay = profile.gravity_delay_seconds;
        let mut time = 0.0;
        let mut travel = 0.0;
        let mut remaining = model.reflections;
        let mut first = None;
        let mut available = eligible.to_vec();
        let mut last_body = None;
        let mut captured_by: Option<usize> = None;
        let radius = profile.wave_resize.map_or(width, |wave| f64::from(wave.initial_radius_m).max(width));
        let lifetime = if model.lifetime_seconds > 0.0 { model.lifetime_seconds } else { self.input.maximum_flight_seconds };
        let manual = manual_after.filter(|t| *t <= lifetime);
        let lifetime = manual.unwrap_or(lifetime);
        while time < lifetime {
            let dt = self.input.frame_seconds.min(lifetime - time);
            if !attractors.is_empty() && !profile.attractor_immune {
                let vel_f64 = Vec3(vel.map(f64::from));
                let cur_speed = vel_f64.length();
                if let Some(dir_now) = vel_f64.normalized() {
                    if let Some(idx) = captured_by {
                        let a = attractors[idx];
                        if !self.attractor_points(a.body, a.part).is_some_and(|(c, _)| pos.minus(c).length() <= a.radius_m) {
                            captured_by = None;
                        }
                    }
                    if captured_by.is_none() {
                        let step_est = cur_speed * dt;
                        for (idx, a) in attractors.iter().enumerate() {
                            if let Some((c, _)) = self.attractor_points(a.body, a.part) {
                                if super::attractor::moving_sphere_entry(pos.minus(c), dir_now, step_est, a.radius_m).is_some() {
                                    captured_by = Some(idx);
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(idx) = captured_by {
                        let a = attractors[idx];
                        if let Some((_, target)) = self.attractor_points(a.body, a.part) {
                            let rem = (a.lifespan_remaining - time).max(0.0);
                            let scale = if a.lifespan_remaining > 0.0 { (0.75 * rem).clamp(0.0, 1.0) } else { 1.0 };
                            let weight = (2.0 * dt * scale * a.strength * cur_speed).min(1.0);
                            let steered = super::attractor::steer_projectile_velocity(
                                pos, vel_f64, target, weight, profile.instant_turn, a.enforce_min_speed, speed,
                            );
                            vel = steered.0.map(|v| v as f32);
                        }
                    }
                }
            }
            let (_, next_velocity) = step_kinematic_flight([0.; 3], vel, dt as f32,
                profile.accel_mps2, profile.velocity_acceleration, profile.min_speed_mps, profile.max_speed_mps,
                true, profile.gravity_multiplier, &mut delay);
            vel = next_velocity;
            if let Some(g) = guidance.filter(|g| time >= g.delay_seconds) {
                let blend = ((time + dt - g.delay_seconds) / g.blend_seconds.max(1e-9)).clamp(0.0, 1.0);
                let target = self.input.reticle_updates.iter().take_while(|key| key.at <= time).last()
                    .map_or(path.aim_target, |key| key.point);
                let forward = Vec3(vel.map(f64::from)).normalized().unwrap_or(path.direction);
                if let Some(toward) = target.minus(pos).normalized() {
                    let cosine = forward.dot(toward).clamp(-1.0, 1.0);
                    let angle = libm::acos(cosine);
                    let limit = g.degrees_per_second.to_radians() * dt * blend;
                    let steered = if angle <= limit {
                        toward
                    } else {
                        let tangent = toward.along(forward, -cosine).normalized().unwrap_or_else(|| {
                            let axis = if forward.0[1].abs() < 0.9 { Vec3([0.,1.,0.]) } else { Vec3([1.,0.,0.]) };
                            axis.along(forward, -axis.dot(forward)).normalized().unwrap_or(forward)
                        });
                        Vec3(forward.0.map(|v| v * libm::cos(limit))).along(tangent, libm::sin(limit))
                    };
                    let magnitude = speed * (1.0 + (g.speed_fraction - 1.0) * blend);
                    vel = steered.0.map(|v| (v * magnitude) as f32);
                }
            }
            let velocity = Vec3(vel.map(f64::from));
            let speed = velocity.length();
            let Some(direction) = velocity.normalized() else { break };
            let step = speed * dt;
            let (surface, surface_normal) = self.projectile_surface(pos, direction);
            let mut hit = self.ballistic_contact(pos, direction, step.min(surface), speed, time, radius, &available);
            // A free contact records the kinetic hit without consuming a surface reflection.
            if profile.free_avatar_pierce {
                while let Some(mut contact) = hit {
                    available[contact.body] = false;
                    contact.seconds = time + contact.travel / speed;
                    contact.travel += travel;
                    path.impacts.push(contact);
                    hit = self.ballistic_contact(pos, direction, step.min(surface), speed, time, radius, &available);
                }
            }
            if hit.is_none() && surface > step {
                pos = pos.along(direction, step);
                travel += step;
                time += dt;
                continue;
            }
            let distance = hit.map_or(surface, |contact| contact.travel);
            pos = pos.along(direction, distance);
            travel += distance;
            time += distance / speed;
            let normal = hit.and_then(|h| self.surface_normal(h)).unwrap_or(surface_normal);
            if let Some(mut contact) = hit {
                contact.seconds = time;
                contact.travel = travel;
                path.impacts.push(contact);
            }
            path.detonations.push(DetonationTrace { point: pos, seconds: time, travel,
                body: hit.map(|h| h.body), expired: false });
            path.stopped_at = Some(pos);
            if remaining == 0 { break; }
            first.get_or_insert(path.impacts.len());
            remaining -= 1;
            if profile.free_avatar_pierce { available.copy_from_slice(eligible); }
            if let Some(body) = last_body.take() { available[body] = eligible[body]; }
            if let Some(contact) = hit {
                available[contact.body] = false;
                last_body = Some(contact.body);
            }
            vel = restitution_reflect(vel, normal.0.map(|v| v as f32), profile.restitution_normal,
                profile.restitution_tangent, 1.0);
            let reflected = Vec3(vel.map(f64::from)).normalized().unwrap_or(normal);
            path.bends.push(SurfaceBend { point: pos, normal, direction: reflected, travel });
            pos = pos.along(reflected, 1e-5);
        }
        if time >= lifetime && (manual.is_some() || profile.explode_on_expiry || timed_expiry)
            && path.detonations.last().is_none_or(|d| d.seconds < time) {
            path.detonations.push(DetonationTrace { point: pos, seconds: time, travel, body: None, expired: true });
        }
        path.stopped_at = Some(pos);
        first.unwrap_or(path.impacts.len())
    }

    /// An explosive projectile follows each reflected leg until a blocking
    /// contact spends its final rebound or the flight timer expires.
    pub(crate) fn trace_rebound_blast(
        &self, path: &mut Flight, regime: u8, model: crate::model::ReboundBlast,
        mut speed: f64, width: f64, eligible: &[bool],
    ) -> usize {
        let Some(mut direction) = path.direction.normalized() else { return 0 };
        let mut from = path.physical_origin(regime);
        let mut seconds = 0.;
        let mut travel = 0.;
        let mut expires_at = (!model.start_life_on_impact).then_some(model.lifetime_seconds);
        let mut direct_before_reflection = None;
        for remaining in (0..=model.reflections).rev() {
            let deadline = expires_at.unwrap_or(self.input.maximum_flight_seconds);
            let reach = speed * (deadline - seconds).max(0.);
            let (ground, surface_normal) = self.projectile_surface(from, direction);
            let hit = self.ballistic_contact(from, direction, reach.min(ground), speed, seconds, width, eligible);
            let floor_contact = hit.is_none() && ground <= reach;
            let leg = hit.as_ref().map_or(reach.min(ground), |h| h.travel);
            let point = from.along(direction, leg);
            let expired = hit.is_none() && !floor_contact;
            if expired && expires_at.is_none() { break; }
            seconds = if expired || speed == 0. { deadline } else { seconds + leg / speed };
            travel += leg;
            if let Some(hit) = hit {
                path.impacts.push(Impact { seconds, travel, ..hit });
            }
            path.detonations.push(DetonationTrace {
                point, seconds, travel, body: hit.map(|h| h.body), expired,
            });
            path.stopped_at = Some(point);
            if expired || remaining == 0 { break; }
            let normal = match hit {
                Some(mut h) => {
                    if let Some(velocity) = self.input.ballistic_target_velocities_mps.get(h.body) {
                        h.point = h.point.along(*velocity, -seconds);
                    }
                    self.surface_normal(h)
                }
                None => Some(surface_normal),
            };
            let Some(normal) = normal else { break };
            expires_at.get_or_insert(seconds + model.lifetime_seconds);
            direct_before_reflection.get_or_insert(path.impacts.len());
            direction = direction.along(normal, -2. * direction.dot(normal));
            path.bends.push(SurfaceBend { point, normal, direction, travel });
            speed *= model.restitution;
            from = point.along(direction, 1e-6);
        }
        direct_before_reflection.unwrap_or(path.impacts.len())
    }

    /// Reflect a kinematic shot off the open-arena floor or a blocking
    /// proxy. Equal normal/tangent restitution preserves mirror direction.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reflect_path(
        &self, path: &mut Flight, origin: Vec3, reflection: crate::model::Ricochet, every_body: bool, speed: Option<f64>, width: f64,
        wave: Option<crate::model::WaveResize>,
        range: f64, pierce: f64, eligible: &[bool],
    ) -> usize {
        let end = range.min(speed.unwrap_or(100_000.) * self.input.maximum_flight_seconds);
        let Some(mut direction) = path.direction.normalized() else { return path.impacts.len() };
        let (first_floor, first_normal) = self.projectile_surface(origin, direction);
        let stop = path.stopped_at.and_then(|at| path.impacts.last().copied().filter(|h| h.point == at));
        let stopping = stop.filter(|h| h.travel <= first_floor);
        path.impacts.retain(|h| h.travel <= first_floor);
        path.stopped_at = stopping.map(|h| h.point);
        let first = path.impacts.len();
        let (mut from, mut travel, mut normal) = if let Some(hit) = stopping {
            if reflection.walls_only { return first; }
            let Some(normal) = self.surface_normal(hit) else { return first };
            (hit.point, hit.travel, normal)
        } else if first_floor < end {
            (origin.along(direction, first_floor), first_floor, first_normal)
        } else {
            return first;
        };
        let eligible_at_launch = eligible;
        let mut eligible = eligible.to_vec();
        let mut budget = path.impacts.last().map_or(pierce as f32, |h| h.remaining);
        for hit in &path.impacts {
            eligible[hit.body] = false;
        }
        for _ in 0..reflection.bounces {
            if reflection.walls_only { eligible.copy_from_slice(eligible_at_launch); }
            direction = direction.along(normal, -2. * direction.dot(normal));
            path.bends.push(SurfaceBend { point: from, normal, direction, travel });
            // Step past the contact to avoid querying that surface at zero.
            from = from.along(direction, 1e-6);
            travel += 1e-6;
            let reach = end - travel;
            if reach <= 0. { break; }
            let (step_to_floor, next_normal) = self.projectile_surface(from, direction);
            let limit = reach.min(step_to_floor);
            let mut first_blocking = None;
            let wave = wave.zip(speed).map(|(mut wave, speed)| {
                let elapsed = (travel / speed) as f32;
                let (radius, height) = crate::rules::geometry::ballistics::wave_dimensions(wave, elapsed, 1.0);
                wave.initial_radius_m = radius;
                wave.initial_height_m = height;
                wave.resize_duration_seconds = (wave.resize_duration_seconds - elapsed).max(0.0);
                (wave, speed)
            });
            let ray = super::Ray::with_wave(from, direction, limit, width, wave);
            for BodyHit { body, proxy, part, enter, exit } in Self::hits(
                &self.bodies, &self.bounds, Some(&self.soa), ray,
            ) {
                if !eligible[body] { continue; }
                let point = from.along(direction, enter);
                let leaving = from.along(direction, exit);
                let thickness = point.minus(leaving).length();
                let material = thickness as f32;
                let passes = every_body || (budget > 0. && material <= budget);
                let hit = Impact {
                    body, proxy: self.bodies[body].proxies[proxy].proxy.cache_index, part,
                    point, exit: leaving, travel: travel + enter,
                    seconds: speed.map_or(0., |v| (travel + enter) / v),
                    material: thickness, remaining: (budget - material).max(0.),
                    radial: false, radial_distance: 0.,
                };
                path.impacts.push(hit);
                eligible[body] = false;
                budget = hit.remaining;
                if !passes {
                    first_blocking = Some(hit);
                    break;
                }
            }
            if let Some(hit) = first_blocking {
                path.stopped_at = Some(hit.point);
                if reflection.walls_only { break; }
                let Some(next_normal) = self.surface_normal(hit) else { break };
                (from, travel, normal) = (hit.point, hit.travel, next_normal);
            } else if step_to_floor < reach {
                from = from.along(direction, step_to_floor);
                travel += step_to_floor;
                normal = next_normal;
                path.stopped_at = Some(from);
            } else {
                path.stopped_at = Some(from.along(direction, reach));
                break;
            }
        }
        first
    }

    pub(super) fn surface_normal(&self, hit: Impact) -> Option<Vec3> {
        let shape = self.bodies[hit.body].proxies.iter().find(|p| p.proxy.cache_index == hit.proxy)?;
        let local = shape.collider.inverse.point(hit.point);
        let local_normal = match shape.collider.shape {
            crate::rules::geometry::Shape::Box { half_extents } => {
                let mut axis = 0;
                let mut best = -1.0_f64;
                for (i, &h) in half_extents.iter().enumerate() {
                    let ratio = local.0[i].abs() / h.max(1e-12);
                    if ratio > best {
                        best = ratio;
                        axis = i;
                    }
                }
                let mut normal = [0.0; 3];
                normal[axis] = if local.0[axis] >= 0.0 { 1.0 } else { -1.0 };
                Vec3(normal)
            }
            _ => {
                let (_, half) = shape.collider.shape.radius_and_half_height();
                Vec3([local.0[0], local.0[1] - local.0[1].clamp(-half, half), local.0[2]])
            }
        };
        shape.collider.inverse.inverse()?.direction(local_normal).normalized()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn trace_kinematic_from(
        &self,
        flight: &mut Flight,
        mut origin: Vec3,
        line: Vec3,
        range: f64,
        width: f64,
        speed: Option<f64>,
        mut remaining: f32,
        eligible: &[bool],
    ) {
        let mut travel = 0.;
        let mut seen = vec![false; self.bodies.len()];
        let direction = line.0.map(|v| v as f32);
        while let Some(BodyHit { body, proxy: slot, part, enter, .. }) =
            self.first_hit(origin, line, range - travel, width, |body| {
                eligible.get(body) == Some(&true) && !seen[body]
            })
        {
            let point = origin.along(line, enter);
            let anchor = point.0.map(|v| v as f32);
            let proxy = &self.bodies[body].proxies[slot];
            let crossing = if remaining > 0. {
                let start = Vec3(reverse_start(anchor, direction, remaining).map(f64::from));
                let delta = Vec3(anchor.map(f64::from)).minus(start);
                // Swap the hit target to the avatar's broad whole-body proxy
                // when present before issuing the reverse raycast.
                let collider = self.bodies[body].radial_proxy.as_ref().unwrap_or(&proxy.collider);
                // One installed collider per supplied handle. Other handles cannot match it.
                let record = collider
                    .shape
                    .intersect(
                        collider.inverse.point(start),
                        collider.inverse.direction(delta),
                    )
                    .filter(|&t| t <= 1.)
                    .map(|t| ReverseHit {
                        reference: 1,
                        point: start.along(delta, t).0.map(|v| v as f32),
                    });
                projectile_exit(anchor, direction, 1, record.as_slice(), remaining)
            } else {
                None
            };
            let (exit, material) = crossing.as_ref().map_or((point, 0.), |hit| {
                (Vec3(hit.point.map(f64::from)), f64::from(hit.material))
            });
            if let Some(hit) = &crossing {
                remaining = hit.remaining;
            }
            let entered = travel + enter;
            flight.impacts.push(Impact {
                body,
                proxy: proxy.proxy.cache_index,
                part,
                point,
                exit,
                seconds: speed.map_or(0., |v| entered / v),
                travel: entered,
                material,
                remaining,
                radial: false,
                radial_distance: 0.,
            });
            let Some(hit) = crossing else { break };
            seen[body] = true;
            let resume = Vec3(hit.resume.map(f64::from));
            travel = entered + resume.minus(point).dot(line).max(0.);
            origin = resume;
        }
    }

    /// Open-scene radial routing after the projectile submits its published position.
    pub fn blast_hits(
        &self,
        direct: Impact,
        center: Vec3,
        radius: f64,
        eligible: &[bool],
    ) -> Vec<Impact> {
        let lo32: [f32; 3] = std::array::from_fn(|k| super::pad_down_4ulp(center.0[k] - radius.max(0.0)));
        let hi32: [f32; 3] = std::array::from_fn(|k| super::pad_up_4ulp(center.0[k] + radius.max(0.0)));
        if hi32[0] < self.soa.scene_low[0]
            || lo32[0] > self.soa.scene_high[0]
            || hi32[1] < self.soa.scene_low[1]
            || lo32[1] > self.soa.scene_high[1]
            || hi32[2] < self.soa.scene_low[2]
            || lo32[2] > self.soa.scene_high[2]
        {
            return Vec::new();
        }
        let mut candidates = Vec::new();
        for (i, body) in self.bodies.iter().enumerate() {
            if eligible.get(i) != Some(&true) {
                continue;
            }
            if hi32[0] < self.soa.actor_min_x[i]
                || lo32[0] > self.soa.actor_max_x[i]
                || hi32[1] < self.soa.actor_min_y[i]
                || lo32[1] > self.soa.actor_max_y[i]
                || hi32[2] < self.soa.actor_min_z[i]
                || lo32[2] > self.soa.actor_max_z[i]
            {
                continue;
            }
            let (overlap, low, high) = if let Some(p) = &body.radial_proxy {
                (p.distance(center) <= radius, p.low, p.high)
            } else {
                (
                    self.distance_to_body(center, i) <= radius,
                    body.low,
                    body.high,
                )
            };
            if !overlap {
                continue;
            }
            let aabb_distance = (0..3)
                .map(|axis| {
                    let offset = (low.0[axis] - center.0[axis])
                        .max(center.0[axis] - high.0[axis])
                        .max(0.);
                    offset * offset
                })
                .sum::<f64>();
            candidates.push((i, aabb_distance));
        }
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
        candidates
            .into_iter()
            .map(|(body, _)| {
                // Select the nearest ray-enabled attachment reference in cache order.
                let proxies = &self.bodies[body].proxies;
                let has_ray = proxies.iter().any(|p| p.proxy.ray_enabled);
                let (proxy, point, distance_sq) = proxies
                    .iter()
                    .filter(|p| !has_ray || p.proxy.ray_enabled)
                    .map(|p| {
                        let point = p.center;
                        let delta = point.minus(center);
                        (&p.proxy, point, delta.dot(delta))
                    })
                    .min_by(|a, b| a.2.total_cmp(&b.2))
                    .unwrap();
                Impact {
                    body,
                    proxy: proxy.cache_index,
                    part: proxy.part,
                    point,
                    exit: point,
                    material: 0.,
                    remaining: 0.,
                    radial: true,
                    radial_distance: libm::sqrt(distance_sq),
                    ..direct
                }
            })
            .collect()
    }

    /// Three-dimensional thrown melee (`Glaive`) outbound, bounce-seek, turnaround,
    /// return-catch, and heavy-recall / bounce detonation trajectory.
    #[allow(clippy::too_many_arguments)]
    pub fn trace_thrown_glaive(
        &self,
        spec: crate::data::unified_3d::GlaiveProj3d,
        speed_multiplier: f64,
        max_bounces: u32,
        pierce_avatars: bool,
        blast_radius_m: f64,
        head: bool,
        player_pos: Vec3,
        eligible: &[bool],
    ) -> (Flight, Vec3, f64) {
        let hand_pos = Vec3([
            player_pos.0[0],
            player_pos.0[1] + 1.38 * self.player_scale,
            player_pos.0[2],
        ]);
        let reticle = &self.reticles[usize::from(head)];
        let aim = reticle
            .hits
            .iter()
            .find(|(body, _)| eligible.get(*body) == Some(&true))
            .map_or(&reticle.fallback, |(_, aim)| aim);
        let aim_target = Vec3(aim.target.map(f64::from));
        let mut dir = aim_target
            .minus(hand_pos)
            .normalized()
            .unwrap_or(reticle.direction);

        let v_out = (f64::from(spec.speed) * speed_multiplier.max(0.1)).max(1.0);
        let d_turn = f64::from(spec.min_dist).max(v_out * f64::from(spec.recall_seconds));
        let sweep_w = f64::from(spec.blade_r.max(spec.sweep_r)).max(0.1);
        let floor_y = self.input.player.world.0[7];

        let mut flight = Flight {
            muzzle: hand_pos,
            camera: self.camera,
            basis_origin: hand_pos,
            head_anchor: reticle.anchor,
            aim_target,
            direction: dir,
            steering_target: None,
            impacts: Vec::new(),
            blast_center: None,
            radial_impacts: Vec::new(),
            beam_endpoint: None,
            beam_contacts: Vec::new(),
            entity: Some("glaive_3d"),
            redirects: Vec::new(),
            bends: Vec::new(),
            detonations: Vec::new(),
            stopped_at: None,
            fire_origin: None,
        };

        let mut from = hand_pos;
        let mut travel = 0.0_f64;
        let mut bounce_history = vec![0u8; self.bodies.len()];
        let seek_dist = f64::from(spec.seek_dist).max(10.0);
        let bounce_cos = libm::cos(f64::from(spec.bounce_cone).to_radians());

        if pierce_avatars {
            // Charged throw or Power Throw without Volatile: pierces straight through avatars out to `d_turn` and back to hand.
            let mut seen = vec![false; self.bodies.len()];
            let ray_out = super::Ray::plain(from, dir, d_turn, sweep_w);
            for BodyHit { body, proxy, part, enter, exit } in
                Self::hits(&self.bodies, &self.bounds, Some(&self.soa), ray_out)
            {
                if eligible.get(body) != Some(&true) || seen[body] {
                    continue;
                }
                seen[body] = true;
                let pt = from.along(dir, enter);
                let ex = from.along(dir, exit);
                flight.impacts.push(Impact {
                    body,
                    proxy: self.bodies[body].proxies[proxy].proxy.cache_index,
                    part,
                    point: pt,
                    exit: ex,
                    seconds: enter / v_out,
                    travel: enter,
                    material: ex.minus(pt).length(),
                    remaining: 1.0,
                    radial: false,
                    radial_distance: 0.0,
                });
            }
            let turn_pt = from.along(dir, d_turn);
            travel = d_turn;
            from = turn_pt;
        } else {
            let mut reflections = 0u32;
            let mut last_body: Option<usize> = None;
            loop {
                let remain = (d_turn - travel).max(0.5);
                let step_floor = floor_distance(from, dir, floor_y);
                let hit = self.first_hit(from, dir, remain.min(step_floor), sweep_w, |b| {
                    eligible.get(b) == Some(&true) && Some(b) != last_body
                });
                if let Some(h) = hit {
                    let pt = from.along(dir, h.enter);
                    let ex = from.along(dir, h.exit);
                    travel += h.enter;
                    let seconds = travel / v_out;
                    let imp = Impact {
                        body: h.body,
                        proxy: self.bodies[h.body].proxies[h.proxy].proxy.cache_index,
                        part: h.part,
                        point: pt,
                        exit: ex,
                        seconds,
                        travel,
                        material: ex.minus(pt).length(),
                        remaining: 0.0,
                        radial: false,
                        radial_distance: 0.0,
                    };
                    flight.impacts.push(imp);
                    flight.detonations.push(DetonationTrace {
                        point: pt,
                        seconds,
                        travel,
                        body: Some(h.body),
                        expired: false,
                    });
                    bounce_history[h.body] = bounce_history[h.body].saturating_add(1);
                    last_body = Some(h.body);
                    from = pt;
                    if reflections >= max_bounces {
                        break;
                    }
                    reflections += 1;
                    // Reflect + `Glaive::FindSeekTarget` minimizing `d_eff / cos(theta)`
                    let refl = self
                        .surface_normal(imp)
                        .map(|n| dir.along(n, -2.0 * dir.dot(n)))
                        .and_then(|d| d.normalized())
                        .unwrap_or(Vec3([-dir.0[0], dir.0[1], -dir.0[2]]));
                    let mut best_seek: Option<(f64, Vec3)> = None;
                    for (bi, b) in self.bodies.iter().enumerate() {
                        if eligible.get(bi) != Some(&true) || Some(bi) == last_body {
                            continue;
                        }
                        let target_c = Vec3(b.center.map(f64::from));
                        let delta = target_c.minus(from);
                        let dist = delta.length();
                        if dist <= 1e-4 || dist > seek_dist {
                            continue;
                        }
                        let to_cand = Vec3([delta.0[0] / dist, delta.0[1] / dist, delta.0[2] / dist]);
                        let cos_t = refl.dot(to_cand);
                        if cos_t < bounce_cos || cos_t <= 1e-4 {
                            continue;
                        }
                        let d_eff = dist + f64::from(bounce_history[bi]) * seek_dist;
                        let score = d_eff / cos_t;
                        if best_seek.is_none_or(|(best, _)| score < best) {
                            best_seek = Some((score, to_cand));
                        }
                    }
                    dir = best_seek.map_or(refl, |(_, seek_dir)| seek_dir);
                    flight.bends.push(SurfaceBend {
                        point: from,
                        normal: Vec3([0., 1., 0.]),
                        direction: dir,
                        travel,
                    });
                    from = from.along(dir, 1e-4);
                } else if step_floor < remain && reflections < max_bounces {
                    let pt = from.along(dir, step_floor);
                    travel += step_floor;
                    reflections += 1;
                    dir = Vec3([dir.0[0], -dir.0[1], dir.0[2]]);
                    from = pt.along(dir, 1e-4);
                } else {
                    from = from.along(dir, remain);
                    travel += remain;
                    break;
                }
                if travel >= d_turn {
                    break;
                }
            }
        }

        // Choose optimal 3D detonation point along the path (`HeavyRecall` or bounce blast).
        let mut best_blast = from;
        if blast_radius_m > 0.0 {
            let mut best_count = 0usize;
            let mut candidates_pts = Vec::with_capacity(flight.impacts.len() + 2);
            for imp in &flight.impacts {
                candidates_pts.push(imp.point);
            }
            if eligible.first() == Some(&true) {
                let c0 = Vec3(self.bodies[0].center.map(f64::from));
                let seg = from.minus(hand_pos);
                let seg_len_sq = seg.dot(seg);
                if seg_len_sq > 1e-6 {
                    let t = c0.minus(hand_pos).dot(seg) / seg_len_sq;
                    candidates_pts.push(hand_pos.along(seg, t.clamp(0.0, 1.0)));
                }
            }
            candidates_pts.push(from);
            for cand in candidates_pts {
                let cnt = (0..self.bodies.len())
                    .filter(|&bi| {
                        eligible.get(bi) == Some(&true)
                            && self.distance_to_radial_body(cand, bi) <= blast_radius_m
                    })
                    .count();
                if cnt > best_count {
                    best_count = cnt;
                    best_blast = cand;
                }
            }
            flight.blast_center = Some(best_blast);
        }

        let return_dist = (best_blast.minus(hand_pos).length() - f64::from(spec.catch_r)).max(0.0);
        let round_trip_s = (travel + return_dist) / v_out;
        (flight, best_blast, round_trip_s)
    }

    /// Three-dimensional ranged melee (`Gunblade` shots, `Quassus` daggers, `Syam` /
    /// `Exalted Blade` / `Desert Wind` energy waves, `Corufell` blast, `Verdilac` projectiles)
    /// emitted from the Warframe's live 3D melee root position.
    #[allow(clippy::too_many_arguments)]
    pub fn trace_ranged_melee_pellet(
        &self,
        player_pos: Vec3,
        spec: Option<crate::rules::geometry::RangedMelee3d>,
        wave_resize: Option<crate::model::WaveResize>,
        head: bool,
        deviation_deg: f64,
        azimuth: f64,
        fallback_half_width: f64,
        pierce: f64,
        every_body: bool,
        speed: Option<f64>,
        range: f64,
        eligible: &[bool],
    ) -> (Flight, Vec<crate::rules::geometry::MeleeSweepHit>) {
        let reticle = &self.reticles[usize::from(head)];
        let aim = reticle
            .hits
            .iter()
            .find(|(body, _)| eligible.get(*body) == Some(&true))
            .map_or(&reticle.fallback, |(_, aim)| aim);
        let aim_target = Vec3(aim.target.map(f64::from));
        let fwd = Vec3([aim_target.0[0] - player_pos.0[0], 0.0, aim_target.0[2] - player_pos.0[2]])
            .normalized()
            .unwrap_or(Vec3([self.player_heading_xz.0, 0.0, self.player_heading_xz.1]));
        let right = Vec3([fwd.0[2], 0.0, -fwd.0[0]]);
        let (mx, my, mz) = spec.map_or((0.0, 0.0, 0.35), |s| {
            (
                f64::from(s.muzzle[0]),
                f64::from(s.muzzle[1]),
                f64::from(s.muzzle[2]).max(0.25),
            )
        });
        let muzzle = Vec3([
            player_pos.0[0] + right.0[0] * mx + fwd.0[0] * mz,
            player_pos.0[1] + (1.38 + my) * self.player_scale,
            player_pos.0[2] + right.0[2] * mx + fwd.0[2] * mz,
        ]);
        let base_dir = aim_target
            .minus(muzzle)
            .normalized()
            .unwrap_or(reticle.direction);
        let dir = if deviation_deg > 1e-9 {
            let rad = deviation_deg.to_radians();
            let angle = azimuth * std::f64::consts::TAU;
            let (s_dev, c_dev) = (libm::sin(rad), libm::cos(rad));
            let (s_phi, c_phi) = (libm::sin(angle), libm::cos(angle));
            let up = Vec3([0.0, 1.0, 0.0]);
            let u = Vec3([
                up.0[1] * base_dir.0[2] - up.0[2] * base_dir.0[1],
                up.0[2] * base_dir.0[0] - up.0[0] * base_dir.0[2],
                up.0[0] * base_dir.0[1] - up.0[1] * base_dir.0[0],
            ])
            .normalized()
            .unwrap_or(Vec3([1.0, 0.0, 0.0]));
            let v = Vec3([
                base_dir.0[1] * u.0[2] - base_dir.0[2] * u.0[1],
                base_dir.0[2] * u.0[0] - base_dir.0[0] * u.0[2],
                base_dir.0[0] * u.0[1] - base_dir.0[1] * u.0[0],
            ]);
            Vec3([
                base_dir.0[0] * c_dev + (u.0[0] * c_phi + v.0[0] * s_phi) * s_dev,
                base_dir.0[1] * c_dev + (u.0[1] * c_phi + v.0[1] * s_phi) * s_dev,
                base_dir.0[2] * c_dev + (u.0[2] * c_phi + v.0[2] * s_phi) * s_dev,
            ])
            .normalized()
            .unwrap_or(base_dir)
        } else {
            base_dir
        };
        let resolved_wave = wave_resize.or_else(|| {
            spec.filter(|s| s.wave_r > 0.0 || s.wave_w > 0.0).map(|s| crate::model::WaveResize {
                initial_radius_m: s.wave_r,
                final_radius_m: s.wave_r,
                resize_duration_seconds: 0.0,
                initial_height_m: s.wave_w,
                final_height_m: s.wave_w,
                box_half_extents_m: None,
                initial_life_seconds: 0.0,
                life_per_hit_seconds: 0.0,
            })
        });
        let width = fallback_half_width.max(0.0);
        let mut flight = Flight {
            muzzle,
            camera: self.camera,
            basis_origin: muzzle,
            head_anchor: reticle.anchor,
            aim_target,
            direction: dir,
            steering_target: None,
            impacts: Vec::new(),
            blast_center: None,
            radial_impacts: Vec::new(),
            beam_endpoint: None,
            beam_contacts: Vec::new(),
            entity: Some("ranged_melee_3d"),
            redirects: Vec::new(),
            bends: Vec::new(),
            detonations: Vec::new(),
            stopped_at: None,
            fire_origin: None,
        };
        let is_bayonet_shot = speed.is_none()
            && spec.is_some_and(|s| (s.wave_r - 0.15).abs() < 1e-4 && s.wave_w == 0.0);
        let eff_range = if is_bayonet_shot { range.max(300.0) } else { range };
        let eff_pierce = if is_bayonet_shot { pierce.max(1.0) } else { pierce };
        let max_range = eff_range.min(speed.unwrap_or(100_000.) * self.input.maximum_flight_seconds);
        let maximum = if every_body { f32::INFINITY } else { (eff_pierce as f32).max(0.0) };
        if let Some(wr) = resolved_wave {
            let ray = super::Ray::with_wave(
                muzzle,
                dir,
                max_range,
                width.max(f64::from(wr.initial_radius_m)),
                Some(wr).zip(speed),
            );
            let mut accumulated = 0.0_f32;
            for BodyHit { body, proxy, part, enter, exit } in Self::hits(&self.bodies, &self.bounds, Some(&self.soa), ray) {
                if eligible.get(body) != Some(&true) {
                    continue;
                }
                let point = muzzle.along(dir, enter);
                let end = muzzle.along(dir, exit);
                let material = end.minus(point).length();
                let seconds = speed.map_or(0., |v| enter / v);
                let crossing = crate::rules::geometry::penetration::traverse(
                    point.0.map(|v| v as f32),
                    body as u64 + 1,
                    &[ReverseHit {
                        reference: body as u64 + 1,
                        point: end.0.map(|v| v as f32),
                    }],
                    crate::rules::geometry::penetration::Budget {
                        maximum,
                        accumulated,
                        infinite: every_body,
                    },
                );
                accumulated = crossing.accumulated;
                let remaining = (maximum - accumulated).max(0.);
                flight.impacts.push(Impact {
                    body,
                    proxy: self.bodies[body].proxies[proxy].proxy.cache_index,
                    part,
                    point,
                    exit: end,
                    seconds,
                    travel: enter,
                    material,
                    remaining,
                    radial: false,
                    radial_distance: 0.,
                });
                if !crossing.continues {
                    flight.stopped_at = Some(point);
                    break;
                }
            }
        } else {
            let remaining = if every_body { 1.0e6_f32 } else { (pierce as f32).max(0.0) };
            self.trace_kinematic_from(
                &mut flight,
                muzzle,
                dir,
                max_range,
                width,
                speed,
                remaining,
                eligible,
            );
        }
        let hits = flight
            .impacts
            .iter()
            .enumerate()
            .map(|(ord, imp)| crate::rules::geometry::MeleeSweepHit {
                body: imp.body,
                proxy: imp.proxy,
                part: imp.part,
                point: imp.point,
                distance: imp.travel,
                time_norm: imp.seconds as f32,
                step_order: ord as u32,
            })
            .collect();
        (flight, hits)
    }

    /// Three-dimensional companion Beast Claw & Hound Melee strike capsule sweep.
    pub fn sweep_beast_melee(
        &self,
        spec: &crate::data::unified_3d::BeastMelee3d,
        preferred_target: Option<usize>,
        clip_cursor: &mut u32,
        bonus_radius_m: f64,
        max_targets: usize,
        eligible: &[bool],
    ) -> super::Melee3dOutcome {
        use crate::rules::geometry::{
            evaluate_query_against_proxies, query_aabb, MeleeSweepHit, SweepQuery,
        };
        let target_idx = preferred_target
            .filter(|&i| eligible.get(i) == Some(&true))
            .unwrap_or_else(|| {
                if eligible.first() == Some(&true) {
                    0
                } else {
                    (0..self.bodies.len())
                        .find(|&i| eligible.get(i) == Some(&true))
                        .unwrap_or(0)
                }
            });
        let target_root = self.bodies[target_idx].root;
        let approach_dist = (f64::from(spec.fwd_m) * 0.65).max(0.6);
        let dir_to_player = self.player_origin.minus(target_root);
        let back = Vec3([dir_to_player.0[0], 0.0, dir_to_player.0[2]])
            .normalized()
            .unwrap_or(Vec3([0.0, 0.0, -1.0]));
        let pet_pos = target_root.along(back, approach_dist);
        let fwd = Vec3([-back.0[0], 0.0, -back.0[2]]);

        let clip_id = if spec.clips.is_empty() {
            0
        } else {
            let idx = spec.clips[(*clip_cursor as usize) % spec.clips.len()];
            *clip_cursor = clip_cursor.wrapping_add(1);
            idx
        };
        let sample = crate::data::unified_3d::sample_pet_clip(clip_id, 0.5);
        let radius = (f64::from(spec.rad_m) + bonus_radius_m.max(0.0)).max(0.3);
        let fwd_m = f64::from(spec.fwd_m);

        let query = if spec.is_kavat {
            let jaw_y = sample.map_or(0.55, |s| s.jaw[1].clamp(0.25, 1.4));
            let p = Vec3([
                pet_pos.0[0] + fwd.0[0] * fwd_m,
                pet_pos.0[1] + jaw_y,
                pet_pos.0[2] + fwd.0[2] * fwd_m,
            ]);
            SweepQuery {
                time: 0.5,
                channel: 0,
                window_id: 1,
                shape_kind: 2,
                radius,
                start: p,
                end: p,
                translation: Vec3([0.0; 3]),
            }
        } else {
            let hand_y = sample.map_or(0.65, |s| s.r_hand[1].clamp(0.2, 1.4));
            let p0 = Vec3([
                pet_pos.0[0] + fwd.0[0] * 0.25,
                pet_pos.0[1] + 0.35,
                pet_pos.0[2] + fwd.0[2] * 0.25,
            ]);
            let p1 = Vec3([
                pet_pos.0[0] + fwd.0[0] * fwd_m,
                pet_pos.0[1] + hand_y,
                pet_pos.0[2] + fwd.0[2] * fwd_m,
            ]);
            SweepQuery {
                time: 0.5,
                channel: 0,
                window_id: 1,
                shape_kind: 3,
                radius,
                start: p0,
                end: p1,
                translation: Vec3([fwd.0[0] * 0.4, 0.0, fwd.0[2] * 0.4]),
            }
        };

        let (qlo, qhi) = query_aabb(&query);
        let qlo32 = qlo.0.map(|v| v as f32);
        let qhi32 = qhi.0.map(|v| v as f32);
        let mut hits = Vec::new();
        for (bi, body) in self.bodies.iter().enumerate() {
            if eligible.get(bi) != Some(&true) {
                continue;
            }
            if qhi32[0] < self.soa.actor_min_x[bi]
                || qlo32[0] > self.soa.actor_max_x[bi]
                || qhi32[1] < self.soa.actor_min_y[bi]
                || qlo32[1] > self.soa.actor_max_y[bi]
                || qhi32[2] < self.soa.actor_min_z[bi]
                || qlo32[2] > self.soa.actor_max_z[bi]
            {
                continue;
            }
            if let Some((proxy_idx, part, pt, dist)) =
                evaluate_query_against_proxies(&query, body.sweep_shapes(), false)
            {
                hits.push(MeleeSweepHit {
                    body: bi,
                    proxy: proxy_idx,
                    part,
                    point: pt,
                    distance: dist,
                    time_norm: 0.5,
                    step_order: 0,
                });
            }
        }
        hits.sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance).then(a.body.cmp(&b.body)));
        hits.truncate(max_targets.max(1));
        let mut out = self.fallback_melee_outcome(pet_pos, (fwd.0[0], fwd.0[2]), hits);
        out.flight.entity = Some("beast_melee_3d");
        out
    }
    /// Where a straight non-homing projectile meets the open-arena floor, if within reach.
    pub(crate) fn floor_contact(
        &self,
        from: Vec3,
        direction: Vec3,
        speed: Option<f64>,
        range: f64,
    ) -> Option<(Vec3, f64, f64)> {
        let line = direction.normalized()?;
        let max_distance = range.min(speed.unwrap_or(100_000.) * self.input.maximum_flight_seconds);
        let (dist, _) = self.projectile_surface(from, line);
        if !dist.is_finite() || dist > max_distance {
            return None;
        }
        Some((from.along(line, dist), dist, speed.map_or(0., |v| dist / v)))
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn floor_distance(from: Vec3, direction: Vec3, floor: f64) -> f64 {
    if direction.0[1] >= 0. || from.0[1] < floor {
        f64::INFINITY
    } else {
        (floor - from.0[1]) / direction.0[1]
    }
}

#[cfg(test)]
mod direct_arc_tests {
    use super::*;
    use crate::model::{BallisticsRuntime, Placement, Scene3d};

    fn row() -> Scene {
        let mut input: Scene3d =
            serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap();
        input.placement = Placement::Supplied;
        let template = input.enemies[0].clone();
        input.enemies.clear();
        for z in [10., 20., 30.] {
            let mut body = template.clone();
            body.world.0[3] = 0.;
            body.world.0[11] = z;
            input.enemies.push(body);
        }
        Scene::new(input,3).unwrap()
    }

    #[test]
    fn stepped_projectile_expires_before_contacts_and_obeys_reverse_exit_budget() {
        let scene = row();
        let eligible = [true;3];
        let launch = |budget: f64, life: f32| {
            let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
            let profile = BallisticsRuntime { initial_speed_mps: 50., max_speed_mps: 50.,
                max_life_seconds: life, step_contact: true, ..Default::default() };
            let start = scene.target_anchor(0,false).along(Vec3([0.,0.,-1.]), 10.);
            path.direction = Vec3([0.,0.,1.]);
            scene.trace_direct_arc(&mut path,start,&profile,50.,0.,40.,budget,false,&eligible,0);
            path.impacts
        };
        assert!(launch(0.,0.1).is_empty());
        assert_eq!(launch(0.,1.).len(),1);
        let hits = launch(6.,1.);
        assert_eq!(hits.len(),3);
        assert!(hits.windows(2).all(|h| h[0].seconds < h[1].seconds && h[0].remaining > h[1].remaining));
    }

    #[test]
    fn head_lock_drops_on_pierce_and_skips_ineligible_targets() {
        let scene = row();
        let eligible = [true,false,true];
        let mut path = scene.launch_flight(false,0.,0.,&eligible,None);
        let profile = BallisticsRuntime { initial_speed_mps: 50., max_speed_mps: 50.,
            max_life_seconds: 5., head_seek_delay: 0.1, ..Default::default() };
        let start = path.muzzle;
        scene.trace_direct_arc(&mut path,start,&profile,50.,0.,40.,6.,false,&eligible,0);
        assert_eq!(path.impacts.iter().map(|h|(h.body,h.part)).collect::<Vec<_>>(),[(0,1),(2,1)]);
    }
}
