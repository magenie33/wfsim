// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::model::{Placement, Scene3d};
use crate::rules::geometry::{Affine, Proxy, Shape};
use crate::scene::fixture;
use std::sync::Arc;

fn scene() -> Scene {
    let mut input: Scene3d = serde_json::from_value(fixture::scene(1, 3, false, false, false)).unwrap();
    input.placement = Placement::Supplied;
    for (body, (x, y)) in input.enemies.iter_mut().zip([
        (0., 0.), (-1., 0.), (1., 0.), (1.125, 0.), (2., 0.),
        (-2., 0.), (3., 0.), (0., 3.), (10., 0.),
    ]) {
        body.world = Affine::IDENTITY;
        body.world.0[3] = x;
        body.world.0[7] = y;
        body.world.0[11] = 5.;
        body.controller.scale = 1.;
        body.steering_center = Vec3([0., 1., 0.]);
        body.candidate_anchor = Vec3([0., 1.5, 0.]);
        body.proxies = [1.5, 1.].into_iter().enumerate().map(|(i, y)| {
            let mut world = Affine::IDENTITY;
            world.0[7] = y;
            Proxy {
                cache_index: i, bone_token: i as u32, part: u8::from(i == 0),
                world, shape: Shape::Sphere { radius: 0.125 }, ray_enabled: true,
            }
        }).collect();
    }
    Scene::new(input, 9).unwrap()
}

fn geometry() -> BeamGeometry {
    BeamGeometry {
        ramp: None, range_m: 30., damage_radius_m: 0.25, radius_takes_multishot: false,
        chain_hops: 3, chain_range_m: 2., chain_damage_per_hop: 0.75,
        chain_compounds: true, chain_branching: crate::rules::chain::Branching::Serial, chain_takes_multishot: false,
        chain_nodes_have_radius: false, beams_count: 1, beams_acquire_deg: 60., beams_range_m: 30.,
    }
}

fn rescan_links(
    scene: &Scene, seed: Impact, beam: BeamGeometry, eligible: &[bool],
) -> Vec<BeamContact> {
    let mut seen = vec![false; eligible.len()];
    seen[seed.body] = true;
    let mut current = seed.body;
    let mut share = 1.;
    let mut path = Vec::new();
    let reach_sq = beam.chain_range_m * beam.chain_range_m;
    for _ in 0..beam.chain_hops {
        let root = scene.root(current);
        let next = eligible.iter().enumerate().filter_map(|(i, &present)| {
            if !present || seen[i] {
                return None;
            }
            let gap = scene.root(i).minus(root);
            let squared = gap.dot(gap);
            (squared <= reach_sq).then_some((squared, i))
        }).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, body)) = next else { break };
        seen[body] = true;
        share = if beam.chain_compounds { share * beam.chain_damage_per_hop } else { beam.chain_damage_per_hop };
        let from = scene.beam_center(current);
        let impact = scene.beam_recipient(body, from);
        path.push(BeamContact { kind: BeamContactKind::Chain, from, impact, share });
        if beam.chain_nodes_have_radius && beam.damage_radius_m > 0. {
            let from = scene.beam_center(body);
            for (other, &present) in eligible.iter().enumerate() {
                if present && !seen[other]
                    && scene.distance_to_body(from, other) <= beam.damage_radius_m
                {
                    seen[other] = true;
                    let impact = scene.beam_recipient(other, from);
                    path.push(BeamContact { kind: BeamContactKind::Radius, from, impact, share });
                }
            }
        }
        if !beam.chain_branching.fans_out() {
            current = body;
        }
    }
    path
}

#[test]
fn chain_contacts_match_rescan_across_independent_seeds() {
    let scene = scene();
    let mut seen = Vec::new();
    for fanout in [false, true] {
        for node_radius in [false, true] {
            for hops in [1, 3, 8] {
                let mut cache = RadiusCache::default();
                let beam = BeamGeometry {
                    chain_branching: if fanout { crate::rules::chain::Branching::LastContact } else { crate::rules::chain::Branching::Serial }, chain_nodes_have_radius: node_radius,
                    chain_compounds: !fanout, chain_hops: hops, ..geometry()
                };
                let eligible = [true, true, true, true, true, true, false, true, true];
                for _ in 0..3 {
                    for body in [0, 2, 1, 0] {
                        let seed = scene.beam_recipient(body, scene.muzzle());
                        let expected = rescan_links(&scene, seed, beam, &eligible);
                        let actual = links(&scene, seed, beam, &eligible, &eligible, &mut seen, &mut cache);
                        assert_eq!(serde_json::to_vec(&actual).unwrap(), serde_json::to_vec(&expected).unwrap(),
                            "fanout={fanout}, node_radius={node_radius}, hops={hops}, seed={body}");
                    }
                }
            }
        }
    }
}

#[test]
fn fanout_refills_after_node_splash_and_uses_3d_range_and_body_order() {
    let scene = scene();
    let beam = BeamGeometry { chain_branching: crate::rules::chain::Branching::LastContact, chain_nodes_have_radius: true, ..geometry() };
    let seed = scene.beam_recipient(0, scene.muzzle());
    let contacts = links(&scene, seed, beam, &[true; 9], &[true; 9], &mut Vec::new(), &mut RadiusCache::default());
    let ordered: Vec<_> = contacts.iter().map(|c| (c.kind, c.impact.body, c.share)).collect();
    assert_eq!(ordered, [
        (BeamContactKind::Chain, 1, 0.75),
        (BeamContactKind::Chain, 2, 0.5625),
        (BeamContactKind::Radius, 3, 0.5625),
        (BeamContactKind::Chain, 4, 0.421875),
    ]);
    assert_eq!(contacts[2].from, scene.beam_center(2));
    assert_eq!(contacts[3].from, scene.beam_center(0));
}

#[test]
fn forked_beams_count_each_ray_once_and_keep_last_hit() {
    let scene = scene();
    let eligible = [true; 9];
    let mut first = scene.launch_flight(false, 0., 0., &eligible, None);
    let body = scene.beam_recipient(0, first.muzzle);
    let other = scene.beam_recipient(1, first.muzzle);
    let head = Impact { part: 1, proxy: 0, travel: 2., ..body };
    first.impacts = vec![body, Impact { travel: 1., ..head }, other];
    let mut empty = first.clone();
    empty.impacts.clear();
    let mut third = first.clone();
    third.impacts = vec![head, Impact { travel: 4., ..body }, other];
    let mut fourth = first.clone();
    fourth.impacts = vec![Impact { travel: 3., ..head }];
    let active = FightParams {
        beam: Some(BeamGeometry {
            chain_hops: 0, damage_radius_m: 0., beams_count: 2, ..geometry()
        }),
        ..FightParams::default()
    };

    // Ending on a head ray retains that final head hit.
    let mut paths = [first.clone(), empty.clone(), third.clone(), fourth.clone()];
    let out = forked_seeds(&scene, &mut paths, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut RadiusCache::default());
    let tags: Vec<_> = out.direct.iter().map(|d| (d.impact.body, d.tags, d.impact.part)).collect();
    assert_eq!(tags, [(0, 3, 1), (1, 2, 0)]);
    assert_eq!(out.direct[0].impact.travel, 3.);
    assert!(out.indirect.is_empty());

    // Ending on a body ray overwrites any earlier head hit (matching native beam_contact).
    let mut paths = [first, empty, fourth, third];
    let out = forked_seeds(&scene, &mut paths, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut RadiusCache::default());
    let tags: Vec<_> = out.direct.iter().map(|d| (d.impact.body, d.tags, d.impact.part)).collect();
    assert_eq!(tags, [(0, 3, 0), (1, 2, 0)]);
    assert_eq!(out.direct[0].impact.travel, 4.);
}

#[test]
fn radius_cache_uses_exact_center_and_radius_and_admits_repeated_queries() {
    let scene = scene();
    let center = Vec3([0.625, 1., 5.]);
    let boundary = scene.distance_to_body(center, 2);
    assert_eq!(boundary, 0.25);
    let query = radius::Query { center, radius: boundary, node: None };
    let near = radius::Query { center: Vec3([center.0[0].next_down(), 1., 5.]), ..query };
    let smaller = radius::Query { radius: boundary.next_down(), ..query };

    for node in [None, Some(2)] {
        let mut cache = RadiusCache::default();
        for (query, within) in [(query, true), (near, false), (smaller, false)] {
            let query = radius::Query { node, ..query };
            assert!(cache.members(&scene, query, 9).is_none());
            let members = cache.members(&scene, query, 9).unwrap();
            assert_eq!(members[0] & (1 << 2) != 0, within);
        }
    }

    // All queries here use the same node slot. A one-off radius leaves its row hot.
    let mut cache = RadiusCache::default();
    let query = radius::Query { node: Some(2), ..query };
    assert!(cache.members(&scene, query, 9).is_none());
    assert!(cache.members(&scene, query, 9).is_some());
    for step in 1..128 {
        let unique = radius::Query { radius: boundary + f64::from(step), ..query };
        assert!(cache.members(&scene, unique, 9).is_none());
        assert!(cache.members(&scene, query, 9).is_some());
    }
    assert!(RadiusCache::default().members(&scene, query, 9).is_none());
}

#[test]
fn endpoint_radius_rows_span_body_words_and_apply_live_masks_in_order() {
    let input = serde_json::from_value(fixture::scene(1, 9, false, false, false)).unwrap();
    let scene = Scene::new(input, 81).unwrap();
    let center = scene.beam_center(0);
    let query = radius::Query { center, radius: 100., node: None };
    let mut cache = RadiusCache::default();
    assert!(cache.members(&scene, query, 81).is_none());
    let members = cache.members(&scene, query, 81).unwrap();
    assert_ne!(members[1] & 1, 0);
    let mut eligible = [true; 81];
    eligible[63] = false;
    let mut taken = [false; 81];
    taken[64] = true;
    let mut seen = [false; 81];
    seen[65] = true;
    let mut hits = Vec::new();
    cache.visit(&scene, query, &eligible, &mut taken, Some(&mut seen), |body| hits.push(body));
    assert_eq!(hits, (0..81).filter(|body| ![63, 64, 65].contains(body)).collect::<Vec<_>>());
    assert!(taken[66] && seen[66]);
    assert!(!taken[65] && !seen[64]);
}

#[test]
fn seeds_and_forked_seeds_share_endpoint_geometry_but_apply_current_exclusions() {
    let scene = scene();
    let active = FightParams {
        beam: Some(BeamGeometry { chain_hops: 0, ..geometry() }),
        ..FightParams::default()
    };
    let all = [true; 9];
    let endpoint = scene.beam_center(2);
    let fresh = || {
        let mut path = scene.launch_flight(false, 0., 0., &all, None);
        path.stopped_at = Some(endpoint);
        path
    };
    let mut cache = RadiusCache::default();
    let mut eligible = all;
    eligible[3] = false;
    for _ in 0..2 {
        let mut path = fresh();
        let result = seeds(&scene, &mut path, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut cache);
        assert_eq!(result.indirect.iter().map(|(hit, _)| hit.body).collect::<Vec<_>>(), [2]);
    }
    let mut first = fresh();
    first.impacts.push(scene.beam_recipient(2, first.muzzle));
    let mut paths = [first, fresh()];
    let result = forked_seeds(&scene, &mut paths, &active, active.range_m, &all, &all, &mut Default::default(), &[], &mut cache);
    assert_eq!(result.direct[0].impact.body, 2);
    assert_eq!(result.indirect.iter().map(|(hit, _)| hit.body).collect::<Vec<_>>(), [3]);
    assert_eq!(paths[0].beam_contacts[0].from, endpoint);
    assert!(paths[1].beam_contacts.is_empty());
}

#[test]
fn beam_caches_release_the_scene_and_miss_after_rewrapping_it() {
    use super::super::{fork_contacts, straight_flights};
    use crate::model::{BeamSpreadMode, Spread, SpreadRuntime, SpreadScaling};

    let scene = Arc::new(scene());
    let live = [true; 9];
    let active = FightParams {
        spread_scaling: Some(SpreadScaling {
            base: Spread { min_deg: 0., max_deg: 0., sampling: None },
            accuracy_bonus: 0., added_spread: 0.,
            runtime: SpreadRuntime {
                beam_mode: Some(BeamSpreadMode::ChildQuat {
                    horizontal_ratio: 0.5, quats: &[[0., 0., 0., 1.]; 4],
                }),
                ..Default::default()
            },
        }),
        ..FightParams::default()
    };
    let mut flights = None;
    let ray = straight_flights::Key::new(&scene, false, &live, false, None, 0., 20., 0., true).unwrap();
    let path = scene.launch_flight(false, 0., 0., &live, None);
    StraightFlights::store(&mut flights, &active, &scene, ray, &path);
    assert!(StraightFlights::get(&flights, &active, &scene, ray).is_some());

    let mut forks = None;
    let fork = fork_contacts::Key::for_tick(
        Some(0.), &active, 0, false, &live, false, None, false, 6, 0.6, 0.,
    ).unwrap();
    ForkContacts::store(&mut forks, &active, &scene, fork, &[]);
    assert!(ForkContacts::get(&forks, &active, &scene, fork).is_some());

    let mut cache = RadiusCache::default();
    cache.bind_scene(&scene);
    let query = radius::Query { center: scene.beam_center(0), radius: 1., node: None };
    assert!(cache.members(&scene, query, 9).is_none());
    assert!(cache.members(&scene, query, 9).is_some());

    // Recycle the same value. A replacement allocation must not inherit any row.
    let Ok(owned) = Arc::try_unwrap(scene) else { panic!("a beam cache kept the scene alive") };
    let next = Arc::new(owned);
    assert!(StraightFlights::get(&flights, &active, &next, ray).is_none());
    assert!(ForkContacts::get(&forks, &active, &next, fork).is_none());
    cache.bind_scene(&next);
    assert!(cache.members(&next, query, 9).is_none());
    assert!(cache.members(&next, query, 9).is_some());
}

#[test]
fn switching_scene_arcs_discards_radius_rows_for_the_old_proxies() {
    let first = Arc::new(scene());
    let mut input = first.input().clone();
    input.enemies[2].proxies[1].shape = Shape::Sphere { radius: 0.0625 };
    let second = Arc::new(Scene::new(input, 9).unwrap());
    let center = first.beam_center(0);
    assert_eq!(second.beam_center(0), center);
    assert_eq!(first.root(2), second.root(2));
    let radius = first.distance_to_body(center, 2);
    assert_eq!(radius, 0.875);
    assert!(second.distance_to_body(center, 2) > radius);
    let endpoint = radius::Query { center, radius, node: None };
    let node = radius::Query { node: Some(0), ..endpoint };
    let active = FightParams {
        beam: Some(BeamGeometry { damage_radius_m: radius, chain_hops: 0, ..geometry() }),
        ..FightParams::default()
    };
    let eligible = [true; 9];
    let flight = |scene: &Scene| {
        let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
        path.stopped_at = Some(center);
        path.impacts.push(scene.beam_recipient(0, path.muzzle));
        path
    };
    let mut cache = RadiusCache::default();
    cache.bind_scene(&first);
    for query in [endpoint, node] {
        assert!(cache.members(&first, query, 9).is_none());
        assert_ne!(cache.members(&first, query, 9).unwrap()[0] & (1 << 2), 0);
    }
    cache.bind_scene(&Arc::clone(&first));
    assert!(cache.members(&first, endpoint, 9).is_some());
    let mut path = flight(&first);
    let warm = seeds(&first, &mut path, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut cache);
    assert_eq!(warm.indirect.iter().map(|(hit, _)| hit.body).collect::<Vec<_>>(), [1, 2]);

    cache.bind_scene(&second);
    assert!(cache.members(&second, node, 9).is_none());
    assert_eq!(cache.members(&second, node, 9).unwrap()[0] & (1 << 2), 0);
    for _ in 0..3 {
        let mut paths = [flight(&second)];
        let result = forked_seeds(&second, &mut paths, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut cache);
        assert_eq!(result.indirect.iter().map(|(hit, _)| hit.body).collect::<Vec<_>>(), [1]);
    }
    assert_eq!(cache.members(&second, endpoint, 9).unwrap()[0] & (1 << 2), 0);

    cache.bind_scene(&first);
    let mut path = flight(&first);
    let restored = seeds(&first, &mut path, &active, active.range_m, &eligible, &eligible, &mut Default::default(), &[], &mut cache);
    assert_eq!(restored.indirect.iter().map(|(hit, _)| hit.body).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn a_corpse_uses_a_chain_hop_without_receiving_damage() {
    let scene = scene();
    let beam = BeamGeometry { chain_range_m: 1.05, chain_hops: 2, ..geometry() };
    let mut live = [false; 9];
    live[0] = true;
    live[4] = true;
    let mut routing = live;
    routing[2] = true;
    let chain = |mask: &[bool]| {
        links(&scene, scene.beam_recipient(0, scene.muzzle()), beam, &live, mask,
            &mut Vec::new(), &mut RadiusCache::default())
    };
    assert!(chain(&live).is_empty());
    let hits = chain(&routing);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].impact.body, 4);
    assert_eq!(hits[0].share, 0.75 * 0.75);
}

#[test]
fn multi_seed_chain_trees_are_independent_across_primary_and_other_chains() {
    let scene = scene();
    let eligible = [true; 9];
    let active = FightParams {
        beam: Some(BeamGeometry {
            chain_hops: 5,
            chain_range_m: 3.0,
            damage_radius_m: 0.,
            beams_count: 1,
            ..geometry()
        }),
        ..FightParams::default()
    };
    let mut ray_a = scene.launch_flight(false, 0., 0., &eligible, None);
    ray_a.impacts = vec![scene.beam_recipient(0, ray_a.muzzle)];
    let mut ray_b = scene.launch_flight(false, 0., 0., &eligible, None);
    ray_b.impacts = vec![scene.beam_recipient(2, ray_b.muzzle)];
    let mut paths = [ray_a, ray_b];
    let out = forked_seeds(
        &scene,
        &mut paths,
        &active,
        active.range_m,
        &eligible,
        &eligible,
        &mut Default::default(),
        &[],
        &mut RadiusCache::default(),
    );
    assert_eq!(out.direct.len(), 2);
    let tree_a: Vec<usize> = out.direct[0].seed.as_ref().unwrap().links.iter().map(|c| c.impact.body).collect();
    let tree_b: Vec<usize> = out.direct[1].seed.as_ref().unwrap().links.iter().map(|c| c.impact.body).collect();
    // Both seeds chain independently: tree A can visit primary seed 2, and tree B can visit
    // nodes already chained by tree A (including primary seed 0).
    assert_eq!(tree_a.len(), 5);
    assert_eq!(tree_b.len(), 5);
    assert!(tree_a.contains(&2), "tree_a={tree_a:?}");
    assert!(tree_b.contains(&0), "tree_b={tree_b:?}");
    assert!(tree_a.iter().any(|b| tree_b.contains(b)), "tree_a={tree_a:?} tree_b={tree_b:?}");
}
