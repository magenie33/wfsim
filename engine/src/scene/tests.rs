// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

fn scene(enemy: usize, rows: usize, contact: bool) -> Scene {
    Scene::new(
        serde_json::from_value(fixture::scene(enemy, rows, contact, false, false)).unwrap(),
        rows * rows,
    )
    .unwrap()
}

#[test]
fn cluster_parent_floor_contact_matches_the_native_sixty_hz_trace() {
    let mut input = scene(1, 1, false).input;
    input.frame_seconds = 1.0 / 60.0;
    let scene = Scene::new(input, 1).unwrap();
    let mut path = scene.launch_flight(false, 0.0, 0.0, &[false], None);
    let floor = scene.input.player.world.0[7];
    path.muzzle = Vec3([1.0, floor + 1.0, 5.0]);
    path.direction = Vec3([0.0, -1.0, 0.0]);
    let base = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[]);
    scene.trace_gravity_contact(&mut path, *base.ballistics.unwrap(), 25.0,
        base.projectile_width_m * 0.5, &[false], true);
    assert!(path.impacts.is_empty());
    let [det] = path.detonations.as_slice() else { panic!("expected one floor explosion") };
    assert!((det.seconds - 0.03179229).abs() < 1e-6);
    assert!((det.point.0[1] - floor - 0.2).abs() < 1e-6);
}

#[test]
fn prepared_neighbours_follow_pose_and_keep_distance_order() {
    for rows in [1, 3, 9] {
        let s = scene(1, rows, false);
        let reference = s.compute_3d_neighbours();
        let actual = s.build_3d_neighbours();
        assert_eq!(s.radial_neighbours.is_some(), rows == 3);
        for i in 0..s.body_count() {
            assert_eq!(actual.list_from(i), reference.list_from(i));
        }
    }
}

#[test]
fn blast_broad_phase_keeps_every_exact_distance_inside_the_radius() {
    let mut input = scene(1, 3, false).input;
    // Exercise accepted near-rigid transforms and the uncertified scale fallback.
    input.placement = Placement::Supplied;
    for (i, b) in input.enemies.iter_mut().enumerate() {
        let scale = if i == 0 { 0.125 } else { 1.0 };
        b.controller.scale = scale as f32;
        b.world = Affine([scale, scale*0.00006, 0., i as f64*3., 0., scale, 0., 0., 0., 0., scale, 4.]);
        if i == 2 { b.world.0[3] = 1e8; }
    }
    let s = Scene::new(input, 9).unwrap();
    assert!(s.bodies[0].radial_bounds.is_none() && s.bodies[2].radial_bounds.is_none());
    assert!(s.bodies[1].radial_bounds.is_some());
    let eligible = [true, true, true, false, true, true, false, true, true];
    let mut rng = 0x9122u64;
    let mut random = || { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; (rng % 10000) as f64 / 400.0 - 5.0 };
    for n in 0..500 {
        let pt = match n {
            0 => Vec3([f64::NAN, 0., 4.]),
            1 => Vec3([1e8, 0., 4.]),
            2 => Vec3([f64::MAX, 0., 4.]),
            _ => Vec3([random(), random(), random()]),
        };
        let distances: Vec<_> = s.bodies.iter().enumerate().filter(|(i, _)| eligible[*i]).map(|(i, body)| {
            let d = body.proxies.iter().filter(|p| p.proxy.ray_enabled)
                .map(|p| p.collider.distance(pt)).fold(f64::INFINITY, f64::min);
            (i, d)
        }).collect();
        let d = distances[n % distances.len()].1;
        for radius in [0., 2.5, d.next_down(), d, d.next_up(), 1e10] {
            let expected: Vec<_> = distances.iter().filter(|(_, v)| *v < radius).map(|(i, v)| (*i, v.to_bits())).collect();
            let actual: Vec<_> = s.radial_distances(pt, radius, &eligible).filter(|(_, v)| *v < radius)
                .map(|(i, v)| (i, v.to_bits())).collect();
            assert_eq!(actual, expected, "{pt:?} with radius {radius}");
        }
    }
}

#[test]
fn indirect_beam_attachment_uses_pose_order_and_current_origin() {
    let mut input = scene(1, 1, false).input;
    let original = input.enemies[0].proxies[0].clone();
    input.head_proxy = 0;
    input.body_proxy = 1;
    for eligible in [true, false] {
        input.enemies[0].proxies = (0..4).map(|slot| {
            let mut p = original.clone();
            p.cache_index = slot;
            p.part = u8::from(slot == 1);
            p.ray_enabled = slot == 1 || (eligible && slot >= 2);
            p
        }).collect();
        let prepared = Scene::new(input.clone(), 1).unwrap();
        let expected = if eligible { prepared.bodies[0].proxies[2].center } else { prepared.beam_center(0) };
        for from in [expected, Vec3([1., -3., 7.])] {
            let impact = prepared.beam_recipient(0, from);
            assert_eq!(impact.proxy, if eligible { 2 } else { 0 });
            assert_eq!(impact.point, expected);
            let delta = expected.minus(from);
            assert_eq!(impact.travel.to_bits(), libm::sqrt(delta.dot(delta)).to_bits());
        }
    }
}

#[test]
fn explosive_reflections_stop_on_the_fourth_contact_or_expiry() {
    let mut input = scene(1, 1, false).input;
    input.placement = Placement::Supplied;
    input.enemies.push(input.enemies[0].clone());
    for (body, z) in input.enemies.iter_mut().zip([2., -2.]) {
        body.world = Affine::IDENTITY;
        body.world.0[11] = z;
        body.controller.scale = 1.;
        body.proxies.truncate(2);
        for (i, proxy) in body.proxies.iter_mut().enumerate() {
            proxy.cache_index = i;
            proxy.world = Affine::IDENTITY;
            proxy.world.0[7] = 1.5;
            proxy.shape = Shape::Sphere { radius: 0.3 };
        }
    }
    input.head_proxy = 0;
    input.body_proxy = 1;
    let scene = Scene::new(input, 2).unwrap();
    let model = crate::model::ReboundBlast {
        reflections: 3, lifetime_seconds: 2.4, restitution: 0.5, start_life_on_impact: true,
    };
    let mut flight = scene.launch_flight(false, 0., 0., &[true; 2], None);
    flight.direction = Vec3([0., 0., 1.]);
    let first = scene.trace_rebound_blast(&mut flight, model, 120., 0., &[true; 2]);
    assert_eq!(first, 1);
    assert_eq!(flight.bends.len(), 3);
    assert_eq!(flight.impacts.iter().map(|h| h.body).collect::<Vec<_>>(), [0, 1, 0, 1]);
    assert_eq!(flight.detonations.len(), 4);
    assert!(flight.detonations.iter().all(|d| !d.expired));
    for (hits, speed) in flight.detonations.windows(2).zip([60., 30., 15.]) {
        assert!(((hits[1].travel - hits[0].travel) / (hits[1].seconds - hits[0].seconds) - speed).abs() < 1e-8);
    }
    let mut open = scene.launch_flight(false, 0., 0., &[false; 2], None);
    open.direction = Vec3([0., 0., 1.]);
    scene.trace_rebound_blast(&mut open, model, 120., 0., &[false; 2]);
    assert!(open.impacts.is_empty());
    let [expiry] = open.detonations.as_slice() else { panic!("one expiry") };
    assert!(expiry.expired);
    assert_eq!((expiry.seconds, expiry.travel), (2.4, 288.));

    // Lifetime countdown starts only on the first eligible contact.
    let model = crate::model::ReboundBlast { lifetime_seconds: 0.1, ..model };
    let mut timed = scene.launch_flight(false, 0., 0., &[true; 2], None);
    timed.direction = Vec3([0., 0., 1.]);
    scene.trace_rebound_blast(&mut timed, model, 120., 0., &[true; 2]);
    let [first, second, expiry] = timed.detonations.as_slice() else { panic!("two impacts and expiry") };
    assert!(!first.expired && !second.expired && expiry.expired);
    assert_eq!(expiry.seconds, first.seconds + model.lifetime_seconds);
}

#[test]
fn demolisher_supplied_pose_respects_head_and_disabled_proxies() {
    let defaults: serde_json::Value = serde_json::from_str(include_str!(
        "../../../data/geometry/source-default.yaml"
    ))
    .unwrap();
    let demolisher = &defaults["enemies"]["demolisher_devourer"];
    let mut input = scene(1, 1, false).input;
    input.placement = Placement::Supplied;
    input.head_proxy = demolisher["head_proxy"].as_u64().unwrap() as usize;
    input.body_proxy = demolisher["body_proxy"].as_u64().unwrap() as usize;
    input.enemies[0] = serde_json::from_value(demolisher["model"].clone()).unwrap();
    input.enemies[0].world = Affine([1.2, 0., 0., 0., 0., 1.2, 0., 0., 0., 0., 1.2, 5.]);
    let prepared = Scene::new(input, 1).unwrap();
    let head = prepared.bodies[0].proxies[prepared.input.head_proxy].center;
    let ray = Ray::plain(
        Vec3([head.0[0], head.0[1], head.0[2] + 3.]),
        Vec3([0., 0., -1.]),
        15.,
        0.,
    );
    let hit = Scene::intersect_body(&prepared.bodies[0], 0, ray).unwrap();
    assert_eq!(hit.part, 1);
}

#[test]
fn player_and_enemy_models_define_contact_and_mounts() {
    assert_eq!(
        fixture::formation(&fixture::scene(0, 5, true, false, false))
            .as_array()
            .unwrap()
            .len(),
        24
    );
    let s = scene(0, 5, true);
    for (index, expected) in [(0, 3), (1, 1)] {
        let supplied = scene(index, 1, false);
        assert_eq!(
            supplied.input.enemies[0]
                .proxies
                .iter()
                .filter(|p| matches!(p.shape, crate::rules::geometry::Shape::Sphere { .. }))
                .count(),
            expected
        );
    }
    assert!((s.root(0).0[2] - 0.87).abs() < 1e-6);
    let h = scene(1, 5, true);
    assert!((h.root(0).0[2] - 0.7825).abs() < 1e-6);
    assert_eq!(s.muzzle, Vec3([0., 1.5, 0.3]));
    let mut input = s.input.clone();
    input.player.bones[48].0[7] += 0.6;
    let taller = Scene::new(input, 25).unwrap();
    assert!((taller.muzzle.0[1] - s.muzzle.0[1] - 0.6).abs() < 1e-12);
    let mut input = s.input.clone();
    input.player.controller.height = 0.1;
    input.player.controller.radius = 0.01;
    assert!(Scene::new(input, 25)
        .unwrap_err()
        .contains("inner segments"));
}

#[test]
fn offset_muzzle_reaches_the_reticle_point_and_can_be_blocked() {
    let mut input = scene(1, 1, false).input;
    input.player.bones[48].0[3] = 0.6;
    input.placement = Placement::Supplied;
    let aimed = |scene: &Scene, eligible: &[bool]| {
        scene.trace(true, 0., 0., Some(100.), None, 0., false, false, 0., 100., eligible, None)
    };
    let s = Scene::new(input.clone(), 1).unwrap();
    let path = aimed(&s, &[true]);
    assert_eq!(path.impacts.len(), 1);
    assert_eq!(path.impacts[0].part, 1);
    assert_eq!(path.muzzle.0[0], 0.6);
    let to_target = path.aim_target.minus(path.muzzle);
    assert!((1. - to_target.normalized().unwrap().dot(path.direction.normalized().unwrap())).abs() < 1e-12);
    let wide = s.trace(true, 12., 0., Some(100.), None, 0., false, false, 0., 100., &[true], None);
    assert!(wide.impacts.iter().all(|hit| hit.part != 1));

    let mut intervening = input.enemies[0].clone();
    let point = path.muzzle.along(to_target, 0.5);
    intervening.world = Affine::IDENTITY;
    for i in 0..3 {
        intervening.world.0[i * 4 + 3] = point.0[i];
    }
    intervening.controller.scale = 1.;
    intervening.radial_proxy = None;
    intervening.proxies = vec![Proxy {
        cache_index: 0, bone_token: 0, part: 0,
        shape: Shape::Sphere { radius: 0.1 },
        world: Affine::IDENTITY, ray_enabled: true,
    }];
    input.enemies.push(intervening);
    let s = Scene::new(input, 2).unwrap();
    let blocked = aimed(&s, &[true; 2]);
    assert_eq!(blocked.aim_target, path.aim_target);
    assert_eq!((blocked.impacts[0].body, blocked.impacts[0].part), (1, 0));
}

#[test]
fn bounds_preserve_ordered_contacts_across_a_grid() {
    let signature = |hits: Vec<BodyHit>| {
        hits.into_iter().map(|hit| {
            (hit.body, hit.proxy, hit.part, hit.enter.to_bits(), hit.exit.to_bits())
        }).collect::<Vec<_>>()
    };
    for enemy in 0..2 {
        let scene = scene(enemy, 5, false);
        assert!(!scene.bounds.is_empty());
        for x in -8..=8 {
            for y in 0..=4 {
                for (maximum, width) in [(0.4, 0.), (4., 0.), (20., 0.1), (20., -0.05)] {
                    let origin = Vec3([f64::from(x), f64::from(y) * 0.5, 4.]);
                    let direction = Vec3([f64::from(x) * 0.06, -0.1, 1.]).normalized().unwrap();
                    let ray = Ray::plain(origin, direction, maximum, width);
                    let accelerated = Scene::hits(&scene.bodies, &scene.bounds, Some(&scene.soa), ray);
                    let linear = Scene::hits(&scene.bodies, &[], None, ray);
                    assert_eq!(signature(accelerated), signature(linear), "{enemy} {ray:?}");
                }
            }
        }
    }
}

#[test]
fn reticle_uses_the_first_eligible_camera_intersection() {
    let initial = scene(1, 1, false);
    let mut input = initial.input.clone();
    input.placement = Placement::Supplied;
    let offset = initial.reticles[1].anchor.minus(initial.camera());
    for fraction in [0.3, 0.6] {
        let center = initial.camera().along(offset, fraction);
        let mut blocker = input.enemies[0].clone();
        blocker.world = Affine::IDENTITY;
        for (axis, value) in center.0.into_iter().enumerate() {
            blocker.world.0[axis * 4 + 3] = value;
        }
        blocker.controller.scale = 1.;
        blocker.radial_proxy = None;
        blocker.proxies = vec![Proxy {
            cache_index: 0,
            bone_token: 0,
            part: 0,
            shape: Shape::Sphere { radius: 0.1 },
            world: Affine::IDENTITY,
            ray_enabled: true,
        }];
        input.enemies.push(blocker);
    }
    let scene = Scene::new(input, 3).unwrap();
    let aim = |eligible: &[bool]| {
        scene.trace(true, 0., 0., None, None, 0., false, false, 0., 100., eligible, None)
            .aim_target
    };
    let first = aim(&[true, true, true]);
    let second = aim(&[true, false, true]);
    let aimed = aim(&[true, false, false]);
    let fallback = aim(&[false, false, false]);
    assert!(first.0[2] < second.0[2] && second.0[2] < aimed.0[2]);
    assert_eq!(fallback, Vec3(scene.reticles[1].anchor.0.map(|v| f64::from(v as f32))));
}

#[test]
fn attachment_refresh_is_between_physical_rounds() {
    use crate::model::{EquippedFire, FireRound, FirePosition, FormKind, WeaponAttachment};

    let mut input = scene(1, 1, false).input;
    let positions = (0..3).map(|i| {
        let mut local = Affine::IDENTITY;
        local.0[3] = f64::from(i);
        FirePosition { bone: None, local }
    }).collect();
    input.player.equipped_fire = Some(EquippedFire {
        attachments: vec![WeaponAttachment {
            mount: input.player.muzzle.clone(),
            bones: Vec::new(),
            profiles: vec![positions],
            initial_cursor: 0,
        }],
        round_order: vec![
            FireRound { attachment: 0, mode: 99, refresh_per_iteration: true, advance_after_round: false },
            FireRound { attachment: 0, mode: 0, refresh_per_iteration: false, advance_after_round: true },
        ],
        round_order_by_form: Default::default(),
    });
    let scene = Scene::new(input, 1).unwrap();
    let origin_x = |groups, state: &mut FireState| {
        scene.fire_origins(state, FormKind::Base, groups).unwrap().into_iter()
            .map(|origin| origin.map(|fire| fire.position.0[0])).collect::<Vec<_>>()
    };
    let mut state = FireState::default();
    assert_eq!(origin_x(&[4, 0, 2, 1], &mut state), [Some(0.), None, Some(1.), Some(2.)]);
    assert_eq!(origin_x(&[1, 1], &mut state), [Some(2.), Some(2.)]);
    assert_eq!(origin_x(&[1], &mut state), [Some(0.)]);
}

#[test]
fn each_round_recomputes_the_25_body_path_and_material_budget() {
    let s = scene(1, 5, false);
    let line = s.trace(
        false,
        0.,
        0.,
        Some(100.),
        None,
        100.,
        false,
        false,
        0.,
        100.,
        &[true; 25],
        None,
    );
    assert!(line.impacts.len() >= 3, "{line:?}");
    let wide = s.trace(
        false,
        12.,
        0.,
        Some(100.),
        None,
        100.,
        false,
        false,
        0.,
        100.,
        &[true; 25],
        None,
    );
    assert_ne!(
        line.impacts.iter().map(|h| h.body).collect::<Vec<_>>(),
        wide.impacts.iter().map(|h| h.body).collect::<Vec<_>>()
    );
    let stopped = s.trace(
        false,
        0.,
        0.,
        Some(100.),
        None,
        0.,
        false,
        false,
        0.,
        100.,
        &[true; 25],
        None,
    );
    assert_eq!(stopped.impacts.len(), 1);
    assert!(stopped.impacts[0].material > 0.1);
    assert_eq!(stopped.impacts[0].remaining, 0.);
    assert!(line.impacts.windows(2).all(|w| w[0].seconds < w[1].seconds));
}

#[test]
fn unsupported_transforms_and_missing_models_are_errors() {
    let s = scene(1, 1, false);
    let mut input = s.input.clone();
    input.player.world.0[0] = 2.;
    assert!(Scene::new(input, 1).is_err());
    assert!(Scene::new(s.input, 25).is_err());
}

#[test]
fn guided_contact_detects_direct_hit_and_misses_when_ineligible() {
    let s = scene(0, 1, false);
    let head = s.bodies[0].proxies[s.input.head_proxy].proxy.world.point(Vec3([0.; 3]));
    let start = [0., head.0[1] as f32, 0.];
    let delta = [0., 0., (head.0[2] + 2.0) as f32];
    let hit = s.guided_contact(start, delta, [0., 0., 0., 1.], 0.02, f64::INFINITY, &[true]);
    assert!(hit.is_some(), "direct flight through target must contact");
    assert_eq!(hit.unwrap().body, 0);
    let miss = s.guided_contact(start, delta, [0., 0., 0., 1.], 0.02, f64::INFINITY, &[false]);
    assert!(miss.is_none(), "ineligible target must not contact");
}

fn guided_grid(scale: f64) -> Scene3d {
    let mut input = scene(0, 1, false).input;
    let mut model = input.enemies[0].clone();
    let mesh = f64::from(1.6_f32);
    model.candidate_anchor = Vec3([0., 1.2 / mesh, 0.]);
    model.steering_center = model.candidate_anchor;
    model.radial_proxy = serde_json::from_value(fixture::full_body_capsule(scale / mesh)).unwrap();
    input.enemies = (0..25).map(|id| {
        let x = f64::from(id % 5 - 2) * 3.;
        let z = 5. + f64::from(id / 5) * 3.;
        let mut body = model.clone();
        body.world = Affine([mesh, 0., 0., x, 0., mesh, 0., 0., 0., 0., mesh, z]);
        body
    }).collect();
    input.placement = Placement::Supplied;
    input.frame_seconds = 1. / 64.;
    input.clear_homing_visibility = true;
    input.player.bones[input.player.muzzle.bone] =
        Affine([1., 0., 0., 0., 0., 1., 0., 2.95, 0., 0., 1., 0.]);
    input
}

#[test]
fn guided_grid_clock_and_radial_routing_match_original_open_scene() {
    let homing = Homing {
        collision_radius: 0.02, initial_speed: 40., maximum_speed: 80.,
        acceleration: 40., turning_seconds: 0.08, seek_distance: 30.,
        seek_cone_deg: 10., minimum_flight_before_seek: 0.,
    };
    let early = [2, 1, 3, 0, 4, 7, 6, 8];
    let late = [2, 1, 3, 7, 6, 8, 0, 4, 5, 9, 12, 11, 13];
    let backlog = [2, 1, 3, 7, 0, 4, 6, 8, 5, 9];
    // Verify guided grid-clock and radial recipient order across both capsule scales.
    for scale in [1., f64::from(1.6_f32)] {
        for (first_substeps, publish_each, acquired, center, owners) in [
            (1, false, 12, [0., 2.95, 0.634765625], early.as_slice()),
            (1, true, 12, [0., 2.755542755126953, 3.947338819503784], late.as_slice()),
            (3, false, 17, [0., 2.95, 1.93359375], &backlog[..if scale == 1. { 8 } else { 10 }]),
        ] {
            let mut input = guided_grid(scale);
            input.guided_updates = (0..18).map(|i| GuidedUpdate {
                substeps: if i == 0 { first_substeps } else { 1 },
                publish_transform: i == 0 || publish_each,
            }).collect();
            let s = Scene::new(input, 25).unwrap();
            let mut path = Flight {
                terminal: None,
                trajectory: Vec::new(),
                muzzle: s.muzzle(), camera: s.camera(), basis_origin: s.camera(), head_anchor: Vec3([0.; 3]),
                aim_target: Vec3([0., 2.95, 5.]), direction: Vec3([0., 0., 1.]),
                steering_target: None, impacts: Vec::new(), blast_center: None,
                radial_impacts: Vec::new(), fire_origin: None,
                beam_endpoint: None, beam_contacts: Vec::new(), entity: None, redirects: Vec::new(),
                bends: Vec::new(), detonations: Vec::new(), stopped_at: None,
            };
            s.trace_guided(&mut path, homing, 100., &[true; 25]);
            assert_eq!(path.steering_target, Some(acquired), "{first_substeps}/{publish_each}");
            let [hit] = path.impacts.as_slice() else { panic!("{path:?}") };
            assert_eq!((hit.body, hit.part), (2, 0), "{hit:?}");
            let blast = path.blast_center.unwrap();
            assert!(blast.minus(Vec3(center)).length() < 0.0003, "{blast:?} vs {center:?}");
            let radius = f64::from(7.8_f32);
            let recipients = s.blast_hits(*hit, blast, radius, &[true; 25]);
            assert_eq!(recipients.iter().map(|h| h.body).collect::<Vec<_>>(), owners);
            for h in recipients {
                let (proxy, part) = match h.body % 5 {
                    0 | 1 => (3, 3),
                    2 => (12, 0),
                    _ => (5, 2),
                };
                assert_eq!((h.proxy, h.part), (proxy, part), "{h:?}");
                assert_eq!(h.point.minus(blast).length(), h.radial_distance);
            }
        }
    }
}

#[test]
fn box_wave_sweep_respects_asymmetric_horizontal_and_vertical_extents() {
    let mut input = scene(1, 1, false).input;
    input.placement = Placement::Supplied;
    let mut enemy = input.enemies[0].clone();
    enemy.world = Affine([1., 0., 0., 0., 0., 1., 0., 1.0, 0., 0., 1., 5.0]);
    enemy.controller.scale = 1.0;
    enemy.radial_proxy = None;
    enemy.proxies = vec![Proxy {
        cache_index: 0,
        bone_token: 0,
        part: 0,
        shape: Shape::Sphere { radius: 0.10 },
        world: Affine::IDENTITY,
        ray_enabled: true,
    }];
    input.enemies = vec![enemy];
    input.head_proxy = 0;
    input.body_proxy = 0;
    let s = Scene::new(input, 1).unwrap();
    let box_wave = crate::model::WaveResize {
        initial_radius_m: 0.0,
        final_radius_m: 0.0,
        initial_height_m: 0.0,
        final_height_m: 0.0,
        resize_duration_seconds: 0.0,
        box_half_extents_m: Some([0.02, 0.13, 0.13]),
        initial_life_seconds: 0.0,
        life_per_hit_seconds: 0.0,
    };
    let dir = Vec3([0.0, 0.0, 1.0]);
    let ray_vert = Ray::with_wave(Vec3([0.0, 1.20, 0.0]), dir, 20.0, 0.0, Some((box_wave, 100.0)));
    assert_eq!(
        Scene::hits(&s.bodies, &s.bounds, Some(&s.soa), ray_vert).len(),
        1,
        "0.20m vertical offset is within 0.13m box half-height + 0.10m sphere"
    );
    let ray_lat = Ray::with_wave(Vec3([0.20, 1.0, 0.0]), dir, 20.0, 0.0, Some((box_wave, 100.0)));
    assert!(
        Scene::hits(&s.bodies, &s.bounds, Some(&s.soa), ray_lat).is_empty(),
        "0.20m lateral offset exceeds 0.02m box half-width + 0.10m sphere"
    );
}

#[test]
fn wave_hit_lifetime_expires_when_unhit_and_chains_across_hits() {
    let mut base_input = scene(1, 1, false).input;
    base_input.placement = Placement::Supplied;
    base_input.head_proxy = 0;
    base_input.body_proxy = 0;
    base_input.player.bones[base_input.player.muzzle.bone] =
        Affine([1., 0., 0., 0., 0., 1., 0., 1.0, 0., 0., 1., 0.]);
    let make_enemy = |z: f64| {
        let mut e = base_input.enemies[0].clone();
        e.world = Affine([1., 0., 0., 0., 0., 1., 0., 1.0, 0., 0., 1., z]);
        e.controller.scale = 1.0;
        e.radial_proxy = None;
        e.proxies = vec![Proxy {
            cache_index: 0,
            bone_token: 0,
            part: 0,
            shape: Shape::Sphere { radius: 0.25 },
            world: Affine::IDENTITY,
            ray_enabled: true,
        }];
        e
    };
    let steflos_wave = crate::model::WaveResize {
        initial_radius_m: 0.1,
        final_radius_m: 4.0,
        initial_height_m: 0.0,
        final_height_m: 0.0,
        resize_duration_seconds: 1.2,
        box_half_extents_m: None,
        initial_life_seconds: 0.5,
        life_per_hit_seconds: 0.3,
    };

    let mut far_only = base_input.clone();
    far_only.enemies = vec![make_enemy(15.0)];
    let s_far = Scene::new(far_only, 1).unwrap();
    let f_miss = s_far.trace_for_form(
        None,
        false,
        0.0,
        0.0,
        Some(20.0),
        None,
        0.0,
        true,
        false,
        0.0,
        Some(steflos_wave),
        200.0,
        &[true],
        None,
    );
    assert!(f_miss.impacts.is_empty(), "15m target at 20 m/s exceeds 0.5s initial life");
    assert!(f_miss.stopped_at.is_some());

    let both = vec![make_enemy(5.0), make_enemy(15.0)];
    let mut chained = base_input;
    chained.enemies = both;
    let s_chain = Scene::new(chained, 2).unwrap();
    let f_hit = s_chain.trace_for_form(
        None,
        false,
        0.0,
        0.0,
        Some(20.0),
        None,
        0.0,
        true,
        false,
        0.0,
        Some(steflos_wave),
        200.0,
        &[true, true],
        None,
    );
    assert_eq!(
        f_hit.impacts.iter().map(|i| i.body).collect::<Vec<_>>(),
        vec![0, 1],
        "5m hit adds +0.3s life (0.8s = 16m), reaching the 15m target"
    );
}

#[test]
fn guided_children_match_the_cluster_launch_and_flight_controls() {
    let model = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[])
        .cluster
        .unwrap()
        .flight
        .unwrap();
    for (seed, velocity, expected) in [
        (
            0x123456789abcdef1,
            [0.0, -25.0, 0.0],
            [
                [0.485295, 0.075891, 0.871051],
                [0.021611, -0.00835, 0.999732],
                [0.417256, -0.908147, -0.034152],
                [0.361833, -0.885134, 0.2926],
                [0.534313, -0.693754, 0.482924],
            ],
        ),
        (
            0xfedcba987654321,
            [0.0, 0.0, 25.0],
            [
                [0.834366, 0.363285, -0.414556],
                [0.339372, 0.9278, 0.154964],
                [0.412726, 0.709568, -0.571113],
                [0.333244, 0.923336, -0.190783],
                [0.378761, 0.916735, 0.12703],
            ],
        ),
        (
            0x55aa55aa13572468,
            [15.0, -12.0, 16.0],
            [
                [0.237473, 0.585141, 0.775381],
                [0.682653, 0.612058, 0.399211],
                [0.455456, 0.879373, 0.138792],
                [0.700657, 0.674832, 0.231692],
                [-0.220396, 0.305161, 0.926446],
            ],
        ),
        (
            0xcafebabe00001234,
            [-10.0, 8.0, -21.0],
            [
                [0.786132, 0.600625, 0.14576],
                [0.415711, 0.569239, -0.709332],
                [0.763098, 0.582215, -0.280547],
                [0.382444, 0.527353, -0.758706],
                [0.260741, 0.600883, 0.755615],
            ],
        ),
        (
            0x42,
            [24.0, -5.0, 5.0],
            [
                [0.079976, 0.939406, 0.333348],
                [-0.239158, 0.570754, -0.785522],
                [0.17561, 0.97025, 0.166659],
                [0.525782, 0.768169, -0.365334],
                [0.345191, 0.936525, 0.061358],
            ],
        ),
    ] {
        let mut rng = crate::rules::rng::Rng::new(seed);
        let rays = model.directions(Vec3(velocity), 5, &mut rng);
        for (ray, native) in rays.iter().zip(expected) {
            assert!(ray.minus(Vec3(native)).length() < 3e-6, "{seed:x} {ray:?}");
        }
    }
    for (seed, bits) in [
        (0x1, 0x404ae0d0),
        (0x43525354, 0x4053af87),
        (0x43525355, 0x401c2243),
        (0x123456789abcdef1, 0x405e46c1),
        (0xdeadbeefcafebabe, 0x4032992d),
    ] {
        assert_eq!(
            model
                .lifetime(&mut crate::rules::rng::Rng::new(seed))
                .to_bits(),
            bits
        );
    }
    let mut input = scene(1, 1, false).input;
    input.frame_seconds = 1. / 60.;
    let scene = Scene::new(input, 1).unwrap();
    for (t, point) in [
        (0.2, [1.7182941, 2.607092, 5.4651804]),
        (0.6833334, [3.7478359, 6.343657, 7.614135]),
        (0.7166667, [3.874859, 6.527405, 7.759781]),
        (0.90000004, [4.589469, 7.1650395, 8.122582]),
        (1.1, [4.449871, 6.3995533, 7.571498]),
        (1.35, [3.665255, 5.171974, 7.214521]),
        (1.8500001, [2.0960195, 2.7168198, 6.500567]),
    ] {
        let end = scene.trace_cluster_child(
            model,
            ChildLaunch {
                origin: Vec3([1., 0.74437237, 5.5]),
                direction: Vec3([0.369529986, 0.92843504, -0.038159999]),
                orientation: None,
                aim: Some(Vec3([1., 1., 6.])),
                actor: None,
                birth: 0.,
                life: t,
            },
            &[false],
            false,
        );
        assert!(
            end.point.minus(Vec3(point)).length() < 0.003,
            "{t}: {:?}",
            end.point
        );
    }
}

#[test]
fn child_guidance_hits_the_native_box_across_frame_rates() {
    let model = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[])
        .cluster
        .unwrap()
        .flight
        .unwrap();
    for (hz, time, point) in [
        (30.0, 1.7499305, [1.9058414, 1.7346197, 8.5]),
        (60.0, 1.5940007, [1.9941881, 1.4670572, 8.5]),
        (120.0, 1.560645, [1.9811782, 1.467946, 8.5]),
    ] {
        let mut input = scene(1, 1, false).input;
        input.frame_seconds = 1. / hz;
        input.cluster_cover.push(crate::model::CoverBox {
            low: Vec3([1.7, 0.6, 7.7]),
            high: Vec3([2.3, 1.8, 8.3]),
        });
        let scene = Scene::new(input, 1).unwrap();
        let end = scene.trace_cluster_child(
            model,
            ChildLaunch {
                origin: Vec3([0., 0.5, 5.]),
                direction: Vec3([0., 0.8, 0.6]),
                orientation: Some([0., 0., 0., 1.]),
                aim: Some(Vec3([2., 1.2, 8.])),
                actor: None,
                birth: 0.,
                life: 3.3075883,
            },
            &[false],
            false,
        );
        assert!(
            !end.expired
                && (end.seconds - time).abs() < 0.002
                && end.point.minus(Vec3(point)).length() < 0.01,
            "{hz} Hz: {} {:?}",
            end.seconds,
            end.point
        );
    }
}

#[test]
fn cluster_cover_releases_an_outward_tangent_and_blocks_an_inward_one() {
    let shape = crate::model::CoverBox {
        low: Vec3([-1., -0.5, -1.]),
        high: Vec3([1., 0., 1.]),
    };
    let origin = Vec3([0., 0.2, 0.]);
    let mut input = scene(1, 1, false).input;
    input.cluster_cover.push(shape);
    let scene = Scene::new(input, 1).unwrap();
    assert!(
        !scene
            .cluster_cover_distance(origin, Vec3([0., 1., 0.]), 2., 0.2)
            .is_finite()
    );
    assert_eq!(
        scene.cluster_cover_distance(origin, Vec3([0., -1., 0.]), 2., 0.2),
        0.
    );
}

#[test]
fn guided_children_retain_the_last_aim_point_after_target_removal() {
    let model = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[])
        .cluster
        .unwrap()
        .flight
        .unwrap();
    for (loss, expected) in [
        (0.3, [-1.496592, 1.2000945, 6.5078063]),
        (0.9, [1.1939932, 1.1993897, 6.0143666]),
    ] {
        let mut input = scene(1, 1, false).input;
        input.frame_seconds = 1. / 60.;
        input.cluster_motion.insert(
            0,
            crate::model::ClusterMotion {
                velocity: Vec3([3., 0., -0.5]),
                removed_at: Some(loss),
            },
        );
        let scene = Scene::new(input, 1).unwrap();
        let end = scene.trace_cluster_child(
            model,
            ChildLaunch {
                origin: Vec3([0., 0.5, 4.]),
                direction: Vec3([0., 0.6, 0.8]),
                orientation: Some([0., 0., 0., 1.]),
                aim: Some(Vec3([-1.5, 1.2, 6.5])),
                actor: Some(0),
                birth: 0.,
                life: 2.4395912,
            },
            &[false],
            false,
        );
        assert!(
            end.expired && end.point.minus(Vec3(expected)).length() < 0.015,
            "{loss} {:?}",
            end.point
        );
    }
}

#[test]
fn cluster_motion_updates_both_torso_aim_and_the_hit_shape() {
    let model = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[])
        .cluster
        .unwrap()
        .flight
        .unwrap();
    let mut input = scene(1, 1, false).input;
    input.placement = Placement::Supplied;
    input.frame_seconds = 1. / 60.;
    let actor = &mut input.enemies[0];
    actor.world = Affine::IDENTITY;
    actor.controller.scale = 1.0;
    for proxy in &mut actor.proxies {
        proxy.world = Affine::IDENTITY;
        proxy.world.0[3] = -1.5;
        proxy.world.0[7] = 1.2;
        proxy.world.0[11] = 6.5;
        proxy.shape = Shape::Box {
            half_extents: [0.3, 0.6, 0.3],
        };
        proxy.ray_enabled = true;
    }
    input.cluster_motion.insert(
        0,
        crate::model::ClusterMotion {
            velocity: Vec3([3., 0., -0.5]),
            removed_at: None,
        },
    );
    let scene = Scene::new(input, 1).unwrap();
    let end = scene.trace_cluster_child(
        model,
        ChildLaunch {
            origin: Vec3([0., 0.5, 4.]),
            direction: Vec3([0., 0.6, 0.8]),
            orientation: Some([0., 0., 0., 1.]),
            aim: Some(Vec3([-1.5, 1.2, 6.5])),
            actor: Some(0),
            birth: 0.,
            life: 2.4395912,
        },
        &[true],
        false,
    );
    assert!(
        end.hit.is_some()
            && (end.seconds - 2.010632).abs() < 0.003
            && end
                .point
                .minus(Vec3([4.0499964, 1.2031182, 5.748899]))
                .length()
                < 0.012,
        "{} {:?}",
        end.seconds,
        end.point
    );
}

#[test]
fn reticle_rocket_open_flight_and_contact_match_client_controls() {
    let base = crate::model::WeaponBase::from_data("tenet_envoy", false, &[]);
    let guidance = base.reticle_guidance.unwrap();
    let physics = base.ballistics.unwrap();
    for hz in [30., 60., 120.] {
        let mut input = scene(1, 1, false).input;
        input.frame_seconds = 1.0 / hz;
        input.maximum_flight_seconds = 6.;
        let s = Scene::new(input, 1).unwrap();
        for (ads, launch, distance) in [
            (false, 40., 240.),
            (true, 40., 63.),
            (true, 64., 65.4),
            (false, 64., 384.),
            (false, 4., 240.),
        ] {
            let mut path = s.launch_flight(false, 0., 0., &[false], None);
            let origin = Vec3([0., 1.5, 0.]);
            path.direction = Vec3([0., 0., 1.]);
            path.aim_target = Vec3([0., 1.5, 100.]);
            let end = s.trace_reticle_rocket(
                &mut path,
                origin,
                guidance,
                physics,
                launch,
                0.,
                ads,
                0.1,
                &[false],
                true,
            );
            assert!((end - 6.).abs() < 1e-6);
            assert_eq!(path.terminal.unwrap().reason, "life_expired");
            assert!((path.stopped_at.unwrap().0[2] - distance).abs() < 0.001);
            assert!(path.detonations.is_empty() && path.impacts.is_empty() && path.radial_impacts.is_empty());
        }
    }
    let mut input = scene(1, 1, false).input;
    input.frame_seconds = 1.0 / 60.;
    input.maximum_flight_seconds = 6.;
    input.cluster_cover.push(crate::model::CoverBox {
        low: Vec3([-5., 0., 20.]),
        high: Vec3([5., 4., 20.5]),
    });
    let s = Scene::new(input, 1).unwrap();
    let mut path = s.launch_flight(false, 0., 0., &[false], None);
    path.direction = Vec3([0., 0., 1.]);
    let end = s.trace_reticle_rocket(
        &mut path,
        Vec3([0., 1.5, 0.]),
        guidance,
        physics,
        40.,
        0.,
        false,
        0.1,
        &[false],
        true,
    );
    assert!((end - 0.4975).abs() < 1e-5, "{end}");
    assert_eq!(path.terminal.unwrap().reason, "world_contact");
    assert_eq!(path.detonations.len(), 1);
}

#[test]
fn reticle_rocket_responds_to_ads_changes_and_moving_aim() {
    use crate::model::ReticleUpdate;
    let base = crate::model::WeaponBase::from_data("tenet_envoy", false, &[]);
    for scenario in ["enter", "exit", "moving"] {
        let mut input = scene(1, 1, false).input;
        input.frame_seconds = 1. / 60.;
        let target = if scenario == "enter" {
            Vec3([6., 1.5, 40.])
        } else {
            Vec3([0., 1.5, 100.])
        };
        input.reticle_updates = match scenario {
            "enter" => vec![ReticleUpdate {
                time: 0.5,
                aiming: true,
                point: Some(target),
            }],
            "exit" => vec![ReticleUpdate {
                time: 1.0,
                aiming: false,
                point: Some(target),
            }],
            _ => (0..=360)
                .map(|i| {
                    let t = f64::from(i) / 60.;
                    ReticleUpdate {
                        time: t,
                        aiming: true,
                        point: Some(Vec3([5. * t.sin(), 1.5, 50.])),
                    }
                })
                .collect(),
        };
        let s = Scene::new(input, 1).unwrap();
        let mut path = s.launch_flight(false, 0., 0., &[false], None);
        path.direction = Vec3([0., 0., 1.]);
        path.aim_target = target;
        s.trace_reticle_rocket(
            &mut path,
            Vec3([0., 1.5, 0.]),
            base.reticle_guidance.unwrap(),
            base.ballistics.unwrap(),
            40.,
            0.,
            scenario != "enter",
            0.1,
            &[false],
            true,
        );
        let sample = path
            .trajectory
            .iter()
            .min_by(|a, b| (a.0 - 2.).abs().total_cmp(&(b.0 - 2.).abs()))
            .unwrap()
            .1;
        let expected = match scenario {
            "enter" => Vec3([4.766, 1.5, 37.064]),
            "exit" => Vec3([0., 1.5, 52.5]),
            _ => Vec3([1.634, 1.5, 22.916]),
        };
        assert!(
            sample.minus(expected).length() < 0.012,
            "{scenario}: {sample:?} vs {expected:?}"
        );
        let end = path.stopped_at.unwrap();
        let expected = match scenario {
            "enter" => Vec3([6.058, 1.5, 40.137]),
            "exit" => Vec3([0., 1.5, 212.5]),
            _ => Vec3([-1.508, 1.5, 50.018]),
        };
        assert!(
            end.minus(expected).length() < 0.025,
            "{scenario}: {end:?} vs {expected:?}"
        );
    }
}

#[test]
fn cannon_and_sporelacer_parents_fall_during_flight_with_velocity_mods() {
    let mut input = scene(1, 1, false).input;
    input.frame_seconds = 1.0 / 60.0;
    let s = Scene::new(input, 1).unwrap();
    for id in ["sporelacer_secondary", "zarr", "kuva_zarr"] {
        let base = crate::model::WeaponBase::from_data(id, false, &[]);
        assert!(base.gravity_impact);
        let physics = *base.ballistics.unwrap();
        let mut controls = Vec::new();
        for multiplier in [1.0, 1.6] {
            let mut path = s.launch_flight(false, 0.0, 0.0, &[false], None);
            path.muzzle = Vec3([0.0, s.player_origin().0[1] + 1.5, 0.0]);
            path.direction = Vec3([0.0, 0.0, 1.0]);
            let speed = f64::from(physics.initial_speed_mps) * multiplier;
            s.trace_gravity_contact(&mut path, physics, speed, 0.0, &[false], true);
            let det = path.detonations.first().expect("floor contact");
            assert!(det.body.is_none() && !det.expired);
            assert!((det.point.0[1] - s.player_origin().0[1]).abs() < 1e-6);
            controls.push(det.point.0[2]);
        }
        assert!(controls[0] > 0.0 && (controls[1] / controls[0] - 1.6).abs() < 0.01);
    }
}
