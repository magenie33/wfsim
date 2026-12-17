use super::*;

#[test]
#[wfsim_gas_macro::metered]
fn operation_combinations_preserve_ordering_and_rounding() {
    let mut scalar = NativeScalar::new(100.0);
    scalar.push(OperationType::ADD_BASE, 20.0);
    scalar.push(OperationType::STACKING_MULTIPLY, 0.5);
    scalar.push(OperationType::MULTIPLY, 2.0);
    scalar.push(OperationType::ADD, 10.0);
    assert_eq!(scalar.value(false), 380.0);

    let mut overridden = NativeScalar::new(100.0);
    overridden.push(OperationType::STACKING_MULTIPLY, 1.0);
    overridden.push(OperationType::SET, 42.4);
    assert_eq!(overridden.value(false), 42.4);
    assert_eq!(overridden.value(true), 42.0);

    assert_eq!(UpgradeType::AVATAR_SHIELD_MAX.0, 140);
    assert_eq!(UpgradeType::WEAPON_PROC_CHANCE_BONUS_NON_WEAKPOINT.0, 369);
    assert_eq!(UpgradeType::WEAPON_PROC_CHANCE_BONUS_WEAKPOINT.0, 370);
    assert_eq!(UpgradeType::WEAPON_PROC_ON_PROC_CHANCE.0, 373);
}

#[test]
#[wfsim_gas_macro::metered]
fn mutating_source_materialization_and_returned_queries_keep_distinct_state() {
    let entry = UpgradeEntry { UpgradeType: UpgradeType::WEAPON_PROC_DAMAGE,
        OperationType: OperationType::STACKING_MULTIPLY, Value: 0.5 };
    let mut parent = NativeScalar::new(100.0);
    parent.install_selected(entry.UpgradeType, [entry], ScalarMutation::Materialize);
    assert_eq!(parent.base(), 150.0);
    assert!(!parent.has_operations());
    let child = parent;
    assert_eq!(child.query_selected(entry.UpgradeType, [entry], false), 225.0);
    assert_eq!(child.base(), 150.0);
    assert!(!child.has_operations());
    let mut pending = NativeScalar::new(100.0);
    pending.install_selected(entry.UpgradeType, [entry], ScalarMutation::RetainOperations);
    assert_eq!(pending.base(), 100.0);
    assert!(pending.has_operations());
    assert_eq!(pending.query_selected(entry.UpgradeType, [entry], false), 150.0);
    assert_eq!(pending.value(false), 150.0);
    pending.push(OperationType::SET, 0.0);
    assert_eq!(pending.value(false), 0.0);
}

#[test]
#[wfsim_gas_macro::metered]
fn neutral_contributions_do_not_install_operation_state_but_set_zero_does() {
    let mut scalar = NativeScalar::new(100.0);
    scalar.push(OperationType::ADD, -0.0);
    scalar.push(OperationType::ADD_BASE, 0.0);
    scalar.push(OperationType::STACKING_MULTIPLY, 0.0);
    scalar.push(OperationType::MULTIPLY, 1.0);
    assert!(!scalar.has_operations());
    scalar.push(OperationType::SET, 0.0);
    assert!(scalar.has_operations());
}

#[test]
#[wfsim_gas_macro::metered]
fn proc_filtered_queries_filter_by_mask_for_parent_and_child() {
    let heat = crate::rules::status::ProcType::new(3).unwrap();
    let slash = crate::rules::status::ProcType::new(2).unwrap();
    let entry = ProcFilteredUpgrade {
        entry: UpgradeEntry { UpgradeType: UpgradeType::WEAPON_PROC_DAMAGE,
            OperationType: OperationType::STACKING_MULTIPLY, Value: 0.6 },
        proc_mask: 1 << 3,
    };
    let mut scalar = NativeScalar::new(100.0);
    scalar.install_selected(entry.entry.UpgradeType, entry.for_proc(heat), ScalarMutation::Materialize);
    assert_eq!(scalar.value(false), 160.0);
    assert_eq!(scalar.query_selected(entry.entry.UpgradeType, entry.for_proc(slash), false), 160.0);
    assert_eq!(scalar.query_selected(entry.entry.UpgradeType, entry.for_proc(heat), false), 256.0);
}

#[test]
#[wfsim_gas_macro::metered]
fn source_fields_and_stat_selection_keep_upgrade_identity() {
    let entry: UpgradeEntry = serde_json::from_str(r#"{"UpgradeType":140,"OperationType":"MULTIPLY","Value":1.58114}"#).unwrap();
    assert_eq!(entry.UpgradeType, UpgradeType::AVATAR_SHIELD_MAX);
    assert_eq!(query(UpgradeType::AVATAR_SHIELD_MAX, 120.0, [entry], true), 190.0);
    assert_eq!(query(UpgradeType::AVATAR_OVERGUARD_MAX, 120.0, [entry], true), 120.0);
    let encoded = serde_json::to_value(entry).unwrap();
    assert!(encoded.get("OperationType").is_some());
    assert!(encoded.get("operation_type").is_none());
}

#[test]
#[wfsim_gas_macro::metered]
fn integer_conversion_preserves_sentinel_and_negative_floor() {
    assert_eq!(round_integer(-1.6), -2.0);
    assert_eq!(round_integer(-1.5), -1.0);
    assert_eq!(round_integer(2147483648.0), 2147483648.0);
    assert_eq!(round_integer(f32::INFINITY), f32::INFINITY);
    assert!(round_integer(f32::NAN).is_nan());
}

#[test]
#[wfsim_gas_macro::metered]
fn ammo_ceiling_beats_lower_bounds_but_explicit_set_wins() {
    use OperationType::{SET, SET_MAX, SET_MIN};
    for first in [true, false] {
        for (op, expected) in [(SET_MIN, 0.), (SET, 1.)] {
            let mut acc = Accumulator::default();
            if first { acc.push(SET_MAX, 0.); }
            acc.push(op, 1.);
            if !first { acc.push(SET_MAX, 0.); }
            assert_eq!(acc.apply(0.5, false), expected);
        }
    }
}
