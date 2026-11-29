// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
mod rotation;
mod queries;

#[test]
fn kinematic_penetration_uses_reverse_order_and_remaining_budget() {
    use penetration::{projectile_exit, reverse_start, ReverseHit};
    let entry = [1., 2., 5.];
    let direction = [0., 0., 1.];
    let near = ReverseHit { reference: 1, point: [1., 2., 5.5] };
    let far = ReverseHit { reference: 1, point: [1., 2., 5.75] };
    let different_handle = ReverseHit { reference: 2, point: [1., 2., 5.25] };
    let attempt = |rows: &[ReverseHit], budget| projectile_exit(entry, direction, 1, rows, budget);
    assert_eq!(reverse_start(entry, direction, 0.75), [1., 2., 5.825]);
    assert!(attempt(&[near], f32::from_bits(0x3effffff)).is_none());
    assert_eq!(attempt(&[near], 0.5).unwrap().remaining.to_bits(), 0);
    assert_eq!(attempt(&[near], f32::from_bits(0x3f000001)).unwrap().remaining.to_bits(), 0x33800000);
    assert_eq!(attempt(&[far, near, different_handle], 0.75).unwrap().point, near.point);
    assert_eq!(attempt(&[near, far, different_handle], 0.75).unwrap().point, far.point);
    assert!(attempt(&[different_handle], 0.75).is_none());
    assert!(attempt(&[], 0.75).is_none());
    assert!(attempt(&[near], 0.).is_none());
    let tangent = attempt(&[ReverseHit { reference: 1, point: entry }], 0.75).unwrap();
    assert_eq!(tangent.remaining, 0.75);
    assert_eq!(tangent.resume, [1., 2., 5.01]);
}

#[test]
fn ray_refinement_selects_nearest_enabled_proxy_and_respects_gates() {
    let head = Proxy {
        cache_index: 0, bone_token: 18, part: 1,
        shape: Shape::Sphere { radius: 0.25 },
        world: Affine([1., 0., 0., 0., 0., 1., 0., 1.8, 0., 0., 1., 5.]),
        ray_enabled: true,
    };
    let torso = Proxy {
        cache_index: 1, bone_token: 14, part: 0,
        shape: Shape::Capsule { radius: 0.3, height: 0.5 },
        world: Affine([1., 0., 0., 0., 0., 1., 0., 1.8, 0., 0., 1., 6.]),
        ray_enabled: true,
    };
    let ray = Ray {
        origin: Vec3([0., 1.8, 0.]),
        direction: Vec3([0., 0., 1.]),
        maximum: 16.,
        previous_best: f64::INFINITY,
        excluded_parts: 0,
    };
    let proxies = [torso, head];
    let Refinement::Contact(hit) = refine(0x1234, &proxies, ray, Gate::Active) else {
        panic!("expected contact");
    };
    assert_eq!((hit.owner, hit.cache_index, hit.part), (0x1234, 0, 1));
    assert!((hit.point.0[2] - 4.75).abs() < 1e-6);

    let excluded = Ray { excluded_parts: 1 << 1, ..ray };
    let Refinement::Contact(body_hit) = refine(0x1234, &proxies, excluded, Gate::Active) else {
        panic!("expected torso fallback");
    };
    assert_eq!(body_hit.cache_index, 1);

    assert!(matches!(refine(1, &proxies[1..], ray, Gate::Inactive), Refinement::Bypassed { .. }));
    assert!(matches!(refine(1, &proxies[1..], ray, Gate::MissingAnimation), Refinement::Bypassed { .. }));
    assert!(matches!(refine(1, &proxies[1..], ray, Gate::EmptyBodyList), Refinement::Bypassed { .. }));
}

#[test]
fn penetration_traversal_accumulates_thickness_and_honors_infinite_flag() {
    use penetration::*;
    let hits = [
        ReverseHit { reference: 1, point: [0., 0., 5.4] },
        ReverseHit { reference: 2, point: [0., 0., 5.1] },
    ];
    let pass = traverse([0., 0., 5.0], 1, &hits, Budget { maximum: 1.0, accumulated: 0.2, infinite: false });
    assert_eq!(pass.matching_index, Some(0));
    assert!(pass.continues);
    assert!((pass.accumulated - 0.6).abs() < 1e-5);

    let stop = traverse([0., 0., 5.0], 1, &hits, Budget { maximum: 0.5, accumulated: 0.2, infinite: false });
    assert!(!stop.continues);

    let inf = traverse([0., 0., 5.0], 1, &hits, Budget { maximum: 0.0, accumulated: 0.0, infinite: true });
    assert!(inf.continues);
}

#[test]
fn an_invalid_transform_or_ray_has_no_contact() {
    let proxy = Proxy {
        cache_index: 5,
        bone_token: 91,
        part: 1,
        shape: Shape::Sphere { radius: 1. },
        world: Affine([0.; 12]),
        ray_enabled: true,
    };
    let ray = Ray {
        origin: Vec3([0., 0., 2.]),
        direction: Vec3([0., 0., -1.]),
        maximum: 10.,
        previous_best: 10.,
        excluded_parts: 0,
    };
    assert!(matches!(
        refine(9, &[proxy], ray, Gate::Active),
        Refinement::Miss
    ));
    assert!(Shape::Sphere { radius: 1. }
        .intersect(Vec3([0.; 3]), Vec3([0.; 3]))
        .is_none());
    assert!(Shape::Sphere { radius: 1. }
        .intersect(Vec3([f64::NAN, 0., 0.]), ray.direction)
        .is_none());
}

#[test]
fn guided_motion_steers_toward_acquired_target_and_accelerates() {
    let mut state = guided::Guided::new([0., 1.5, 0.], [0., 0., 1.], 40.);
    let target = [3.0_f32, 1.5, 10.0];
    for _ in 0..10 {
        state.step(Some(target), 1.0 / 60.0, 0.08, 40., 80.);
    }
    assert!(state.position[0] > 0.0, "must steer toward +x target");
    assert!(state.position[2] > 5.0, "must advance forward");
    assert!(state.flight > 0.15);
}
