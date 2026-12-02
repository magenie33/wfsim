// SPDX-License-Identifier: AGPL-3.0-or-later
//! Schedule geometry-derived recipients through the ordinary pellet damage path.
use super::*;
use std::{cell::Cell, rc::Rc};

pub(super) mod beam;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChildStage { Contact, Explosion }

#[derive(Debug, Clone)]
pub(super) struct SpatialLanding {
    pub impact: crate::scene::Impact,
    pub miss: bool,
    pub terminal_miss: Option<&'static str>,
    pub first: bool,
    pub last: bool,
    pub instance: u32,
    pub follows: bool,
    pub contact: usize,
    pub splash: bool,
    pub child: Option<ChildStage>,
    pub beam: Option<beam::Seed>,
    pub redirected: bool,
    pub pierced: bool,
    progress: Rc<Cell<Progress>>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Progress {
    landed: bool,
    big: bool,
    head: bool,
}

#[wfsim_gas_macro::metered]
impl SpatialLanding {
    pub fn aggregate(&self, landed: &mut bool, big: &mut bool, head: &mut bool) {
        let mut p = self.progress.get();
        p.landed |= *landed;
        p.big |= *big;
        p.head |= *head;
        *landed = p.landed;
        *big = p.big;
        *head = p.head;
        self.progress.set(p);
    }
}

/// Per-impact data needed to sort a launch before cloning its shot payload.
struct PendingLanding {
    t: f64,
    impact: crate::scene::Impact,
    beam: Option<beam::Seed>,
    instance: u32,
    contact: usize,
    follows: bool,
    splash: bool,
    child: Option<ChildStage>,
    redirected: bool,
    pierced: bool,
    radial_only: bool,
    miss: bool,
    terminal_miss: Option<&'static str>,
    round_multishot: f64,
    beam_merge: Option<f64>,
}

#[wfsim_gas_macro::metered]
impl PendingLanding {
    fn new(t: f64, impact: crate::scene::Impact) -> Self {
        Self {
            t,
            impact,
            beam: None,
            instance: 0,
            contact: 0,
            follows: false,
            splash: false,
            child: None,
            redirected: false,
            pierced: false,
            radial_only: false,
            miss: false,
            terminal_miss: None,
            round_multishot: 1.0,
            beam_merge: None,
        }
    }

    fn into_landing(
        self,
        shot: &Landing,
        progress: &Rc<Cell<Progress>>,
        burst_completed: Option<bool>,
        first: bool,
        last: bool,
    ) -> Landing {
        Landing {
            t: self.t,
            spatial: Some(SpatialLanding {
                impact: self.impact,
                miss: self.miss,
                terminal_miss: self.terminal_miss,
                first,
                last,
                instance: self.instance,
                follows: self.follows,
                contact: self.contact,
                splash: self.splash,
                child: self.child,
                beam: self.beam,
                redirected: self.redirected,
                pierced: self.pierced,
                progress: progress.clone(),
            }),
            radial_only: self.radial_only || shot.radial_only,
            n_pellets: u32::from(!self.miss),
            rounds: if self.miss {
                shot.rounds
            } else {
                Rounds::single(1, self.round_multishot)
            },
            beam_merge: self.beam_merge.unwrap_or(shot.beam_merge),
            burst_starts: first && shot.burst_starts,
            burst_completed,
            ..shot.clone()
        }
    }
}

#[wfsim_gas_macro::metered]
fn enqueue_landings(
    queue: &mut super::landing_queue::LandingQueue,
    mut events: Vec<PendingLanding>,
    shot: &Landing,
    progress: &Rc<Cell<Progress>>,
    burst_completed: Option<bool>,
) {
    events.sort_by(|a, b| a.t.total_cmp(&b.t));
    let Some(first) = events.first() else { return };
    let last = events.len() - 1;
    queue.extend_sorted_iter(
        first.t,
        events[last].t,
        events.into_iter().enumerate().map(|(i, event)| {
            event.into_landing(shot, progress, burst_completed, i == 0, i == last)
        }),
    );
}

#[wfsim_gas_macro::metered]
pub(super) fn launch(
    l: &Landing,
    active: &FightParams,
    me: &mut Combatant,
    bodies: &[Body],
    rec: &mut crate::record::Record,
) {
    let burst_completed = Some(
        me.ammo
            .rounds_this_mag
            .is_multiple_of(active.burst.map_or(1, |b| b.count.max(1))),
    );
    let scene = stormpath::posed_scene(&me.params.scene_3d, bodies, l.t);
    if active.beam.is_some_and(|beam| beam.damage_radius_m > 0.) {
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
    let groups = l.rounds.groups(l.n_pellets);
    let misses = (scene.miss_chance > 0.).then(|| {
        groups.iter().map(|&copies| copies > 0 && me.d.aim.chance(scene.miss_chance)).collect::<Vec<_>>()
    });
    let origins = scene.fire_origins(&mut me.fire_state, active.form, &groups);
    let eligible: Vec<_> = bodies
        .iter()
        .map(|b| b.state.phase == Phase::Physical)
        .collect();
    let head_attractors: Vec<_> = bodies
        .iter()
        .map(|b| b.state.phase == Phase::Physical && b.debuffs.head_attractor_until.is_some_and(|u| u > l.t))
        .collect();
    let mut miss_stopped_at: Option<crate::rules::geometry::Vec3> = None;
    let progress = Rc::new(Cell::new(Progress::default()));
    let mut events = Vec::new();
    let accuracy = active.spread_scaling.map_or_else(crate::model::SpreadRuntime::default, |s| s.runtime);
    let enter_forked_beam = active.continuous && l.spread.is_some() && match accuracy.beam_mode {
        Some(crate::model::BeamSpreadMode::ChildQuat { .. } | crate::model::BeamSpreadMode::Fan { .. }) => true,
        Some(crate::model::BeamSpreadMode::Smoothed { .. }) => l.spread.is_some_and(|s| !s.is_pinpoint()),
        None => l.blob_stacks > 1 && l.spread.is_some_and(|s| !s.is_pinpoint()),
    };
    if enter_forked_beam {
        launch_forked_beam(
            l, active, me, &scene, &eligible, &head_attractors, &origins, misses.as_deref(),
            head_weight, all, accuracy, &mut events, rec,
        );
    } else {
        let split_multishot = active.cluster.is_some_and(|c| c.flight.is_some()) || l.spread.is_some_and(|s| {
            !s.is_pinpoint()
                || accuracy.extra_floor.is_some()
                || accuracy.multishot_cone.is_some()
                || accuracy.fan.is_some()
                || accuracy.extra_spread.is_some()
        });
        let total_emissions = if split_multishot { l.n_pellets as usize } else { groups.len() };
        let ordinary = groups.iter().copied().enumerate().filter(|(_, copies)| *copies > 0)
            .map(|(round, copies)| (round, if split_multishot { 1 } else { copies }, 0u32));
        let additional_groups: &[u32] = if split_multishot { &groups } else { &[] };
        let extra = additional_groups.iter().copied().enumerate()
            .flat_map(|(round, copies)| (1..copies).map(move |copy_idx| (round, 1, copy_idx)));
        let mut emitted = 0;
        for (iteration, (round, copies, copy_offset)) in ordinary.chain(extra).enumerate() {
            let first_instance = emitted;
            emitted += copies;
            let active = if copy_offset > 0 { active.additional_projectile.as_deref().unwrap_or(active) } else { active };
            let charging = me.incarnon.in_base_form && !me.params.gauge_charging_body_parts.is_empty();
            let weakpoint_aim = if charging { 1. } else { scene.weakpoint_aim.unwrap_or(head_weight / all.max(1e-20)) };
            let head = me.d.aim.next_f64() < weakpoint_aim;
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
            } else if let (Some(s), Some(fan)) = (spread, accuracy.fan) {
                let jitter = if s.is_pinpoint() { 0.5 } else { me.d.aim.next_f64() };
                fan.sample(iteration, total_emissions.max(1), s.min_deg, jitter)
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
        let rebound = active.rebound_blast.zip(active.projectile_speed_mps);
        let gravity_cluster = active.ballistics.zip(active.projectile_speed_mps).filter(|(p, _)|
            (active.gravity_impact || (active.cluster.is_some() && p.explode_on_impact && !p.explode_on_expiry))
            && p.gravity_multiplier > 0.0 && p.initial_speed_mps > 0.0 && p.max_life_seconds > 0.0
            && !p.can_bounce && active.homing.is_none() && !head_attractors.iter().any(|v| *v));
        // A straight flight must reach either body or terrain before its lifetime ends.
        let straight = active.ballistics.zip(active.projectile_speed_mps)
            .filter(|(p, _)| p.wave_resize.is_none() && p.gravity_multiplier == 0.0 &&
                active.reticle_guidance.is_none() && active.homing.is_none() && rebound.is_none() &&
                active.simulor_parts.is_none() && active.mutalist_parts.is_none() &&
                active.bespoke.as_ref().is_none_or(|b| b.beacon_crit_chance_bonus == 0.0))
            .and_then(|(p,v)| crate::rules::geometry::ballistics::StraightFlight::from_profile(p, v, scene.input().frame_seconds));
        let horizon = active.ballistics.filter(|p| p.max_life_seconds > 0.0)
            .map_or(scene.input().maximum_flight_seconds, |p| f64::from(p.max_life_seconds).min(scene.input().maximum_flight_seconds));
        let arrival = |distance, seconds| straight.map_or(seconds, |m| m.arrival(distance, horizon));
        let flight_limit = active.ballistics.filter(|b| b.max_life_seconds > 0.0
            && (!active.range_m.is_finite() || b.wave_resize.is_none_or(|wave| wave.life_per_hit_seconds == 0.0)))
            .and_then(|b| active.projectile_speed_mps.map(|v| v * f64::from(b.max_life_seconds)))
            .map_or(active.range_m, |distance| active.range_m.min(distance));
        let flight_limit = straight.map_or(flight_limit, |m| active.range_m.min(m.distance(horizon)));
        let query_speed = straight.map(|m| m.distance(horizon) / horizon).or(active.projectile_speed_mps);
        let rocket = active.reticle_guidance.zip(active.ballistics).zip(active.projectile_speed_mps);
        let settles_detonations = rebound.is_some() || gravity_cluster.is_some() || rocket.is_some();
        let mut cluster_spawn = None;
        let (mut path, reflected_from) = if let Some(((guidance, physics), speed)) = rocket {
            let regime = scene.active_aim_regime(Some(active.form.id()));
            let mut path = scene.launch_flight_with_regime(head, dev, phi, &eligible, fire_origin, regime);
            let origin = if regime == 1 { path.basis_origin } else { path.muzzle };
            let duration = scene.trace_reticle_rocket(&mut path, origin, guidance, physics, speed, l.t,
                active.tenno.state.aiming, active.projectile_width_m * 0.5, &eligible, rec.is_on());
            me.bespoke.tracked_rockets_until = me.bespoke.tracked_rockets_until.max(l.t + duration);
            (path, usize::MAX)
        } else if let Some((profile, speed)) = gravity_cluster {
            let regime = scene.active_aim_regime(Some(active.form.id()));
            let mut path = scene.launch_flight_with_regime(head, dev, phi, &eligible, fire_origin, regime);
            cluster_spawn = scene.trace_gravity_contact(&mut path, *profile, speed, active.projectile_width_m * 0.5, &eligible, rec.is_on());
            (path, usize::MAX)
        } else if let Some((model, speed)) = rebound {
            let mut path = scene.launch_flight(head, dev, phi, &eligible, fire_origin);
            let reflected = scene.trace_rebound_blast(
                &mut path, model, speed, active.projectile_width_m * 0.5, &eligible,
            );
            for hit in &mut path.impacts { hit.seconds = arrival(hit.travel, hit.seconds); }
            for hit in &mut path.redirects { hit.seconds = arrival(hit.travel, hit.seconds); }
            (path, reflected)
        } else {
            let every_body = active.infinite_body_punch_through
                || active.ballistics.is_some_and(|b| b.free_avatar_pierce);
            let max_range = flight_limit;
            let drag = active.simulor_parts.as_ref().map(|p| (p.spec.initial_speed_mps, p.spec.drag_per_second))
                .or_else(|| active.mutalist_parts.as_ref().map(|p| (p.spec.initial_speed_mps, p.spec.drag_per_second)));
            let max_range = drag.filter(|(_, drag)| *drag > 0.0).map_or(max_range, |(speed, drag)| {
                max_range.min(active.projectile_speed_mps.unwrap_or(speed) / drag)
            });
            let homing = active.homing.or_else(|| {
                let speed = active.projectile_speed_mps? as f32;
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
            let mut path = scene.trace_for_form(
                Some(active.form.id()),
                head, dev, phi, query_speed, homing, pierce,
                every_body, active.projectile_reverse_query,
                trace_width, active.ballistics.and_then(|b| b.wave_resize),
                max_range, &eligible, fire_origin,
            );
            let phys_origin = if scene.active_aim_regime(Some(active.form.id())) == 1 {
                path.basis_origin
            } else {
                path.muzzle
            };
            scene.apply_head_attractor(
                &mut path, phys_origin, active.projectile_speed_mps, trace_width,
                max_range, pierce, every_body, &head_attractors,
            );
            if let Some(lock) = active.lock_on {
                lock_shot(&scene, active, lock, &eligible, head, l.t, bodies, me, &mut path);
            }
            let reflected = active.ricochet.filter(|r| r.reflects_from_surfaces)
                .map_or(usize::MAX, |r| scene.reflect_path(&mut path, r.bounces,
                    active.projectile_speed_mps, active.projectile_width_m * 0.5,
                    max_range, pierce, &eligible));
            (path, reflected)
        };
        let mut seeds = beam::seeds(&scene, &mut path, active, &eligible, me.tendril.count, &mut me.beam_radius_cache);
        let mut contact_blasts = Vec::new();
        let mut surface_blasts = Vec::new();
        let arming_m = active.ballistics.map_or(0.0, |b| f64::from(b.arming_distance_m));
        let expiry_only_fuse_m = active
            .ballistics
            .filter(|b| active.orb.is_none() && b.explode_on_expiry && !b.explode_on_impact && b.max_life_seconds > 0.0)
            .and_then(|b| active.projectile_speed_mps.map(|v| {
                let life = f64::from(b.max_life_seconds);
                straight.map_or(v * life, |m| m.distance(life))
            }));
        // Orb contacts feed the merge handler, which emits its own area damage.
        let impact_radial = active.radial.filter(|_| active.simulor_parts.is_none() && active.mutalist_parts.is_none());
        let blast_contact = if impact_radial.is_some_and(|r| r.blast_kind == crate::model::BlastKind::Terminal) {
            path.impacts.iter().rposition(|hit| Some(hit.point) == path.stopped_at)
        } else {
            Some(0)
        };
        if let Some(radial) = impact_radial.filter(|_| settles_detonations) {
            for det in &path.detonations {
                if det.travel < arming_m {
                    if det.body.is_some() {
                        contact_blasts.push(Vec::new());
                    }
                    continue;
                }
                let recipients: Vec<_> = if gravity_cluster.is_some() || rocket.is_some() {
                    scene.cluster_blast_recipients(det.point, radial.radius_m, l.t + det.seconds, &eligible).collect()
                } else { scene.radial_distances(det.point, radial.radius_m, &eligible).collect() };
                let hits: Vec<_> = recipients.into_iter().filter_map(|(body, distance)| {
                    (radial.falloff_at(distance) > 0.).then_some(crate::scene::Impact {
                        body, proxy: 0, part: 0, point: det.point, exit: det.point,
                        seconds: det.seconds, travel: det.travel, material: 0., remaining: 0.,
                        radial: true, radial_distance: distance,
                    })
                }).collect();
                path.radial_impacts.extend_from_slice(&hits);
                if det.body.is_some() {
                    contact_blasts.push(hits);
                } else {
                    surface_blasts.extend(hits);
                }
            }
        } else if let (Some(hit), Some(radial)) = (blast_contact.and_then(|i| path.impacts.get(i)).copied(), impact_radial) {
            if radial.on_direct_hit
                && hit.travel >= arming_m
                && expiry_only_fuse_m.is_none_or(|fuse_m| hit.travel + 1e-6 >= fuse_m)
            {
                if let Some(center) = path.blast_center {
                    path.radial_impacts = scene.blast_hits(hit, center, f64::from(radial.radius_m as f32), &eligible);
                } else if active.homing.is_none() {
                    path.radial_impacts = scene.radial_distances(hit.point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                        (radial.falloff_at(distance) > 0.).then_some(crate::scene::Impact {
                            body, part: 0, radial: true, radial_distance: distance, ..hit
                        })
                    }).collect();
                }
            }
        } else if let Some(radial) = impact_radial.filter(|_| path.impacts.is_empty() && rebound.is_none() && active.homing.is_none()) {
            let floor_hit = scene.floor_contact(
                path.muzzle, path.direction, query_speed, flight_limit,
            );
            if let Some(fuse_m) = expiry_only_fuse_m {
                if floor_hit.is_none_or(|(_, dist, _)| dist >= fuse_m) {
                    if let Some(line) = path.direction.normalized() {
                        let point = path.muzzle.along(line, fuse_m);
                        let seconds = active.ballistics.map_or(0., |b| f64::from(b.max_life_seconds));
                        path.detonations.push(crate::scene::DetonationTrace {
                            point, seconds, travel: fuse_m, body: None, expired: true,
                        });
                        path.stopped_at = Some(point);
                        let hits: Vec<_> = scene.radial_distances(point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                            (radial.falloff_at(distance) > 0.).then_some(crate::scene::Impact {
                                body, proxy: 0, part: 0, point, exit: point,
                                seconds, travel: fuse_m, material: 0., remaining: 0.,
                                radial: true, radial_distance: distance,
                            })
                        }).collect();
                        path.radial_impacts.extend_from_slice(&hits);
                        surface_blasts.extend(hits);
                    }
                }
            } else if let Some((point, travel, seconds)) = floor_hit.filter(|&(_, travel, _)| travel >= arming_m) {
                let seconds = arrival(travel, seconds);
                path.detonations.push(crate::scene::DetonationTrace {
                    point, seconds, travel, body: None, expired: false,
                });
                path.stopped_at = Some(point);
                let hits: Vec<_> = scene.radial_distances(point, radial.radius_m, &eligible).filter_map(|(body, distance)| {
                    (radial.falloff_at(distance) > 0.).then_some(crate::scene::Impact {
                        body, proxy: 0, part: 0, point, exit: point,
                        seconds, travel, material: 0., remaining: 0.,
                        radial: true, radial_distance: distance,
                    })
                }).collect();
                path.radial_impacts.extend_from_slice(&hits);
                surface_blasts.extend(hits);
            }
        }
        let each = l.rounds.per_round(l.n_pellets);
        let instance_each = if split_multishot { 1.0 } else { each };
        for (contact, hit) in path.impacts.iter().enumerate() {
            let count = if active.continuous || split_multishot || contact == 0 || rebound.is_some() {
                copies
            } else {
                each.floor() as u32 + u32::from(me.d.extra.chance(each.fract()))
            };
            // Direct and immediate radial instances retain per-instance ordering.
            for local in 0..count {
                let instance = first_instance + local;
                let follows = copy_offset + local > 0;
                events.push(PendingLanding {
                    instance,
                    follows,
                    contact,
                    beam: seeds.direct.get_mut(contact).and_then(Option::take),
                    redirected: contact >= reflected_from,
                    pierced: (active.infinite_body_punch_through || pierce > 0.) && Some(hit.point) != path.stopped_at,
                    round_multishot: instance_each,
                    ..PendingLanding::new(l.t + hit.seconds, *hit)
                });
                if let Some(rc) = active.ricochet.filter(|r| !r.reflects_from_surfaces && (!r.weakpoint_only || hit.part == 1)) {
                    for impact in redirects(&scene, *hit, rc, &eligible, &mut me.d.spine) {
                        path.redirects.push(impact);
                        events.push(PendingLanding {
                            instance,
                            follows,
                            redirected: true,
                            round_multishot: instance_each,
                            ..PendingLanding::new(l.t + hit.seconds, impact)
                        });
                    }
                }
                if let Some(rad) = impact_radial {
                    let radial_impacts = if settles_detonations {
                        contact_blasts[contact].as_slice()
                    } else if Some(contact) == blast_contact {
                        path.radial_impacts.as_slice()
                    } else {
                        &[]
                    };
                    for &impact in radial_impacts {
                        events.push(PendingLanding {
                            instance,
                            follows,
                            contact,
                            splash: impact.body != hit.body,
                            redirected: contact >= reflected_from,
                            radial_only: true,
                            round_multishot: instance_each,
                            ..PendingLanding::new(l.t + hit.seconds + rad.delay_seconds, impact)
                        });
                    }
                }
            }
        }
        if let Some(rad) = impact_radial {
            for &impact in &surface_blasts {
                for local in 0..copies {
                    let instance = first_instance + local;
                    let follows = copy_offset + local > 0;
                    events.push(PendingLanding {
                        instance,
                        follows,
                        splash: true,
                        radial_only: true,
                        round_multishot: instance_each,
                        ..PendingLanding::new(l.t + impact.seconds + rad.delay_seconds, impact)
                    });
                }
            }
        }
        if cluster_spawn.is_none() && active.cluster.is_some_and(|c| c.flight.is_some()) {
            cluster_spawn = path.impacts.first().map(|h|(h.point,path.direction,h.seconds))
                .or_else(||path.detonations.first().map(|d|(d.point,path.direction,d.seconds)));
        }
        if let (Some((origin, incoming, seconds)), Some(cluster)) = (cluster_spawn, active.cluster) {
            if let Some(model) = cluster.flight {
                let birth = l.t + seconds;
                let targets: Vec<_> = (0..eligible.len()).filter(|&body| eligible[body]
                    && scene.cluster_offset(body,birth).is_some_and(|delta| {
                        let point=scene.target_anchor(body,false).along(delta,1.0);
                        point.minus(origin).length()<=f64::from(model.seek) && scene.cluster_visible(origin,point)
                    })).collect();
                let directions = model.directions(incoming, cluster.count as usize, &mut me.d.blast_dir);
                for (index, direction) in directions.into_iter().enumerate() {
                    let target = targets.get(index % targets.len().max(1)).copied();
                    let end = scene.trace_cluster_child(model, crate::scene::ChildLaunch {
                        origin, direction, orientation:None, aim:target.map(|body| scene.target_anchor(body,false)),
                        actor:target, birth, life:model.lifetime(&mut me.d.blast_dir),
                    }, &eligible, rec.is_on());
                    let at = birth + end.seconds;
                    if let Some(mut hit) = end.hit {
                        hit.radial = true;
                        hit.seconds = end.seconds;
                        events.push(PendingLanding { instance: first_instance, follows: copy_offset > 0,
                            child: Some(ChildStage::Contact), radial_only: true,
                            ..PendingLanding::new(at, hit) });
                    }
                    let mut blast_hits = Vec::new();
                    for (body, distance) in scene.cluster_blast_recipients(end.point, cluster.blast.radius_m, at, &eligible) {
                        if cluster.blast.falloff_at(distance) <= 0.0 { continue; }
                        let impact = crate::scene::Impact { body, proxy: 0, part: 0, point: end.point,
                            exit: end.point, travel: 0., seconds: end.seconds, remaining: 0., material: 0.,
                            radial: true, radial_distance: distance };
                        events.push(PendingLanding { instance: first_instance, follows: copy_offset > 0,
                            child: Some(ChildStage::Explosion), radial_only: true, splash: end.hit.is_none_or(|h| h.body != body),
                            ..PendingLanding::new(at, impact) });
                        if rec.is_on() { blast_hits.push(impact); }
                    }
                    if rec.is_on() {
                        let mut child_path = scene.launch_flight(false, 0., 0., &eligible, None);
                        child_path.muzzle = origin;
                        child_path.trajectory = end.trajectory;
                        child_path.direction = direction;
                        child_path.steering_target = target;
                        child_path.entity = Some("cluster_child");
                        child_path.stopped_at = Some(end.point);
                        child_path.impacts.extend(end.hit.map(|mut h| { h.seconds = end.seconds; h }));
                        child_path.radial_impacts = blast_hits;
                        child_path.detonations.push(crate::scene::DetonationTrace {
                            point: end.point, seconds: end.seconds, travel: end.point.minus(origin).length(),
                            body: end.hit.map(|h| h.body), expired: end.expired,
                        });
                        rec.trace_spatial(birth, l.shot, round as u32, child_path);
                    }
                }
            }
        }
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
                        .floor_contact(path.muzzle, path.direction, active.projectile_speed_mps, active.range_m)
                        .map(|(pt, _, _)| pt)
                })
            });
        }
        if path.impacts.is_empty() && !indirect && surface_blasts.is_empty() {
            if let Some(terminal) = path.terminal {
                let impact = crate::scene::Impact {
                    body: 0, proxy: 0, part: 0, point: terminal.point, exit: terminal.point,
                    seconds: terminal.seconds, travel: 0., material: 0., remaining: 0., radial: false, radial_distance: 0.,
                };
                events.push(PendingLanding {
                    miss: true,
                    terminal_miss: Some(if terminal.reason == "life_expired" {
                        "rocket expired without impact"
                    } else { "rocket explosion reached no enemy" }),
                    ..PendingLanding::new(l.t + terminal.seconds, impact)
                });
            } else {
                rec.push(l.t, None, crate::record::Kind::Miss { reason: "3d trajectory reached no enemy" });
            }
        }
        rec.trace_spatial(l.t, l.shot, round as u32, path);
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
    enqueue_landings(&mut me.in_flight, events, l, &progress, burst_completed);
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn launch_forked_beam(
    l: &Landing,
    active: &FightParams,
    me: &mut Combatant,
    scene: &crate::scene::Scene,
    eligible: &[bool],
    head_attractors: &[bool],
    origins: &Option<Vec<Option<crate::scene::FireOrigin>>>,
    misses: Option<&[bool]>,
    head_weight: f64,
    all: f64,
    accuracy: crate::model::SpreadRuntime,
    events: &mut Vec<PendingLanding>,
    rec: &mut crate::record::Record,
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
    let mut paths = Vec::with_capacity(ray_count as usize);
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
        let trace_width = active_trace_width_m(active, l.beam_ramp);
        let mut path = scene.trace_for_form(
            Some(active.form.id()),
            head, dev, phi, active.projectile_speed_mps, active.homing, pierce,
            active.infinite_body_punch_through, active.projectile_reverse_query,
            trace_width, active.ballistics.and_then(|b| b.wave_resize), active.range_m, eligible, fire_origin,
        );
        let phys_origin = if scene.active_aim_regime(Some(active.form.id())) == 1 {
            path.basis_origin
        } else {
            path.muzzle
        };
        scene.apply_head_attractor(
            &mut path, phys_origin, active.projectile_speed_mps, trace_width,
            active.range_m, pierce, active.infinite_body_punch_through, head_attractors,
        );
        paths.push(path);
    }
    if let Some(mode) = accuracy.beam_mode {
        me.beam_spread_state.finish_tick(mode, dt);
    }
    let forked = beam::forked_seeds(scene, &mut paths, active, eligible, me.tendril.count, &mut me.beam_radius_cache);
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
        rec.trace_spatial(l.t, l.shot, ray as u32, path);
    }
}

#[wfsim_gas_macro::metered]
fn redirects(
    scene: &crate::scene::Scene, seed: crate::scene::Impact, rc: crate::model::Ricochet,
    eligible: &[bool], rng: &mut Rng,
) -> Vec<crate::scene::Impact> {
    let mut eligible = eligible.to_vec();
    let mut current = seed;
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
        let anchor = if rc.headshot_chance >= 1.0 || (rc.headshot_chance > 0.0 && rng.chance(rc.headshot_chance)) {
            scene.target_anchor(target, true)
        } else {
            scene.random_part_anchor(target, rng.next_f64())
        };
        let Some(direction) = anchor.minus(current.point).normalized() else { break };
        let reach = anchor.minus(current.point).length() + 1e-6;
        let Some(hit) = scene.contact_impact(current.point, direction, reach, 0., &eligible) else { break };
        path.push(hit);
        current = hit;
    }
    path
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn lock_shot(
    scene: &crate::scene::Scene, active: &FightParams, lock: crate::model::LockOn,
    eligible: &[bool], head: bool, now: f64, bodies: &[Body], me: &mut Combatant, path: &mut crate::scene::Flight,
) {
    let forward = path.aim_target.minus(path.camera).normalized()
        .or_else(|| path.aim_target.minus(path.muzzle).normalized())
        .unwrap_or(path.direction);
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
    use crate::fight::landing_queue::{tests::landing, LandingQueue};
    use crate::rules::geometry::Vec3;
    use crate::scene::Impact;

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
        let progress = Rc::new(Cell::new(Progress::default()));
        let mut queue = LandingQueue::new();
        queue.push_back(landing(-1.0, 7));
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
                    beam_merge: Some(1.0),
                    ..PendingLanding::new(0.0, impact(2))
                },
                PendingLanding::new(f64::NAN, impact(3)),
            ],
            &shot,
            &progress,
            Some(true),
        );
        assert_eq!(queue.candidates().count(), 5);
        let mut queued = queue.iter();
        assert_eq!(queued.next().unwrap().shot, Some(7));
        let batch: Vec<_> = queued.collect();
        for ((event, body), index) in batch.iter().zip([1, 0, 2, 3]).zip(0..4) {
            let spatial = event.spatial.as_ref().unwrap();
            assert_eq!(spatial.impact.body, body);
            assert_eq!(spatial.first, index == 0);
            assert_eq!(spatial.last, index == 3);
            assert_eq!(event.burst_starts, spatial.first);
            assert_eq!(event.burst_completed, Some(true));
            assert_eq!(event.shot, shot.shot);
            assert_eq!(event.n_pellets, 1);
            assert!(Rc::ptr_eq(&spatial.progress, &progress));
        }
        let radial = batch[0].spatial.as_ref().unwrap();
        assert!(batch[0].radial_only && radial.splash && radial.redirected && radial.follows);
        assert_eq!((radial.instance, radial.contact), (2, 4));
        assert_eq!(batch[0].rounds.per_round(1), 2.5);
        assert_eq!(batch[0].t.to_bits(), (-0.0f64).to_bits());
        assert_eq!(batch[1].beam_merge, 3.0);
        assert_eq!(batch[2].beam_merge, 1.0);
        assert!(batch[2].spatial.as_ref().unwrap().beam.as_ref().unwrap().multishot);
        assert!(batch[3].t.is_nan());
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
            &shot,
            &Rc::new(Cell::new(Progress::default())),
            Some(false),
        );
        let event = queue.remove(0).unwrap();
        let spatial = event.spatial.unwrap();
        assert!(spatial.miss && spatial.first && spatial.last);
        assert!(event.radial_only && event.burst_starts);
        assert_eq!(event.burst_completed, Some(false));
        assert_eq!(event.n_pellets, 0);
        assert_eq!(event.rounds.total(), 3);
        assert_eq!(event.rounds.per_round(3), 4.0);
    }
}
