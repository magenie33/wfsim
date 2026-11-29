use super::*;

#[test]
#[wfsim_gas_macro::metered]
fn critical_rolls_and_factors_follow_tier_formula() {
    assert_eq!(roll(0.0, 0, &mut NativeRng::new(1)), 0);
    assert_eq!(roll(1.0, 0, &mut NativeRng::new(1)), 1);
    assert_eq!(roll(2.0, 0, &mut NativeRng::new(1)), 2);
    assert_eq!(roll(3.0, 0, &mut NativeRng::new(1)), 3);
    assert_eq!(roll(0.0, 2, &mut NativeRng::new(1)), 2);
    assert_eq!(factor(0, 2.5), 1.0);
    assert_eq!(factor(1, 2.5), 2.5);
    assert_eq!(factor(2, 2.5), 4.0);
    assert_eq!(factor(3, 2.5), 5.5);
    assert_eq!(apply_factor(100.0, factor(2, 2.5)), 400.0);
}

#[test]
#[wfsim_gas_macro::metered]
fn quantizer_and_low_critical_factors_preserve_step_precision() {
    assert!((quantize(2.0) - 2.0).abs() < 1e-3);
    assert!((quantize(2.2) - 2.2).abs() < 0.01);
    assert!(factor(1, 0.5) < 1.0);
    assert!(apply_factor(100.0, factor(1, 0.5)) < 100.0);
}

#[test]
#[wfsim_gas_macro::metered]
fn critical_roll_keeps_byte_conversion_and_inclusive_discrete_boundary() {
    assert_eq!(roll(256.0, 0, &mut NativeRng::new(0)), 0);
    assert_eq!(roll(257.0, 0, &mut NativeRng::new(0)), 1);
    let mut probe = NativeRng::new(0);
    let fraction = probe.unit();
    let mut rng = NativeRng::new(0);
    assert_eq!(roll(fraction, 0, &mut rng), 1);
    assert_eq!(rng.state(), probe.state());
}

#[test]
#[wfsim_gas_macro::metered]
fn selected_and_live_critical_operations_fold_additively_with_flat_bonus() {
    let inputs = CriticalInputs::selected(0.3, 2.5, 1.5, 1.2, 0.0, 0.0);
    assert!((inputs.chance(0.5, 0.1) - (0.3 * (1.0 + 1.5 + 0.5) + 0.1)).abs() < 1e-6);
    assert!((inputs.damage(0.3, 0.8, 0.5) - (2.5 * (1.0 + 1.2 + 0.8) + 0.5)).abs() < 1e-6);
}

#[test]
#[wfsim_gas_macro::metered]
fn conditional_base_is_selected_before_static_and_live_damage_operations() {
    let inputs = CriticalInputs::selected(0.32, 5.0, 0.0, 1.0, 0.0, 0.0)
        .with_damage_gate(2.0, 0.4, 1.0, 0.0);
    assert_eq!(inputs.damage(0.32, 1.0, 0.5), 15.5);
    assert_eq!(inputs.damage(0.4, 1.0, 0.5), 6.5);
    assert_eq!(inputs.damage(0.5, 1.0, 0.5), 6.5);
}

#[test]
#[wfsim_gas_macro::metered]
fn supplying_chance_preserves_the_independent_pending_damage_query() {
    let mut inputs = CriticalInputs::selected(0.32, 2.0, 1.5, 1.0, 0.0, 0.0);
    inputs.set_supplied_chance(1.0, 0.0);
    assert_eq!(inputs.chance(100.0, 0.0), 1.0);
    assert_eq!(inputs.damage(1.0, 0.5, 0.25), 5.25);
    inputs.set_supplied_damage(3.0, 2.0, None);
    assert_eq!(inputs.chance(0.0, 0.0), 1.0);
    assert_eq!(inputs.damage(1.0, 0.5, 0.25), 4.25);
}
