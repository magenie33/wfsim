use super::*;

#[test]
fn every_melee_slide_keeps_full_follow_through_and_valid_combo_duration() {
    let melee: Vec<_> = all().iter().filter(|s| s.weapon_type.as_str() == "melee").collect();
    assert!(melee.len() >= 1700);
    for s in melee {
        if s.form == "slide" {
            assert_eq!(s.attack.follow_through, Some(1.0), "{}: slide component keeps full damage", s.id);
        }
        if s.class != "beast_claws" && !s.class.contains("sentinel") {
            assert!(s.combo_duration_seconds > 0.0, "{}: combo duration must be positive", s.id);
        }
    }
}

#[test]
fn shared_melee_actions_and_trees_load_cleanly() {
    let (_, text) = crate::data::files_under("melee/").find(|(p, _)| *p == "melee/actions.yaml").unwrap();
    let catalog: serde_json::Value = serde_norway::from_str(text).unwrap();
    let actions = catalog["actions"].as_object().unwrap();
    let trees = catalog["trees"].as_object().unwrap();
    assert_eq!(actions.len(), 689);
    assert_eq!(trees.len(), 117);
}

#[test]
fn calibrated_weapon_clocks_and_packets_reach_melee_inputs() {
    for id in ["garuda_talons_heavy", "garuda_prime_talons_heavy", "valkyr_talons_heavy"] {
        let base = crate::model::WeaponBase::from_data(id, true, &[]);
        let p = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        assert_eq!(p.combo_script[0].windup_seconds, 0.75, "{id}: charge before the first input");
    }
    let base = crate::model::WeaponBase::from_data("caustacyst_heavy", true, &[]);
    let p = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    assert_eq!(p.combo_script[0].windup_seconds, 0.5);
    assert_eq!(base_panel("sun_and_moon_slide", false).follow_through, Some(1.0), "slides keep full damage");
    assert_eq!(spec("glaive_prime_charged_throw").unwrap().attack.radial.as_ref().unwrap().falloff_reduction, Some(0.0),
        "recall is not the bounce explosion's falloff consumer");
    let p = base_panel("corufell_prime_heavy", false);
    assert!((p.base_fire_rate - 65.0 / 60.0).abs() < 1e-9);
    assert_eq!(p.base_status_chance, 0.2, "the actual heavy projectile's status");
    assert_eq!(spec("sun_and_moon").unwrap().attack.follow_through, Some(0.55));
    assert_eq!(base_panel("guandao_prime", false).combo_duration_seconds, 6.0);
    assert_eq!(base_panel("pulmonars", false).combo_duration_seconds, 9.0);
    assert_eq!(base_panel("vitrica", false).combo_duration_seconds, 10.0);
    assert!(base_panel("xoris", false).combo_duration_seconds.is_infinite());
}
