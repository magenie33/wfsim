// SPDX-License-Identifier: AGPL-3.0-or-later
//! ClusterBombProjectile launch arc and independent contact/explosion packets.
//! See docs/MECHANICS.md, Cluster bomblets, and WEAPON-CLOSURE-LUA-EDGES.
use super::*;
use crate::rules::geometry::Vec3;

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn launch(
    scene: &crate::scene::Scene,
    spec: crate::model::ClusterFlight,
    parts: crate::build::loadout::ResolvedCluster,
    point: Vec3,
    host: Option<usize>,
    incoming: Vec3,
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
    let base = libm::atan2(-incoming.0[0], -incoming.0[2]);
    let slots = if spec.arc_deg >= 360. {
        count
    } else {
        count.saturating_sub(1)
    }
    .max(1);
    for i in 0..count {
        let angle = base
            + (spec.shift_deg + spec.arc_deg * (f64::from(i) / f64::from(slots) - 0.5))
                .to_radians();
        let (x, z) = libm::sincos(angle);
        let mut child = scene.launch_flight(false, 0., 0., eligible, None);
        child.entity = Some("cluster");
        child.muzzle = point;
        child.direction = Vec3([x, spec.vertical, z]).normalized().unwrap_or(incoming);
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
