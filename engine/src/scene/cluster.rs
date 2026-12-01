// SPDX-License-Identifier: AGPL-3.0-or-later
//! Guided cluster emission and first-contact flight (PHANTASMA-CLUSTER-01).
use super::{Impact, Scene, Vec3};
use crate::model::ClusterFlight;
use crate::rules::rng::Rng;

type V = [f32; 3];
type Q = [f32; 4];
#[wfsim_gas_macro::metered]
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[wfsim_gas_macro::metered]
fn unit(a: V) -> V {
    let l = libm::sqrtf(dot(a, a));
    if l > 0.0 {
        a.map(|x| x / l)
    } else {
        [0., 0., 1.]
    }
}
#[wfsim_gas_macro::metered]
fn forward_q(dir: V) -> Q {
    let [x, y, z] = unit(dir);
    if z < -0.999999 {
        return [0., 1., 0., 0.];
    }
    let s = libm::sqrtf(2. * (1. + z));
    [-y / s, x / s, 0., s * 0.5]
}
#[wfsim_gas_macro::metered]
fn rotate(q: Q, v: V) -> V {
    use crate::rules::geometry::rotation::cross;
    let axis = [q[0], q[1], q[2]];
    let t = cross(axis, v).map(|x| 2. * x);
    let c = cross(axis, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + c[i])
}
#[wfsim_gas_macro::metered]
fn local_look(current: Q, direction: V) -> Q {
    let [x, y, z, w] = current;
    let local = unit(rotate([-x, -y, -z, w], direction));
    let (sy, cy) = libm::sincosf(libm::atan2f(local[0], local[2]) * 0.5);
    let (sp, cp) = libm::sincosf(-libm::asinf(local[1].clamp(-1., 1.)) * 0.5);
    let [a, b, c, d] = [cy * sp, sy * cp, -sy * sp, cy * cp];
    [
        w * a + x * d + y * c - z * b,
        w * b - x * c + y * d + z * a,
        w * c + x * b - y * a + z * d,
        w * d - x * a - y * b - z * c,
    ]
}

#[wfsim_gas_macro::metered]
fn slerp(a: Q, mut b: Q, weight: f32) -> Q {
    let mut cos = a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    if cos < 0. {
        b = b.map(|v| -v);
        cos = -cos;
    }
    if cos >= 0.99999 {
        let q: Q = std::array::from_fn(|i| a[i] + weight * (b[i] - a[i]));
        let length = libm::sqrtf(q.iter().map(|v| v * v).sum());
        return q.map(|v| v / length);
    }
    let angle = libm::acosf(cos);
    let inv = 1. / libm::sinf(angle);
    let left = libm::sinf((1. - weight) * angle) * inv;
    let right = libm::sinf(weight * angle) * inv;
    std::array::from_fn(|i| a[i] * left + b[i] * right)
}

#[wfsim_gas_macro::metered]
impl ClusterFlight {
    pub(crate) fn directions(&self, incoming: Vec3, count: usize, rng: &mut Rng) -> Vec<Vec3> {
        let axis = unit(rotate(forward_q(incoming.0.map(|v| v as f32)), self.axis));
        let shift = (2. * self.shift) * rng.unit() - self.shift;
        (0..count.min(20))
            .map(|_| {
                let (x, y, k) = loop {
                    let x = 2. * rng.unit() - 1.;
                    let y = 2. * rng.unit() - 1.;
                    let s = x * x + y * y;
                    if s > 0. && s < 1. {
                        break (x, y, libm::sqrtf(-2. * libm::logf(s) / s));
                    }
                };
                let angle = |v: f32| {
                    (shift + (k * v * self.arc / 3.).clamp(-self.arc, self.arc)).to_radians() * 0.5
                };
                let (sx, cx) = libm::sincosf(angle(x));
                let (sy, cy) = libm::sincosf(angle(y));
                Vec3(unit(rotate([sx * cy, cx * sy, -sx * sy, cx * cy], axis)).map(f64::from))
            })
            .collect()
    }
    pub(crate) fn lifetime(&self, rng: &mut Rng) -> f32 {
        (self.life + (rng.unit() * (2. * self.variance) - self.variance)).max(0.)
    }
}

pub(crate) struct ChildLaunch {
    pub origin: Vec3,
    pub direction: Vec3,
    pub orientation: Option<[f32; 4]>,
    pub aim: Option<Vec3>,
    pub actor: Option<usize>,
    pub birth: f64,
    pub life: f32,
}
pub(crate) struct ChildTerminal {
    pub point: Vec3,
    pub seconds: f64,
    pub hit: Option<Impact>,
    pub expired: bool,
    pub trajectory: Vec<(f64, Vec3)>,
}
#[wfsim_gas_macro::metered]
impl crate::model::CoverBox {
    fn distance_vector(&self, p: Vec3) -> Vec3 {
        Vec3(std::array::from_fn(|i| {
            p.0[i] - p.0[i].clamp(self.low.0[i], self.high.0[i])
        }))
    }
    fn sweep(&self, from: Vec3, line: Vec3, reach: f64, radius: f64) -> Option<f64> {
        let offset = self.distance_vector(from);
        if (offset.dot(offset) - radius * radius).abs() < 1e-7 && offset.dot(line) > 0.0 {
            return None;
        }
        let mut cuts = [0.0; 8];
        cuts[1] = reach;
        let mut count = 2;
        for i in 0..3 {
            if line.0[i] == 0.0 {
                continue;
            }
            for face in [self.low.0[i], self.high.0[i]] {
                let t = (face - from.0[i]) / line.0[i];
                if t > 0. && t < reach {
                    cuts[count] = t;
                    count += 1;
                }
            }
        }
        cuts[..count].sort_by(f64::total_cmp);
        for interval in cuts[..count].windows(2) {
            let (lo, hi) = (interval[0], interval[1]);
            let offset = self.distance_vector(from.along(line, lo));
            if offset.dot(offset) <= radius * radius {
                return Some(lo);
            }
            let mid = from.along(line, (lo + hi) * 0.5);
            let mut a = 0.;
            let mut b = 0.;
            let mut c = -radius * radius;
            for i in 0..3 {
                if mid.0[i] < self.low.0[i] || mid.0[i] > self.high.0[i] {
                    let x = from.0[i] - mid.0[i].clamp(self.low.0[i], self.high.0[i]);
                    let v = line.0[i];
                    a += v * v;
                    b += x * v;
                    c += x * x;
                }
            }
            let disc = b * b - a * c;
            if a > 0. && disc >= 0. {
                let t = (-b - disc.sqrt()) / a;
                if t >= lo && t <= hi {
                    return Some(t);
                }
            }
        }
        None
    }
}
#[wfsim_gas_macro::metered]
impl Scene {
    pub(crate) fn cluster_offset(&self, actor: usize, time: f64) -> Option<Vec3> {
        match self.input.cluster_motion.get(&actor) {
            Some(m) if m.removed_at.is_some_and(|t| time >= t) => None,
            Some(m) => Some(Vec3(m.velocity.0.map(|v| v * (time - self.motion_epoch)))),
            None => Some(Vec3([0.; 3])),
        }
    }
    fn child_contact(
        &self,
        from: Vec3,
        line: Vec3,
        reach: f64,
        radius: f64,
        time: f64,
        eligible: &[bool],
    ) -> Option<Impact> {
        let outward = |body: &super::Body, start: Vec3| {
            let before = body.distance(start);
            (before - radius).abs() < 1e-6 && body.distance(start.along(line, 1e-5)) > before
        };
        let convert = |h: super::BodyHit| Impact {
            body: h.body,
            proxy: self.bodies[h.body].proxies[h.proxy].proxy.cache_index,
            part: h.part,
            point: from.along(line, h.enter),
            exit: from.along(line, h.exit),
            seconds: 0.0,
            travel: h.enter,
            material: 0.0,
            remaining: 0.0,
            radial: false,
            radial_distance: 0.0,
        };
        if self.input.cluster_motion.is_empty() {
            let first = self.first_hit(from, line, reach, radius, |i| eligible[i])?;
            if first.enter > 1e-7 || !outward(&self.bodies[first.body], from) {
                return Some(convert(first));
            }
            return self
                .first_hit(from, line, reach, radius, |i| {
                    eligible[i] && !outward(&self.bodies[i], from)
                })
                .map(convert);
        }
        self.bodies
            .iter()
            .enumerate()
            .filter(|(i, _)| eligible[*i])
            .filter_map(|(i, body)| {
                let start = from.minus(self.cluster_offset(i, time)?);
                if outward(body, start) {
                    return None;
                }
                self.first_hit(start, line, reach, radius, |j| j == i)
                    .map(convert)
            })
            .min_by(|a, b| a.travel.total_cmp(&b.travel))
    }

    pub(super) fn cluster_cover_distance(
        &self,
        from: Vec3,
        line: Vec3,
        reach: f64,
        radius: f64,
    ) -> f64 {
        self.input
            .cluster_cover
            .iter()
            .filter_map(|b| b.sweep(from, line, reach, radius))
            .min_by(f64::total_cmp)
            .unwrap_or(f64::INFINITY)
    }
    pub(crate) fn cluster_visible(&self, from: Vec3, to: Vec3) -> bool {
        let delta = to.minus(from);
        delta.normalized().is_none_or(|dir| {
            self.cluster_cover_distance(from, dir, delta.length(), 0.) >= delta.length()
        })
    }
    pub(crate) fn cluster_blast_recipients<'a>(
        &'a self,
        from: Vec3,
        radius: f64,
        time: f64,
        eligible: &'a [bool],
    ) -> impl Iterator<Item = (usize, f64)> + 'a {
        self.bodies
            .iter()
            .zip(eligible)
            .enumerate()
            .filter_map(move |(i, (b, eligible))| {
                let local = from.minus(self.cluster_offset(i, time)?);
                if !eligible || b.radial_distance(local) > radius {
                    return None;
                }
                let (low, high) = b
                    .radial_proxy
                    .as_ref()
                    .map_or((b.low, b.high), |p| (p.low, p.high));
                let bounds = crate::model::CoverBox { low, high };
                let offset = bounds.distance_vector(local);
                let d = offset.length();
                (d <= 1. || self.cluster_visible(from, from.minus(offset)))
                    .then_some((i, d.min(radius.next_down())))
            })
    }

    pub(crate) fn trace_cluster_child(
        &self,
        model: &ClusterFlight,
        launch: ChildLaunch,
        eligible: &[bool],
        trace: bool,
    ) -> ChildTerminal {
        let ChildLaunch {
            origin,
            direction: initial,
            orientation,
            aim,
            actor,
            birth,
            life,
        } = launch;
        let mut trajectory = Vec::new();
        if trace {
            trajectory.push((0.0, origin));
        }
        let mut pos = origin.0.map(|v| v as f32);
        let mut dir = initial.0.map(|v| v as f32);
        let mut target = aim.map(|p| {
            p.along(
                actor
                    .and_then(|i| self.cluster_offset(i, birth))
                    .unwrap_or(Vec3([0.; 3])),
                1.0,
            )
            .0
            .map(|x| x as f32)
        });
        let mut clock = 0.0_f32;
        let mut noise_clock = 0.0_f32;
        let mut noise_index = 0;
        let mut smooth = 0.0_f32;
        let mut rotation = orientation.unwrap_or_else(|| forward_q(dir));
        let mut steering_clock = 0.0;
        let mut carry = 0.0;
        while clock < life {
            let frame_dt = (self.input.frame_seconds as f32).min(life - clock);
            let unguided = clock < model.unguided;
            let dt = if unguided {
                let step = frame_dt.min(model.unguided - clock);
                carry = frame_dt - step;
                step
            } else {
                frame_dt + std::mem::take(&mut carry)
            };
            let speed = if unguided {
                noise_clock += dt;
                if noise_clock > 1. / 60. {
                    noise_clock -= 1. / 60.;
                    if let Some(m) = model.noise.get(noise_index) {
                        let [x, y, z] = dir;
                        dir = [
                            x * m[0] + y * m[2] + z * m[5],
                            y * m[3] + z * m[6],
                            x * m[1] + y * m[4] + z * m[7],
                        ];
                    }
                    noise_index += 1;
                }
                model.speed
            } else {
                smooth = (smooth + frame_dt).min(model.handover);
                steering_clock += dt;
                if let Some(index) = actor {
                    if let (Some(origin), Some(offset)) =
                        (aim, self.cluster_offset(index, birth + f64::from(clock)))
                    {
                        target = Some(origin.along(offset, 1.0).0.map(|v| v as f32));
                    }
                }
                let wanted = target.map_or(rotation, |p| {
                    local_look(rotation, std::array::from_fn(|i| p[i] - pos[i]))
                });

                let cos = rotation
                    .iter()
                    .zip(wanted)
                    .map(|(x, y)| x * y)
                    .sum::<f32>()
                    .abs()
                    .min(1.);
                let angle = 2. * libm::acosf(cos);
                let max = model.turn_deg.to_radians() * steering_clock;
                rotation = slerp(rotation, wanted, if angle > max { max / angle } else { 1. });
                let t = smooth / model.handover;
                dir = rotate(slerp(forward_q(dir), rotation, t * t * t), [0., 0., 1.]);
                model.guided_speed
            };
            let next: V = std::array::from_fn(|i| pos[i] + dir[i] * speed * dt);
            let from = Vec3(pos.map(f64::from));
            let delta = Vec3(next.map(f64::from)).minus(from);
            if let Some(line) = delta.normalized() {
                let length = delta.length();
                let floor = self.input.player.world.0[7] + f64::from(model.sweep);
                let ground = if line.0[1] < 0. {
                    ((floor - from.0[1]) / line.0[1]).max(0.)
                } else {
                    f64::INFINITY
                };
                let ground =
                    ground.min(self.cluster_cover_distance(from, line, length, model.sweep.into()));
                let hit = self.child_contact(
                    from,
                    line,
                    ground.min(length),
                    model.sweep.into(),
                    birth + f64::from(clock + frame_dt),
                    eligible,
                );
                if hit.is_some() || ground <= length {
                    let dist = hit.as_ref().map_or(ground, |h| h.travel);
                    let point = from.along(line, dist);
                    let seconds = f64::from(clock) + f64::from(frame_dt) * dist / length;
                    if trace {
                        trajectory.push((seconds, point));
                    }
                    return ChildTerminal {
                        trajectory,
                        point,
                        seconds,
                        hit,
                        expired: false,
                    };
                }
            }
            pos = next;
            clock += frame_dt;
            if trace
                && trajectory
                    .last()
                    .is_none_or(|(t, _)| f64::from(clock) - t >= 1.0 / 60.0 || clock >= life)
            {
                trajectory.push((f64::from(clock), Vec3(pos.map(f64::from))));
            }
        }
        ChildTerminal {
            trajectory,
            point: Vec3(pos.map(f64::from)),
            seconds: life.into(),
            hit: None,
            expired: true,
        }
    }
}
