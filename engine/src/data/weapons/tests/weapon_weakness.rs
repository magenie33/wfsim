use super::*;

#[test]
fn weapon_weakness_reaches_resolved_panel_and_shared_fight() {
    for (id, expected) in [
        ("laetum", 0.5),
        ("laetum_incarnon", 0.5),
        ("ocucor", 0.2),
        ("phantasma_prime", 0.2),
        ("arbucep", 0.2),
        ("larkspur_prime", 0.2),
        ("larkspur_prime_charged", 0.2),
        ("morgha_alt", 0.2),
        ("kuva_nukor", 0.0),
        ("skana", 0.0),
    ] {
        let base = WeaponBase::from_data(id, true, &[]);
        assert_eq!(base.weakness_bonus, Some(expected), "{id}");
        let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        let params = crate::fight::FightParams::from_panel(&panel,
            &crate::arena::Arena::training(1.0), &crate::data::arcanes::ArcaneFx::none());
        assert_eq!(panel.weakness_bonus, Some(expected), "{id}");
        assert_eq!(params.weakness_bonus, Some(expected), "{id}");
    }
}
