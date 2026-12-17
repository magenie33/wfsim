use super::*;
use crate::rules::rng::NativeRng;
use crate::rules::upgrades::{Accumulator, OperationType};

#[wfsim_gas_macro::metered]
fn probability(state: &ConditionalState, chance: f32) -> f32 {
    let mut accumulator = Accumulator::default();
    accumulator.push(OperationType::ADD, chance);
    if state.active { accumulator.push(OperationType::SET, 0.0); }
    accumulator.apply(0.0, false)
}

#[test]
#[wfsim_gas_macro::metered]
fn ranked_upgrade_linear_scaling_and_unlock_offsets() {
    let spec: RankedUpgrade = serde_json::from_str(
        r#"{"UpgradeType":253,"OperationType":"STACKING_MULTIPLY","Value":0.15,"FusionPowerStep":0,"FusionPowerCurve":"QC_LINEAR"}"#
    ).unwrap();
    for locked in 0..2 {
        assert!(spec.unlocked_value(locked, 10, 2).is_none());
    }
    let r0 = spec.unlocked_value(0, 10, 0).unwrap();
    let r5 = spec.unlocked_value(5, 10, 0).unwrap();
    let r10 = spec.unlocked_value(10, 10, 0).unwrap();
    assert!((r0 - 0.15).abs() < 1e-6);
    assert!((r5 - 0.90).abs() < 1e-6);
    assert!((r10 - 1.65).abs() < 1e-6);
}

#[test]
#[wfsim_gas_macro::metered]
fn conditional_parameters_scale_chance_duration_and_stacks() {
    let spec: ConditionalParameters = serde_json::from_str(
        r#"{"UpgradeChance":0.1,"UpgradeChanceScalePerRank":0.1,"ChanceScalesWithRank":true,"UpgradeDuration":2.0,"DurationScalesWithRank":true,"MaxConditionalStacks":1,"MaxConditionalStacksFusionStep":1}"#
    ).unwrap();
    let low = spec.at(0);
    let high = spec.at(3);
    assert!(high.chance > low.chance);
    assert!(high.duration_seconds > low.duration_seconds);
    assert!(high.max_stacks > low.max_stacks);
}

#[test]
#[wfsim_gas_macro::metered]
fn encumber_sampler_respects_probability_and_updates_counters() {
    let mut zero = ProcCounters::default();
    zero.add(ProcType::new(0).unwrap(), 1);
    let mut rng = NativeRng::new(42);
    assert!(!zero.encumber(0.0, 0x1fff, &mut rng));
    assert_eq!(zero.types().count(), 1);

    let mut always = ProcCounters::default();
    always.add(ProcType::new(0).unwrap(), 1);
    assert!(always.encumber(1.0, 0x1fff, &mut rng));
    assert_eq!(always.types().count(), 2);
}

#[test]
#[wfsim_gas_macro::metered]
fn derived_packet_preserves_scalar_and_resets_location_state() {
    for part in [HitPart::BODY, HitPart::HEAD, HitPart::ANY_PART] {
        let mut incoming = DamageData::new(250.5_f32);
        incoming.part = part;
        incoming.position = [1.0, 2.0, 3.0, 1.0];
        incoming.selected_proxy = Some(2);
        let copied = incoming.derived_packet();
        assert_eq!(copied.scalar.to_bits(), 250.5_f32.to_bits());
        assert_eq!(copied.part, HitPart::UNSPECIFIED);
        assert_eq!(copied.position, [0.0; 4]);
        assert_eq!(copied.selected_proxy, None);
    }
}

#[test]
#[wfsim_gas_macro::metered]
fn conditional_state_blocks_reproc_until_cooldown_expires() {
    let chance = 1.0_f32;
    let mut state = ConditionalState::default();
    let mut random = NativeRng::new(7);
    assert_eq!(probability(&state, chance), 1.0);
    let mut counters = ProcCounters::default();
    counters.add(ProcType::new(10).unwrap(), 1);
    assert!(counters.encumber(probability(&state, chance), 0x1fff, &mut random));
    assert!(state.activate(ConditionalUpgrade { CanReproc: false, UpgradeDuration: 1.0, ..ConditionalUpgrade::default() }));
    assert_eq!(probability(&state, chance), 0.0);
    state.update(0.5);
    assert_eq!(probability(&state, chance), 0.0);
    state.update(0.6);
    assert_eq!(probability(&state, chance), 1.0);
}

#[test]
#[wfsim_gas_macro::metered]
fn encumber_uses_the_native_candidate_draw_before_origin_filtering() {
    // R83 extra.json, candidates Electricity, Toxin and Gas.
    let toxin = ProcType::new(6).unwrap();
    for (seed, extra) in [(1, false), (15, true)] {
        let mut packet = DamageData::new(1.0_f32);
        packet.origin_proc = Some(toxin);
        packet.procs.set_forced(toxin);
        let mut rng = NativeRng::new(seed);
        assert_eq!(packet.procs.encumber(0.04, (1 << 5) | (1 << 6) | (1 << 9), &mut rng), extra);
        packet.evaluate_default_procs(false);
        assert_eq!(packet.procs.count(toxin), 1 + u8::from(extra));
    }
}
