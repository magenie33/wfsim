use super::*;

#[test]
fn scourge_primary_and_throw_forms_keep_radial_and_economy_boundaries() {
    for id in ["scourge", "scourge_prime", "scourge_thrown", "scourge_prime_thrown"] {
        let w = spec(id).unwrap();
        let p = base_panel(id, false);
        assert!(w.attack.fire_rate > 0.0, "{id}");
        assert!(p.base_crit_chance > 0.0 && p.base_status_chance > 0.0, "{id}");
        let radial = w.attack.radial.as_ref().unwrap();
        assert!(radial.radius_m > 0.0 && radial.damage.values().sum::<f64>() > 0.0, "{id}");
        assert!(!radial.takes_condition_overload, "{id}");
    }
    for id in ["scourge_thrown", "scourge_prime_thrown"] {
        let w = spec(id).unwrap();
        assert_eq!(w.magazine, Some(1.0), "{id}");
        assert!(w.attack.attractor_seconds.unwrap() > 0.0, "{id}");
        let bare = crate::model::WeaponBase::from_data(id, false, &[]);
        for aiming in [false, true] {
            let mut tenno = crate::data::tenno::default_tenno().clone();
            tenno.state.aiming = aiming;
            let p = crate::build::loadout::resolve_for(&bare, &[], crate::model::StackPolicy::Emergent, &tenno);
            let spread = p.spread.unwrap();
            assert!(spread.min_deg >= 0.0 && spread.max_deg >= spread.min_deg, "{id}: aim {aiming}");
        }
    }
}
