use super::*;

#[test]
fn enemy_hit_proxies_have_valid_weakness_and_multipliers() {
    let enemies = crate::data::enemies::all();
    let with_proxies: Vec<_> = enemies.iter().filter(|e| !e.hit_proxies.is_empty()).collect();
    assert!(!with_proxies.is_empty());
    for enemy in with_proxies {
        for proxy in &enemy.hit_proxies {
            assert!(proxy.weakness.is_finite(), "{}", enemy.id);
            assert!(proxy.damage_multiplier.is_none_or(|m| m > 0.0 && m.is_finite()), "{}", enemy.id);
        }
    }
}

#[test]
fn magnetic_weakness_follows_each_form_and_the_shared_fight_constructor() {
    use crate::build::loadout::resolve;
    use crate::fight::FightParams;
    for id in ["laetum", "laetum_incarnon", "phantasma_prime", "phantasma_prime_charged"] {
        let base = WeaponBase::from_data(id, true, &[]);
        let expected = if id.starts_with("laetum") { 0.5 } else { 0.2 };
        let panel = resolve(&base, &[], crate::model::StackPolicy::AssumedMax);
        let params = FightParams::from_panel(&panel, &crate::arena::Arena::training(1.0),
            &crate::data::arcanes::ArcaneFx::none());
        assert_eq!(params.weakness_bonus, Some(expected), "{id}");
    }
}
