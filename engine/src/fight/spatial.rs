// SPDX-License-Identifier: AGPL-3.0-or-later
//! Schedule geometry-derived recipients through the ordinary pellet damage path.
use super::*;
use std::{cell::Cell, rc::Rc};

pub(super) mod beam;
mod direct_fork;
mod fork_contacts;
mod straight_flights;
mod lightning;
mod cluster;

#[wfsim_gas_macro::metered]
fn reverse_side(incoming: crate::rules::geometry::Vec3, offset: crate::rules::geometry::Vec3) -> bool {
    incoming.dot(offset) <= 0.
}
pub(super) use fork_contacts::ForkContacts;
pub(super) use straight_flights::StraightFlights;

#[wfsim_gas_macro::metered]
fn acquire_extending_beam(scene: &crate::scene::Scene, active: &FightParams, path: &mut crate::scene::Flight,
    range: f64, eligible: &[bool]) {
    let Some((_, _, cone)) = active.bespoke.as_ref().and_then(|b| b.extending_beam) else { return };
    if cone <= 0.0 || !path.impacts.is_empty() || range <= 0.0 { return; }
    let Some(line) = path.aim_target.minus(path.camera).normalized() else { return };
    let Some(target) = scene.beam_acquire(path.muzzle, path.camera, line, cone, range, eligible).into_iter().next() else { return };
    let Some(direction) = target.point.minus(path.muzzle).normalized() else { return };
    let reach = scene.floor_contact(path.muzzle, direction, None, range).map_or(range, |(_, d, _)| d);
    if let Some(hit) = scene.contact_impact(path.muzzle, direction, reach, active.projectile_width_m * 0.5, eligible) {
        path.direction = direction;
        path.stopped_at = Some(hit.point);
        path.impacts.push(hit);
    }
}

#[wfsim_gas_macro::metered]
fn active_trace_width_m(active: &FightParams, beam_ramp: f64) -> f64 {
    match active.beam_ramp.or_else(|| active.beam.and_then(|b| b.ramp)) {
        Some(ramp) if ramp.initial_width_m > 0.0 && ramp.ceiling > active.beam_ramp_floor => {
            let focus = ((beam_ramp - active.beam_ramp_floor) / (ramp.ceiling - active.beam_ramp_floor))
                .clamp(0.0, 1.0);
            ramp.initial_width_m + (active.projectile_width_m - ramp.initial_width_m) * focus
        }
        _ => active.projectile_width_m,
    }
}

/// A spatial landing uses the recipient as the primary target of settlement.
/// The rest of the source configuration is shared by all of its landings.
pub(super) struct Recipient<'p> {
    source: &'p FightParams,
    index: usize,
    params: FightParams,
}

#[wfsim_gas_macro::metered]
impl<'p> Recipient<'p> {
    pub(super) fn params<'a>(
        source: &'p FightParams,
        cached: &'a mut Option<Box<Self>>,
        index: usize,
    ) -> &'a FightParams
    where
        'p: 'a,
    {
        if index == 0 && source.gauge_charging_body_parts.is_empty() {
            return source;
        }
        if cached.as_ref().is_none_or(|view| !std::ptr::eq(view.source, source)) {
            let mut params = source.clone();
            params.gauge_charging_body_parts.clear();
            *cached = Some(Box::new(Self { source, index: 0, params }));
        }
        let view = cached.as_mut().unwrap();
        if view.index != index {
            let spec = source.body(index).expect("prepared spatial recipient");
            view.params.foe.clone_from(spec.params);
            view.params.faction_multiplier = source.faction_multiplier_for(spec.params.faction);
            view.params.body_parts.clear();
            view.params.body_parts.extend_from_slice(spec.body_parts);
            view.params.target_at = spec.at;
            view.index = index;
        }
        &view.params
    }
}

#[derive(Clone, Copy)]
pub(super) struct ReboundLeg {
    speed: f64,
    until: f64,
    remaining: u32,
}

#[derive(Clone)]
pub(super) struct HomingPass {
    pub launched_at: f64,
    pub spawn_origin: crate::rules::geometry::Vec3,
    pub remaining_hits: u32,
    pub spec: crate::model::HomingReturnSpec,
}

/// Q98 P3 FindBounceTarget (0x0117d9ac) minimizes a signed quotient.
#[wfsim_gas_macro::metered]
fn glaive_score(distance: f64, dot: f64, visited: bool, others: usize) -> Option<f64> {
    if dot.abs() < 1e-6 { return None; }
    let penalties = others + usize::from(visited);
    Some((distance + 20.0 * penalties as f64) / dot)
}

/// Q98 P3 Glaive::Return and UpdateFlight damp velocity before accelerating
/// to the modded speed cap. The catch sphere and recall timeout bound the trip.
#[wfsim_gas_macro::metered]
fn return_seconds(distance: f64, speed: f64, accel: f64) -> f64 {
    let remaining = (distance - 6.0).max(0.0);
    let v0 = 0.2 * speed;
    let ramp = (speed - v0) / accel;
    let ramp_distance = 0.5 * (v0 + speed) * ramp;
    if remaining <= ramp_distance {
        (libm::sqrt(v0 * v0 + 2.0 * accel * remaining) - v0) / accel
    } else {
        ramp + (remaining - ramp_distance) / speed
    }
    .min(2.0)
}

#[derive(Clone)]
pub(super) struct ReturningBounce {
    pub seek: Option<crate::rules::geometry::ballistics::BounceSeek>,
    pub launched_at: f64,
    pub remaining_bounces: u32,
    pub speed_mps: f64,
    pub return_accel: f64,
    pub range_m: f64,
    pub chance: f64,
    pub headshot_chance: f64,
    pub arming_m: f64,
    pub last_dir: crate::rules::geometry::Vec3,
    pub last_proc: Option<crate::rules::damage::DamageType>,
    pub visited: Vec<usize>,
}

/// Client `RandomProcGlaive::PickProc` (`0x140163b40`): picks uniformly from
/// `{Heat, Cold, Electricity, Toxin}` excluding the previous bounce's element.
#[wfsim_gas_macro::metered]
pub(super) fn pick_nonrepeating_primary(
    last: Option<crate::rules::damage::DamageType>,
    rng: &mut Rng,
) -> crate::rules::damage::DamageType {
    use crate::rules::damage::DamageType;
    const PRIMARY_ELEMENTS: [DamageType; 4] = [
        DamageType::Heat,
        DamageType::Cold,
        DamageType::Electricity,
        DamageType::Toxin,
    ];
    let mut candidates = [DamageType::Heat; 4];
    let mut n = 0usize;
    for &elem in &PRIMARY_ELEMENTS {
        if Some(elem) != last {
            candidates[n] = elem;
            n += 1;
        }
    }
    let idx = ((rng.next_f64() * n as f64) as usize).min(n.saturating_sub(1));
    candidates[idx]
}

pub(super) struct SweepContact {
    pub share: f64,
    pub ordinal: usize,
    pub generation: u32,
    pub crit_tier: Rc<Cell<Option<u32>>>,
}

#[derive(Clone, Copy)]
pub(super) struct InFlightRay {
    pub muzzle: crate::rules::geometry::Vec3,
    pub direction: crate::rules::geometry::Vec3,
    pub width_m: f64,
    pub range_m: f64,
    pub launched_offset: crate::rules::geometry::Vec3,
    pub launched_pose: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChildPacket { Contact, Blast }

pub(super) struct SpatialLanding {
    pub sweep: Option<SweepContact>,
    pub impact: crate::scene::Impact,
    pub in_flight_ray: Option<InFlightRay>,
    pub launched_offset: crate::rules::geometry::Vec3,
    pub launched_pose: u8,
    pub miss: bool,
    pub first: bool,
    pub last: bool,
    pub instance: u32,
    pub follows: bool,
    pub contact: usize,
    pub splash: bool,
    pub unattached: bool,
    pub impact_pulse: bool,
    pub child: Option<ChildPacket>,
    pub dissolving_blast: Option<bool>,
    pub planted_contact: bool,
    pub grenade_fuse: Option<(f64, bool)>,
    pub mercy: bool,
    pub bubble: Option<super::nullifier::Contact>,
    pub ray: u32,
    pub rebound_leg: Option<ReboundLeg>,
    pub returning_bounce: Option<ReturningBounce>,
    pub homing_pass: Option<HomingPass>,
    pub forced_radial_proc: Option<crate::rules::damage::DamageType>,
    pub remote_detonation: bool,
    pub defer_lingering_seconds: f64,
    pub refresh_orb_gen: Option<u32>,
    pub lightning: bool,
    pub beam: Option<beam::Seed>,
    pub redirected: bool,
    pub requeried: bool,
}

struct SpatialShot {
    unique: Cell<[Option<usize>; 3]>,
    per_instance_unique: std::cell::RefCell<Vec<(u32, [Option<usize>; 3])>>,
    blocked: std::cell::RefCell<Vec<(u32, u32)>>,
    combo_contacts: Option<u32>,
    combo_factor: Cell<Option<f64>>,
    landing: Landing,
    progress: Cell<Progress>,
}

/// A queued contact owns its geometry and shares the pull's resolved values.
pub(super) struct SpatialArrival {
    pub(super) t: f64,
    pub(super) spatial: SpatialLanding,
    pub(super) radial_only: bool,
    pub(super) round_multishot: f64,
    pub(super) beam_merge: Option<f64>,
    shot: Rc<SpatialShot>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Progress {
    head_pellets: u32,
    landed: bool,
    big: bool,
    head: bool,
}

#[wfsim_gas_macro::metered]
impl SpatialArrival {
    pub(super) fn shot(&self) -> &Landing {
        &self.shot.landing
    }

    pub(super) fn was_blocked(&self) -> bool {
        self.shot
            .blocked
            .borrow()
            .contains(&(self.spatial.ray, self.spatial.instance))
    }
    pub(super) fn block_ray(&self) {
        self.shot
            .blocked
            .borrow_mut()
            .push((self.spatial.ray, self.spatial.instance));
    }

    pub(super) fn deflect(
        &self,
        scene: &crate::scene::Scene,
        active: &FightParams,
        actor_states: &[Body],
        at: f64,
        queue: &mut super::landing_queue::LandingQueue,
        rec: &mut crate::record::Record,
    ) {
        let Some(gate) = self.spatial.bubble else { return };
        if !gate.speed.is_finite() {
            return;
        }
        let travel = ((at - gate.fired_at) * gate.speed).max(0.);
        let point = gate.from.along(gate.dir, travel);
        let Some(normal) = point.minus(gate.center).normalized() else {
            return;
        };
        let direction = gate.dir.along(normal, -2. * gate.dir.dot(normal));
        let from = point.along(direction, 1e-5);
        let eligible: Vec<_> = actor_states.iter().map(|b| b.state.phase == Phase::Physical).collect();
        let reach = (active.range_m - travel)
            .min(gate.speed * scene.input().maximum_flight_seconds)
            .min(scene.projectile_surface(from, direction).0);
        let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
        path.muzzle = from;
        path.direction = direction;
        path.entity = Some("nullifier_deflection");
        if let Some(mut impact) =
            scene.contact_impact(from, direction, reach, active.projectile_width_m * 0.5, &eligible)
        {
            impact.seconds = impact.travel / gate.speed;
            let stamp = at + impact.seconds;
            path.impacts.push(impact);
            let event = PendingLanding {
                redirected: true,
                instance: self.spatial.instance,
                ray: self.spatial.ray.wrapping_add(1 << 30),
                ..PendingLanding::new(stamp, impact)
            }
            .into_arrival(&self.shot, false, false);
            queue.extend_sorted_iter(stamp, stamp, std::iter::once(event));
        }
        rec.trace_spatial(at, self.shot().shot, self.spatial.instance, path);
    }
    pub(super) fn unique_contacts(&self, landed: bool) -> u32 {
        let mut seen = self.shot.unique.get();
        if landed && !self.radial_only && !self.spatial.miss && !seen.contains(&Some(self.spatial.impact.body)) {
            if let Some(free) = seen.iter_mut().find(|s| s.is_none()) {
                *free = Some(self.spatial.impact.body);
                self.shot.unique.set(seen);
            }
        }
        seen.iter().flatten().count() as u32
    }
    /// `StalkerBowInvisibilityOnMultiHitMod.lua` counts distinct victims per
    /// individual arrow (`arrowId`), never summing across multishot arrows.
    pub(super) fn max_instance_unique_contacts(&self, landed: bool) -> u32 {
        let mut map = self.shot.per_instance_unique.borrow_mut();
        if landed && !self.radial_only && !self.spatial.miss {
            let inst = self.spatial.instance;
            let body = self.spatial.impact.body;
            let entry = if let Some((_, seen)) = map.iter_mut().find(|(id, _)| *id == inst) {
                seen
            } else {
                map.push((inst, [None; 3]));
                &mut map.last_mut().unwrap().1
            };
            if !entry.contains(&Some(body)) {
                if let Some(free) = entry.iter_mut().find(|s| s.is_none()) {
                    *free = Some(body);
                }
            }
        }
        map.iter()
            .map(|(_, seen)| seen.iter().flatten().count() as u32)
            .max()
            .unwrap_or(0)
    }
    pub(super) fn same_shot(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.shot, &other.shot)
    }

    pub(super) fn spawn_radial(
        &self,
        t: f64,
        impact: crate::scene::Impact,
        splash: bool,
        impact_pulse: bool,
        launched_offset: crate::rules::geometry::Vec3,
        launched_pose: u8,
    ) -> Self {
        Self {
            t,
            spatial: SpatialLanding {
                sweep: None,
                impact,
                in_flight_ray: None,
                launched_offset,
                launched_pose,
                miss: false,
                first: false,
                last: false,
                instance: self.spatial.instance,
                follows: self.spatial.follows,
                contact: self.spatial.contact,
                splash,
                unattached: self.spatial.unattached,
                child: None,
                impact_pulse,
                dissolving_blast: None,
                planted_contact: false,
                grenade_fuse: None,
                mercy: false,
                bubble: None,
                ray: self.spatial.ray,
                rebound_leg: None,
                returning_bounce: None,
                homing_pass: None,
                forced_radial_proc: None,
                remote_detonation: false,
                defer_lingering_seconds: 0.0,
                refresh_orb_gen: self.spatial.refresh_orb_gen,
                lightning: false,
                beam: None,
                redirected: self.spatial.redirected,
                requeried: true,
            },
            radial_only: true,
            round_multishot: self.round_multishot,
            beam_merge: None,
            shot: Rc::clone(&self.shot),
        }
    }

    /// Spawn a live 3D radial explosion for a returning-projectile bounce arrival
    /// (e.g. Cedo / Cedo Prime glaive) using current live target positions/poses
    /// and a single per-explosion `RandomProcGlaive` element (`0x14156c580`).
    #[allow(clippy::too_many_arguments)]
    #[wfsim_gas_macro::metered]
    pub(super) fn spawn_returning_radial(
        &mut self,
        at: f64,
        base_scene: &crate::scene::Scene,
        active: &FightParams,
        bodies: &[Body],
        rng: &mut Rng,
        queue: &mut super::landing_queue::LandingQueue,
    ) {
        let Some(bounce) = self.spatial.returning_bounce.as_mut() else {
            return;
        };
        let Some(rad) = active.radial.filter(|r| r.on_direct_hit) else {
            return;
        };
        if self.spatial.impact.travel < bounce.arming_m {
            return;
        }
        let chosen_proc = active
            .bespoke
            .as_deref()
            .is_some_and(|b| b.radial_random_nonrepeating_primary_proc)
            .then(|| {
                let p = pick_nonrepeating_primary(bounce.last_proc, rng);
                bounce.last_proc = Some(p);
                p
            });
        let center = self.spatial.impact.point;
        let reach = rad.radius_m;
        let has_cover = !base_scene.input().cover.is_empty();
        let delay = rad.contact_delay(rng);
        let stamp = at + delay;
        for (bi, body) in bodies.iter().enumerate() {
            if body.state.phase != Phase::Physical {
                continue;
            }
            let off = super::displacement::live_offset(body, at);
            let pose = super::displacement::active_pose(body, at);
            let (dist, proxy, part) = base_scene.distance_and_nearest_proxy_posed(center, bi, off, pose);
            if dist > reach || rad.falloff_at(dist) <= 0.0 {
                continue;
            }
            if has_cover && base_scene.obstructed(center, base_scene.body_aabb_center_posed(bi, off, pose)) {
                continue;
            }
            let rad_impact = crate::scene::Impact {
                body: bi,
                proxy,
                part,
                point: center,
                exit: center,
                seconds: self.spatial.impact.seconds,
                travel: self.spatial.impact.travel,
                material: 0.0,
                remaining: 0.0,
                radial: true,
                radial_distance: dist,
            };
            let mut ev = self.spawn_radial(stamp, rad_impact, bi != self.spatial.impact.body, false, off, pose);
            ev.spatial.forced_radial_proc = chosen_proc;
            queue.push_spatial(ev);
        }
    }

    /// Advance a returning bouncing projectile by one live hop (`Glaive::StepAndSmartBounce`,
    /// `0x1412486ab`), or begin its return flight to the wielder when bounces exhaust,
    /// `AutoRecallTimer` (3.0 s) elapses, or no eligible target remains in seek range.
    #[allow(clippy::too_many_arguments)]
    #[wfsim_gas_macro::metered]
    pub(super) fn advance_returning_bounce(
        &mut self,
        at: f64,
        base_scene: &crate::scene::Scene,
        bodies: &[Body],
        bespoke: &mut BespokeState,
        rng: &mut Rng,
        queue: &mut super::landing_queue::LandingQueue,
    ) -> Option<f64> {
        const AUTO_RECALL_SECONDS: f64 = 3.0;

        let mut bounce = self.spatial.returning_bounce.take()?;
        let cur_point = self.spatial.impact.point;
        let cur_body = self.spatial.impact.body;
        if !bounce.visited.contains(&cur_body) {
            bounce.visited.push(cur_body);
        }

        // Non-returning impacts have a reflection budget but no recall timer.
        let limit = if bounce.seek.is_some() { base_scene.input().maximum_flight_seconds } else { AUTO_RECALL_SECONDS };
        let can_bounce = !self.spatial.miss && bounce.remaining_bounces > 0
            && (at - bounce.launched_at) < limit
            && (bounce.chance >= 1.0 || rng.chance(bounce.chance));

        let mut next_target: Option<(usize, crate::rules::geometry::Vec3, f64, crate::rules::geometry::Vec3, u8)> = None;
        if can_bounce {
            let has_cover = !base_scene.input().cover.is_empty();
            let mut targeted = Vec::new();
            if bounce.seek.is_none() && bespoke.returning_in_flight > 1 {
                for event in queue.iter() {
                    if let super::landing_queue::Arrival::Spatial(other) = event {
                        if !other.spatial.miss && other.spatial.returning_bounce.as_ref().is_some_and(|b| b.seek.is_none()) {
                            targeted.push(other.spatial.impact.body);
                        }
                    }
                }
            }
            let mut best_score = f64::INFINITY;
            for (bi, body) in bodies.iter().enumerate() {
                if body.state.phase != Phase::Physical || bi == cur_body
                    || (bounce.seek.is_some() && bounce.visited.contains(&bi))
                {
                    continue;
                }
                let off = super::displacement::live_offset(body, at);
                let pose = super::displacement::active_pose(body, at);
                let dist = base_scene.distance_if_near_radial_body_posed(cur_point, bi, off, pose, bounce.range_m);
                if dist > bounce.range_m {
                    continue;
                }
                let anchor = base_scene.body_aabb_center_posed(bi, off, pose);
                if has_cover && base_scene.obstructed(cur_point, anchor) {
                    continue;
                }
                let delta = anchor.minus(cur_point);
                let center_dist = delta.length();
                let score = if let Some(rule) = bounce.seek {
                    let Some(score) = crate::rules::geometry::ballistics::bounce_seek_score(
                        cur_point.0.map(|v| v as f32), bounce.last_dir.0.map(|v| v as f32),
                        anchor.0.map(|v| v as f32), rule,
                    ) else { continue };
                    f64::from(score)
                } else {
                    let Some(dir) = delta.normalized() else { continue };
                    let others = targeted.iter().filter(|&&body| body == bi).count();
                    let Some(score) = glaive_score(center_dist, dir.dot(bounce.last_dir),
                        bounce.visited.contains(&bi), others) else { continue };
                    score
                };
                if score < best_score {
                    best_score = score;
                    next_target = Some((bi, anchor, center_dist, off, pose));
                }
            }
        }

        if let Some((target_bi, anchor, hop_dist, off, pose)) = next_target {
            let speed = bounce.speed_mps.max(1e-9);
            let hop_dt = hop_dist / speed;
            let arrive_t = at + hop_dt;
            if arrive_t <= bounce.launched_at + limit {
            let dir = anchor.minus(cur_point).normalized().unwrap_or(bounce.last_dir);
            let (proxy, part) = base_scene.nearest_proxy_to_posed(anchor, target_bi, off, pose);
            let impact = crate::scene::Impact {
                body: target_bi,
                proxy,
                part: if bounce.headshot_chance >= 1.0
                    || (bounce.headshot_chance > 0.0 && rng.chance(bounce.headshot_chance))
                {
                    1
                } else {
                    part
                },
                point: anchor,
                exit: anchor,
                seconds: self.spatial.impact.seconds + hop_dt,
                travel: self.spatial.impact.travel + hop_dist,
                material: 0.0,
                remaining: 0.0,
                radial: false,
                radial_distance: 0.0,
            };
            bounce.remaining_bounces -= 1;
            bounce.last_dir = dir;
            let next_arrival = SpatialArrival {
                t: arrive_t,
                spatial: SpatialLanding {
                    sweep: None,
                    impact,
                    in_flight_ray: None,
                    launched_offset: off,
                    launched_pose: pose,
                    miss: false,
                    first: false,
                    last: false,
                    instance: self.spatial.instance,
                    follows: self.spatial.follows,
                    contact: self.spatial.contact + 1,
                    splash: false,
                    unattached: false,
                    child: None,
                    impact_pulse: false,
                    dissolving_blast: None,
                    planted_contact: false,
                    grenade_fuse: None,
                    mercy: false,
                    bubble: None,
                    ray: self.spatial.ray,
                    rebound_leg: None,
                    returning_bounce: Some(bounce),
                    homing_pass: None,
                    forced_radial_proc: None,
                    remote_detonation: false,
                    defer_lingering_seconds: 0.0,
                    refresh_orb_gen: None,
                    lightning: false,
                    beam: None,
                    redirected: true,
                    requeried: false,
                },
                radial_only: false,
                round_multishot: self.round_multishot,
                beam_merge: None,
                shot: Rc::clone(&self.shot),
            };
            queue.push_spatial(next_arrival);
            return None;
            }
        }

        if bounce.seek.is_some() { return None; }
        let distance = cur_point.minus(base_scene.player_origin()).length();
        let ret_t = at + return_seconds(distance, bounce.speed_mps, bounce.return_accel);
        bespoke.returning_ready_at = bespoke.returning_ready_at.max(ret_t);
        bespoke.returning_in_flight = bespoke.returning_in_flight.saturating_sub(1);
        if bespoke.returning_in_flight == 0 {
            Some(bespoke.returning_ready_at + bespoke.returning_refire_interval)
        } else {
            None
        }
    }

    /// Advance a guided returning missile (`BryskoShotgun.lua::OnProjectileContact`)
    /// to its next torso pass on the same live target, or nearest living target
    /// within `seek_range_m` if the locked target died, capped by `max_life_seconds`.
    #[wfsim_gas_macro::metered]
    pub(super) fn advance_homing_pass(
        &mut self,
        at: f64,
        base_scene: &crate::scene::Scene,
        bodies: &[Body],
        queue: &mut super::landing_queue::LandingQueue,
    ) {
        let Some(mut pass) = self.spatial.homing_pass.take() else {
            return;
        };
        if !self.spatial.miss {
            if pass.remaining_hits == 0 {
                return;
            }
            pass.remaining_hits -= 1;
        }
        let cur_body = self.spatial.impact.body;
        let cur_point = self.spatial.impact.point;
        let next_target = if !self.spatial.miss
            && bodies.get(cur_body).is_some_and(|b| b.state.phase == Phase::Physical)
        {
            let off = super::displacement::live_offset(&bodies[cur_body], at);
            let pose = super::displacement::active_pose(&bodies[cur_body], at);
            let anchor = base_scene.body_aabb_center_posed(cur_body, off, pose);
            Some((cur_body, anchor, 0.0, off, pose))
        } else {
            let has_cover = !base_scene.input().cover.is_empty();
            let mut best_dist = f64::INFINITY;
            let mut best = None;
            for (bi, body) in bodies.iter().enumerate() {
                if body.state.phase != Phase::Physical {
                    continue;
                }
                let off = super::displacement::live_offset(body, at);
                let pose = super::displacement::active_pose(body, at);
                let surf = base_scene.distance_if_near_radial_body_posed(
                    cur_point,
                    bi,
                    off,
                    pose,
                    pass.spec.seek_range_m,
                );
                if surf > pass.spec.seek_range_m {
                    continue;
                }
                let anchor = base_scene.body_aabb_center_posed(bi, off, pose);
                if has_cover && base_scene.obstructed(cur_point, anchor) {
                    continue;
                }
                let center_dist = anchor.minus(cur_point).length();
                if center_dist < best_dist {
                    best_dist = center_dist;
                    best = Some((bi, anchor, center_dist, off, pose));
                }
            }
            best
        };
        let Some((target_bi, anchor, move_dist, off, pose)) = next_target else {
            return;
        };
        let speed = pass.spec.turn_speed_mps.max(1e-9);
        let dt = if self.spatial.miss {
            (move_dist / speed).max(0.05)
        } else {
            pass.spec.turn_duration_seconds + move_dist / speed
        };
        let arrive_t = at + dt;
        if arrive_t > pass.launched_at + pass.spec.max_life_seconds {
            return;
        }
        let travel = anchor.minus(pass.spawn_origin).length();
        let impact = crate::scene::Impact {
            body: target_bi,
            proxy: base_scene.torso_proxy(target_bi),
            part: 0,
            point: anchor,
            exit: anchor,
            seconds: arrive_t - pass.launched_at,
            travel,
            material: 0.0,
            remaining: 0.0,
            radial: false,
            radial_distance: 0.0,
        };
        queue.push_spatial(SpatialArrival {
            t: arrive_t,
            spatial: SpatialLanding {
                sweep: None,
                impact,
                in_flight_ray: None,
                launched_offset: off,
                launched_pose: pose,
                miss: false,
                first: false,
                last: false,
                instance: self.spatial.instance,
                follows: true,
                contact: self.spatial.contact + 1,
                splash: false,
                unattached: false,
                child: None,
                impact_pulse: false,
                dissolving_blast: None,
                planted_contact: false,
                grenade_fuse: None,
                mercy: false,
                bubble: None,
                ray: self.spatial.ray,
                rebound_leg: None,
                returning_bounce: None,
                homing_pass: Some(pass),
                forced_radial_proc: None,
                remote_detonation: false,
                defer_lingering_seconds: 0.0,
                refresh_orb_gen: None,
                lightning: false,
                beam: None,
                redirected: false,
                requeried: false,
            },
            radial_only: false,
            round_multishot: self.round_multishot,
            beam_merge: None,
            shot: Rc::clone(&self.shot),
        });
    }

    pub(super) fn reflect_from_corpse(
        &self,
        at: f64,
        scene: &crate::scene::Scene,
        active: &FightParams,
        bodies: &[Body],
        queue: &mut super::landing_queue::LandingQueue,
        rec: &mut crate::record::Record,
    ) {
        let offsets: Vec<_> = scene
            .input()
            .ballistic_target_velocities_mps
            .iter()
            .map(|v| crate::rules::geometry::Vec3(v.0.map(|n| n * (at - self.shot().t))))
            .collect();
        let moving = (!offsets.is_empty()).then(|| scene.with_offsets(&offsets)).flatten();
        let scene = moving.as_ref().unwrap_or(scene);
        let Some(leg) = self.spatial.rebound_leg else { return };
        let Some(radial) = active.radial else { return };
        let hit = self.spatial.impact;
        let mut eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
        // The first leg leaves the fallen part before the replacement body can intercept it.
        eligible[hit.body] = false;
        let up = crate::rules::geometry::Vec3([0., 1., 0.]);
        let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
        path.muzzle = hit.point.along(up, 1e-5);
        path.direction = up;
        path.entity = Some("corpse_rebound");
        let model = crate::model::ReboundBlast {
            reflections: leg.remaining,
            lifetime_seconds: (leg.until - at).max(0.),
            restitution: active.rebound_blast.expect("rebound projectile").restitution,
            start_life_on_impact: false,
        };
        scene.trace_rebound_blast(&mut path, 0, model, leg.speed, active.projectile_width_m * 0.5, &eligible);
        eligible[hit.body] = true;
        let mut events = Vec::new();
        for (leg_idx, det) in path.detonations.iter().enumerate() {
            let stamp = at + det.seconds;
            if let Some(body) = det.body {
                if let Some(impact) = path.impacts.iter().find(|h| h.body == body && h.travel == det.travel) {
                    let depth = leg_idx as u32 + 1;
                    let rebound_leg = (depth <= leg.remaining).then(|| ReboundLeg {
                        remaining: leg.remaining - depth,
                        speed: leg.speed * (0..depth).fold(1., |v, _| v * model.restitution),
                        until: leg.until,
                    });
                    events.push(PendingLanding {
                        instance: self.spatial.instance,
                        redirected: true,
                        rebound_leg,
                        contact: self.spatial.contact + leg_idx + 1,
                        ..PendingLanding::new(stamp, *impact)
                    });
                }
            }
            for (body, distance) in scene.burst_distances(det.point, radial.radius_m, det.seconds, &eligible) {
                if radial.falloff_at(distance) <= 0. {
                    continue;
                }
                let (proxy, part) = scene.nearest_proxy_to(det.point, body);
                let impact = crate::scene::Impact {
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
                path.radial_impacts.push(impact);
                events.push(PendingLanding {
                    instance: self.spatial.instance,
                    redirected: true,
                    radial_only: true,
                    splash: det.body != Some(body),
                    ..PendingLanding::new(stamp, impact)
                });
            }
        }
        rec.redirect_rebound(self.shot().shot, hit);
        rec.trace_spatial(at, self.shot().shot, self.spatial.instance, path);
        let arrivals = events.into_iter().map(|e| e.into_arrival(&self.shot, false, false));
        queue.replace_rebound(self, arrivals);
    }

    pub(super) fn combo_factor(&self, active: &FightParams, state: &mut DoubleTap, firing_inactive_form: bool) -> f64 {
        let (Some(count), Some((per, cap, duration))) = (self.shot.combo_contacts, active.consecutive_hit_damage)
        else {
            return self.shot().dt_mult;
        };
        if let Some(value) = self.shot.combo_factor.get() {
            return value;
        }
        let previous = if firing_inactive_form {
            state.other.0
        } else if self.t < state.expiry {
            state.hits
        } else {
            0
        };
        let hits = if count > 0 { previous.saturating_add(count) } else { 0 };
        if firing_inactive_form {
            state.other = (hits, duration);
        } else {
            state.hits = hits;
            state.expiry = self.t + duration;
        }
        let value = 1. + per * f64::from(hits.saturating_sub(1).min(cap));
        self.shot.combo_factor.set(Some(value));
        value
    }

    pub(super) fn five_head_pellets(&self, hits: u32) -> bool {
        let mut progress = self.shot.progress.get();
        let before = progress.head_pellets;
        progress.head_pellets += hits;
        self.shot.progress.set(progress);
        before < 5 && progress.head_pellets >= 5
    }

    pub(super) fn aggregate(&self, landed: &mut bool, big: &mut bool, head: &mut bool) {
        let mut p = self.shot.progress.get();
        p.landed |= *landed;
        p.big |= *big;
        p.head |= *head;
        *landed = p.landed;
        *big = p.big;
        *head = p.head;
        self.shot.progress.set(p);
    }
}

/// Per-impact data needed to sort a launch before queueing its contacts.
struct PendingLanding {
    sweep: Option<SweepContact>,
    t: f64,
    impact: crate::scene::Impact,
    in_flight_ray: Option<InFlightRay>,
    launched_offset: crate::rules::geometry::Vec3,
    launched_pose: u8,
    beam: Option<beam::Seed>,
    instance: u32,
    contact: usize,
    follows: bool,
    splash: bool,
    unattached: bool,
    impact_pulse: bool,
    child: Option<ChildPacket>,
    dissolving_blast: Option<bool>,
    planted_contact: bool,
    grenade_fuse: Option<(f64, bool)>,
    mercy: bool,
    bubble: Option<super::nullifier::Contact>,
    ray: u32,
    rebound_leg: Option<ReboundLeg>,
    returning_bounce: Option<ReturningBounce>,
    homing_pass: Option<HomingPass>,
    forced_radial_proc: Option<crate::rules::damage::DamageType>,
    remote_detonation: bool,
    defer_lingering_seconds: f64,
    refresh_orb_gen: Option<u32>,
    lightning: bool,
    redirected: bool,
    radial_only: bool,
    miss: bool,
    round_multishot: f64,
    beam_merge: Option<f64>,
}

#[wfsim_gas_macro::metered]
impl PendingLanding {
    fn new(t: f64, impact: crate::scene::Impact) -> Self {
        Self {
            sweep: None,
            t,
            impact,
            in_flight_ray: None,
            launched_offset: crate::rules::geometry::Vec3([0.; 3]),
            launched_pose: 0,
            beam: None,
            instance: 0,
            contact: 0,
            follows: false,
            splash: false,
            unattached: false,
            child: None,
            impact_pulse: false,
            dissolving_blast: None,
            planted_contact: false,
            grenade_fuse: None,
            mercy: false,
            bubble: None,
            ray: 0,
            rebound_leg: None,
            returning_bounce: None,
            homing_pass: None,
            forced_radial_proc: None,
            remote_detonation: false,
            defer_lingering_seconds: 0.0,
            refresh_orb_gen: None,
            lightning: false,
            redirected: false,
            radial_only: false,
            miss: false,
            round_multishot: 1.0,
            beam_merge: None,
        }
    }

    fn pulse(fired_at: f64, impact: crate::scene::Impact, instance: u32, splash: bool, round_multishot: f64) -> Self {
        Self {
            instance,
            follows: instance > 0,
            splash,
            impact_pulse: true,
            radial_only: true,
            round_multishot,
            ..Self::new(fired_at + impact.seconds, impact)
        }
    }

    fn into_arrival(
        self,
        shot: &Rc<SpatialShot>,
        first: bool,
        last: bool,
    ) -> super::landing_queue::Arrival {
        super::landing_queue::Arrival::Spatial(SpatialArrival {
            t: self.t,
            spatial: SpatialLanding {
                sweep: self.sweep,
                impact: self.impact,
                in_flight_ray: self.in_flight_ray,
                launched_offset: self.launched_offset,
                launched_pose: self.launched_pose,
                miss: self.miss,
                first,
                last,
                instance: self.instance,
                follows: self.follows,
                contact: self.contact,
                splash: self.splash,
                unattached: self.unattached,
                child: self.child,
                impact_pulse: self.impact_pulse,
                dissolving_blast: self.dissolving_blast,
                planted_contact: self.planted_contact,
                grenade_fuse: self.grenade_fuse,
                mercy: self.mercy,
                bubble: self.bubble,
                ray: self.ray,
                rebound_leg: self.rebound_leg,
                returning_bounce: self.returning_bounce,
                homing_pass: self.homing_pass,
                forced_radial_proc: self.forced_radial_proc,
                remote_detonation: self.remote_detonation,
                defer_lingering_seconds: self.defer_lingering_seconds,
                refresh_orb_gen: self.refresh_orb_gen,
                lightning: self.lightning,
                beam: self.beam,
                redirected: self.redirected,
                requeried: false,
            },
            radial_only: self.radial_only || shot.landing.radial_only,
            round_multishot: self.round_multishot,
            beam_merge: self.beam_merge,
            shot: Rc::clone(shot),
        })
    }
}

#[wfsim_gas_macro::metered]
fn enqueue_landings(
    queue: &mut super::landing_queue::LandingQueue,
    events: Vec<PendingLanding>,
    shot: Landing,
    burst_completed: Option<bool>,
) {
    enqueue_contacts(queue, events, shot, burst_completed, None);
}

#[wfsim_gas_macro::metered]
fn enqueue_contacts(
    queue: &mut super::landing_queue::LandingQueue,
    mut events: Vec<PendingLanding>,
    mut shot: Landing,
    burst_completed: Option<bool>,
    combo_contacts: Option<u32>,
) {
    events.sort_by(|a, b| {
        a.t.total_cmp(&b.t)
            .then_with(|| b.bubble.is_some().cmp(&a.bubble.is_some()))
    });
    let Some(first) = events.first() else { return };
    let last = events.len() - 1;
    shot.burst_completed = burst_completed;
    let shot = Rc::new(SpatialShot {
        unique: Cell::default(),
        per_instance_unique: Default::default(),
        blocked: Default::default(),
        landing: shot,
        progress: Cell::default(),
        combo_contacts,
        combo_factor: Cell::default(),
    });
    queue.extend_sorted_iter(
        first.t,
        events[last].t,
        events.into_iter().enumerate().map(|(i, event)| {
            event.into_arrival(&shot, i == 0, i == last)
        }),
    );
}

#[wfsim_gas_macro::metered]
pub(super) fn enqueue_sweep(queue: &mut super::landing_queue::LandingQueue, shot: Landing,
    flight: crate::scene::Flight, bodies: &[Body], follow_through: f64, burst: bool, rec: &mut crate::record::Record) {
    let crit_tier = Rc::new(Cell::new(None));
    let count = if follow_through == 0. { 1 } else { flight.impacts.len() };
    let events = flight.impacts.iter().take(count).enumerate().map(|(i, impact)| PendingLanding {
        sweep: Some(SweepContact {
            share: f64::from(crate::rules::math::powf_f32(follow_through as f32, i as f32)),
            ordinal: i, generation: bodies[impact.body].state.generation, crit_tier: Rc::clone(&crit_tier),
        }),
        ..PendingLanding::new(shot.t + impact.seconds, *impact)
    }).collect();
    if rec.is_on() {
        rec.trace_spatial(shot.t, shot.shot, 0, flight);
    }
    enqueue_landings(queue, events, shot, Some(burst));
}

#[wfsim_gas_macro::metered]
pub(super) fn launch<'p>(
    l: Landing,
    active: &'p FightParams,
    me: &mut Combatant<'p>,
    r: &mut RunResult,
    bodies: &[Body],
    rec: &mut crate::record::Record,
    entities: &mut Vec<Entity>,
) {
    let airburst = if active.bespoke.as_ref().is_some_and(|b| b.airborne_detonation)
        && active.tenno.state.airborne_detonation_seconds > 0.0 {
        let triggers = &mut me.bespoke.airborne_triggers;
        while triggers.front().is_some_and(|t| *t <= l.t) { triggers.pop_front(); }
        triggers.push_back(l.t + active.tenno.state.airborne_detonation_seconds);
        triggers.front().map(|t| *t - l.t)
    } else { None };
    let projectile_speed_mps = active.projectile_speed_mps.map(|speed| speed * l.flight_speed_multiplier);
    let burst_completed = Some(
        active
            .burst
            .is_some_and(|b| b.count >= 2 && me.ammo.rounds_this_mag.is_multiple_of(b.count)),
    );
    let Some(scene) = me.params.scene_3d.as_ref().cloned() else {
        return;
    };
    let (scene, aimed_rebuilt) = super::displacement::posed_aimed(
        scene,
        bodies,
        l.t,
        (me.params.respawn_cooldown_seconds > 0.0).then_some(me.aimed_body),
        &mut me.bespoke.moved_scene,
        &mut me.aimed_scene_cache,
    );
    if aimed_rebuilt {
        me.ray_screen = None;
    }
    let player_shift = scene
        .input()
        .player_travel
        .map(|travel| me.arc.wielder_at(&me.params.tenno, l.t).travel_offset(travel));
    let scene = if player_shift.is_some() || me.bespoke.teleport_shift.is_some() {
        let shift = player_shift.unwrap_or(crate::rules::geometry::Vec3([0.;3])).along(me.bespoke.teleport_shift.unwrap_or(crate::rules::geometry::Vec3([0.;3])), 1.);
        scene.with_player_offset(shift).map(std::sync::Arc::new).unwrap_or(scene)
    } else { scene };
    let scene = me.shard_scene.as_mut().and_then(|cache| cache.for_shot(&scene, bodies, l.t)).unwrap_or(scene);
    let scene = if !scene.input().ballistic_target_velocities_mps.is_empty() && bodies.iter().any(|b| b.debuffs.inkblot_until > l.t) {
        let factors: Vec<_> = bodies.iter().map(|b| if b.debuffs.inkblot_until > l.t && b.state.overguard <= 0. { 0.5 } else { 1. }).collect();
        scene.with_target_speeds(&factors).map(std::sync::Arc::new).unwrap_or(scene)
    } else { scene };
    let scene = if let Some(recoil)=scene.input().recoil {
        let before=me.bespoke.last_recoil.map_or(0.,|(at,kick)| (kick-(l.t-at)*recoil.recovery_deg_per_second).max(0.));
        let support = if l.t < me.windows.support_until {0.5} else {0.};
        let live_recoil = super::run::buff_total(active, crate::model::BuffGrant::Recoil, &mut me.buff_stacks, l.t);
        me.bespoke.last_recoil=Some((l.t,(before+recoil.kick_deg*(1.+active.recoil_reduction+live_recoil-support).max(0.)).min(89.)));
        if before>0. { let mut moved=(*scene).clone(); moved.recoil_pitch_deg=before; std::sync::Arc::new(moved) } else { scene }
    } else if active.recoil_mode != crate::model::RecoilMode::Off {
        let spool_frac = active.sustained_fire_rate.map_or(0.0, |s| {
            super::after::spool_after_pause(active, &me.spool, me.ammo.refills, l.t) / s.display_span().2.max(1.0)
        });
        if let Some((sp, spin_scale)) = active
            .recoil_runtime
            .and_then(|rt| rt.spring_for(active.tenno.state.aiming, spool_frac))
        {
            let dt = (l.t - me.bespoke.spring_last_t).max(0.0);
            super::run::step_recoil_spring(
                &mut me.bespoke.spring_px,
                &mut me.bespoke.spring_vx,
                &mut me.bespoke.spring_py,
                &mut me.bespoke.spring_vy,
                &mut me.bespoke.spring_ix,
                &mut me.bespoke.spring_iy,
                dt,
                sp.stiffness,
                sp.dampening,
            );
            me.bespoke.spring_last_t = l.t;
            let pitch = (5.0 * me.bespoke.spring_py).clamp(-85.0, 85.0);
            let yaw = (5.0 * me.bespoke.spring_px).clamp(-85.0, 85.0);
            let support = if l.t < me.windows.support_until { -0.5 } else { 0.0 };
            let live_recoil = super::run::buff_total(active, crate::model::BuffGrant::Recoil, &mut me.buff_stacks, l.t);
            let mod_scale = (1.0 + active.recoil_reduction + live_recoil + support).max(0.0);
            if mod_scale > 0.0 && spin_scale > 0.0 && (sp.strength[0] != 0.0 || sp.strength[1] != 0.0) {
                let uz = me.d.extra.next_f64();
                let uy = me.d.extra.next_f64();
                let ux = me.d.extra.next_f64();
                let us = me.d.extra.next_f64();
                let mut dz = sp.z[0] + (sp.z[1] - sp.z[0]) * uz;
                let mut dy = sp.y[0] + (sp.y[1] - sp.y[0]) * uy;
                let mut dx = sp.x[0] + (sp.x[1] - sp.x[0]) * ux;
                if sp.normalize {
                    let len = (dx * dx + dy * dy + dz * dz).sqrt();
                    if len > 1e-12 {
                        dx /= len;
                        dy /= len;
                        dz /= len;
                    }
                }
                let _ = dz;
                let strength = (sp.strength[0] + (sp.strength[1] - sp.strength[0]) * us) * spin_scale * mod_scale;
                me.bespoke.spring_ix -= dx * strength;
                me.bespoke.spring_iy -= dy * strength;
            }
            if pitch != 0.0 || yaw != 0.0 {
                let mut moved = (*scene).clone();
                moved.recoil_pitch_deg = pitch;
                moved.recoil_yaw_deg = yaw;
                me.ray_screen = None;
                std::sync::Arc::new(moved)
            } else {
                scene
            }
        } else {
            scene
        }
    } else {scene};
    if active.beam.is_some_and(|beam| beam.damage_radius_m > 0. || beam.chain_hops > 0) {
        me.beam_radius_cache.bind_scene(&scene);
    }
    let parts = if me.incarnon.in_base_form && !me.params.gauge_charging_body_parts.is_empty() {
        &me.params.gauge_charging_body_parts
    } else {
        &me.params.body_parts
    };
    let head_weight: f64 = parts
        .iter()
        .filter(|p| p.is_head)
        .map(|p| p.aim_weight)
        .sum();
    let all: f64 = parts.iter().map(|p| p.aim_weight).sum();
    let extension = active.bespoke.as_ref().and_then(|b| b.extending_beam);
    let live_range_add = if active.unmodded_range_m.is_finite() {
        active.unmodded_range_m
            * super::run::buff_total(
                active,
                crate::model::BuffGrant::BeamRangePercent,
                &mut me.buff_stacks,
                l.t,
            )
    } else {
        0.0
    };
    let range = me.bespoke.deployed_range(active, l.t, l.live_rate) + live_range_add;
    let groups = l.rounds.groups(l.n_pellets);
    let misses = (scene.miss_chance > 0.).then(|| {
        groups.iter().map(|&copies| copies > 0 && me.d.aim.chance(scene.miss_chance)).collect::<Vec<_>>()
    });
    let origins = scene.fire_origins(&mut me.fire_state, active.form, &groups);
    let eligible: Vec<_> = bodies
        .iter()
        .map(|b| b.state.phase == Phase::Physical)
        .collect();
    if let Some(mites) = active.bespoke.as_ref().and_then(|b| b.mite_launcher) {
        let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
        let forward = path
            .aim_target
            .minus(path.camera)
            .normalized()
            .unwrap_or(path.direction);
        let speed = projectile_speed_mps.unwrap_or(40.);
        let reach = active.range_m * speed / 40.;
        let aim = scene.contact_impact(path.camera, forward, reach, 0., &eligible);
        let execution = aim.filter(|h| {
            active
                .body(h.body)
                .is_some_and(|spec| bodies[h.body].can_mercy(spec.params, l.t))
        });
        let impacts = execution.map_or_else(
            || {
                scene
                    .beam_acquire(path.muzzle, path.camera, forward, mites.cone_deg, reach, &eligible)
                    .into_iter()
                    .take(mites.targets)
                    .collect()
            },
            |h| vec![h],
        );
        let mut events = Vec::new();
        for (index, mut impact) in impacts.into_iter().enumerate() {
            impact.part = 0;
            impact.seconds = if execution.is_some() { 0. } else { impact.travel / speed };
            path.impacts.push(impact);
            events.push(PendingLanding {
                instance: index as u32,
                mercy: execution.is_some(),
                ..PendingLanding::new(l.t + impact.seconds, impact)
            });
        }
        if events.is_empty() {
            let before = me.ammo.loaded;
            me.ammo.loaded = (me.ammo.loaded + l.spend_this_shot).min(me.ammo.cap);
            if active.spends_ammo_pool() {
                r.ammo_spent = (r.ammo_spent - (me.ammo.loaded - before)).max(0.0);
            }
        }
        rec.trace_spatial(l.t, l.shot, 0, path);
        enqueue_landings(&mut me.in_flight, events, l, burst_completed);
        return;
    }
    let corpse_mask = active.bespoke.as_ref().filter(|b| b.corpse_conduction_seconds > 0.0).and_then(|rule| {
        eligible.iter().any(|live| !live).then(|| bodies.iter().zip(&eligible).map(|(b, live)| {
            *live || b.state.last_death_at.is_some_and(|at| l.t < at + rule.corpse_conduction_seconds)
        }).collect::<Vec<_>>())
    });
    let conductors = corpse_mask.as_deref().unwrap_or(&eligible);
    let mut active_attractors: Vec<crate::scene::ActiveAttractor> = Vec::new();
    for (body_idx, b) in bodies.iter().enumerate() {
        if b.state.phase != Phase::Physical {
            continue;
        }
        if let Some(until) = b.debuffs.head_attractor_until.filter(|&u| u > l.t) {
            active_attractors.push(crate::scene::ActiveAttractor {
                body: body_idx,
                radius_m: 1.0,
                strength: 1.0,
                part: crate::scene::AttractorPart::Head,
                enforce_min_speed: true,
                lifespan_remaining: (until - l.t).max(0.0),
            });
        }
        if b.debuffs.radiant_attractor_until.is_some_and(|u| u > l.t) {
            active_attractors.push(crate::scene::ActiveAttractor {
                body: body_idx,
                radius_m: 2.0,
                strength: 1.0,
                part: b.debuffs.radiant_attractor_part,
                enforce_min_speed: false,
                lifespan_remaining: 0.0,
            });
        }
    }
    let mut miss_stopped_at: Option<crate::rules::geometry::Vec3> = None;
    let mut events = Vec::new();
    let accuracy = active.spread_scaling.map_or_else(crate::model::SpreadRuntime::default, |s| s.runtime);
    let enter_forked_beam = active.continuous && l.spread.is_some() && match accuracy.beam_mode {
        Some(crate::model::BeamSpreadMode::ChildQuat { .. } | crate::model::BeamSpreadMode::Fan { .. }) => true,
        Some(crate::model::BeamSpreadMode::Smoothed { .. }) => l.spread.is_some_and(|s| !s.is_pinpoint()),
        None => l.blob_stacks > 1 && l.spread.is_some_and(|s| !s.is_pinpoint()),
    };
    // Q83 BehaviorOverrides and W3D UpdateEndpoint. A single lock accepts
    // every child. The initial acquisition costs one firing tick (wiki).
    let mut locked = false;
    if let Some(angle) = active.bespoke.as_ref().and_then(|b| b.multi_lock_deg) {
        let manual = scene.weakpoint_aim.unwrap_or(head_weight / all.max(1e-20));
        let path = scene.launch_flight(false, 0., 0., &eligible, None);
        let forward = path.aim_target.minus(path.camera).normalized().unwrap_or(path.direction);
        let count = active.base_multishot.max(1.) as usize;
        let targets: Vec<_> = scene.beam_acquire(path.muzzle, path.camera, forward, angle, range, &eligible)
            .into_iter().filter(|hit| !scene.obstructed(path.muzzle, hit.point)).take(count).collect();
        if !targets.is_empty() && !me.d.aim.chance(manual) {
            locked = true;
            let held = &mut me.bespoke.beam_locks;
            if l.t - me.bespoke.lock_polled_at > 1.5 / l.live_rate.max(1e-6) { held.clear(); }
            me.bespoke.lock_polled_at = l.t;
            for (contact, hit) in targets.iter().enumerate() {
                if held.contains(&(hit.body, bodies[hit.body].state.generation)) {
                    let children = 1 + (count - 1 - contact) / targets.len();
                    events.push(PendingLanding {
                        contact,
                        beam_merge: Some(l.beam_merge * children as f64 / count as f64),
                        ..PendingLanding::new(l.t, *hit)
                    });
                }
            }
            held.clear();
            held.extend(targets.iter().map(|h| (h.body, bodies[h.body].state.generation)));
        } else { me.bespoke.beam_locks.clear(); }
    }
    if !locked && enter_forked_beam {
        launch_forked_beam(
            &l, active, me, &scene, bodies, range, &eligible, conductors, &active_attractors, &origins, misses.as_deref(),
            head_weight, all, accuracy, &mut events, rec, entities,
        );
    } else if !locked {
        let split_multishot = active.sticky_grenade_chance > 0.0 || active.impact_explosion.is_some_and(|b| b.dissolves_projectile) || l.spread.is_some_and(|s| {
            !s.is_pinpoint()
                || accuracy.extra_floor.is_some()
                || accuracy.multishot_cone.is_some()
                || accuracy.fan.is_some()
                || accuracy.extra_spread.is_some()
        });
        let total_emissions = if split_multishot { l.n_pellets as usize } else { groups.len() };
        let each = l.rounds.per_round(l.n_pellets);
        let instance_each = if split_multishot { 1.0 } else { each };
        let ordinary = groups.iter().copied().enumerate().filter(|(_, copies)| *copies > 0)
            .map(|(round, copies)| (round, if split_multishot { 1 } else { copies }, 0u32));
        let additional_groups: &[u32] = if split_multishot { &groups } else { &[] };
        let extra = additional_groups.iter().copied().enumerate()
            .flat_map(|(round, copies)| (1..copies).map(move |copy_idx| (round, 1, copy_idx)));
        let seek = active.ballistics.and_then(|b| {
            (b.avatar_bounces > 0).then_some((b.bounce_seek?, u32::from(b.avatar_bounces)))
        });
        let returning = active.bespoke.as_ref().is_some_and(|b| b.returning_projectile);
        let homing_return = active.bespoke.as_ref().and_then(|b| {
            b.homing_return.zip(b.max_projectile_contacts.filter(|&n| n > 1))
        });
        let remote_airburst = active.bespoke.as_ref().is_some_and(|b| b.remote_airburst);
        let refresh_orb_gen = (active.lingering.is_some_and(|f| f.stacking == crate::model::FieldStacking::Refresh)
            && active.radial.is_some_and(|r| r.delay_seconds > 0.0))
            .then(|| {
                me.bespoke.refresh_orb_seq = me.bespoke.refresh_orb_seq.wrapping_add(1);
                me.bespoke.refresh_orb_seq
            });
        let mut remote_rays: Vec<(u32, u32, usize, crate::scene::Flight)> = Vec::new();
        for (iteration, (round, copies, copy_offset)) in ordinary.chain(extra).enumerate() {
            let ray_start = events.len();
            let charging = me.incarnon.in_base_form && !me.params.gauge_charging_body_parts.is_empty();
            let weakpoint_aim = if charging { 1. } else { scene.weakpoint_aim.unwrap_or(head_weight / all.max(1e-20)) };
            let head = me.d.aim.next_f64() < weakpoint_aim;
            if let Some(rule) = active.bespoke.as_ref().filter(|b| b.support_spear_radius > 0.) {
                if iteration > 0 {
                    continue;
                }
                let mut path = scene.launch_flight(head, 0., 0., &eligible, origins.as_ref().and_then(|o| o[round]));
                if let Some(ground) = scene.aimed_ground_point() {
                    if let Some(dir) = ground.minus(path.muzzle).normalized() {
                        path.direction = dir;
                        path.aim_target = ground;
                    }
                }
                let model = crate::model::ReboundBlast {
                    reflections: 0,
                    lifetime_seconds: 10.,
                    restitution: 0.,
                    start_life_on_impact: false,
                };
                let profile = crate::model::BallisticsRuntime {
                    gravity_multiplier: 0.2,
                    ..Default::default()
                };
                scene.trace_ballistic_bursts(
                    &mut path,
                    model,
                    &profile,
                    projectile_speed_mps.unwrap_or(90.),
                    0.,
                    None,
                    None,
                    false,
                    &eligible,
                    &active_attractors,
                );
                if let Some(det) = path.detonations.first().filter(|d| !d.expired) {
                    let start = l.t + det.seconds;
                    let fields = &mut me.bespoke.support_fields;
                    fields.retain(|f| f.end > l.t);
                    for field in fields.iter_mut() {
                        field.end = field.end.min(start);
                    }
                    if let Some(hit) = path.impacts.first() {
                        events.push(PendingLanding::new(start, *hit));
                        super::displacement::eval_player_self_stagger_with_tiers(
                            me,
                            active,
                            scene.player_origin(),
                            det.point,
                            3.0,
                            &[1],
                            start,
                        );
                    } else {
                        fields.push(super::support_spear::Field {
                            center: det.point,
                            start,
                            end: start + 10.,
                            radius: rule.support_spear_radius,
                        });
                    }
                }
                rec.trace_spatial(l.t, l.shot, 0, path);
                continue;
            }
            if let Some(payload) = active.bespoke.as_ref().and_then(|b| b.grenade_payload) {
                let mut path = scene.launch_flight(head, 0., 0., &eligible, origins.as_ref().and_then(|o| o[round]));
                let tether = matches!(payload, crate::model::GrenadePayload::Tether { .. });
                let targets: Vec<_> = eligible
                    .iter()
                    .enumerate()
                    .map(|(i, live)| *live && (!tether || bodies[i].debuffs.knockdown.is_some_and(|end| end > l.t)))
                    .collect();
                let speed = projectile_speed_mps.unwrap_or(20.);
                let profile = crate::model::BallisticsRuntime {
                    gravity_multiplier: 0.9,
                    ..Default::default()
                };
                let model = crate::model::ReboundBlast {
                    reflections: 0,
                    lifetime_seconds: 10.,
                    restitution: 0.,
                    start_life_on_impact: false,
                };
                scene.trace_ballistic_bursts(&mut path, model, &profile, speed, 0., airburst, None, true, &targets, &active_attractors);
                if let Some(det) = path.detonations.first() {
                    let sticky =
                        !tether && active.sticky_grenade_chance > 0. && me.d.extra.chance(active.sticky_grenade_chance);
                    let arm = if det.expired {
                        0.
                    } else if tether {
                        10.
                    } else if sticky {
                        5.
                    } else {
                        0.
                    };
                    let hit = path.impacts.first().copied().unwrap_or(crate::scene::Impact {
                        body: 0,
                        proxy: 0,
                        part: 0,
                        point: det.point,
                        exit: det.point,
                        seconds: det.seconds,
                        travel: det.travel,
                        material: 0.,
                        remaining: 0.,
                        radial: false,
                        radial_distance: 0.,
                    });
                    for local in 0..copies {
                        events.push(PendingLanding {
                            planted_contact: true,
                            grenade_fuse: Some((arm, det.expired)),
                            miss: tether || det.body.is_none(),
                            instance: copy_offset + local,
                            ..PendingLanding::new(l.t + det.seconds, hit)
                        });
                    }
                }
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
            if misses.as_ref().is_some_and(|misses| misses[round]) {
                let origin = origins.as_ref().and_then(|origins| origins[round]);
                let path = scene.launch_flight(head, 0., 0., &eligible, origin);
                rec.push(l.t, None, crate::record::Kind::Miss { reason: "scenario miss" });
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
            let spread = l.spread.map(|mut s| {
                if let Some(scale) = accuracy.charge_attenuation {
                    s.min_deg *= f64::from(scale);
                }
                s
            });
            let (dev, phi) = if accuracy.first_pellet_pinpoint && iteration == 0 {
                (0., 0.)
            } else if let Some(cone) = accuracy.multishot_cone.filter(|_| iteration > 0 && total_emissions > 1) {
                cone.sample(iteration, total_emissions, accuracy.charge_attenuation.unwrap_or(1.0))
            } else if let Some(fan) = accuracy.fan {
                let jitter = if spread.is_none_or(|s| s.is_pinpoint()) { 0.5 } else { me.d.aim.next_f64() };
                fan.sample(iteration, total_emissions.max(1), spread.map_or(0., |s| s.min_deg), jitter)
            } else if let Some(mut s) = spread {
                if let Some(floor) = accuracy.extra_floor.filter(|_| l.n_pellets > 1) {
                    let base = groups.len().max(1);
                    if iteration >= base {
                        let lower = floor + (iteration - base) as f32 * 0.2 / base as f32;
                        s.min_deg = s.min_deg.max(f64::from(lower));
                    }
                }
                if let Some(extra_sp) = accuracy.extra_spread.filter(|_| l.n_pellets > 1) {
                    let h_ratio = s.sampling.map_or(0.5, |sp| sp.horizontal_ratio);
                    if extra_sp.uniform {
                        extra_sp.sample(s.min_deg, h_ratio, 0., 1., iteration as u32, l.n_pellets)
                    } else if s.is_pinpoint() && extra_sp.rotation_offset_deg == 0.0 {
                        (0., 0.)
                    } else {
                        extra_sp.sample(
                            s.min_deg,
                            h_ratio,
                            me.d.blast_dir.next_f64(),
                            me.d.aim.next_f64(),
                            iteration as u32,
                            l.n_pellets,
                        )
                    }
                } else if !s.is_pinpoint() {
                    s.sample(
                        me.d.aim.next_f64(),
                        me.d.blast_dir.next_f64(),
                        me.d.aim.next_f64(),
                        iteration as u32,
                        total_emissions.max(1) as u32,
                    )
                } else {
                    (0., 0.)
                }
            } else {
                (0., 0.)
            };
        let pierce = if active.continuous
            && active.beam.is_some_and(|b| b.damage_radius_m > 0.)
            && !active.infinite_body_punch_through
        {
            0.
        } else {
            active.punch_through_m + l.pierce_live_m
        };
        let fire_origin = origins.as_ref().and_then(|o| o[round]);
        let regime = scene.active_aim_regime(Some(active.form.id()));
        let rebound = active.rebound_blast.zip(projectile_speed_mps);
        let mut stepped_surface = None;
        let (mut path, reflected_from) = if let Some((model, speed)) = rebound {
            let mut path = scene.launch_flight_with_regime(head, dev, phi, &eligible, fire_origin, regime);
            let guidance = active.bespoke.as_ref().and_then(|b| b.reticle_guidance);
            let spear_ballistics = active.bespoke.as_ref().is_some_and(|b|b.radial_launch_velocity.is_some()).then(|| {
                let mut profile=active.ballistics.copied().unwrap_or_default();
                profile.gravity_multiplier=0.2; profile
            });
            let reflected = if let Some(profile) = spear_ballistics.as_ref().or(active.ballistics).filter(|b| b.gravity_multiplier > 0.0 || guidance.is_some()) {
                scene.trace_ballistic_bursts(&mut path, model, profile, speed, active.projectile_width_m * 0.5, airburst, guidance.filter(|_| active.tenno.state.aiming), guidance.is_some(), &eligible, &active_attractors)
            } else {
                scene.trace_rebound_blast(&mut path, regime, model, speed, active.projectile_width_m * 0.5, &eligible)
            };
            (path, reflected)
        } else {
            let every_body = seek.is_none() && (active.infinite_body_punch_through
                || active.ballistics.is_some_and(|b| b.free_avatar_pierce));
            let max_range = active
                .ballistics
                .filter(|b| b.max_life_seconds > 0.0 && !active.range_m.is_finite())
                .and_then(|b| projectile_speed_mps.map(|v| v * f64::from(b.max_life_seconds)))
                .unwrap_or(range);
            let homing = active.homing.or_else(|| {
                let speed = projectile_speed_mps? as f32;
                (active.bespoke.as_ref().is_some_and(|b| b.beacon_crit_chance_bonus > 0.0)
                    && l.t < me.bespoke.beacon_until)
                    .then_some(crate::model::Homing {
                        collision_radius: active.projectile_width_m as f32 * 0.5,
                        initial_speed: speed,
                        maximum_speed: speed,
                        acceleration: 0.0,
                        turning_seconds: 0.05,
                        seek_distance: 200.0,
                        seek_cone_deg: 180.0,
                        minimum_flight_before_seek: 0.0,
                    })
            });
            let trace_width = active_trace_width_m(active, l.beam_ramp);
            let wave = active.ballistics.and_then(|b| b.wave_resize);
            let key = if active.continuous && !split_multishot
                && dev.to_bits() == 0 && phi.to_bits() == 0
                && projectile_speed_mps.is_none() && homing.is_none()
                && wave.is_none() && !active.projectile_reverse_query
                && active.rebound_blast.is_none() && active.lock_on.is_none()
                && extension.is_none_or(|(_, _, cone)| cone <= 0.) && active.ricochet.is_none() && active.attractor_seconds.is_none()
                && !rec.is_on() && !rec.native_trace_is_on()
                && scene.recoil_pitch_deg == 0. && scene.recoil_yaw_deg == 0.
            {
                straight_flights::Key::new(
                    &scene, head, &eligible, !active_attractors.is_empty(), fire_origin,
                    trace_width, max_range, pierce, every_body,
                )
            } else { None };
            let mut path = if active_attractors.is_empty() && homing.is_none() && projectile_speed_mps.is_some()
                && active.ballistics.is_some_and(|b| b.step_contact || b.head_seek_delay > 0.)
            {
                scene.launch_flight_with_regime(head, dev, phi, &eligible, fire_origin, regime)
            } else if let Some(path) = key.and_then(|key| {
                StraightFlights::get(&me.straight_flights, active, &scene, key)
            }) {
                path
            } else {
                let screen = if (active.continuous || (split_multishot && total_emissions > 1))
                    && homing.is_none() && !active.projectile_reverse_query && wave.is_none()
                    && scene.recoil_pitch_deg == 0. && scene.recoil_yaw_deg == 0. {
                    crate::scene::RayScreen::bind(&mut me.ray_screen, &scene)
                } else { None };
                let path = scene.trace_for_form_screened(
                    Some(active.form.id()),
                    head, dev, phi, projectile_speed_mps, homing, pierce,
                    every_body, active.projectile_reverse_query,
                    trace_width, wave, max_range, &eligible, fire_origin, screen,
                );
                if let Some(key) = key {
                    StraightFlights::store(&mut me.straight_flights, active, &scene, key, &path);
                }
                path
            };
            let phys_origin = path.physical_origin(regime);
            let projectile_attracted = scene.apply_attractors(
                &mut path, phys_origin, projectile_speed_mps, trace_width,
                max_range, pierce, every_body, &eligible,
                active.ballistics, active.ricochet, &active_attractors,
            );
            if let Some((b, speed)) = active.ballistics.zip(projectile_speed_mps)
                .filter(|(b, _)| !projectile_attracted && homing.is_none() && (b.step_contact || b.head_seek_delay > 0.))
            {
                stepped_surface = scene.trace_direct_arc(&mut path, phys_origin, b, speed,
                    trace_width * 0.5, range, pierce, every_body, &eligible, me.aimed_body);
            } else if !projectile_attracted && active.ballistics.is_some_and(|b| b.velocity_acceleration > 0.0 || active.range_fuse().is_some()) {
                let step = scene.input().frame_seconds;
                for imp in &mut path.impacts {
                    imp.seconds = active.scaled_flight_seconds(imp.travel, step, l.flight_speed_multiplier);
                }
                for det in &mut path.detonations {
                    det.seconds = active.scaled_flight_seconds(det.travel, step, l.flight_speed_multiplier);
                }
            }
            if let Some((body, _)) = l.marked_body {
                let mut hit = scene.beam_recipient(body, path.muzzle);
                hit.seconds = projectile_speed_mps.map_or(0., |speed| hit.travel / speed);
                path.direction = hit.point.minus(path.muzzle).normalized().unwrap_or(path.direction);
                path.impacts.clear();
                path.impacts.push(hit);
                path.stopped_at = Some(hit.point);
                path.blast_center = None;
            } else if let Some(lock) = active.lock_on {
                lock_shot(&scene, active, lock, max_range, &eligible, head, l.t, bodies, me, &mut path);
            }
            let reflected = if projectile_attracted {
                usize::MAX
            } else {
                active.ricochet.filter(|r| r.reflects_from_surfaces)
                    .map_or(usize::MAX, |r| scene.reflect_path(&mut path, phys_origin, r, every_body,
                        projectile_speed_mps, active.projectile_width_m * 0.5, wave,
                        max_range, pierce, &eligible))
            };
            (path, reflected)
        };
        let (origin, line) = (path.muzzle, path.direction);
        let surface = || {
            if active.ballistics.is_some_and(|b| b.step_contact) { stepped_surface }
            else { scene.floor_contact(origin, line, projectile_speed_mps, active.range_m) }
        };
        if remote_airburst {
            remote_rays.push((copy_offset, copies, round, path));
            continue;
        }
        if let Some(limit) = active.range_fuse() {
            // A growing wave can overlap a body beyond the fuse. Only the
            // explosion reaches past the projectile's maximum direct range.
            path.impacts.retain(|h| scene.distance_to_body(path.muzzle, h.body) <= limit);
        }
        acquire_extending_beam(&scene, active, &mut path, range, &eligible);
        if let Some(explosion) = active.impact_explosion.filter(|b| b.dissolves_projectile) {
            let (chance, blast) = (explosion.chance, explosion.part);
            let surface = scene.floor_contact(path.muzzle, path.direction, projectile_speed_mps, range);
            let direct = path.impacts.first().copied().filter(|h| surface.is_none_or(|(_, d, _)| h.travel <= d));
            let stop = direct.map(|h| (h.point, h.travel, h.seconds)).or(surface);
            if let Some((point, travel, seconds)) = stop.filter(|_| me.d.extra.chance(chance)) {
                super::displacement::eval_player_self_stagger_with_tiers(
                    me,
                    active,
                    scene.player_origin(),
                    point,
                    blast.radius_m,
                    &[1, 1, 1, 3],
                    l.t + seconds,
                );
                path.impacts.clear();
                path.radial_impacts.clear();
                path.stopped_at = Some(point);
                if let Some(hit) = direct {
                    path.impacts.push(hit);
                    events.push(PendingLanding { instance: copy_offset, follows: copy_offset > 0,
                        dissolving_blast: Some(false), ..PendingLanding::new(l.t + seconds, hit) });
                }
                for (body, distance) in scene.radial_distances(point, blast.radius_m, &eligible) {
                    if distance > blast.radius_m { continue; }
                    let (proxy, part) = scene.nearest_proxy_to(point, body);
                    let impact = crate::scene::Impact { body, part, proxy, point, exit: point,
                        travel, seconds, material: 0.0, remaining: 0.0, radial: true, radial_distance: distance };
                    path.radial_impacts.push(impact);
                    events.push(PendingLanding { instance: copy_offset, follows: copy_offset > 0,
                        radial_only: true, splash: direct.is_none_or(|h| body != h.body),
                        dissolving_blast: Some(true), ..PendingLanding::new(l.t + seconds, impact) });
                }
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
        }
        let sticky = active.sticky_grenade_chance > 0.0 && me.d.extra.chance(active.sticky_grenade_chance);
        let sticky_delay = if sticky && active.max_live_projectiles.is_none() { 4.0 } else { 0.0 };
        if sticky && active.max_live_projectiles.is_some() && path.impacts.is_empty() {
            if let Some((point, travel, seconds)) = surface() {
                let impact = crate::scene::Impact { body: 0, proxy: 0, part: 0, point, exit: point,
                    travel, seconds, material: 0.0, remaining: 0.0, radial: false, radial_distance: 0.0 };
                events.push(PendingLanding { miss: true, planted_contact: true, instance: copy_offset,
                    ..PendingLanding::new(l.t + seconds, impact) });
                path.stopped_at = Some(point);
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
        }
        let cube = active.bespoke.as_ref().and_then(|b| b.shootable_cube);
        if let Some((rule, speed, blast)) = active.bespoke.as_ref().filter(|b| b.intercept_radius_m > 0.0)
            .zip(projectile_speed_mps).zip(active.radial).map(|((b, speed), blast)| (b, speed, blast)) {
            if let Some((point, travel, seconds)) = scene.intercepted(&path, l.t, speed, range, rule.intercept_radius_m) {
                super::displacement::eval_player_self_stagger(
                    me,
                    active,
                    scene.player_origin(),
                    point,
                    blast.radius_m,
                    l.t + seconds,
                );
                path.impacts.clear();
                path.radial_impacts.clear();
                path.stopped_at = Some(point);
                path.detonations.push(crate::scene::DetonationTrace { point, travel, seconds, body: None, expired: false });
                for (body, distance) in scene.radial_distances(point, blast.radius_m, &eligible) {
                    if blast.falloff_at(distance) <= 0.0 { continue; }
                    let (proxy, part) = scene.nearest_proxy_to(point, body);
                    let impact = crate::scene::Impact { body, point, exit: point, travel, seconds,
                        part, proxy, material: 0.0, remaining: 0.0, radial: true, radial_distance: distance };
                    path.radial_impacts.push(impact);
                    for i in 0..copies {
                        events.push(PendingLanding { instance: copy_offset + i, follows: copy_offset + i > 0,
                            splash: true, radial_only: true, ..PendingLanding::new(l.t + seconds, impact) });
                    }
                }
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
        }
        if let Some((spec, blast)) = cube.zip(active.radial) {
            let floor = scene.floor_contact(path.muzzle, path.direction, projectile_speed_mps, active.range_m);
            let plant = me.other.is_some();
            if plant || (path.impacts.is_empty() && floor.is_none()) {
                // The cube-and-beam policy aims short of the first surface so the beam can hit the cube.
                let distance = if plant {
                    path.impacts.first().map_or(active.range_m, |h| h.travel)
                        .min(floor.map_or(active.range_m, |(_, dist, _)| dist)) - blast.radius_m
                } else { active.range_m };
                let point = path.muzzle.along(path.direction, distance.max(0.0));
                spawn_quanta_cubes(copies, l.t, spec, blast, active.compression_keeps,
                    super::interactive_orbs::OrbCentre::Spatial(point), active.compression_multiplier != 1.0,
                    &mut me.bespoke);
                path.impacts.clear();
                path.radial_impacts.clear();
                path.stopped_at = Some(point);
                rec.trace_spatial(l.t, l.shot, round as u32, path);
                continue;
            }
            path.impacts.truncate(1);
        }
        let mut seeds = beam::seeds(&scene, &mut path, active, range, &eligible, conductors, &mut me.tendril, bodies, &mut me.beam_radius_cache);
        let mut contact_blasts = Vec::new();
        let mut surface_blasts = Vec::new();
        let arming_m = active.ballistics.map_or(0.0, |b| f64::from(b.arming_distance_m));
        let expiry_only_fuse_m = active
            .ballistics
            .filter(|b| cube.is_none() && active.orb.is_none() && b.explode_on_expiry && !b.explode_on_impact && b.max_life_seconds > 0.0)
            .and_then(|b| projectile_speed_mps.map(|v| v * f64::from(b.max_life_seconds)));
        let spatial_radial = active.radial.filter(|_| active.max_live_projectiles.is_none() && active.simulor_parts.is_none() && !returning && seek.is_none());
        let delayed_blast = spatial_radial.is_some_and(|r| r.delay_seconds > 0.
            || r.delay_max_seconds.is_some_and(|d| d > 0.) || active.sticky_grenade_chance > 0.);
        let mut direct_blast_center = None;
        let mut surface_centers = Vec::new();
        let terminal_wave = spatial_radial.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Terminal)
            && active.ballistics.is_some_and(|b| b.is_wave_projectile && b.free_avatar_pierce);
        if let Some(radial) = spatial_radial.filter(|_| rebound.is_some()) {
            for det in &path.detonations {
                if det.travel < arming_m {
                    if det.body.is_some() {
                        contact_blasts.push(Vec::new());
                    }
                    continue;
                }
                let velocities = &scene.input().ballistic_target_velocities_mps;
                let cold_pulse = active.impact_radial.filter(|pulse| {
                    let mut types = [DamageType::Impact; DamageType::ALL.len()];
                    let count = pulse.forced_procs.fill(&mut types);
                    types[..count].contains(&DamageType::Cold)
                });
                let moving_delayed = !velocities.is_empty() && radial.delay_seconds > 0.0;
                let moving = moving_delayed.then(|| velocities.iter().enumerate().filter_map(|(body, &velocity)| {
                    if !eligible[body] { return None; }
                    let at = l.t + det.seconds;
                    let relative = det.point.along(velocity, -det.seconds);
                    let foe = active.body(body)?.params;
                    let target = &bodies[body];
                    let stacks = target.debuffs.freeze.iter().filter(|&&e| e > at).count();
                    let catches = cold_pulse.is_some_and(|pulse| scene.distance_to_body(relative, body) <= pulse.radius_m)
                        && !foe.status_immunities.contains(&DamageType::Cold);
                    let cap = if target.state.overguard > 0.0 { 4 } else { foe.stack_caps.map_or(10, |c| c.general.min(10)) };
                    let count = (stacks + usize::from(catches)).min(cap);
                    let frozen = target.debuffs.frozen_until.is_some_and(|e| e > at)
                        || (catches && count == 10 && !foe.cannot_be_frozen);
                    let speed = if frozen { 0.0 } else { DebuffState::chill_speed(count) };
                    let distance = scene.distance_to_body(relative.along(velocity, -speed * radial.delay_seconds), body);
                    (distance <= radial.radius_m).then_some((body, distance))
                }));
                let instant = (!moving_delayed).then(|| scene.burst_distances(det.point, radial.radius_m, det.seconds, &eligible));
                let hits: Vec<_> = instant.into_iter().flatten().chain(moving.into_iter().flatten()).filter_map(|(body, distance)| {
                    (radial.falloff_at(distance) > 0.).then(|| {
                        let (proxy, part) = scene.nearest_proxy_to(det.point, body);
                        crate::scene::Impact {
                            body, proxy, part, point: det.point, exit: det.point,
                            seconds: det.seconds, travel: det.travel, material: 0., remaining: 0.,
                            radial: true, radial_distance: distance,
                        }
                    })
                }).collect();
                path.radial_impacts.extend_from_slice(&hits);
                super::displacement::eval_player_self_stagger(
                    me,
                    active,
                    scene.player_origin(),
                    det.point,
                    radial.radius_m,
                    l.t + det.seconds + radial.delay_seconds,
                );
                if det.body.is_some() {
                    contact_blasts.push(hits);
                } else {
                    if delayed_blast { surface_centers.push((det.point, det.travel, det.seconds)); }
                    surface_blasts.extend(hits);
                }
            }
        } else if terminal_wave {
            if let Some(radial) = spatial_radial {
                let (dist, _) = scene.projectile_surface(path.muzzle, path.direction);
                if dist.is_finite() && dist <= range && dist >= arming_m {
                    let point = path.muzzle.along(path.direction, dist);
                    let seconds = projectile_speed_mps.map_or(0.0, |v| dist / v);
                    super::displacement::eval_player_self_stagger(
                        me,
                        active,
                        scene.player_origin(),
                        point,
                        radial.radius_m,
                        l.t + seconds + radial.delay_seconds,
                    );
                    path.detonations.push(crate::scene::DetonationTrace {
                        point, seconds, travel: dist, body: None, expired: false,
                    });
                    path.stopped_at = Some(point);
                    let hits: Vec<_> = scene.radial_distances(point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                        (radial.falloff_at(distance) > 0.0).then(|| {
                            let (proxy, part) = scene.nearest_proxy_to(point, body);
                            crate::scene::Impact {
                                body, proxy, part, point, exit: point,
                                seconds, travel: dist, material: 0.0, remaining: 0.0,
                                radial: true, radial_distance: distance,
                            }
                        })
                    }).collect();
                    path.radial_impacts.extend_from_slice(&hits);
                    if delayed_blast { surface_centers.push((point, dist, seconds)); }
                    surface_blasts.extend(hits);
                }
            }
        } else if let Some(radial) = spatial_radial.filter(|_| active.radial_on_every_pierced_body && !path.impacts.is_empty()) {
            for &hit in &path.impacts {
                let blast = radial.for_attachment(hit.remaining <= 0.);
                let hits = scene.radial_distances(hit.point, blast.radius_m, &eligible)
                    .filter_map(|(body, distance)| (blast.falloff_at(distance) > 0.).then(|| {
                        let (proxy, part) = scene.nearest_proxy_to(hit.point, body);
                        crate::scene::Impact {
                            body, proxy, part, radial: true, radial_distance: distance, ..hit
                        }
                    })).collect::<Vec<_>>();
                path.radial_impacts.extend_from_slice(&hits);
                contact_blasts.push(hits);
            }
        } else if let (Some(hit), Some(radial)) = (
            if spatial_radial.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Terminal) {
                path.impacts.last().copied()
            } else {
                path.impacts.first().copied()
            },
            spatial_radial,
        ) {
            if radial.on_direct_hit
                && hit.travel >= arming_m
                && expiry_only_fuse_m.is_none_or(|fuse_m| hit.travel + 1e-6 >= fuse_m)
            {
                let det_center = path.blast_center.unwrap_or(hit.point);
                direct_blast_center = Some(det_center);
                super::displacement::eval_player_self_stagger(
                    me,
                    active,
                    scene.player_origin(),
                    det_center,
                    radial.radius_m,
                    l.t + hit.seconds + if sticky_delay > 0.0 { sticky_delay } else { radial.delay_seconds },
                );
                if let Some(center) = path.blast_center {
                    path.radial_impacts = scene.blast_hits(hit, center, f64::from(radial.radius_m as f32), &eligible);
                } else if active.homing.is_none() {
                    path.radial_impacts = scene.radial_distances(hit.point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                        (radial.falloff_at(distance) > 0.).then(|| {
                            let (proxy, part) = scene.nearest_proxy_to(hit.point, body);
                            crate::scene::Impact {
                                body, proxy, part, radial: true, radial_distance: distance, ..hit
                            }
                        })
                    }).collect();
                }
            }
        } else if let Some(radial) = spatial_radial.filter(|_| rebound.is_none() && active.homing.is_none()) {
            let radial = radial.for_attachment(false);
            let floor_hit = surface();
            if let Some(fuse_m) = expiry_only_fuse_m.or_else(|| active.range_fuse().filter(|_| floor_hit.is_none())) {
                if floor_hit.is_none_or(|(_, dist, _)| dist >= fuse_m) {
                    if let Some(line) = path.direction.normalized() {
                        let point = path.muzzle.along(line, fuse_m);
                        let seconds = active.scaled_flight_seconds(fuse_m, scene.input().frame_seconds, l.flight_speed_multiplier);
                        super::displacement::eval_player_self_stagger(
                            me,
                            active,
                            scene.player_origin(),
                            point,
                            radial.radius_m,
                            l.t + seconds + radial.delay_seconds,
                        );
                        path.detonations.push(crate::scene::DetonationTrace {
                            point, seconds, travel: fuse_m, body: None, expired: true,
                        });
                        path.stopped_at = Some(point);
                        let hits: Vec<_> = scene.radial_distances(point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                            (radial.falloff_at(distance) > 0.).then(|| {
                                let (proxy, part) = scene.nearest_proxy_to(point, body);
                                crate::scene::Impact {
                                    body, proxy, part, point, exit: point,
                                    seconds, travel: fuse_m, material: 0., remaining: 0.,
                                    radial: true, radial_distance: distance,
                                }
                            })
                        }).collect();
                        path.radial_impacts.extend_from_slice(&hits);
                        if delayed_blast { surface_centers.push((point, fuse_m, seconds)); }
                        surface_blasts.extend(hits);
                    }
                }
            } else if let Some((point, travel, seconds)) = floor_hit.filter(|&(_, travel, _)| travel >= arming_m) {
                super::displacement::eval_player_self_stagger(
                    me,
                    active,
                    scene.player_origin(),
                    point,
                    radial.radius_m,
                    l.t + seconds + if sticky_delay > 0.0 { sticky_delay } else { radial.delay_seconds },
                );
                path.detonations.push(crate::scene::DetonationTrace {
                    point, seconds, travel, body: None, expired: false,
                });
                path.stopped_at = Some(point);
                let hits: Vec<_> = scene.radial_distances(point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                    (radial.falloff_at(distance) > 0.).then(|| {
                        let (proxy, part) = scene.nearest_proxy_to(point, body);
                        crate::scene::Impact {
                            body, proxy, part, point, exit: point,
                            seconds, travel, material: 0., remaining: 0.,
                            radial: true, radial_distance: distance,
                        }
                    })
                }).collect();
                path.radial_impacts.extend_from_slice(&hits);
                if delayed_blast { surface_centers.push((point, travel, seconds)); }
                surface_blasts.extend(hits);
            }
        }
        // Reverse blast geometry follows the weapon page cited by the entry.
        // Use the impact plane until a narrower aperture is measured.
        if active.bespoke.as_ref().is_some_and(|b| b.reverse_blast) {
            let direct = path.impacts.first().map(|hit| hit.body);
            let inside = |hit: &crate::scene::Impact| {
                Some(hit.body) == direct || reverse_side(path.direction,
                    scene.body_aabb_center(hit.body).minus(hit.point))
            };
            path.radial_impacts.retain(inside);
            surface_blasts.retain(inside);
        }
        if let Some((rule, part)) = active.bespoke.as_ref().and_then(|b| b.attraction_field).and_then(|rule| {
            let part = if let Some(interval) = rule.pulse_seconds {
                let blast = active.radial.filter(|r| r.delay_seconds > 0. && interval > 0.)?;
                let mut clock = lingering_of(&blast, None);
                clock.duration_seconds = blast.delay_seconds;
                clock.tick_rate = 1. / interval;
                clock
            } else { active.lingering? };
            Some((rule, part))
        }) {
            let impact = path.impacts.first().map(|h| (h.point, h.seconds))
                .or_else(|| path.detonations.first().map(|d| (d.point, d.seconds)))
                .or_else(|| scene.floor_contact(path.muzzle, path.direction, projectile_speed_mps, range).map(|(p, _, t)| (p, t)));
            if let Some((center, flight)) = impact {
                let start = l.t + flight;
                if rule.replace_previous {
                    for entity in entities.iter_mut() {
                        if let Entity::Cloud(field) = entity {
                            if field.owner == me.seat && field.attraction.is_some_and(|f| f.replace_previous) {
                                field.expires_at = Some(field.expires_at.unwrap_or(start).min(start));
                            }
                        }
                    }
                }
                for _ in 0..copies {
                    entities.push(Entity::Cloud(FieldState { attack: modular::Attack::Ordinary, disc: None,
                        carrier: None, corpse_motion: None, attraction: Some(rule), attached_host: None, evolution: false, co_host: None, glass_recipient: None,
                        expires_at: Some(start + part.duration_seconds), owner: me.seat,
                        next_tick: start + part.first_tick_delay_seconds,
                        ticks_left: u32::MAX, part, damage_multiplier: 1., center: Some(center),
                    }));
                }
                if let Some(blast) = active.radial.filter(|r| r.delay_seconds > 0.) {
                    let mut candidates: Vec<_> = scene.radial_distances(center, rule.radius_m.max(blast.radius_m), &eligible)
                        .map(|(body, distance)| {
                            let (proxy, part) = scene.nearest_proxy_to(center, body);
                            crate::scene::Impact { body, part, proxy, point: center, exit: center,
                                seconds: flight, travel: center.minus(path.muzzle).length(), material: 0., remaining: 0.,
                                radial: true, radial_distance: distance }
                        }).collect();
                    if path.impacts.is_empty() {
                        surface_blasts.clone_from(&candidates);
                        surface_centers.clear();
                        surface_centers.push((center, center.minus(path.muzzle).length(), flight));
                    } else {
                        direct_blast_center = Some(center);
                    }
                    path.radial_impacts.clear();
                    path.radial_impacts.append(&mut candidates);
                }
            }
        }
        if let Some(ink) = active.bespoke.as_ref().filter(|b| b.ink_puddle_seconds > 0.) {
            let contact = path.detonations.first().map(|d| (d.point, d.seconds))
                .or_else(|| path.impacts.last().map(|h| (h.point, h.seconds)));
            if let Some(((point, seconds), radial)) = contact.zip(active.radial) {
                let start = l.t + seconds;
                me.bespoke.ink_puddles.retain(|&(_, _, end, _)| end > l.t);
                me.bespoke.ink_puddles.push((point, start, start + ink.ink_puddle_seconds, radial.radius_m));
            }
        }
        // The immediate pulse queries its own sphere at projectile contact.
        let mut pulse_hits = Vec::new();
        let mut pulse_on_surface = false;
        if let Some(pulse) = active.impact_radial.filter(|r| r.takes_multishot || copy_offset == 0) {
            let contact = path.detonations.first().map(|d| (d.point, d.travel, d.seconds)).or_else(|| match path.impacts.first() {
                Some(hit) => Some((hit.point, hit.travel, hit.seconds)),
                None => surface(),
            });
            if let Some((point, travel, seconds)) = contact.filter(|(_, travel, _)| *travel >= arming_m) {
                pulse_on_surface = path.impacts.is_empty();
                for (body, distance) in scene.burst_distances(point, pulse.radius_m, seconds, &eligible) {
                    if pulse.falloff_at(distance) > 0.0 {
                        let (proxy, part) = scene.nearest_proxy_to(point, body);
                        pulse_hits.push(crate::scene::Impact {
                            body, part, proxy, point, exit: point, seconds, travel,
                            material: 0.0, remaining: 0.0, radial: true, radial_distance: distance,
                        });
                    }
                }
            }
        }
        let return_accel = active.ballistics.map(|b| f64::from(b.accel_mps2))
            .filter(|&a| a > 0.).unwrap_or_else(|| active.projectile_speed_mps.unwrap_or(60.).max(1e-9));
        if returning && path.impacts.is_empty() {
            let speed = projectile_speed_mps.unwrap_or(60.0).max(1e-9);
            let floor_d = scene
                .floor_contact(path.muzzle, path.direction, projectile_speed_mps, 100.0)
                .map(|(_, d, _)| d)
                .unwrap_or(20.0)
                .min(100.0);
            let out_dt = (floor_d / speed).min(3.0);
            let ret_dt = return_seconds(out_dt * speed, speed, return_accel);
            me.bespoke.returning_ready_at = me.bespoke.returning_ready_at.max(l.t + out_dt + ret_dt);
        }
        if returning || seek.is_some() || homing_return.is_some() {
            path.impacts.truncate(1);
        }
        let initial_radial_len = path.radial_impacts.len();
        for (contact, hit) in path.impacts.iter().enumerate() {
            let count = if split_multishot || contact == 0 || rebound.is_some() {
                copies
            } else {
                each.floor() as u32 + u32::from(me.d.extra.chance(each.fract()))
            };
            // Direct and immediate radial instances retain per-instance ordering.
            for local in 0..count {
                let instance = copy_offset + local;
                let follows = instance > 0;
                let rebound_leg = rebound.filter(|_| active.bespoke.as_ref().is_some_and(|b| b.corpse_head_rebound))
                    .and_then(|(model, speed)| {
                        let bounce = path.detonations.iter().position(|det| det.body == Some(hit.body) && det.travel == hit.travel)? as u32 + 1;
                        (bounce <= model.reflections).then(|| ReboundLeg { remaining: model.reflections-bounce,
                            speed: speed * (0..bounce).fold(1.,|v,_|v*model.restitution),
                            until: l.t + path.detonations[0].seconds + model.lifetime_seconds })
                    });
                let returning_bounce = if (returning || seek.is_some()) && contact == 0 {
                    if returning { me.bespoke.returning_in_flight += 1; }
                    let rc = active.ricochet.unwrap_or(crate::model::Ricochet {
                        bounces: 0,
                        chance: 0.0,
                        range_m: 20.0,
                        headshot_chance: 0.0,
                        weakpoint_only: false,
                        reflects_from_surfaces: false,
                        damage_scale: 1.0,
                        walls_only: false,
                    });
                    Some(ReturningBounce {
                        return_accel,
                        launched_at: l.t,
                        seek: seek.map(|s| s.0),
                        remaining_bounces: seek.map_or(rc.bounces, |s| s.1),
                        speed_mps: projectile_speed_mps.unwrap_or(60.0).max(1e-9),
                        range_m: seek.map_or(rc.range_m, |s| f64::from(s.0.range_m)),
                        chance: if seek.is_some() { 1. } else { rc.chance },
                        headshot_chance: rc.headshot_chance,
                        arming_m,
                        last_dir: path.direction,
                        last_proc: None,
                        visited: Vec::new(),
                    })
                } else {
                    None
                };
                let homing_pass = if contact == 0 {
                    homing_return.map(|(spec, max_hits)| HomingPass {
                        launched_at: l.t,
                        spawn_origin: path.physical_origin(regime),
                        remaining_hits: max_hits.saturating_sub(1),
                        spec,
                    })
                } else {
                    None
                };
                let first_event = events.len();
                let in_flight_ray = (contact == 0
                    && !returning && seek.is_none()
                    && homing_return.is_none()
                    && projectile_speed_mps.is_some()
                    && !active.continuous
                    && rebound.is_none()
                    && active.homing.is_none()
                    && active.ballistics.is_none_or(|b| b.gravity_multiplier == 0.0 && b.head_seek_delay == 0. && b.wave_resize.is_none())
                    && !active.projectile_reverse_query
                    && active_attractors.is_empty()
                    && l.marked_body.is_none()
                    && active.lock_on.is_none()
                    && hit.seconds > 1e-6
                    && !active.radial_first)
                    .then(|| InFlightRay {
                        muzzle: path.physical_origin(regime),
                        direction: path.direction,
                        width_m: active_trace_width_m(active, l.beam_ramp),
                        range_m: range,
                        launched_offset: super::displacement::live_offset(&bodies[hit.body], l.t),
                        launched_pose: super::displacement::active_pose(&bodies[hit.body], l.t),
                    });
                events.push(PendingLanding {
                    instance,
                    follows,
                    contact,
                    in_flight_ray,
                    rebound_leg,
                    returning_bounce,
                    homing_pass,
                    defer_lingering_seconds: if contact == 0 { sticky_delay } else { 0.0 },
                    beam: seeds.direct.get_mut(contact).and_then(Option::take),
                    redirected: contact >= reflected_from,
                    planted_contact: sticky && contact == 0 && active.max_live_projectiles.is_some(),
                    round_multishot: instance_each,
                    ..PendingLanding::new(l.t + hit.seconds, *hit)
                });
                if !returning {
                if let Some(rc) = active.ricochet.filter(|r| !active.continuous && !r.reflects_from_surfaces && (!r.weakpoint_only || hit.part == 1)) {
                    let bounce_contact_base = path.impacts.len();
                    let ricochet_eligible: Vec<bool> = eligible
                        .iter()
                        .enumerate()
                        .map(|(i, &ok)| {
                            ok && bodies[i].debuffs.ragdoll_until <= l.t + hit.seconds
                        })
                        .collect();
                    for (hop_idx, impact) in redirects(&scene, *hit, rc, projectile_speed_mps, &ricochet_eligible, &mut me.d.spine).into_iter().enumerate() {
                        let hop_contact = bounce_contact_base + hop_idx;
                        path.redirects.push(impact);
                        events.push(PendingLanding {
                            instance,
                            follows,
                            contact: hop_contact,
                            redirected: true,
                            round_multishot: instance_each,
                            ..PendingLanding::new(l.t + impact.seconds, impact)
                        });
                        if let Some(rad) = active.radial.filter(|r| r.on_direct_hit && impact.travel >= arming_m) {
                            let delay = if sticky_delay > 0.0 {
                                sticky_delay
                            } else {
                                rad.contact_delay(&mut me.d.extra)
                            };
                            for (body, distance) in scene.radial_distances(impact.point, rad.radius_m, &eligible) {
                                if rad.falloff_at(distance) <= 0.0 {
                                    continue;
                                }
                                let (proxy, part) = scene.nearest_proxy_to(impact.point, body);
                                let rad_impact = crate::scene::Impact {
                                    body,
                                    proxy,
                                    part,
                                    point: impact.point,
                                    exit: impact.point,
                                    seconds: impact.seconds,
                                    travel: impact.travel,
                                    material: 0.0,
                                    remaining: 0.0,
                                    radial: true,
                                    radial_distance: distance,
                                };
                                path.radial_impacts.push(rad_impact);
                                events.push(PendingLanding {
                                    instance,
                                    follows,
                                    contact: hop_contact,
                                    splash: body != impact.body,
                                    redirected: true,
                                    radial_only: true,
                                    round_multishot: instance_each,
                                    ..PendingLanding::new(l.t + impact.seconds + delay, rad_impact)
                                });
                            }
                        }
                    }
                }
                }
                if let Some(rule) = active.bespoke.as_ref().and_then(|b| b.lightning_chain) {
                    lightning::schedule(&scene, rule, *hit, l.t, instance, &eligible, &mut me.bespoke.lightning_failures,
                        &mut me.d.extra, &mut events);
                }
                if contact == 0 && active.impact_radial.is_some_and(|r| r.takes_multishot || !follows) {
                    for &impact in &pulse_hits {
                        events.push(PendingLanding::pulse(l.t, impact, instance, impact.body != hit.body, instance_each));
                    }
                }
                if let Some(rad) = spatial_radial {
                    let blast_contact = if rad.blast_kind == crate::model::BlastKind::Terminal {
                        path.impacts.len().saturating_sub(1)
                    } else {
                        0
                    };
                    let radial_impacts = if rebound.is_some() || active.radial_on_every_pierced_body {
                        contact_blasts[contact].as_slice()
                    } else if !terminal_wave && contact == blast_contact {
                        &path.radial_impacts[..initial_radial_len]
                    } else {
                        &[]
                    };
                    if refresh_orb_gen.is_some() && instance > 0 { continue; }
                    // A delayed sphere can acquire its first victim after launch.
                    if radial_impacts.is_empty() {
                        if !delayed_blast || hit.travel < arming_m { continue; }
                        let point = if rebound.is_some() || active.radial_on_every_pierced_body {
                            hit.point
                        } else if !terminal_wave && contact == blast_contact {
                            let Some(center) = direct_blast_center else { continue };
                            center
                        } else {
                            continue;
                        };
                        let delay = if sticky_delay > 0. { sticky_delay } else { rad.contact_delay(&mut me.d.extra) };
                        events.push(PendingLanding {
                            instance, follows, contact, miss: true, radial_only: true,
                            unattached: hit.remaining > 0., redirected: contact >= reflected_from,
                            refresh_orb_gen, round_multishot: instance_each,
                            ..PendingLanding::new(l.t + hit.seconds + delay, crate::scene::Impact {
                                point, exit: point, radial: true, ..*hit
                            })
                        });
                        continue;
                    }
                    let delay = if sticky_delay > 0.0 { sticky_delay } else { rad.contact_delay(&mut me.d.extra) };
                    for &impact in radial_impacts {
                        if active.radial_first && impact.body == hit.body {
                            events.insert(first_event, PendingLanding {
                                instance, follows, contact, radial_only: true, refresh_orb_gen, round_multishot: instance_each,
                                ..PendingLanding::new(l.t + hit.seconds + delay, crate::scene::Impact { radial_distance: 0., ..impact })
                            });
                            continue;
                        }
                        events.push(PendingLanding {
                            instance,
                            follows,
                            contact,
                            splash: impact.body != hit.body,
                            unattached: hit.remaining > 0.,
                            redirected: contact >= reflected_from,
                            radial_only: true,
                            refresh_orb_gen,
                            round_multishot: instance_each,
                            ..PendingLanding::new(l.t + hit.seconds + delay, impact)
                        });
                    }
                }
            }
        }
        let cluster_det = active
            .bespoke
            .as_ref()
            .and_then(|b| b.cluster_flight)
            .zip(active.cluster)
            .and_then(|(spec, parts)| {
                path.detonations
                    .first()
                    .filter(|_| path.impacts.is_empty())
                    .map(|det| {
                        let normal = if det.expired {
                            crate::rules::geometry::Vec3([0.; 3])
                        } else {
                            scene.projectile_surface(path.muzzle, path.direction).1
                        };
                        (spec, parts, det.point, det.seconds, path.direction, normal)
                    })
            });
        if spatial_radial.is_some()
            || stepped_surface.is_some()
            || active.bespoke.as_ref().is_some_and(|b| b.turret_disc.is_some())
        {
            let surface = surface_blasts.first().map(|h| (h.point, h.seconds))
                .or_else(|| stepped_surface.map(|(p, _, t)| (p, t)))
                .or_else(|| {
                    active.bespoke.as_ref()?.turret_disc?;
                    path.detonations.iter().find(|d| d.body.is_none()).map(|d| (d.point, d.seconds))
                        .or_else(|| {
                            scene
                                .floor_contact(path.muzzle, path.direction, projectile_speed_mps, active.range_m)
                                .map(|(p, _, dt)| (p, dt))
                        })
                });
            if let Some((point, seconds)) = surface.filter(|_| path.impacts.is_empty()) {
                if let Some(fp) = active
                    .lingering
                    .filter(|_| active.bespoke.as_ref().is_none_or(|b| b.attraction_field.is_none()))
                {
                    let start_t = l.t + seconds + sticky_delay;
                    let field_copies = if fp.stacking == crate::model::FieldStacking::Refresh { 1 } else { copies };
                    if fp.stacking == crate::model::FieldStacking::Refresh {
                        entities.retain(|e| !matches!(e, Entity::Cloud(f) if f.owner == me.seat));
                    }
                    let mut part = fp;
                    let boost = if me.field_duration_boost { active.field_duration_on_empty_reload } else { 1.0 };
                    part.duration_seconds *= boost;
                    for _ in 0..field_copies {
                        let mut field = FieldState {
                            attack: modular::Attack::Ordinary,
                            disc: None,
                            carrier: None,
                            corpse_motion: None,
                            attraction: None,
                            attached_host: None,
                            evolution: false,
                            glass_recipient: None,
                            co_host: None,
                            expires_at: None,
                            owner: me.seat,
                            next_tick: start_t + part.first_tick_delay_seconds,
                            ticks_left: super::fields::lingering_tick_count(&part),
                            part,
                            damage_multiplier: 1.0,
                            center: Some(point),
                        };
                        if let Some(rule) = active.bespoke.as_ref().and_then(|b| b.turret_disc) {
                            carriers::deploy(&mut field, rule, &mut me.bespoke, me.params, point, start_t, l.spend_this_shot, seconds);
                        }
                        entities.push(Entity::Cloud(field));
                    }
                }
            }
        }
        if let Some(rad) = spatial_radial {
            // Keep empty detonations out of the recorded hit list. Body zero is
            // only a valid index for the queue and never claims a recipient.
            let recipients = surface_blasts.len();
            for &(point, travel, seconds) in &surface_centers {
                if !surface_blasts.iter().any(|h| h.point == point && h.seconds == seconds) {
                    surface_blasts.push(crate::scene::Impact {
                        body: 0, proxy: 0, part: 0, point, exit: point, seconds, travel,
                        material: 0., remaining: 0., radial: true, radial_distance: 0.,
                    });
                }
            }
            let delays = (!surface_blasts.is_empty() && rad.delay_max_seconds.is_some()).then(||
                (0..copies).map(|_| rad.contact_delay(&mut me.d.extra)).collect::<Vec<_>>());
            for (index, &impact) in surface_blasts.iter().enumerate() {
                let contact = if delayed_blast && rebound.is_some() {
                    path.impacts.len() + surface_centers.iter()
                        .position(|&(p, _, t)| p == impact.point && t == impact.seconds).unwrap_or(0)
                } else { 0 };
                let blast_copies = if refresh_orb_gen.is_some() { 1 } else { copies };
                for local in 0..blast_copies {
                    let instance = copy_offset + local;
                    if refresh_orb_gen.is_some() && instance > 0 { continue; }
                    let follows = instance > 0;
                    events.push(PendingLanding {
                        instance,
                        follows,
                        contact,
                        miss: index >= recipients,
                        splash: true,
                        unattached: true,
                        radial_only: true,
                        refresh_orb_gen,
                        round_multishot: instance_each,
                        ..PendingLanding::new(l.t + impact.seconds + if sticky_delay > 0.0 { sticky_delay } else { delays.as_ref().map_or(rad.delay_seconds, |v| v[local as usize]) }, impact)
                    });
                }
            }
        }
        if pulse_on_surface {
            let count = if active.impact_radial.is_some_and(|r| r.takes_multishot) { copies } else { 1 };
            for local in 0..count {
                for &impact in &pulse_hits {
                    events.push(PendingLanding::pulse(l.t, impact, copy_offset + local, true, instance_each));
                }
            }
        }
        path.radial_impacts.extend(pulse_hits);
        let indirect = !seeds.indirect.is_empty();
        for (impact, seed) in seeds.indirect {
            let beam_merge = if seed.multishot { l.beam_merge } else { 1. };
            events.push(PendingLanding {
                beam: Some(seed),
                beam_merge: Some(beam_merge),
                ..PendingLanding::new(l.t, impact)
            });
        }
        if miss_stopped_at.is_none() {
            miss_stopped_at = path.stopped_at.or_else(|| {
                active.attractor_seconds.and_then(|_| {
                    scene
                        .floor_contact(path.muzzle, path.direction, projectile_speed_mps, active.range_m)
                        .map(|(pt, _, _)| pt)
                })
            });
        }
        if active.arrow_recovery > 0. && !active.infinite_reserve {
            let stop = path.stopped_at.map(|point| (point, point.minus(path.muzzle).length()))
                .or_else(|| scene.floor_contact(path.muzzle, path.direction, projectile_speed_mps, range).map(|(pt, travel, _)| (pt, travel)))
                .or_else(|| path.impacts.last().map(|h| (h.exit, h.travel + h.material)));
            if let Some((point, travel)) = stop {
                let root = scene.player_origin();
                let hip = crate::rules::geometry::Vec3([root.0[0], root.0[1] + 1.09 * f64::from(scene.input().player.controller.scale), root.0[2]]);
                if point.minus(hip).length() <= active.pickup_range_m {
                    for _ in 0..copies {
                        if me.d.extra.chance(active.arrow_recovery) {
                            me.bespoke.arrow_pickups.push(l.t + projectile_speed_mps.map_or(0., |speed| travel / speed));
                        }
                    }
                }
            }
        }
        if active.cold_trail.is_some() {
            lay_spatial_cold_trail(me.seat, active, &scene, &path, l.t, copies, entities);
        }
        if path.impacts.is_empty() && !indirect && path.radial_impacts.is_empty() {
            rec.push(
                l.t,
                None,
                crate::record::Kind::Miss {
                    reason: "3d trajectory reached no enemy",
                },
            );
        }
        shot_health_orbs(&path, &scene, active, me, l.t, range, entities);
        // Different native pellets can share a copy index and contact number.
        // Keep their delayed spheres on separate rays during live retargeting.
        if me.fixed.has_projectors || delayed_blast {
            for event in &mut events[ray_start..] {
                event.ray = iteration as u32;
            }
        }
        if me.fixed.has_projectors {
            for (body,actor) in bodies.iter().enumerate() {
                let Some(foe)=active.body(body) else{continue};
                if foe.params.nullifier_radius_m<=0. || actor.state.phase!=Phase::Physical {continue;}
                let center=scene.root(body);
                let delta=path.muzzle.minus(center);
                let shape=crate::rules::geometry::Shape::Sphere{radius:foe.params.nullifier_radius_m};
                let Some(travel)=shape.intersect(delta,path.direction) else{continue};
                let limit=path.impacts.first().map_or(range,|h|h.travel);
                if travel<=1e-8 || travel>limit || travel>scene.projectile_surface(path.muzzle,path.direction).0 {continue;}
                let speed=projectile_speed_mps.unwrap_or(f64::INFINITY);
                let seconds=travel/speed;
                let point=path.muzzle.along(path.direction,travel);
                let impact=crate::scene::Impact{body,proxy:0,part:0,point,exit:point,travel,seconds,material:0.,remaining:0.,radial:false,radial_distance:0.};
                for local in 0..copies {
                    events.push(PendingLanding{bubble:Some(super::nullifier::Contact{from:path.muzzle,dir:path.direction,center,
                        max_radius:foe.params.nullifier_radius_m,speed,fired_at:l.t,limit}), ray:iteration as u32,
                        instance:copy_offset+local,miss:true,..PendingLanding::new(l.t+seconds,impact)});
                }
            }
        }
        rec.trace_spatial(l.t, l.shot, round as u32, path);
        if let Some((spec, parts, point, seconds, dir, normal)) = cluster_det {
            for local in 0..copies {
                cluster::launch(
                    &scene,
                    spec,
                    parts,
                    point,
                    None,
                    dir,
                    normal,
                    &eligible,
                    l.t + seconds,
                    copy_offset + local,
                    &mut me.d.blast_dir,
                    &mut events,
                    rec,
                    l.shot,
                );
            }
        }
        }
        if !remote_rays.is_empty() {
            let speed = projectile_speed_mps.unwrap_or(50.0).max(1e-9);
            let max_life_s = active
                .ballistics
                .map_or(2.0, |b| f64::from(b.max_life_seconds))
                .max(0.05);
            let grav = active.ballistics.map_or(0.0, |b| f64::from(b.gravity_multiplier));
            let max_travel = max_life_s * speed;
            let contacts_s: Vec<(Option<crate::scene::Impact>, Option<f64>)> = remote_rays
                .iter()
                .map(|(_, _, _, path)| {
                    let enemy_hit = path.impacts.first().copied();
                    let floor_s = scene
                        .floor_contact(path.muzzle, path.direction, projectile_speed_mps, max_travel)
                        .map(|(_, _, s)| s);
                    (enemy_hit, floor_s)
                })
                .collect();
            let shared_det_s = if active.tenno.state.airborne_detonation_seconds > 0.0 {
                active.tenno.state.airborne_detonation_seconds.min(max_life_s)
            } else {
                let earliest_s = contacts_s
                    .iter()
                    .filter_map(|(eh, fs)| match (eh.map(|h| h.seconds), *fs) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    })
                    .fold(f64::INFINITY, f64::min);
                if !earliest_s.is_finite() {
                    max_life_s
                } else {
                    // `RemoteMineStateBehavior` has `ArmingDistance = 0` and no arming dud gate.
                    (earliest_s - 0.01).max(0.0)
                }
            };
            let has_cover = !scene.input().cover.is_empty();
            let mut latest_active_s = 0.0_f64;
            for ((copy_offset, copies, round, mut path), (enemy_hit, floor_s)) in
                remote_rays.into_iter().zip(contacts_s)
            {
                let hit_before_det = match (enemy_hit, floor_s) {
                    (Some(h), Some(fs)) if h.seconds <= fs && h.seconds <= shared_det_s => Some((Some(h), h.seconds)),
                    (Some(h), None) if h.seconds <= shared_det_s => Some((Some(h), h.seconds)),
                    (_, Some(fs)) if fs <= shared_det_s => Some((None, fs)),
                    _ => None,
                };
                if let Some((dud_enemy, dud_s)) = hit_before_det {
                    latest_active_s = latest_active_s.max(dud_s);
                    if let Some(hit) = dud_enemy {
                        for local in 0..copies {
                            let instance = copy_offset + local;
                            events.push(PendingLanding {
                                instance,
                                follows: instance > 0,
                                contact: 0,
                                round_multishot: instance_each,
                                ..PendingLanding::new(l.t + hit.seconds, hit)
                            });
                        }
                    }
                } else if let Some(rad) = active.radial {
                    latest_active_s = latest_active_s.max(shared_det_s + 0.01);
                    let travel = speed * shared_det_s;
                    let mut det_pt = path.muzzle.along(path.direction, travel);
                    if grav > 0.0 {
                        det_pt.0[1] = (det_pt.0[1] - 0.5 * 9.81 * grav * shared_det_s * shared_det_s).max(0.05);
                    }
                    super::displacement::eval_player_self_stagger(
                        me,
                        active,
                        scene.player_origin(),
                        det_pt,
                        rad.radius_m,
                        l.t + shared_det_s + rad.delay_seconds,
                    );
                    path.impacts.clear();
                    path.stopped_at = Some(det_pt);
                    path.detonations.push(crate::scene::DetonationTrace {
                        point: det_pt,
                        seconds: shared_det_s,
                        travel,
                        body: None,
                        expired: shared_det_s >= max_life_s - 1e-9,
                    });
                    let hits: Vec<_> = scene
                        .radial_distances(det_pt, rad.radius_m, &eligible)
                        .filter_map(|(body, distance)| {
                            if rad.falloff_at(distance) <= 0.0 {
                                return None;
                            }
                            if has_cover && scene.obstructed(det_pt, scene.body_aabb_center(body)) {
                                return None;
                            }
                            let (proxy, part) = scene.nearest_proxy_to(det_pt, body);
                            Some(crate::scene::Impact {
                                body,
                                proxy,
                                part,
                                point: det_pt,
                                exit: det_pt,
                                seconds: shared_det_s,
                                travel,
                                material: 0.0,
                                remaining: 0.0,
                                radial: true,
                                radial_distance: distance,
                            })
                        })
                        .collect();
                    path.radial_impacts.extend_from_slice(&hits);
                    for impact in hits {
                        for local in 0..copies {
                            let instance = copy_offset + local;
                            // `RemoteMineStateBehavior::DestroyDelay = 0.01 s` per queued mine.
                            let stagger = 0.01 * (instance as f64);
                            events.push(PendingLanding {
                                instance,
                                follows: instance > 0,
                                splash: true,
                                unattached: true,
                                radial_only: true,
                                remote_detonation: true,
                                round_multishot: instance_each,
                                ..PendingLanding::new(l.t + shared_det_s + stagger + rad.delay_seconds, impact)
                            });
                        }
                    }
                }
                rec.trace_spatial(l.t, l.shot, round as u32, path);
            }
            // RemoteMineStateBehavior DestroyDelay = 0.01 s; one volley tracked at a time.
            me.bespoke.returning_ready_at = me.bespoke.returning_ready_at.max(l.t + latest_active_s);
        }
    }
    if events.is_empty() {
        let miss_pt = miss_stopped_at.unwrap_or_else(|| scene.muzzle());
        let impact = crate::scene::Impact {
            body: 0,
            proxy: 0,
            part: 0,
            point: miss_pt,
            exit: miss_pt,
            seconds: 0.,
            travel: 0.,
            material: 0.,
            remaining: 0.,
            radial: false,
            radial_distance: 0.,
        };
        events.push(PendingLanding {
            miss: true,
            ..PendingLanding::new(l.t, impact)
        });
    }
    let contacts = active.consecutive_hit_damage.map(|_| {
        events
            .iter()
            .filter(|e| !e.miss && !e.radial_only && !e.redirected)
            .map(|e| {
                let count = if active.consecutive_hit_radial_only && active.radial.is_some() {
                    2
                } else {
                    1
                };
                let debuffs = &bodies[e.impact.body].debuffs;
                let attracted =
                    debuffs.head_attractor_until.is_some_and(|t| t > e.t) || debuffs.attractor.iter().any(|t| *t > e.t);
                count * if attracted { 2 } else { 1 }
            })
            .sum()
    });
    for ev in &mut events {
        if let Some(b) = bodies.get(ev.impact.body) {
            ev.launched_offset = super::displacement::live_offset(b, l.t);
            ev.launched_pose = super::displacement::active_pose(b, l.t);
        }
    }
    enqueue_contacts(&mut me.in_flight, events, l, burst_completed, contacts);
}

#[wfsim_gas_macro::metered]
fn shot_health_orbs(
    path: &crate::scene::Flight,
    scene: &crate::scene::Scene,
    active: &FightParams,
    me: &Combatant,
    fired: f64,
    range: f64,
    entities: &mut Vec<Entity>,
) {
    let Some(rule) = active.bespoke.as_ref().filter(|b| b.orb_shot_bonus > 0.) else {
        return;
    };
    let speed = active.projectile_speed_mps.unwrap_or(f64::INFINITY);
    let stop = path
        .stopped_at
        .map_or(range, |end| end.minus(path.muzzle).length())
        .min(scene.projectile_surface(path.muzzle, path.direction).0);
    for (index, orb) in scene.input().health_orbs.iter().enumerate() {
        if me.arc.picked_health_orbs.contains(&index) {
            continue;
        }
        let shape = crate::rules::geometry::Shape::Sphere {
            radius: 0.25 + active.projectile_width_m * 0.5,
        };
        let direct = shape
            .intersect(path.muzzle.minus(orb.position), path.direction)
            .filter(|distance| *distance <= stop)
            .map(|distance| fired + distance / speed);
        let blast = active.radial.and_then(|r| {
            let point = path
                .blast_center
                .or_else(|| path.detonations.first().map(|d| d.point))
                .or_else(|| path.impacts.first().map(|h| h.point))?;
            (point.minus(orb.position).length() <= r.radius_m)
                .then(|| fired + point.minus(path.muzzle).length() / speed + r.delay_seconds)
        });
        if let Some(at) = direct
            .into_iter()
            .chain(blast)
            .filter(|t| *t >= orb.at)
            .min_by(f64::total_cmp)
        {
            entities.push(Entity::HealthOrb {
                owner: me.seat,
                at,
                index,
                health: orb.health * (1. + rule.orb_shot_bonus),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn launch_forked_beam<'p>(
    l: &Landing,
    active: &'p FightParams,
    me: &mut Combatant<'p>,
    scene: &std::sync::Arc<crate::scene::Scene>,
    bodies: &[Body],
    range: f64,
    eligible: &[bool],
    conductors: &[bool],
    active_attractors: &[crate::scene::ActiveAttractor],
    origins: &Option<Vec<Option<crate::scene::FireOrigin>>>,
    misses: Option<&[bool]>,
    head_weight: f64,
    all: f64,
    accuracy: crate::model::SpreadRuntime,
    events: &mut Vec<PendingLanding>,
    rec: &mut crate::record::Record,
    entities: &mut Vec<Entity>,
) {
    let charging = me.incarnon.in_base_form && !me.params.gauge_charging_body_parts.is_empty();
    let weakpoint_aim = if charging { 1. } else { scene.weakpoint_aim.unwrap_or(head_weight / all.max(1e-20)) };
    let head = me.d.aim.next_f64() < weakpoint_aim;
    let fire_origin = origins.as_ref().and_then(|o| o.first().copied().flatten());
    if misses.is_some_and(|m| m.first() == Some(&true)) {
        let path = scene.launch_flight(head, 0., 0., eligible, fire_origin);
        rec.push(l.t, None, crate::record::Kind::Miss { reason: "scenario miss" });
        rec.trace_spatial(l.t, l.shot, 0, path);
        return;
    }
    let mut spread = l.spread.expect("forked beam has spread");
    if let Some(scale) = accuracy.charge_attenuation {
        spread.min_deg *= f64::from(scale);
    }
    let pierce = if active.beam.is_some_and(|b| b.damage_radius_m > 0.) && !active.infinite_body_punch_through {
        0.
    } else {
        active.punch_through_m + l.pierce_live_m
    };
    let ray_count = l.blob_stacks.max(1);
    let per_ray_merge = l.beam_merge / f64::from(ray_count);
    let dt = (1.0 / l.live_rate.max(1e-4)) as f32;
    let live_accuracy = if active.live_accuracy {
        super::run::buff_total(active, crate::model::BuffGrant::Accuracy, &mut me.buff_stacks, l.t)
    } else {
        0.0
    };
    let mode_cone_deg = accuracy.beam_mode.map(|mode| {
        me.beam_spread_state.prepare_tick(
            active as *const FightParams,
            me.ammo.refills,
            mode,
            active.spread_scaling,
            spread.min_deg,
            live_accuracy,
        )
    });
    let trace_width = active_trace_width_m(active, l.beam_ramp);
    let has_attractors = !active_attractors.is_empty();
    let key = fork_contacts::Key::for_tick(
        mode_cone_deg, active, me.tendril.count, rec.is_on(),
        eligible, has_attractors, fire_origin,
        head, ray_count, trace_width, pierce,
    );
    let extending = range != active.range_m || active.bespoke.as_ref()
        .and_then(|b| b.extending_beam).is_some_and(|(_, _, cone)| cone > 0.);
    let shoot_orbs =
        !scene.input().health_orbs.is_empty() && active.bespoke.as_ref().is_some_and(|b| b.orb_shot_bonus > 0.);
    let key = key.filter(|_| !extending && !shoot_orbs && scene.recoil_pitch_deg == 0. && scene.recoil_yaw_deg == 0.);
    if let Some(key) = key {
        if let Some(direct) = ForkContacts::get(&me.fork_contacts, active, scene, key) {
            for (contact, &(impact, tags)) in direct.iter().enumerate() {
                events.push(PendingLanding {
                    contact,
                    beam_merge: Some(f64::from(tags) * per_ray_merge),
                    ..PendingLanding::new(l.t + impact.seconds, impact)
                });
            }
            me.beam_spread_state.finish_tick(accuracy.beam_mode.unwrap(), dt, active.tenno.state.aiming);
            return;
        }
    }
    let mut screen = if ray_count > 1 && key.is_none() && active.homing.is_none()
        && !active.projectile_reverse_query && active.ballistics.is_none_or(|b| b.wave_resize.is_none())
        && scene.recoil_pitch_deg == 0. && scene.recoil_yaw_deg == 0. {
        crate::scene::RayScreen::bind(&mut me.ray_screen, scene)
    } else { None };
    let mut direct = (!extending && !shoot_orbs && direct_fork::supports(
        active, accuracy.beam_mode, mode_cone_deg, spread.is_pinpoint(), me.tendril.count,
        rec.is_on() || rec.native_trace_is_on(), has_attractors,
    )).then(|| direct_fork::DirectFork::new(
        crate::scene::DirectBeam::new(scene, eligible, active.form.id(), head, fire_origin,
            active.projectile_speed_mps, range, trace_width, pierce),
        scene.body_count(),
    ));
    let mut paths = if direct.is_some() { Vec::new() } else { Vec::with_capacity(ray_count as usize) };
    for ray in 0..ray_count {
        let (dev, phi) = if let (Some(mode), Some(cone_deg)) = (accuracy.beam_mode, mode_cone_deg) {
            me.beam_spread_state.sample_ray(
                mode,
                cone_deg,
                ray,
                dt,
                &mut me.d.aim,
                &mut me.d.blast_dir,
            )
        } else if spread.is_pinpoint() {
            (0., 0.)
        } else {
            spread.sample(
                me.d.aim.next_f64(),
                me.d.blast_dir.next_f64(),
                me.d.aim.next_f64(),
                ray,
                ray_count,
            )
        };
        if let Some(direct) = &mut direct {
            direct.push_ray(dev, phi, screen.as_deref_mut());
            continue;
        }
        let mut path = scene.trace_for_form_screened(
            Some(active.form.id()),
            head, dev, phi, active.projectile_speed_mps, active.homing, pierce,
            active.infinite_body_punch_through, active.projectile_reverse_query,
            trace_width, active.ballistics.and_then(|b| b.wave_resize), range, eligible, fire_origin,
            screen.as_deref_mut(),
        );
        let phys_origin = if scene.active_aim_regime(Some(active.form.id())) == 1 {
            path.basis_origin
        } else {
            path.muzzle
        };
        scene.apply_attractors(
            &mut path, phys_origin, active.projectile_speed_mps, trace_width,
            range, pierce, active.infinite_body_punch_through, eligible,
            active.ballistics, active.ricochet, active_attractors,
        );
        acquire_extending_beam(scene, active, &mut path, range, eligible);
        paths.push(path);
    }
    if let Some(mode) = accuracy.beam_mode {
        me.beam_spread_state.finish_tick(mode, dt, active.tenno.state.aiming);
    }
    let forked = match direct {
        Some(direct) => beam::ForkedSeeds { direct: direct.into_direct(), indirect: Vec::new() },
        None => beam::forked_seeds(scene, &mut paths, active, range, eligible, conductors, &mut me.tendril, bodies, &mut me.beam_radius_cache),
    };
    if let Some(key) = key {
        ForkContacts::store(&mut me.fork_contacts, active, scene, key, &forked.direct);
    }
    let hit_any = !forked.direct.is_empty() || !forked.indirect.is_empty();
    for (contact, entry) in forked.direct.into_iter().enumerate() {
        events.push(PendingLanding {
            contact,
            beam: entry.seed,
            beam_merge: Some(f64::from(entry.tags) * per_ray_merge),
            ..PendingLanding::new(l.t + entry.impact.seconds, entry.impact)
        });
    }
    for (impact, seed) in forked.indirect {
        let beam_merge = if seed.multishot { l.beam_merge } else { 1. };
        events.push(PendingLanding {
            beam: Some(seed),
            beam_merge: Some(beam_merge),
            ..PendingLanding::new(l.t, impact)
        });
    }
    if !hit_any {
        rec.push(
            l.t,
            None,
            crate::record::Kind::Miss {
                reason: "3d trajectory reached no enemy",
            },
        );
    }
    for (ray, path) in paths.into_iter().enumerate() {
        if shoot_orbs {
            shot_health_orbs(&path, scene, active, me, l.t, range, entities);
        }
        rec.trace_spatial(l.t, l.shot, ray as u32, path);
    }
}

#[wfsim_gas_macro::metered]
fn redirects(
    scene: &crate::scene::Scene, seed: crate::scene::Impact, rc: crate::model::Ricochet,
    projectile_speed_mps: Option<f64>, eligible: &[bool], rng: &mut Rng,
) -> Vec<crate::scene::Impact> {
    let mut eligible = eligible.to_vec();
    let mut current = seed;
    let mut elapsed_s = seed.seconds;
    let mut total_travel = seed.travel;
    let mut path = Vec::new();
    for _ in 0..rc.bounces {
        if rc.chance <= 0.0 || (rc.chance < 1.0 && !rng.chance(rc.chance)) {
            break;
        }
        eligible[current.body] = false;
        let candidates: Vec<usize> = eligible
            .iter()
            .enumerate()
            .filter_map(|(body, &present)| {
                (present && scene.distance_to_radial_body(current.point, body) <= rc.range_m)
                    .then_some(body)
            })
            .collect();
        if candidates.is_empty() {
            break;
        }
        let target = if candidates.len() == 1 {
            candidates[0]
        } else {
            let pick = ((rng.next_f64() * candidates.len() as f64) as usize).min(candidates.len() - 1);
            candidates[pick]
        };
        let anchor = if rc.headshot_chance >= 1.0 {
            scene.target_anchor(target, true)
        } else {
            scene.random_part_anchor(target, rng.next_f64())
        };
        let Some(direction) = anchor.minus(current.point).normalized() else { break };
        let reach = anchor.minus(current.point).length() + 1e-6;
        let Some(mut hit) = scene.contact_impact(current.point, direction, reach, 0., &eligible) else { break };
        let hop_dist = hit.travel;
        total_travel += hop_dist;
        if let Some(speed) = projectile_speed_mps {
            elapsed_s += hop_dist / speed.max(1e-9);
        }
        hit.travel = total_travel;
        hit.seconds = elapsed_s;
        path.push(hit);
        current = hit;
    }
    path
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn lock_shot(
    scene: &crate::scene::Scene, active: &FightParams, lock: crate::model::LockOn, live_range: f64,
    eligible: &[bool], head: bool, now: f64, bodies: &[Body], me: &mut Combatant, path: &mut crate::scene::Flight,
) {
    let forward = path.aim_target.minus(path.camera).normalized()
        .or_else(|| path.aim_target.minus(path.muzzle).normalized())
        .unwrap_or(path.direction);
    if lock.beam_auto_lock {
        // LotusBeamFireBehavior::FireLocked locks within LockOnDistanceOverride,
        // hardcodes TORSO (part = 0), and skips punch-through while locked.
        let lock_range = lock.range_m + (live_range - active.range_m);
        let candidates = scene.beam_acquire(path.muzzle, path.camera, forward, lock.acquire_deg, lock_range, eligible);
        let Some(chosen) = candidates.first() else { return; };
        let actor = chosen.body;
        let anchor = scene.target_anchor(actor, false);
        let Some(dir) = anchor.minus(path.muzzle).normalized() else { return; };
        if let Some(mut hit) = scene.contact_impact(path.muzzle, dir, live_range, 0.0, eligible) {
            hit.part = 0;
            hit.seconds = active.projectile_speed_mps.map_or(0.0, |speed| hit.travel / speed);
            path.steering_target = Some(actor);
            path.direction = dir;
            path.impacts.clear();
            path.stopped_at = Some(hit.point);
            path.impacts.push(hit);
        }
        return;
    }
    if lock.targets == 4 {
        if now - me.bespoke.lock_polled_at >= 0.05 - 1e-9 {
            me.bespoke.lock_polled_at = now;
            let lose_deg = lock.lose_deg.unwrap_or_else(|| (lock.acquire_deg * 1.5).max(60.0));
            let mut valid: Vec<(usize, u32, f64)> = Vec::new();
            for (body_idx, is_eligible) in eligible.iter().copied().enumerate() {
                if !is_eligible {
                    continue;
                }
                let generation = bodies[body_idx].state.generation;
                let dist = scene.distance_to_body(path.muzzle, body_idx);
                if dist > lock.range_m {
                    continue;
                }
                let held = me.bespoke.lock_slots.contains(&Some((body_idx, generation)));
                let max_angle = if held { lose_deg } else { lock.acquire_deg };
                let center = scene.target_anchor(body_idx, false);
                let angle_deg = center
                    .minus(path.camera)
                    .normalized()
                    .map_or(0.0, |v| {
                        use crate::rules::math::Portable;
                        v.dot(forward).clamp(-1.0, 1.0).acos_portable().to_degrees()
                    });
                if angle_deg > max_angle {
                    continue;
                }
                let score = (dist / lock.range_m.max(1e-9)) * 100.0 + (angle_deg / max_angle.max(1e-9));
                if score < 100.0 {
                    valid.push((body_idx, generation, score));
                }
            }
            if valid.is_empty() {
                me.bespoke.lock_slots = [None; 4];
            } else if valid.len() == 1 {
                let only = Some((valid[0].0, valid[0].1));
                me.bespoke.lock_slots = [only; 4];
            } else {
                for slot in &mut me.bespoke.lock_slots {
                    if let Some((b, g)) = *slot {
                        if !valid.iter().any(|&(vb, vg, _)| vb == b && vg == g) {
                            *slot = None;
                        }
                    }
                }
                for slot_idx in 0..4 {
                    if me.bespoke.lock_slots[slot_idx].is_none() {
                        let best = valid.iter().copied().min_by(|a, b| {
                            let ca = me.bespoke.lock_slots.iter().filter(|&&s| s == Some((a.0, a.1))).count();
                            let cb = me.bespoke.lock_slots.iter().filter(|&&s| s == Some((b.0, b.1))).count();
                            ca.cmp(&cb).then_with(|| a.2.total_cmp(&b.2))
                        });
                        if let Some((b, g, _)) = best {
                            me.bespoke.lock_slots[slot_idx] = Some((b, g));
                        }
                    }
                }
            }
        }
        let slot_idx = (me.ammo.rounds_this_mag.saturating_sub(1) as usize) % 4;
        let Some((actor, generation)) = me.bespoke.lock_slots[slot_idx] else {
            return;
        };
        if !eligible.get(actor).copied().unwrap_or(false) || bodies[actor].state.generation != generation {
            return;
        }
        let mut distinct = [None; 4];
        let mut locked_bodies = 0u32;
        for s in me.bespoke.lock_slots.into_iter().flatten() {
            if !distinct[..locked_bodies as usize].contains(&Some(s)) {
                distinct[locked_bodies as usize] = Some(s);
                locked_bodies += 1;
            }
        }
        let gap = scene.distance_to_body(path.muzzle, actor);
        let Some((miss, head_keep)) = lock.at(gap, locked_bodies.max(1)) else { return };
        path.steering_target = Some(actor);
        path.impacts.clear();
        path.stopped_at = None;
        if me.d.aim.chance(miss) { return; }
        let anchor = scene.target_anchor(actor, head && me.d.aim.chance(head_keep));
        let Some(dir) = anchor.minus(path.muzzle).normalized() else { return };
        path.direction = dir;
        if let Some(mut hit) = scene.contact_impact(path.muzzle, dir, active.range_m, active.projectile_width_m * 0.5, eligible) {
            hit.seconds = active.projectile_speed_mps.map_or(0., |speed| hit.travel / speed);
            path.stopped_at = Some(hit.point);
            path.impacts.push(hit);
        }
        return;
    }
    let candidates = scene.beam_acquire(path.muzzle, path.camera, forward, lock.acquire_deg, lock.range_m, eligible);
    let choices = &candidates[..candidates.len().min(lock.targets as usize)];
    if choices.is_empty() { return; }
    let round = me.ammo.rounds_this_mag.saturating_sub(1) as usize;
    let actor = choices[round % choices.len()].body;
    let gap = scene.distance_to_body(path.muzzle, actor);
    let Some((miss, head_keep)) = lock.at(gap, choices.len() as u32) else { return };
    path.steering_target = Some(actor);
    path.impacts.clear();
    path.stopped_at = None;
    if me.d.aim.chance(miss) { return; }
    let anchor = scene.target_anchor(actor, head && me.d.aim.chance(head_keep));
    let Some(dir) = anchor.minus(path.muzzle).normalized() else { return };
    path.direction = dir;
    if let Some(mut hit) = scene.contact_impact(path.muzzle, dir, active.range_m, active.projectile_width_m * 0.5, eligible) {
        hit.seconds = active.projectile_speed_mps.map_or(0., |speed| hit.travel / speed);
        path.stopped_at = Some(hit.point);
        path.impacts.push(hit);
    }
}

#[cfg(test)]
mod enqueue_tests {
    use super::*;
    use crate::fight::landing_queue::{tests::landing, Arrival, LandingQueue};
    use crate::rules::geometry::Vec3;
    use crate::scene::Impact;

    #[test]
    fn glaive_scores_keep_the_sign_and_count_each_other_disc() {
        assert_eq!(glaive_score(5., 0., false, 0), None);
        assert_eq!(glaive_score(5., 0.5, true, 2), Some(130.));
        assert_eq!(glaive_score(5., -0.5, true, 2), Some(-130.));
        assert!(glaive_score(5., -0.25, true, 0).unwrap() < glaive_score(5., -1., false, 0).unwrap());
    }

    #[test]
    fn return_clock_limits_catch_ramp_and_cruise() {
        for speed in [60., 75.] {
            assert_eq!(return_seconds(6., speed, speed), 0.);
            assert!((return_seconds(6. + 0.16 * speed, speed, speed) - 0.4).abs() < 1e-9);
            assert!((return_seconds(6. + 0.68 * speed, speed, speed) - 1.).abs() < 1e-9);
            assert_eq!(return_seconds(1000., speed, speed), 2.);
        }
    }

    #[test]
    fn delayed_miss_expands_into_real_recipients_only_once() {
        let mut queue = LandingQueue::new();
        let mut h = impact(0);
        h.point = Vec3([2., 3., 4.]);
        h.radial = true;
        enqueue_landings(&mut queue, vec![PendingLanding {
            miss: true, radial_only: true, unattached: true, refresh_orb_gen: Some(4), ray: 3,
            ..PendingLanding::new(1.5, h)
        }], landing(1., 42), None);
        let Arrival::Spatial(event) = queue.remove(0).unwrap() else { panic!() };
        assert!(event.spatial.miss && event.radial_only && !event.spatial.requeried);
        assert_eq!(event.spatial.impact.point, h.point);
        let extra = event.spawn_radial(event.t, h, true, false, Vec3([0.; 3]), 0);
        assert!(!extra.spatial.miss && extra.spatial.requeried && extra.spatial.unattached);
        assert_eq!(extra.spatial.refresh_orb_gen, Some(4));
        assert_eq!(extra.spatial.ray, 3);
    }

    fn impact(body: usize) -> Impact {
        Impact {
            body,
            proxy: 0,
            part: 0,
            point: Vec3([0.0; 3]),
            exit: Vec3([0.0; 3]),
            seconds: 0.0,
            travel: 0.0,
            material: 0.0,
            remaining: 0.0,
            radial: false,
            radial_distance: 0.0,
        }
    }

    #[test]
    fn materializes_sorted_spatial_batch_with_stable_ties() {
        let mut shot = landing(1.0, 42);
        shot.burst_starts = true;
        shot.beam_merge = 3.0;
        shot.profile = Some(String::from("profile"));
        let mut queue = LandingQueue::new();
        queue.push_back(landing(-1.0, 7));
        let profile_ptr = shot.profile.as_ref().unwrap().as_ptr();
        enqueue_landings(
            &mut queue,
            vec![
                PendingLanding::new(0.0, impact(0)),
                PendingLanding {
                    instance: 2,
                    follows: true,
                    contact: 4,
                    splash: true,
                    redirected: true,
                    radial_only: true,
                    round_multishot: 2.5,
                    ..PendingLanding::new(-0.0, impact(1))
                },
                PendingLanding {
                    beam: Some(beam::Seed { kind: None, multishot: true, links: Vec::new() }),
                    beam_merge: Some(-0.0),
                    ..PendingLanding::new(0.0, impact(2))
                },
                PendingLanding::new(f64::from_bits(0x7ff8_0000_0000_0042), impact(3)),
            ],
            shot,
            Some(true),
        );
        assert_eq!(queue.len(), 5);
        let mut queued = queue.iter();
        assert_eq!(queued.next().unwrap().shot().shot, Some(7));
        let batch: Vec<_> = queued.map(|event| match event {
            Arrival::Spatial(arrival) => arrival,
            Arrival::Shot(_) => panic!("expected spatial arrival"),
        }).collect();
        for ((event, body), index) in batch.iter().zip([1, 0, 2, 3]).zip(0..4) {
            let spatial = &event.spatial;
            assert_eq!(spatial.impact.body, body);
            assert_eq!(spatial.first, index == 0);
            assert_eq!(spatial.last, index == 3);
            assert!(event.shot().burst_starts);
            assert_eq!(event.shot().burst_completed, Some(true));
            assert_eq!(event.shot().shot, Some(42));
            assert_eq!(event.shot().profile.as_ref().unwrap().as_ptr(), profile_ptr);
            assert!(Rc::ptr_eq(&event.shot, &batch[0].shot));
        }
        let radial = &batch[0].spatial;
        assert!(batch[0].radial_only && radial.splash && radial.redirected && radial.follows);
        assert_eq!((radial.instance, radial.contact), (2, 4));
        assert_eq!(batch[0].round_multishot.to_bits(), 2.5f64.to_bits());
        assert_eq!(batch[0].t.to_bits(), (-0.0f64).to_bits());
        assert_eq!(batch[1].beam_merge, None);
        assert_eq!(batch[1].shot().beam_merge, 3.0);
        assert_eq!(batch[2].beam_merge.unwrap().to_bits(), (-0.0f64).to_bits());
        assert!(batch[2].spatial.beam.as_ref().unwrap().multishot);
        assert_eq!(batch[3].t.to_bits(), 0x7ff8_0000_0000_0042);
    }

    #[test]
    fn singleton_miss_preserves_shot_rounds_and_both_boundaries() {
        let mut shot = landing(1.0, 42);
        shot.rounds = Rounds::single(3, 4.0);
        shot.burst_starts = true;
        shot.radial_only = true;
        let mut queue = LandingQueue::new();
        enqueue_landings(
            &mut queue,
            vec![PendingLanding { miss: true, ..PendingLanding::new(shot.t, impact(0)) }],
            shot,
            Some(false),
        );
        let Arrival::Spatial(event) = queue.remove(0).unwrap() else {
            panic!("expected spatial arrival");
        };
        let spatial = &event.spatial;
        assert!(spatial.miss && spatial.first && spatial.last);
        assert!(event.radial_only && event.shot().burst_starts);
        assert_eq!(event.shot().burst_completed, Some(false));
        assert_eq!(event.shot().rounds.total(), 3);
        assert_eq!(event.shot().rounds.per_round(3), 4.0);
    }

    #[test]
    fn interleaved_launches_keep_independent_progress() {
        let mut queue = LandingQueue::new();
        enqueue_landings(
            &mut queue,
            vec![PendingLanding::new(1.0, impact(0)), PendingLanding::new(3.0, impact(1))],
            landing(0.0, 1),
            Some(true),
        );
        enqueue_landings(
            &mut queue,
            vec![PendingLanding::new(2.0, impact(2))],
            landing(1.5, 2),
            Some(false),
        );
        for (id, time, input, expected) in [
            (1, 1.0, (true, false, true), (true, false, true)),
            (2, 2.0, (false, true, false), (false, true, false)),
            (1, 3.0, (false, false, false), (true, false, true)),
        ] {
            let (index, _) = queue.peek_best(None, f64::INFINITY, None).unwrap();
            let Arrival::Spatial(event) = queue.remove(index).unwrap() else {
                panic!("expected spatial arrival");
            };
            assert_eq!(event.t, time);
            assert_eq!(event.shot().shot, Some(id));
            let (mut landed, mut big, mut head) = input;
            event.aggregate(&mut landed, &mut big, &mut head);
            assert_eq!((landed, big, head), expected);
        }
    }
}
