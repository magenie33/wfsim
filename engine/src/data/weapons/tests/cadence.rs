use super::*;
use crate::model::RefireRule;

#[test]
fn refire_profiles_preserve_semi_auto_and_rate_rules() {
    assert_eq!(spec("braton_prime").unwrap().attack.refire, RefireRule::Rate);
    assert_eq!(RefireRule::SemiAutomatic { skip_wait_on_empty: true }.interval(20.0, true), 0.0);
    assert!(RefireRule::SemiAutomatic { skip_wait_on_empty: false }.interval(20.0, true) > 0.0);
    for rpm in [60.0_f32, 300.0, 600.0, 1200.0] {
        let rate = f64::from(rpm * (1.0_f32 / 60.0));
        let clocked = RefireRule::NativeRate.clock_rate(rate);
        assert!(clocked > 0.0 && clocked.is_finite());
        let interval = RefireRule::NativeRate.interval(rate, false);
        assert!((interval * clocked - 1.0).abs() < 1e-5, "{rpm}");
        let semi = RefireRule::SemiAutomatic { skip_wait_on_empty: false }.interval(rate, false);
        assert!(semi >= interval - 1e-6, "{rpm}");
    }
}

#[test]
fn beast_claws_have_valid_base_stats_and_slot_restrictions() {
    let claws: Vec<_> = all().iter().filter(|w| w.class == "beast_claws").collect();
    assert_eq!(claws.len(), 17);
    for w in claws {
        let panel = base_panel(&w.id, false);
        assert!(panel.base_vector.total() > 0.0, "{}", w.id);
        assert!(panel.base_crit_chance > 0.0 && panel.base_crit_damage >= 1.5, "{}", w.id);
        assert!(panel.base_status_chance > 0.0, "{}", w.id);
        assert!(!crate::data::weapons::has_exilus_slot(&w.id), "{}", w.id);
        assert!(crate::data::weapons::arcane_pools(&w.id).is_empty(), "{}", w.id);
        assert!(w.no_riven, "{}", w.id);
        assert!(crate::build::rivens::class_for_weapon(&w.id).is_none(), "{}", w.id);
        let assumed = w.attack.refire.assumed_interval().unwrap();
        assert!((1.0..1.2).contains(&assumed), "{}: {assumed}", w.id);
    }
    let kavat = spec("adarza_claws").unwrap().attack.refire.assumed_interval().unwrap();
    let kubrow = spec("chesa_claws").unwrap().attack.refire.assumed_interval().unwrap();
    assert!(kavat > 1.13 && kavat < 1.14);
    assert_eq!(kubrow, 1.0);
}

#[test]
fn claw_cards_apply_damage_crit_and_conversion_without_a_second_damage_formula() {
    use crate::build::loadout::resolve;
    use crate::model::StackPolicy;
    use crate::rules::damage::DamageType as D;
    let pool = crate::data::mods::pool_for_weapon("adarza_claws");
    let pick = |id: &str| pool.iter().find(|m| m.id == id).unwrap();
    let base = base_panel("adarza_claws", false);
    let p = resolve(&base, &[pick("maul"), pick("bite")], StackPolicy::BaseOnly);
    assert!(crate::rules::upgrades::near_f32(p.damage.total(), 90.0 * 4.3));
    assert!(crate::rules::upgrades::near_f32(p.crit_chance, 0.3 * 4.3));
    assert!(crate::rules::upgrades::near_f32(p.crit_damage, crate::rules::damage::quantize_base_crit_damage(2.5) * 3.2));
    let p = resolve(&base, &[pick("brute_conditioning")], StackPolicy::BaseOnly);
    assert!(crate::rules::upgrades::near_f32(p.damage.get(D::Impact), 90.0 * 4.85));
    assert_eq!(p.damage.get(D::Slash), 0.0);
    assert_eq!(p.damage.get(D::Puncture), 0.0);
    let base = base_panel("panzer_claws", false);
    let p = resolve(&base, &[pick("frost_jaw"), pick("burning_claws")], StackPolicy::BaseOnly);
    assert_eq!(p.damage.get(D::Viral), 0.0, "both elemental masks convert after coalescing");
    assert!(crate::rules::upgrades::near_f32(p.damage.get(D::Heat), 45.0 + 90.0 * 0.6 + 90.0 * 3.3));
    assert_eq!(p.damage.get(D::Slash), 45.0);
    let p = resolve(&base, &[pick("cull_the_weak"), pick("immunity_resistance")], StackPolicy::BaseOnly);
    assert_eq!(p.noncrit_bonus, Some((1.0, 2.4)));
    assert!(crate::rules::upgrades::near_f32(p.co_per_type, 0.6));
    assert_eq!(p.status_damage_multiplier, 1.5);
}
