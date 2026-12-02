// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::rules::geometry::{eye::eye_aim, glaive, Affine, Shape, Vec3};

#[test]
fn forward_entries_and_exits_include_tangents_and_the_origin() {
    let capsule = Shape::Capsule { radius: 1., height: 2. };
    let sphere = Shape::Sphere { radius: 1. };
    for (shape, origin, direction, expected) in [
        (capsule, [-2., 0., 0.], [1., 0., 0.], Some((1., 3.))),
        (capsule, [0., 4., 0.], [0., -2., 0.], Some((1., 3.))),
        (capsule, [0., -4., 0.], [0., -2., 0.], None),
        (capsule, [0., 1., 0.], [0., 1., 0.], Some((0., 1.))),
        (capsule, [-2., 2., 0.], [1., 0., 0.], Some((2., 2.))),
        (sphere, [-2., -0., 0.], [1., 0., 0.], Some((1., 3.))),
        (sphere, [-2., 1., 0.], [1., 0., 0.], Some((2., 2.))),
        (sphere, [0., 0., 0.], [0., 0., 0.], None),
    ] {
        assert_eq!(shape.interval(Vec3(origin), Vec3(direction)), expected);
        assert_eq!(shape.intersect(Vec3(origin), Vec3(direction)), expected.map(|v| v.0));
    }
}

// Independent oracle for the ordered binary64 quadratic and clipping rules.
fn round_interval_reference(shape: Shape, origin: Vec3, direction: Vec3) -> Option<(f64, f64)> {
    fn dot([x, y, z]: [f64; 3], [dx, dy, dz]: [f64; 3]) -> f64 {
        (x * dx + y * dy) + z * dz
    }

    fn quadratic(a: f64, b: f64, c: f64) -> [Option<f64>; 2] {
        let d = b * b - 4.0 * a * c;
        if a == 0.0 || d < 0.0 {
            return [None, None];
        }
        let s = d.sqrt();
        [Some((-b - s) / (2.0 * a)), Some((-b + s) / (2.0 * a))]
    }

    let (radius, half) = match shape {
        Shape::Sphere { radius } => (radius, 0.0),
        Shape::Capsule { radius, height } => (radius, height * 0.5),
        Shape::Box { .. } => unreachable!(),
    };
    let [x, y, z] = origin.0;
    let [dx, dy, dz] = direction.0;
    let a = dot(direction.0, direction.0);
    if radius < 0.0 || half < 0.0 || a == 0.0 || !radius.is_finite() || !half.is_finite()
        || origin.0.into_iter().chain(direction.0).any(|v| !v.is_finite())
    {
        return None;
    }
    let rr = radius * radius;
    let nearest = [x, y - y.clamp(-half, half), z];
    let inside = dot(nearest, nearest) <= rr;
    let mut enter = f64::INFINITY;
    let mut exit = if inside { 0.0 } else { f64::NEG_INFINITY };
    let mut accept = |t| {
        enter = enter.min(t);
        exit = exit.max(t);
    };

    if half > 0.0 && !(y > half && dy >= 0.0 || y < -half && dy <= 0.0) {
        for t in quadratic(dx * dx + dz * dz, 2.0 * (x * dx + z * dz), x * x + z * z - rr)
            .into_iter().flatten()
        {
            if t >= 0.0 && (y + dy * t).abs() <= half {
                accept(t);
            }
        }
    }
    for (i, cap) in [-half, half].into_iter().enumerate() {
        if half == 0.0 && i == 1 && y != 0.0
            || half > 0.0 && (i == 0 && y > -half && dy >= 0.0 || i == 1 && y < half && dy <= 0.0)
        {
            continue;
        }
        let offset = [x, y - cap, z];
        for t in quadratic(a, 2.0 * dot(offset, direction.0), dot(offset, offset) - rr)
            .into_iter().flatten()
        {
            let py = y + dy * t;
            if t >= 0.0 && (half == 0.0 || i == 0 && py <= -half || i == 1 && py >= half) {
                accept(t);
            }
        }
    }
    if inside {
        Some((0.0, exit))
    } else {
        enter.is_finite().then_some((enter, exit))
    }
}

fn assert_round_matches_reference(shape: Shape, origin: Vec3, direction: Vec3) {
    let expected = round_interval_reference(shape, origin, direction);
    let bits = |(entry, exit): (f64, f64)| [entry.to_bits(), exit.to_bits()];
    assert_eq!(shape.interval(origin, direction).map(bits), expected.map(bits), "{shape:?} {origin:?} {direction:?}");
    assert_eq!(
        shape.intersect(origin, direction).map(f64::to_bits),
        expected.map(|(entry, _)| entry.to_bits()),
        "{shape:?} {origin:?} {direction:?}"
    );
}

#[test]
fn rounded_projected_miss_can_still_hit_a_cap() {
    let z = 1.0_f64.next_up().next_up();
    let c = (4.0 + z * z) - 1.0;
    assert!(16.0 - 4.0 * c < 0.0);
    let shape = Shape::Capsule { radius: 1.0, height: 4.0 };
    let origin = Vec3([-2.0, 0.0, z]);
    let direction = Vec3([1.0, 1.0, 0.0]);
    assert_eq!(round_interval_reference(shape, origin, direction), Some((2.0, 2.0)));
    assert_round_matches_reference(shape, origin, direction);
}

#[test]
fn round_queries_match_reference_at_binary64_edges() {
    let tiny = f64::from_bits(1);
    let huge = f64::MAX;
    for radius in [1.0, -0.0, tiny, 1e200, -1.0, f64::INFINITY, f64::NAN] {
        for shape in [
            Shape::Sphere { radius },
            Shape::Capsule { radius, height: 2.0 },
            Shape::Capsule { radius, height: -tiny },
            Shape::Capsule { radius, height: huge },
            Shape::Capsule { radius, height: -2.0 },
            Shape::Capsule { radius, height: f64::INFINITY },
            Shape::Capsule { radius, height: f64::NAN },
        ] {
            for (o, d) in [
                ([1.0, 0.0, -0.0], [-0.0, 1.0, 0.0]),
                ([-0.0, -0.0, -0.0], [1.0, 1.0, 1.0]),
                ([1.0, 1.0, -0.0], [-1.0, 0.0, 0.0]),
                ([1.0, -1.0, 0.0], [-1.0, -0.0, 0.0]),
                ([-1.0, 0.0, 0.0], [tiny, -0.0, 0.0]),
                ([0.0, 2.0, 0.0], [0.0, -2.0, 0.0]),
                ([0.0; 3], [1.0, 0.0, 0.0]),
                ([-2.0, 0.0, 0.0], [1e154, 0.0, 0.0]),
                ([0.0; 3], [huge, 0.0, 0.0]),
                ([huge, 0.0, 0.0], [-1.0, 0.0, 0.0]),
                ([0.0, huge, 0.0], [0.0, -1.0, 0.0]),
            ] {
                assert_round_matches_reference(shape, Vec3(o), Vec3(d));
            }
            for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                for axis in 0..3 {
                    let (mut o, mut d) = ([-2.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
                    o[axis] = bad;
                    assert_round_matches_reference(shape, Vec3(o), Vec3(d));
                    d[axis] = bad;
                    assert_round_matches_reference(shape, Vec3([-2.0, 0.0, 0.0]), Vec3(d));
                }
            }
        }
    }
}

#[test]
fn round_queries_match_reference_for_grazing_and_sheared_rays() {
    let inverse = Affine([1.5, 0.25, 0.1, 2.0, 0.1, 0.75, -0.3, 1.0, 0.2, 0.4, 2.0, -1.0])
        .inverse().unwrap();
    for shape in [Shape::Sphere { radius: 1.0 }, Shape::Capsule { radius: 1.0, height: 2.0 }] {
        for x in [-1.0, -2.0, -1e8, -1e15] {
            for y in [-2.0, -1.0, -0.0, 0.0, 1.0, 2.0] {
                for z in [1.0_f64.next_down(), 1.0, 1.0_f64.next_up()] {
                    for dy in [-0.5, -0.0, 0.5] {
                        let (origin, direction) = (Vec3([x, y, z]), Vec3([1.0, dy, 0.0]));
                        assert_round_matches_reference(shape, origin, direction);
                        assert_round_matches_reference(shape, inverse.point(origin), inverse.direction(direction));
                    }
                }
            }
        }
    }
}

#[test]
fn eye_projection_keeps_fire_origin_and_aim_basis_separate() {
    let eye = eye_aim(
        [0., 1.8, -3.],
        [0., 0., 1.],
        [0., 1.8, 10.],
        [0., 1.5, 0.],
        [0., 0., 1.],
        [0., 1., 0., 0.],
    );
    assert!((eye.target[2] - 10.0).abs() < 1e-4);
    assert!(eye.basis.iter().all(|v| v.is_finite()));
}

#[test]
fn glaive_query_descriptors_and_impact_selection_follow_motion_segment() {
    let start = [0., 1.5, 0.];
    let delta = [0., 0., 1.0];
    let ends: Vec<_> = glaive::query_ends(start, delta, [0., 0., 0., 1.], 0.02, false).collect();
    assert!(!ends.is_empty());
    assert!(ends.iter().all(|e| e[2] > start[2]));
    let hit = glaive::impact_record(
        delta,
        true,
        [([0., 1.5, 0.5], true, [0., 0., -1.])],
    );
    assert_eq!(hit, Some([0., 1.5, 0.5]));
    let rejected = glaive::impact_record(
        delta,
        true,
        [([0., 1.5, 0.5], false, [0., 0., -1.])],
    );
    assert_eq!(rejected, None);
}

#[test]
fn homing_uses_root_range_anchor_score_and_first_equal_candidate() {
    let score_a = glaive::candidate_score([0.; 3], [0., 0., 1.], [0., 0., 8.], [0., 1., 8.], 30., 0.9848077);
    let score_b = glaive::candidate_score([0.; 3], [0., 0., 1.], [0., 0., 12.], [0., 1., 12.], 30., 0.9848077);
    let out_of_range = glaive::candidate_score([0.; 3], [0., 0., 1.], [0., 0., 35.], [0., 1., 35.], 30., 0.9848077);
    assert!(score_a.is_some() && score_b.is_some());
    assert!(out_of_range.is_none());

    let mut checked = Vec::new();
    let winner = glaive::select_candidate(
        [(0_usize, 0.99_f32), (1, 0.99), (2, 0.95)],
        |id| {
            checked.push(id);
            id != 2
        },
    );
    assert_eq!(winner, Some(0), "first equal visible candidate wins");
    assert_eq!(checked, [0, 2]);
}
