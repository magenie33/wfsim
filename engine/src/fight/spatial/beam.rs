// SPDX-License-Identifier: AGPL-3.0-or-later
//! Open-arena geometry for continuous weapons. Damage settles through the
//! ordinary beam and chain paths after the complete set of seeds is known.
use super::*;
use crate::model::BeamGeometry;
use crate::rules::geometry::Vec3;
use crate::scene::{BeamContact, BeamContactKind, Flight, Impact, Scene};

mod chain_order;
mod radius;
pub(in crate::fight) use radius::RadiusCache;

#[derive(Debug, Clone)]
pub(in crate::fight) struct Seed {
    pub kind: Option<BeamContactKind>,
    pub multishot: bool,
    pub links: Vec<BeamContact>,
}

#[derive(Default)]
pub(super) struct Seeds {
    pub direct: Vec<Option<Seed>>,
    pub indirect: Vec<(Impact, Seed)>,
}

pub(super) struct ForkedDirect {
    pub impact: Impact,
    pub tags: u32,
    pub seed: Option<Seed>,
}

#[derive(Default)]
pub(super) struct ForkedSeeds {
    pub direct: Vec<ForkedDirect>,
    pub indirect: Vec<(Impact, Seed)>,
}

#[wfsim_gas_macro::metered]
fn radius_recipient(scene: &Scene, active: &FightParams, body: usize, endpoint: Vec3) -> Impact {
    let mut impact = scene.beam_recipient(body, endpoint);
    if active.bespoke.as_ref().is_some_and(|b| b.beam_radius_hits_nearest_part) {
        impact.part = scene.nearest_part_to(endpoint, body);
        impact.point = scene.body_part_origin(body, impact.part);
        impact.exit = impact.point;
        impact.travel = impact.point.minus(endpoint).length();
    }
    impact
}

#[wfsim_gas_macro::metered]
impl Seed {
    fn new(kind: Option<BeamContactKind>, multishot: bool) -> Self {
        Self { kind, multishot, links: Vec::new() }
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn seeds(
    scene: &Scene, path: &mut Flight, active: &FightParams, live_range: f64, eligible: &[bool], conductors: &[bool], tendrils: &mut Tendrils, bodies: &[Body],
    radius_cache: &mut RadiusCache,
) -> Seeds {
    let beam = active.beam.filter(|b| b.chain_hops > 0 || b.damage_radius_m > 0. || b.beams_count > 1);
    if beam.is_none() && tendrils.count == 0 {
        return Seeds::default();
    }
    let mut seeds = Seeds {
        direct: path.impacts.iter().map(|_| Some(Seed::new(None, true))).collect(),
        indirect: Vec::new(),
    };
    let mut taken = vec![false; eligible.len()];
    for hit in &path.impacts {
        taken[hit.body] = true;
    }
    let reticle = path.aim_target.minus(path.muzzle).normalized().unwrap_or(path.direction);
    let sight_line = path.aim_target.minus(path.camera).normalized().unwrap_or(reticle);
    if let Some(beam) = beam {
        if beam.damage_radius_m > 0. {
            let line = path.direction.normalized().unwrap_or(reticle);
            let endpoint = path
                .stopped_at
                .or_else(|| path.impacts.last().map(|hit| hit.point))
                .or_else(|| scene.floor_contact(path.muzzle, line, None, live_range).map(|(p, _, _)| p))
                .unwrap_or_else(|| path.muzzle.along(line, live_range));
            path.beam_endpoint = Some(endpoint);
            radius_cache.visit(
                scene, radius::Query { center: endpoint, radius: beam.damage_radius_m, node: None },
                eligible, &mut taken, None, |body| {
                    let impact = radius_recipient(scene, active, body, endpoint);
                    add_seed(&mut seeds, path, impact, endpoint,
                             BeamContactKind::Radius, beam.radius_takes_multishot);
                },
            );
        }
        let count = (beam.beams_count as usize).saturating_sub(path.impacts.len());
        if beam.beams_count > 1 && count > 0 {
            let muzzle = path.muzzle;
            let range = beam.beams_range_m + (live_range - beam.range_m);
            let candidates = scene.beam_acquire(muzzle, path.camera, sight_line, beam.beams_acquire_deg, range, eligible);
            let mut remaining = count;
            for impact in candidates {
                if remaining == 0 { break; }
                if taken[impact.body] { continue; }
                taken[impact.body] = true;
                add_seed(&mut seeds, path, impact, muzzle, BeamContactKind::Acquired, true);
                remaining -= 1;
            }
        }
        if beam.chain_hops > 0 {
            let mut seen = Vec::new();
            for (index, (hit, seed)) in path.impacts.iter().zip(&mut seeds.direct).enumerate() {
                if beam.chain_branching.last_only() && index + 1 != path.impacts.len() {
                    continue;
                }
                seed.as_mut().unwrap().links = links(scene, *hit, beam, eligible, conductors, &mut taken, &mut seen, radius_cache);
            }
            for (hit, seed) in &mut seeds.indirect {
                seed.links = links(scene, *hit, beam, eligible, conductors, &mut taken, &mut seen, radius_cache);
            }
        }
    }
    if tendrils.count > 0 && active.tendril_max > 0 {
        let muzzle = path.muzzle;
        let candidates = retain_locks(scene, muzzle, path.camera, sight_line, active, tendrils, bodies, eligible, &taken);
        let mut remaining = tendrils.count;
        for impact in candidates {
            if remaining == 0 {
                break;
            }
            if taken[impact.body] {
                continue;
            }
            taken[impact.body] = true;
            add_seed(&mut seeds, path, impact, muzzle, BeamContactKind::Tendril, true);
            remaining -= 1;
        }
    }
    for seed in seeds.direct.iter().filter_map(Option::as_ref).chain(seeds.indirect.iter().map(|(_, seed)| seed)) {
        path.beam_contacts.extend_from_slice(&seed.links);
    }
    seeds
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn forked_seeds(
    scene: &Scene, paths: &mut [Flight], active: &FightParams, live_range: f64, eligible: &[bool], conductors: &[bool], tendrils: &mut Tendrils, bodies: &[Body],
    radius_cache: &mut RadiusCache,
) -> ForkedSeeds {
    let mut out = ForkedSeeds::default();
    if paths.is_empty() {
        return out;
    }
    let beam = active.beam.filter(|b| b.chain_hops > 0 || b.damage_radius_m > 0. || b.beams_count > 1);
    let has_secondary = beam.is_some() || (tendrils.count > 0 && active.tendril_max > 0);
    let mut taken = vec![false; eligible.len()];
    let mut direct_slot = vec![None::<(usize, usize)>; eligible.len()];
    for (ray, path) in paths.iter().enumerate() {
        for hit in &path.impacts {
            if let Some((slot, last_ray)) = &mut direct_slot[hit.body] {
                let direct = &mut out.direct[*slot];
                if *last_ray != ray {
                    *last_ray = ray;
                    direct.tags += 1;
                }
                direct.impact = *hit;
            } else {
                taken[hit.body] = true;
                direct_slot[hit.body] = Some((out.direct.len(), ray));
                out.direct.push(ForkedDirect {
                    impact: *hit,
                    tags: 1,
                    seed: has_secondary.then(|| Seed::new(None, true)),
                });
            }
        }
    }
    if !has_secondary {
        return out;
    }
    let reticle = paths[0].aim_target.minus(paths[0].muzzle).normalized().unwrap_or(paths[0].direction);
    let sight_line = paths[0].aim_target.minus(paths[0].camera).normalized().unwrap_or(reticle);
    if let Some(beam) = beam {
        if beam.damage_radius_m > 0. {
            let mut seen_endpoints: Vec<Vec3> = Vec::new();
            for path in paths.iter_mut() {
                let line = path.direction.normalized().unwrap_or(reticle);
                let endpoint = path
                    .stopped_at
                    .or_else(|| path.impacts.last().map(|hit| hit.point))
                    .or_else(|| scene.floor_contact(path.muzzle, line, None, active.range_m).map(|(p, _, _)| p))
                    .unwrap_or_else(|| path.muzzle.along(line, active.range_m));
                path.beam_endpoint = Some(endpoint);
                // Deduplicate sphere queries within 1e-4 per axis.
                if seen_endpoints.iter().any(|prev| (0..3).all(|i| (prev.0[i] - endpoint.0[i]).abs() <= 1e-4)) {
                    continue;
                }
                seen_endpoints.push(endpoint);
                // Batch exclusion prevents overlapping spheres and direct hits from double-counting.
                radius_cache.visit(
                    scene, radius::Query { center: endpoint, radius: beam.damage_radius_m, node: None },
                    eligible, &mut taken, None, |body| {
                        let impact = radius_recipient(scene, active, body, endpoint);
                        path.beam_contacts.push(BeamContact {
                            kind: BeamContactKind::Radius, from: endpoint, impact, share: 1.,
                        });
                        out.indirect.push((impact, Seed::new(Some(BeamContactKind::Radius), beam.radius_takes_multishot)));
                    },
                );
            }
        }
        let count = (beam.beams_count as usize).saturating_sub(out.direct.len());
        if beam.beams_count > 1 && count > 0 {
            let muzzle = paths[0].muzzle;
            let range = beam.beams_range_m + (live_range - beam.range_m);
            let candidates = scene.beam_acquire(muzzle, paths[0].camera, sight_line, beam.beams_acquire_deg, range, eligible);
            let mut remaining = count;
            for impact in candidates {
                if remaining == 0 { break; }
                if taken[impact.body] { continue; }
                taken[impact.body] = true;
                paths[0].beam_contacts.push(BeamContact {
                    kind: BeamContactKind::Acquired, from: muzzle, impact, share: 1.,
                });
                out.indirect.push((impact, Seed::new(Some(BeamContactKind::Acquired), true)));
                remaining -= 1;
            }
        }
        if beam.chain_hops > 0 {
            let mut seen = Vec::new();
            let direct_len = out.direct.len();
            for (index, entry) in out.direct.iter_mut().enumerate() {
                if beam.chain_branching.last_only() && index + 1 != direct_len {
                    continue;
                }
                let chain = links(scene, entry.impact, beam, eligible, conductors, &mut taken, &mut seen, radius_cache);
                paths[0].beam_contacts.extend_from_slice(&chain);
                entry.seed.as_mut().unwrap().links = chain;
            }
            for (hit, seed) in &mut out.indirect {
                let chain = links(scene, *hit, beam, eligible, conductors, &mut taken, &mut seen, radius_cache);
                paths[0].beam_contacts.extend_from_slice(&chain);
                seed.links = chain;
            }
        }
    }
    if tendrils.count > 0 && active.tendril_max > 0 {
        let muzzle = paths[0].muzzle;
        let candidates = retain_locks(scene, muzzle, paths[0].camera, sight_line, active, tendrils, bodies, eligible, &taken);
        let mut remaining = tendrils.count;
        for impact in candidates {
            if remaining == 0 { break; }
            if taken[impact.body] { continue; }
            taken[impact.body] = true;
            paths[0].beam_contacts.push(BeamContact {
                kind: BeamContactKind::Tendril, from: muzzle, impact, share: 1.,
            });
            out.indirect.push((impact, Seed::new(Some(BeamContactKind::Tendril), true)));
            remaining -= 1;
        }
    }
    out
}

#[wfsim_gas_macro::metered]
fn add_seed(seeds: &mut Seeds, path: &mut Flight, impact: Impact,
            from: Vec3, kind: BeamContactKind, multishot: bool) {
    path.beam_contacts.push(BeamContact { kind, from, impact, share: 1. });
    seeds.indirect.push((impact, Seed::new(Some(kind), multishot)));
}

#[wfsim_gas_macro::metered]
fn next_link(
    scene: &Scene, current: usize, reach_sq: f64, eligible: &[bool], taken: &[bool],
    seen: &[bool], fanout: bool,
) -> Option<usize> {
    let root = scene.root(current);
    let mut best: Option<(bool, f64, usize)> = None;
    for (body, &present) in eligible.iter().enumerate() {
        if !present || seen[body] {
            continue;
        }
        let occupied = taken[body];
        if occupied && (fanout || matches!(best, Some((false, _, _)))) {
            continue;
        }
        let gap = scene.root(body).minus(root);
        let squared = gap.dot(gap);
        if squared <= reach_sq {
            // Body order already breaks distance ties within either priority.
            match best {
                Some((previous, distance, _))
                    if occupied == previous && !squared.total_cmp(&distance).is_lt() => {}
                _ => best = Some((occupied, squared, body)),
            }
        }
    }
    best.map(|(_, _, body)| body)
}

#[wfsim_gas_macro::metered]
fn fanout_targets(
    scene: &Scene, seed: usize, reach_sq: f64, eligible: &[bool], taken: &[bool],
    hops: usize, node_radius: bool,
) -> Vec<(f64, usize)> {
    let root = scene.root(seed);
    let mut candidates = Vec::new();
    for (body, &present) in eligible.iter().enumerate() {
        if present && body != seed && !taken[body] {
            let gap = scene.root(body).minus(root);
            let squared = gap.dot(gap);
            if squared <= reach_sq {
                candidates.push((squared, body));
            }
        }
    }
    // A node's splash can consume a later candidate before its turn.
    let compare = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    if !node_radius && hops < candidates.len() {
        candidates.select_nth_unstable_by(hops, compare);
        candidates.truncate(hops);
    }
    candidates.sort_unstable_by(compare);
    candidates
}

#[wfsim_gas_macro::metered]
#[allow(clippy::too_many_arguments)]
fn links(
    scene: &Scene, seed: Impact, beam: BeamGeometry, eligible: &[bool], conductors: &[bool], taken: &mut [bool],
    seen: &mut Vec<bool>, radius_cache: &mut RadiusCache,
) -> Vec<BeamContact> {
    seen.clear();
    seen.resize(eligible.len(), false);
    seen[seed.body] = true;
    let mut current = seed.body;
    let mut share = 1.;
    let mut path = Vec::new();
    let reach_sq = beam.chain_range_m * beam.chain_range_m;
    let node_radius = beam.chain_nodes_have_radius && beam.damage_radius_m > 0.;
    let mut fanout = (beam.chain_branching.fans_out() && beam.chain_hops > 1).then(|| {
        let hops = beam.chain_hops as usize;
        let targets = match radius_cache.chain_row(scene, seed.body, eligible.len(), reach_sq) {
            Some(row) => chain_order::fanout_targets(row, reach_sq, conductors, taken, hops, node_radius),
            None => fanout_targets(scene, seed.body, reach_sq, conductors, taken, hops, node_radius),
        };
        targets.into_iter()
    });
    for _ in 0..beam.chain_hops {
        let next = match &mut fanout {
            Some(targets) => targets.find(|&(_, body)| !taken[body]).map(|(_, body)| body),
            None => match radius_cache.chain_row(scene, current, eligible.len(), reach_sq) {
                Some(row) => chain_order::next_link(row, reach_sq, conductors, taken, seen, beam.chain_branching.fans_out()),
                None => next_link(scene, current, reach_sq, conductors, taken, seen, beam.chain_branching.fans_out()),
            },
        };
        let Some(body) = next else { break };
        taken[body] = true;
        seen[body] = true;
        share = if beam.chain_compounds { share * beam.chain_damage_per_hop } else { beam.chain_damage_per_hop };
        if !eligible[body] {
            current = body;
            continue;
        }
        let from = scene.beam_center(current);
        let impact = scene.beam_recipient(body, from);
        path.push(BeamContact { kind: BeamContactKind::Chain, from, impact, share });
        if node_radius {
            let node_center = scene.beam_center(body);
            radius_cache.visit(
                scene, radius::Query { center: node_center, radius: beam.damage_radius_m, node: Some(body) },
                eligible, taken, Some(seen), |other| {
                    let splash = scene.beam_recipient(other, node_center);
                    path.push(BeamContact { kind: BeamContactKind::Radius, from: node_center, impact: splash, share });
                },
            );
        }
        if !beam.chain_branching.fans_out() {
            current = body;
        }
    }
    path
}

#[cfg(test)]
#[path = "../tests/spatial_beam.rs"]
mod tests;

/// Hold existing links before acquiring new links. A respawn is a new actor.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(in crate::fight) fn retain_locks(
    scene: &Scene,
    muzzle: Vec3,
    camera: Vec3,
    line: Vec3,
    p: &FightParams,
    tendrils: &mut Tendrils,
    bodies: &[Body],
    eligible: &[bool],
    taken: &[bool],
) -> Vec<Impact> {
    let hold = p
        .bespoke
        .as_ref()
        .map_or(0., |b| b.tendril_hold_deg)
        .max(p.tendril_acquire_deg);
    let mut hits = scene.beam_acquire(muzzle, camera, line, hold, p.tendril_range_m, eligible);
    let retained = |i| tendrils.locks.contains(&(i, bodies[i].state.generation));
    let limit = libm::cos(p.tendril_acquire_deg.to_radians());
    hits.retain(|h| {
        !taken[h.body]
            && (retained(h.body)
                || scene
                    .beam_center(h.body)
                    .minus(camera)
                    .normalized()
                    .is_some_and(|v| v.dot(line) >= limit))
    });
    hits.sort_by_key(|h| !retained(h.body));
    hits.truncate(tendrils.count as usize);
    tendrils.locks = hits.iter().map(|h| (h.body, bodies[h.body].state.generation)).collect();
    hits
}
