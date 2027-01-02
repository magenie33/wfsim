// SPDX-License-Identifier: AGPL-3.0-or-later
//! ClusterBombProjectile launch arc and independent contact/explosion packets.
//! See docs/MECHANICS.md, Cluster bomblets, and WEAPON-CLOSURE-LUA-EDGES.
use super::*;
use crate::rules::geometry::Vec3;

use crate::rules::geometry::rotation::{cross, euler_to_quaternion};
use crate::rules::math::Portable;

/// Unit quaternion rotation via two cross products.
#[wfsim_gas_macro::metered]
fn rotate([x, y, z, w]: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let axis = [x, y, z];
    let t = cross(axis, v).map(|a| 2. * a);
    let c = cross(axis, t);
    std::array::from_fn(|i| v[i] + w * t[i] + c[i])
}

/// Q98 P3 OnImpact and Die reflect the velocity and align local +Z to it.
/// An antiparallel reference uses a half turn around Y.
#[wfsim_gas_macro::metered]
fn launch_axis(incoming: Vec3, normal: Vec3, local: [f64; 3]) -> [f32; 3] {
    let reference = if normal.length() > 0.01 {
        let n = normal.normalized().unwrap_or(normal);
        incoming.along(n, -2. * incoming.dot(n))
    } else {
        incoming
    };
    let [x, y, z] = reference.normalized().unwrap_or(Vec3([0., 0., 1.])).0;
    let norm = libm::sqrt(x * x + y * y + (1. + z) * (1. + z));
    let q = if norm > 1e-9 {
        [-y, x, 0., 1. + z].map(|a| (a / norm) as f32)
    } else {
        [0., 1., 0., 0.]
    };
    rotate(q, local.map(|a| a as f32))
}

/// Q98 P3 0x0157d4e0 uses a polar Gaussian pair bounded at three sigma.
#[wfsim_gas_macro::metered]
fn cone_angles(rng: &mut Rng, shift: f64, arc: f64) -> [f32; 2] {
    loop {
        let x = 2. * rng.next_f64() - 1.;
        let y = 2. * rng.next_f64() - 1.;
        let r = x * x + y * y;
        if r > 0. && r < 1. {
            let scale = libm::sqrt(-2. * r.ln_portable() / r);
            return [x, y].map(|v| (shift + (v * scale).clamp(-3., 3.) * (arc / 3.)) as f32);
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn launch(
    scene: &crate::scene::Scene,
    spec: crate::model::ClusterFlight,
    parts: crate::build::loadout::ResolvedCluster,
    point: Vec3,
    host: Option<usize>,
    incoming: Vec3,
    normal: Vec3,
    eligible: &[bool],
    start: f64,
    instance: u32,
    rng: &mut Rng,
    events: &mut Vec<PendingLanding>,
    rec: &mut crate::record::Record,
    shot: Option<u32>,
) {
    let count = parts.count.round().clamp(0., 20.) as u32;
    let mut targets = eligible.to_vec();
    if let Some(body) = host {
        targets[body] = false;
    }
    let cone = spec.cluster_direction.map(|local| {
        let shift = (2. * rng.next_f64() - 1.) * spec.shift_deg;
        (launch_axis(incoming, normal, local), shift)
    });
    let base = libm::atan2(-incoming.0[0], -incoming.0[2]);
    let slots = if spec.arc_deg >= 360. {
        count
    } else {
        count.saturating_sub(1)
    }
    .max(1);
    for i in 0..count {
        let mut child = scene.launch_flight(false, 0., 0., eligible, None);
        child.entity = Some("cluster");
        child.muzzle = point;
        child.direction = if let Some((axis, shift)) = cone {
            let [pitch, yaw] = cone_angles(rng, shift, spec.arc_deg);
            let q = euler_to_quaternion([yaw, pitch, 0.]);
            Vec3(rotate(q, axis).map(f64::from))
                .normalized()
                .unwrap_or(incoming)
        } else {
            let angle = base
                + (spec.shift_deg + spec.arc_deg * (f64::from(i) / f64::from(slots) - 0.5))
                    .to_radians();
            let (x, z) = libm::sincos(angle);
            Vec3([x, spec.vertical, z]).normalized().unwrap_or(incoming)
        };
        let life = spec.lifetime
            + if spec.lifetime_variance > 0. {
                (rng.next_f64() * 2. - 1.) * spec.lifetime_variance
            } else {
                0.
            };
        let model = crate::model::ReboundBlast {
            reflections: 0,
            lifetime_seconds: life,
            restitution: 0.,
            start_life_on_impact: false,
        };
        let profile = crate::model::BallisticsRuntime {
            gravity_multiplier: spec.gravity_multiplier as f32,
            ..Default::default()
        };
        scene.trace_ballistic_bursts(
            &mut child,
            model,
            &profile,
            spec.speed,
            0.,
            None,
            None,
            true,
            &targets,
            &[],
        );
        let Some(det) = child.detonations.first() else {
            continue;
        };
        let at = start + det.seconds + spec.embed_time;
        if let Some(h) = child.impacts.first() {
            events.push(PendingLanding {
                instance,
                follows: instance > 0,
                radial_only: true,
                child: Some(ChildPacket::Contact),
                ..PendingLanding::new(at, crate::scene::Impact { radial: true, ..*h })
            });
        }
        for (body, distance) in
            scene.burst_distances(det.point, parts.blast.radius_m, det.seconds, eligible)
        {
            if parts.blast.falloff_at(distance) <= 0. {
                continue;
            }
            let (proxy, part) = scene.nearest_proxy_to(det.point, body);
            let hit = crate::scene::Impact {
                body,
                proxy,
                part,
                point: det.point,
                exit: det.point,
                travel: det.travel,
                seconds: det.seconds,
                material: 0.,
                remaining: 0.,
                radial: true,
                radial_distance: distance,
            };
            child.radial_impacts.push(hit);
            events.push(PendingLanding {
                instance,
                follows: instance > 0,
                radial_only: true,
                child: Some(ChildPacket::Blast),
                splash: det.body != Some(body),
                ..PendingLanding::new(at, hit)
            });
        }
        rec.trace_spatial(start, shot, i, child);
    }
}

#[wfsim_gas_macro::metered]
impl SpatialArrival {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::fight) fn release_cluster(
        &self,
        scene: &crate::scene::Scene,
        spec: crate::model::ClusterFlight,
        parts: crate::build::loadout::ResolvedCluster,
        bodies: &[Body],
        rng: &mut Rng,
        queue: &mut super::super::landing_queue::LandingQueue,
        rec: &mut crate::record::Record,
    ) {
        let hit = self.spatial.impact;
        let eligible: Vec<_> = bodies
            .iter()
            .map(|b| b.state.phase == Phase::Physical)
            .collect();
        if !eligible[hit.body] || self.was_blocked() {
            return;
        }
        let Some(direction) = hit.point.minus(scene.muzzle()).normalized() else {
            return;
        };
        let mut events = Vec::new();
        launch(
            scene,
            spec,
            parts,
            hit.point,
            Some(hit.body),
            direction,
            // The contact packet has no proxy normal. Approximate normal incidence.
            Vec3(direction.0.map(|v| -v)),
            &eligible,
            self.t,
            self.spatial.instance,
            rng,
            &mut events,
            rec,
            self.shot().shot,
        );
        for mut e in events {
            let body = &bodies[e.impact.body];
            e.launched_offset = super::super::displacement::live_offset(body, self.t);
            e.launched_pose = super::super::displacement::active_pose(body, self.t);
            e.ray = self.spatial.ray;
            if let super::super::landing_queue::Arrival::Spatial(child) =
                e.into_arrival(&self.shot, false, false)
            {
                queue.push_spatial(child);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_forward_follows_reflection_and_preserves_up_at_half_turn() {
        let forward = Vec3([0., 0., 1.]);
        assert_eq!(launch_axis(forward, Vec3([0.; 3]), forward.0), [0., 0., 1.]);
        assert_eq!(launch_axis(forward, forward, [0., 0.5, 1.]), [0., 0.5, -1.]);
        let axis = launch_axis(forward, Vec3([1., 0., -1.]), forward.0);
        assert!((axis[0] - 1.).abs() < 1e-6 && axis[2].abs() < 1e-6);
    }

    #[test]
    fn gaussian_angles_share_shift_but_vary_independently() {
        let mut rng = Rng::new(17);
        let mut sum = [0.; 2];
        let mut product = 0.;
        for _ in 0..4096 {
            let angles = cone_angles(&mut rng, 10., 25.);
            for (i, a) in angles.into_iter().enumerate() {
                assert!((-15. ..=35.).contains(&a));
                sum[i] += a - 10.;
            }
            product += (angles[0] - 10.) * (angles[1] - 10.);
        }
        assert!(sum.iter().all(|s| s.abs() / 4096. < 0.6));
        assert!(product.abs() / 4096. < 5.);
    }
}
