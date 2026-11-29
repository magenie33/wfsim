// SPDX-License-Identifier: AGPL-3.0-or-later
use super::super::guided::Guided;
use super::super::rotation::*;

#[test]
fn angular_smoothing_converges_and_wraps_into_canonical_range() {
    let mut velocity = [0.0_f32; 3];
    let mut current = [0.0_f32; 3];
    let desired = [0.2_f32, 0.5, 0.0];
    for _ in 0..30 {
        current = steer_euler(current, Some(desired), &mut velocity, 0.08, true, 1.0 / 60.0);
    }
    assert!((current[0] - desired[0]).abs() < 0.05);
    assert!((current[1] - desired[1]).abs() < 0.05);
    let wrapped = canonical_euler([200.0, -200.0, 0.0]);
    for angle in wrapped {
        assert!(angle.abs() <= 180.0 + 1e-4);
    }
}

#[test]
fn guided_step_with_world_advances_position_and_flight_time() {
    let mut state = Guided::new([0., 1.5, 0.], [0., 0., 1.], 40.);
    let world_orientation = state.orientation;
    state.step_with_world(Some([1.0, 1.5, 10.0]), 1.0 / 60.0, 0.08, 40., 80., world_orientation);
    assert!(state.position[2] > 0.5);
    assert!(state.position.iter().all(|v| v.is_finite()));
}

#[test]
fn rotation_polynomials_and_transforms_round_trip() {
    for angle in [-1.2_f32, -0.5, 0.0, 0.4, 1.1] {
        let (s, c) = sin_cos(angle);
        assert!((s - angle.sin()).abs() < 1e-5);
        assert!((c - angle.cos()).abs() < 1e-5);
        assert!((asin(s) - angle).abs() < 1e-4);
    }
    let euler = [0.25_f32, -0.4, 0.1];
    let q = euler_to_quaternion(euler);
    let back_q = quaternion_to_euler(q);
    let basis = euler_to_basis(euler);
    let back_b = basis_to_euler(basis);
    let dir = quaternion_direction(q);
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    assert!((len - 1.0).abs() < 1e-4);
    for i in 0..3 {
        assert!((back_q[i] - euler[i]).abs() < 1e-3);
        assert!((back_b[i] - euler[i]).abs() < 1e-3);
    }
    assert!((reciprocal_sqrt(4.0) - 0.5).abs() < 1e-4);
    let la = look_at([0., 0., 0., 0.], [0., 0., 1., 0.], [0., 1., 0., 0.]);
    assert!(la.iter().all(|v| v.is_finite()));
}

#[test]
fn nonfinite_angles_do_not_index_the_finite_atan_table() {
    assert!(atan2(f32::NAN, 1.).is_nan());
    assert!(atan2(1., f32::NAN).is_nan());
    assert_eq!(atan2(f32::INFINITY, f32::INFINITY).to_bits(), 0x3f490fdb);
    assert_eq!(
        atan2(f32::NEG_INFINITY, f32::NEG_INFINITY).to_bits(),
        0xc016cbe4
    );
}
