use super::*;

#[test]
fn ranked_mod_effects_compile_for_every_declared_rank() {
    let mut checked = 0;
    for (_, text) in crate::data::files_under("mods/") {
        let raw: ModFile = serde_norway::from_str(text).unwrap();
        for eff in &raw.effects {
            if eff.get("UpgradeType").is_none() {
                continue;
            }
            for rank in 0..=raw.max_rank {
                let compiled = effect_at_rank(eff, rank, raw.max_rank);
                assert!(effect(&raw.id, &compiled).is_some(), "{} rank {rank} must compile", raw.id);
                assert!(n(&compiled, "rankMax").unwrap().is_finite());
                checked += 1;
            }
        }
    }
    assert!(checked > 800);
}

#[test]
fn serration_pool_and_lower_ranks_use_exact_rank_scaling() {
    let pool = class_pool("rifle");
    let card = pool.iter().find(|m| m.id == "serration").unwrap();
    let amount = |m: &ModDef| match m.effects[0] {
        ModEffect::BaseDamage(v) => v,
        ref other => panic!("Serration consumer {other:?}"),
    };
    assert_eq!(amount(card), 1.649999976158142);
    let source_base: f32 = "0.15000001".parse().unwrap();
    assert_ne!(amount(card) as f32, source_base * 11.0_f32);
    assert_eq!(amount(&at_rank("serration@5").unwrap()), 0.8999999761581421);
}

#[test]
#[should_panic(expected = "authoritative rank inputs")]
fn ranked_mods_reject_a_second_rank_value_source() {
    let e: Value = serde_norway::from_str("kind: base_damage_bonus\nUpgradeType: 253\nOperationType: STACKING_MULTIPLY\nValue: 0.15000001\nFusionPowerStep: 0\nFusionPowerCurve: QC_LINEAR\nrankMax: 1.65\n").unwrap();
    effect_at_rank(&e, 10, 10);
}
