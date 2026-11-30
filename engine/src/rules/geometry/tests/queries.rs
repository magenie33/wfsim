// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::rules::geometry::{eye::eye_aim, glaive};

#[test]
fn forward_entries_and_exits_include_tangents_and_the_origin() {
    use crate::rules::geometry::{Shape, Vec3};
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
