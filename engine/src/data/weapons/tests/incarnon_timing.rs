use super::*;

#[test]
fn incarnon_transitions_scale_with_reload_speed_and_match_cycle_downtime() {
    let arena = crate::arena::Arena::training(60.0);
    let arcane = crate::data::arcanes::ArcaneFx::none();
    let mut checked = 0;
    for form in all().iter().filter(|s| s.form == "incarnon" && s.gauge_form.is_some()) {
        let base_spec = spec(form.transforms_from.as_deref().unwrap()).unwrap();
        let raw = WeaponBase::from_data(&form.id, true, &[]);
        let gauge = raw.gauge_form.unwrap();
        assert!(gauge.transmute_in > 0.0 && gauge.transmute_in.is_finite(), "{} entry", form.id);
        assert!(gauge.transmute_out > 0.0 && gauge.transmute_out.is_finite(), "{} exit", form.id);
        assert_eq!(raw.base_reload, gauge.transmute_in + gauge.transmute_out, "{} full cycle", form.id);
        let base = WeaponBase::from_data(&base_spec.id, true, &[]);
        let normal = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        let mut transformed = crate::build::loadout::resolve(&raw, &[], crate::model::StackPolicy::Emergent);
        for speed_bonus in [0.0, 0.5] {
            transformed.reload_bonus = speed_bonus;
            let params = crate::fight::FightParams::incarnon_cycle_from_panels(
                &transformed, &normal, false, crate::fight::LockMode::Initial(0), &arena, &arcane,
            );
            let cycle = params.cycle.unwrap();
            assert_eq!(cycle.transmute_seconds, gauge.transmute_in / (1.0 + speed_bonus));
            assert_eq!(cycle.transmute_out_seconds, gauge.transmute_out / (1.0 + speed_bonus));
        }
        checked += 1;
    }
    assert!(checked > 0, "must cover playable Incarnon forms");
    let torid = WeaponBase::from_data("torid_incarnon", true, &[]).gauge_form.unwrap();
    assert_eq!((torid.transmute_in, torid.transmute_out), (1.4, 0.6));
}
