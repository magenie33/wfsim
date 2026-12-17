// SPDX-License-Identifier: AGPL-3.0-or-later
use super::super::{fanout_targets, links, next_link, BeamGeometry, RadiusCache};
use super::*;
use crate::model::{Placement, Scene3d};
use crate::rules::geometry::{Affine, Proxy, Shape, Vec3};
use crate::scene::fixture;
use std::sync::Arc;

fn chain_scene() -> Arc<Scene> {
    let mut input: Scene3d =
        serde_json::from_value(fixture::scene(1, 3, false, false, false)).unwrap();
    input.placement = Placement::Supplied;
    for (body, [x, y, z]) in input.enemies.iter_mut().zip([
        [0., 0., 0.],
        [-1., 0., 0.],
        [1., 0., 0.],
        [1.125, 0., 0.],
        [0., 2., 0.],
        [0., -2., 0.],
        [0., 0., 2.],
        [0., 3., 0.],
        [10., 0., 0.],
    ]) {
        body.world = Affine::IDENTITY;
        body.world.0[3] = x;
        body.world.0[7] = y;
        body.world.0[11] = z + 5.;
        body.controller.scale = 1.;
        body.steering_center = Vec3([0., 1., 0.]);
        body.candidate_anchor = Vec3([0., 1.5, 0.]);
        body.proxies = [1.5, 1.]
            .into_iter()
            .enumerate()
            .map(|(i, y)| {
                let mut world = Affine::IDENTITY;
                world.0[7] = y;
                Proxy {
                    cache_index: i,
                    bone_token: i as u32,
                    part: u8::from(i == 0),
                    world,
                    shape: Shape::Sphere { radius: 0.125 },
                    ray_enabled: true,
                }
            })
            .collect();
    }
    Arc::new(Scene::new(input, 9).unwrap())
}

#[test]
fn ordered_rows_match_scan_priority_and_fanout_prefix() {
    let scene = chain_scene();
    let mut cache = RadiusCache::default();
    cache.bind_scene(&scene);

    for origin in 0..9 {
        assert!(cache.chain_row(&scene, origin, 9, 4.).is_none());
        let row = cache.chain_row(&scene, origin, 9, 4.).unwrap();
        for reach_sq in [0., 1.0_f64.next_down(), 1., 4.0_f64.next_down(), 4., 100.] {
            for mask in 0_u16..512 {
                let set = |mask: u16, body| mask & (1_u16 << body) != 0;
                let eligible = std::array::from_fn::<_, 9, _>(|body| set(mask, body));
                let taken = std::array::from_fn::<_, 9, _>(|body| set(mask.rotate_left(3), body));
                let seen = std::array::from_fn::<_, 9, _>(|body| {
                    body == origin || set(mask.rotate_right(4), body)
                });
                for fanout in [false, true] {
                    assert_eq!(
                        super::next_link(row, reach_sq, &eligible, &taken, &seen, fanout),
                        next_link(&scene, origin, reach_sq, &eligible, &taken, &seen, fanout)
                    );
                    assert_eq!(
                        super::fanout_targets(row, reach_sq, &eligible, &taken, 2, fanout),
                        fanout_targets(&scene, origin, reach_sq, &eligible, &taken, 2, fanout)
                    );
                }
            }
        }
    }

    assert!(cache.chain_row(&scene, 0, 9, f64::NAN).is_none());
    assert!(cache.chain_row(&scene, 0, 9, f64::INFINITY).is_none());
    assert!(cache.chain_row(&scene, 0, 8, 4.).is_none());
    let different = chain_scene();
    assert!(cache.chain_row(&different, 0, 9, 4.).is_none());
    cache.bind_scene(&different);
    assert!(cache.chain_row(&different, 0, 9, 4.).is_none());
    let reference = Arc::new((*scene).clone().with_reference_fallback());
    cache.bind_scene(&reference);
    for _ in 0..2 {
        assert!(cache.chain_row(&reference, 0, 9, 4.).is_none());
    }
    let large = Arc::new(
        Scene::new(
            serde_json::from_value(fixture::scene(1, 9, false, false, false)).unwrap(),
            81,
        )
        .unwrap(),
    );
    cache.bind_scene(&large);
    assert!(cache.chain_row(&large, 0, 81, 4.).is_none());
}

#[test]
fn warm_links_match_original_contacts_across_seeds_and_radius_consumption() {
    let scene = chain_scene();
    let mut cache = RadiusCache::default();
    cache.bind_scene(&scene);
    for origin in 0..9 {
        assert!(cache.chain_row(&scene, origin, 9, 4.).is_none());
        assert!(cache.chain_row(&scene, origin, 9, 4.).is_some());
    }
    for (fanout, hops, node_radius, compounds) in [
        (false, 5, false, true),
        (false, 2, false, false),
        (true, 1, false, false),
        (true, 3, false, true),
        (true, 3, true, true),
        (false, 3, true, true),
    ] {
        let beam = BeamGeometry {
            ramp: None,
            range_m: 37.,
            damage_radius_m: if node_radius { 0.25 } else { 0. },
            radius_takes_multishot: false,
            chain_hops: hops,
            chain_range_m: 2.,
            chain_damage_per_hop: 0.75,
            chain_compounds: compounds,
            chain_branching: if fanout { crate::rules::chain::Branching::LastContact } else { crate::rules::chain::Branching::Serial },
            chain_takes_multishot: false,
            chain_nodes_have_radius: node_radius,
            beams_count: 1,
            beams_acquire_deg: 0.,
            beams_range_m: 0.,
        };
        let eligible = [true, true, true, true, true, true, false, true, true];
        let mut taken = [true, false, true, false, false, false, false, false, false];
        let mut expected_taken = taken;
        for origin in [0, 2, 1, 0] {
            let seed = scene.beam_recipient(origin, scene.muzzle());
            let actual = links(
                &scene,
                seed,
                beam,
                &eligible,
                &eligible,
                &mut taken,
                &mut Vec::new(),
                &mut cache,
            );
            let expected = links(
                &scene,
                seed,
                beam,
                &eligible,
                &eligible,
                &mut expected_taken,
                &mut Vec::new(),
                &mut RadiusCache::default(),
            );
            assert_eq!(
                serde_json::to_vec(&actual).unwrap(),
                serde_json::to_vec(&expected).unwrap(),
                "fanout={fanout}, hops={hops}, node_radius={node_radius}, origin={origin}"
            );
            assert_eq!(taken, expected_taken);
        }
    }
}
