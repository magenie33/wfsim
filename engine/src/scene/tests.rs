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
    let mut input = scene(1, 3, false).input().clone();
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
            for &(body, exact) in &distances {
                let screened = s.distance_if_near(pt, body, radius);
                assert_eq!(screened <= radius, exact <= radius);
                if exact <= radius {
                    assert_eq!(screened.to_bits(), exact.to_bits());
                }
            }
        }
    }
}

#[test]
fn indirect_beam_attachment_uses_pose_order_and_current_origin() {
    let mut input = scene(1, 1, false).input().clone();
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
fn explosive_reflections_stop_at_the_contact_limit_or_armed_expiry() {
    let mut input = scene(1, 1, false).input().clone();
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
        reflections: 5, lifetime_seconds: 2.4, restitution: 0.5, start_life_on_impact: true,
    };
    let mut flight = scene.launch_flight(false, 0., 0., &[true; 2], None);
    flight.direction = Vec3([0., 0., 1.]);
    let first = scene.trace_rebound_blast(&mut flight, 0, model, 120., 0., &[true; 2]);
    assert_eq!(first, 1);
    assert_eq!(flight.bends.len(), 5);
    assert_eq!(flight.impacts.iter().map(|h| h.body).collect::<Vec<_>>(), [0, 1, 0, 1, 0, 1]);
    assert_eq!(flight.detonations.len(), 6);
    assert!(flight.detonations.iter().all(|d| !d.expired));
    for (hits, speed) in flight.detonations.windows(2).zip([60., 30., 15., 7.5, 3.75]) {
        assert!(((hits[1].travel - hits[0].travel) / (hits[1].seconds - hits[0].seconds) - speed).abs() < 1e-8);
    }
    let mut open = scene.launch_flight(false, 0., 0., &[false; 2], None);
    open.direction = Vec3([0., 0., 1.]);
    scene.trace_rebound_blast(&mut open, 0, model, 120., 0., &[false; 2]);
    assert!(open.impacts.is_empty());
    assert!(open.detonations.is_empty());

    // The first contact can arrive later than the entire fuse duration.
    let short = crate::model::ReboundBlast { lifetime_seconds: 0.001, ..model };
    let mut late = scene.launch_flight(false, 0., 0., &[true; 2], None);
    late.direction = Vec3([0., 0., 1.]);
    scene.trace_rebound_blast(&mut late, 0, short, 120., 0., &[true; 2]);
    let [landing, expiry] = late.detonations.as_slice() else { panic!("one contact arms expiry") };
    assert!(landing.body.is_some() && landing.seconds > short.lifetime_seconds && expiry.expired);
    assert_eq!(expiry.seconds, landing.seconds + short.lifetime_seconds);

    // Lifetime countdown starts only on the first eligible contact.
    let model = crate::model::ReboundBlast { lifetime_seconds: 0.1, ..model };
    let mut timed = scene.launch_flight(false, 0., 0., &[true; 2], None);
    timed.direction = Vec3([0., 0., 1.]);
    scene.trace_rebound_blast(&mut timed, 0, model, 120., 0., &[true; 2]);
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
    let mut input = scene(1, 1, false).input().clone();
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
    let mut input = s.input().clone();
    input.player.bones[48].0[7] += 0.6;
    let taller = Scene::new(input, 25).unwrap();
    assert!((taller.muzzle.0[1] - s.muzzle.0[1] - 0.6).abs() < 1e-12);
    let mut input = s.input().clone();
    input.player.controller.height = 0.1;
    input.player.controller.radius = 0.01;
    assert!(Scene::new(input, 25)
        .unwrap_err()
        .contains("inner segments"));
}

#[test]
fn offset_muzzle_reaches_the_reticle_point_and_can_be_blocked() {
    let mut input = scene(1, 1, false).input().clone();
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
    let mut input = initial.input().clone();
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

    let mut input = scene(1, 1, false).input().clone();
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
    let mut input = s.input().clone();
    input.player.world.0[0] = 2.;
    assert!(Scene::new(input, 1).is_err());
    assert!(Scene::new(s.input().clone(), 25).is_err());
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
    let mut input = scene(0, 1, false).input().clone();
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
    let mut input = scene(1, 1, false).input().clone();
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
    let mut base_input = scene(1, 1, false).input().clone();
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
fn an_attached_hit_proxy_enters_the_same_ray_query_as_its_host() {
    let plain = scene(1, 1, false);
    let shoot = |s: &Scene| s.trace(false, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &[true], None);
    let original = shoot(&plain);
    let contact = original.impacts.first().expect("the body is on the ray");
    let point = contact.point.along(original.direction, -0.4);
    let mut world = Affine::IDENTITY;
    [world.0[3], world.0[7], world.0[11]] = point.0;
    let proxy = Proxy {cache_index: 500, bone_token: 0, part: 6, world, ray_enabled: true,
        shape: Shape::Box {half_extents: [0.075, 0.32, 0.1]}};
    let posed = plain.with_attached_proxies(std::iter::once((0, proxy))).unwrap();
    let decorated = shoot(&posed);
    assert_eq!(decorated.impacts[0].proxy, 500);
    assert!(decorated.impacts[0].travel < contact.travel);
    assert_ne!(shoot(&plain).impacts[0].proxy, 500);
}

#[test]
fn transient_pose_matches_full_rebuild_for_unchanged_and_moved_targets() {
    let base = scene(1, 5, false);
    let moved = base.with_offsets_and_poses(&[Vec3([0.; 3]), Vec3([-2., 0., 3.])], &[0, 0, 3]).unwrap();
    let full = base.rebuild_pose(moved.input().clone()).unwrap();
    assert!(moved.radial_neighbours.is_none());
    assert_ne!(moved.bodies[1].root.0, base.bodies[1].root.0);
    assert_eq!(moved.melee_gap, full.melee_gap);
    assert_eq!(moved.slam_distance, full.slam_distance);
    let actual = moved.build_3d_neighbours();
    let expected = full.build_3d_neighbours();
    for i in 0..base.body_count() {
        assert_eq!(actual.list_from(i), expected.list_from(i));
        assert_eq!(moved.bodies[i].low.0, full.bodies[i].low.0);
        assert_eq!(moved.bodies[i].high.0, full.bodies[i].high.0);
    }
}

#[test]
fn translated_proxy_frames_match_full_composition_bit_for_bit() {
    let mut input = scene(1, 3, false).input().clone();
    input.placement = Placement::Supplied;
    let b = &mut input.enemies[0];
    b.controller.scale = 1.25;
    b.world = Affine([0.75, 0., -1., 0.1, 0., 1.25, 0., 0.125, 1., 0., 0.75, 12.]);
    b.proxies[0].shape = Shape::Box { half_extents: [0.13, 0.46, 0.3] };
    let base = Scene::new(input, 9).unwrap();
    let mut prior = base.clone();
    let mut previous = [Vec3([0.; 3])];
    let mut states = [0];
    for (dx, pose) in [(1e7, 0), (0.125, 0), (0.1, 3), (0.75, 3), (-2.3, 3), (0.7, 1), (-1e-9, 0)] {
        let offsets = [Vec3([dx, -0.25, 0.2])];
        let next = base.update_pose(&offsets, &[pose], Some((&prior, &previous, &states))).unwrap();
        let full = base.rebuild_pose(next.input().clone()).unwrap();
        for (a, b) in next.bodies[0].proxies.iter().zip(full.bodies[0].proxies.iter()) {
            assert_eq!(a.proxy.world.0.map(f64::to_bits), b.proxy.world.0.map(f64::to_bits));
            assert_eq!(a.collider.inverse.0.map(f64::to_bits), b.collider.inverse.0.map(f64::to_bits));
            assert_eq!(a.collider.low.0.map(f64::to_bits), b.collider.low.0.map(f64::to_bits));
            assert_eq!(a.collider.high.0.map(f64::to_bits), b.collider.high.0.map(f64::to_bits));
        }
        prior = next;
        previous = offsets;
        states = [pose];
    }
    assert!(base.with_offsets_and_poses(&[Vec3([f64::INFINITY, 0., 0.])], &[]).is_none());
}

#[test]
fn consecutive_poses_keep_only_matching_transforms() {
    let base = scene(1, 5, false);
    let mut offsets = [Vec3([0.; 3]); 25];
    let mut poses = [0; 25];
    offsets[0] = Vec3([1., 0., -2.]);
    offsets[1] = Vec3([3., 0., 0.]);
    poses[2] = 3;
    let first = base.with_offsets_and_poses(&offsets, &poses).unwrap();
    let mut next = offsets;
    next[1] = Vec3([0.; 3]);
    next[3] = Vec3([-1., 1., 0.]);
    let second = base.update_pose(&next, &poses, Some((&first, &offsets, &poses))).unwrap();
    let fresh = base.with_offsets_and_poses(&next, &poses).unwrap();
    assert_eq!(second.melee_gap, fresh.melee_gap);
    assert_eq!(second.slam_distance, fresh.slam_distance);
    for i in 0..base.body_count() {
        assert_eq!(second.input.enemies[i].world.0, fresh.input.enemies[i].world.0);
        assert_eq!(second.bodies[i].low.0, fresh.bodies[i].low.0);
        assert_eq!(second.bodies[i].high.0, fresh.bodies[i].high.0);
    }
}

#[test]
fn pose_updates_match_fresh_bounds_aim_and_contact_order() {
    for rows in [1, 3, 5, 9] {
        let base = scene(1, rows, false).with_shooting_policy(Some(0.5), 0.);
        let n = base.body_count();
        let mut offsets = vec![Vec3([0.; 3]); n];
        let mut poses = vec![0; n];
        let mut previous = base.clone();
        for step in 1..=5 {
            let mut next = offsets.clone();
            let mut states = poses.clone();
            next[step % n] = Vec3([step as f64 * 0.35, 0., -0.1]);
            next[(step + 2) % n] = Vec3([0.; 3]);
            states[step % n] = step as u8;
            let moved = base.update_pose(&next, &states, Some((&previous, &offsets, &poses))).unwrap();
            let full = Scene::new(moved.input().clone(), n).unwrap().with_shooting_policy(Some(0.5), 0.);
            assert_eq!(moved.melee_gap, full.melee_gap);
            assert_eq!(moved.slam_distance, full.slam_distance);
            assert_eq!(moved.soa, full.soa);
            for head in [false, true] {
                let fire = |s: &Scene| serde_json::to_value(s.launch_flight(head, 0., 0., &vec![true; n], None)).unwrap();
                assert_eq!(fire(&moved), fire(&full));
            }
            for maximum in [10., 1.0e6, 1.0e6 + 1., f64::INFINITY] {
                let ray = Ray::plain(moved.camera(), moved.reticles[1].direction, maximum, 0.15);
                let contacts = |s: &Scene| {
                    let mut hits = Vec::new();
                    Scene::visit_hits(&s.bodies, &s.bounds, Some(&s.soa), ray, |_| true, |h| {
                        hits.push((h.body, h.proxy, h.part, h.enter.to_bits(), h.exit.to_bits()));
                    });
                    hits
                };
                assert_eq!(contacts(&moved), contacts(&full));
            }
            (previous, offsets, poses) = (moved, next, states);
        }
        assert!(base.with_offsets(&[Vec3([f64::INFINITY, 0., 0.])]).is_none());
    }
}

#[test]
fn transient_pose_preserves_screened_contacts_across_traversal_limits() {
    for n in [1usize, 7, 8, 64, 65] {
        let mut input = scene(1, 9, false).input().clone();
        input.enemies.truncate(n);
        input.ballistic_target_velocities_mps.truncate(n);
        input.inkblot_hits.retain(|h| h.body < n);
        input.placement = crate::model::Placement::Supplied;
        let base = Scene::new(input, n).unwrap().with_shooting_policy(Some(1.), 0.);
        let posed = base.with_offsets(&[Vec3([0.25, 0., -0.25])]).unwrap();
        let full = Scene::new(posed.input().clone(), n).unwrap().with_shooting_policy(Some(1.), 0.);
        drop(base);
        let head = full.body_part_origin(0, 1);
        let dir = head.minus(full.camera()).normalized().unwrap();
        for width in [-0.01, -0.0, 0.15] {
            for max in [1e6, 1e6 + 1., f64::INFINITY] {
                let ray = Ray::plain(full.camera(), dir, max, width);
                let contacts = |s: &Scene| {
                    let mut out = Vec::new();
                    Scene::visit_screened(
                        &s.bodies, &s.bounds, Some(&s.soa), ray, None,
                        |i| i == 0 || i % 2 == 1,
                        |v| out.push((v.body, v.proxy, v.part, v.enter.to_bits(), v.exit.to_bits())),
                    );
                    out
                };
                let expected = contacts(&full);
                if width > 0. { assert!(!expected.is_empty()); }
                assert_eq!(contacts(&posed), expected, "n={n} max={max} w={width}");
            }
        }
    }
}

#[test]
fn recycled_scene_matches_every_fresh_pose() {
    for rows in [1, 3, 5, 9] {
        let base = scene(1, rows, false).with_shooting_policy(Some(0.5), 0.);
        let n = base.body_count();
        let mut shifts = vec![Vec3([0.; 3]); n];
        let mut poses = vec![0; n];
        let mut prior = base.with_offsets_and_poses(&shifts, &poses).unwrap();
        for step in 0..24 {
            let mut next = shifts.clone();
            let mut states = poses.clone();
            for i in 0..n {
                if (i + step) % 3 == 2 { continue; }
                if i % 3 != 1 {
                    states[i] = [3, 3, 4, 1, 2, 0, 5, 7][(step + i) % 8];
                }
                next[i] = if (step + i) % 5 == 0 {
                    Vec3([0.; 3])
                } else {
                    Vec3([0.1 * step as f64, -0.375, i as f64 * 0.125])
                };
            }
            let fresh = base.with_offsets_and_poses(&next, &states).unwrap();
            let moved = base.recycle_pose(&next, &states, &mut prior, &shifts, &poses).unwrap();
            assert_eq!(moved.soa, fresh.soa);
            assert_eq!(moved.slam_distance, fresh.slam_distance);
            assert_eq!(moved.melee_gap, fresh.melee_gap);
            for (i, (a, b)) in moved.bodies.iter().zip(fresh.bodies.iter()).enumerate() {
                assert_eq!(a.world.0.map(f64::to_bits), b.world.0.map(f64::to_bits));
                for (p, q) in moved.input.enemies[i].proxies.iter().zip(&fresh.input.enemies[i].proxies) {
                    assert_eq!(p.world.0.map(f64::to_bits), q.world.0.map(f64::to_bits));
                }
                for (p, q) in a.proxies.iter().zip(b.proxies.iter()) {
                    assert_eq!(p.proxy.world.0.map(f64::to_bits), q.proxy.world.0.map(f64::to_bits));
                    assert_eq!(p.collider.inverse.0.map(f64::to_bits), q.collider.inverse.0.map(f64::to_bits));
                    assert_eq!(p.collider.low.0.map(f64::to_bits), q.collider.low.0.map(f64::to_bits));
                    assert_eq!(p.collider.high.0.map(f64::to_bits), q.collider.high.0.map(f64::to_bits));
                }
            }
            prior = moved;
            shifts = next;
            poses = states;
        }
    }
}

#[test]
fn with_aimed_body_tracks_live_body_and_head_proxies_including_prone() {
    let mut model = scene(1, 3, false).input().clone();
    model.enemies.truncate(2);
    model.ballistic_target_velocities_mps.truncate(2);
    model.inkblot_hits.retain(|h| h.body < 2);
    model.placement = crate::model::Placement::Supplied;
    for e in &mut model.enemies {
        e.enemy_id = Some("thrax_centurion".into());
    }
    let base = Scene::prepare(model, 2, false, None).unwrap();

    let aimed0 = base.with_aimed_body(0);
    for slot in [0usize, 1] {
        for k in 0..3 {
            assert!(
                (aimed0.reticles[slot].anchor.0[k] - base.reticles[slot].anchor.0[k]).abs() < 1e-9,
                "standing reticle[{slot}].anchor[{k}] mismatch: {} vs {}",
                aimed0.reticles[slot].anchor.0[k],
                base.reticles[slot].anchor.0[k]
            );
        }
    }

    // Knock both targets prone (`pose = 2`); `with_aimed_body` must track the live prone proxy.
    let prone = base
        .with_offsets_and_poses(&[Vec3([0.; 3]); 2], &[2, 2])
        .unwrap();
    let eligible = [true, true];
    for target_idx in [0usize, 1] {
        let aimed = prone.with_aimed_body(target_idx);
        let live_body_center = prone.bodies[target_idx]
            .proxies
            .iter()
            .find(|p| p.proxy.cache_index == prone.input.body_proxy)
            .unwrap()
            .center;
        for k in 0..3 {
            assert!(
                (aimed.reticles[0].anchor.0[k] - live_body_center.0[k]).abs() < 1e-9,
                "prone body[{target_idx}] anchor[{k}] did not follow live body_proxy"
            );
        }
        assert!(
            aimed.recoil_hits_aimed_part(None, target_idx, false, Some(0), (0.0, 0.0), &eligible),
            "zero-recoil baseline ray on prone body[{target_idx}] must hit part 0"
        );
    }
}

#[test]
fn recoil_hits_aimed_part_rejects_body_occluded_behind_head() {
    let mut input: Scene3d =
        serde_json::from_value(fixture::scene(0, 1, false, false, false)).unwrap();
    // Place a head sphere directly in front of a larger body sphere along the recoil-up ray.
    let mut e = input.enemies[0].clone();
    e.world = Affine([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 10.]);
    e.controller.scale = 1.0;
    e.proxies = vec![
        Proxy {
            cache_index: 0,
            bone_token: 0,
            part: 0,
            ray_enabled: true,
            shape: Shape::Sphere { radius: 0.6 },
            world: Affine([1., 0., 0., 0., 0., 1., 0., 1.2, 0., 0., 1., 10.3]),
        },
        Proxy {
            cache_index: 1,
            bone_token: 1,
            part: 1,
            ray_enabled: true,
            shape: Shape::Sphere { radius: 0.25 },
            world: Affine([1., 0., 0., 0., 0., 1., 0., 1.65, 0., 0., 1., 9.8]),
        },
        Proxy {
            cache_index: 2,
            bone_token: 2,
            part: 2,
            ray_enabled: true,
            shape: Shape::Sphere { radius: 0.25 },
            world: Affine([1., 0., 0., 0., 0., 1., 0., 1.2, 0., 0., 1., 9.5]),
        },
    ];
    input.enemies = vec![e];
    input.body_proxy = 0;
    input.head_proxy = 1;
    let scene = Scene::new(input, 1).unwrap();
    let eligible = [true];
    assert!(
        scene.recoil_hits_aimed_part(None, 0, false, Some(0), (0.0, 0.0), &eligible),
        "baseline chest ray hitting a non-weakpoint limb (part 2) in front of torso must pass body-aim gate"
    );
    // Deflect upward onto the head (y=1.65 at z=9.8): ray passes through head (part 1)
    // before entering the overlapping body sphere (part 0) behind it.
    let up_deg = libm::atan((1.65_f64 - 1.2) / 10.0).to_degrees();
    assert!(
        !scene.recoil_hits_aimed_part(None, 0, false, Some(0), (up_deg, 0.0), &eligible),
        "body-aim gate must reject a recoil-up ray whose nearest hit is head"
    );
    assert!(
        scene.recoil_hits_aimed_part(None, 0, false, Some(1), (up_deg, 0.0), &eligible),
        "nearest hit on that recoil-up ray is head (part 1)"
    );
}

#[test]
fn random_part_anchor_samples_distinct_body_parts_uniformly() {
    let mut input: Scene3d = serde_json::from_value(fixture::scene(1, 1, false, false, false)).unwrap();
    input.placement = Placement::Supplied;
    let body = &mut input.enemies[0];
    body.world = Affine::IDENTITY;
    body.world.0[11] = 5.;
    body.controller.scale = 1.;
    // 1 torso (part 0), 1 head (part 1), and 4 duplicate left-arm proxies (part 2).
    let make = |i: usize, part: u8, y: f64| {
        let mut world = Affine::IDENTITY;
        world.0[7] = y;
        Proxy {
            cache_index: i,
            bone_token: i as u32,
            part,
            world,
            shape: Shape::Sphere { radius: 0.1 },
            ray_enabled: true,
        }
    };
    body.proxies = vec![
        make(0, 0, 1.0),
        make(1, 1, 1.8),
        make(2, 2, 1.3),
        make(3, 2, 1.4),
        make(4, 2, 1.5),
        make(5, 2, 1.6),
    ];
    let scene = Scene::new(input, 1).unwrap();
    // Uniform draw over 3 distinct parts {0, 1, 2} must ignore the 4x proxy multiplicity on part 2.
    assert!((scene.random_part_anchor(0, 0.10).0[1] - 1.0).abs() < 1e-9);
    assert!((scene.random_part_anchor(0, 0.50).0[1] - 1.8).abs() < 1e-9);
    assert!((scene.random_part_anchor(0, 0.85).0[1] - 1.3).abs() < 1e-9);
}
