use super::*;

#[test]
fn secondary_forms_load_with_valid_rates_and_resources() {
    let secondaries: Vec<_> = all().iter().filter(|s| s.weapon_type.as_str() == "secondary").collect();
    assert!(secondaries.len() >= 200);
    for s in secondaries {
        assert!(s.attack.fire_rate > 0.0 && s.attack.fire_rate.is_finite(), "{}", s.id);
    }
}

#[test]
fn secondary_components_and_resource_boundaries_reach_the_model() {
    for (id, rate, reload) in [("riot_848", 8.0, 1.24), ("efv_8_mars_alt", 1.5, 2.1),
        ("tenet_detron", 3.3333333333333335, 1.0)] {
        let p = base_panel(id, false);
        assert!((p.base_fire_rate - rate).abs() < 1e-8, "{id}: RPM");
        assert!((p.base_reload - reload).abs() < 1e-8, "{id}: reload");
    }
    let p = base_panel("scyotid_snare", false);
    assert_eq!(p.base_reload, 1.6, "magazine reload is not the toggle state's 0.01 s");
    assert_eq!(spec("scyotid_snare").unwrap().attack.ammo_cost, 4.0);
    let p = base_panel("tenet_plinx_charged", false);
    assert!(p.battery.is_none(), "full-clip composite does not borrow its parent's battery");
    assert_eq!(p.base_reload, 2.5);
    let orb = spec("grimoire_active").unwrap();
    assert_eq!(orb.magazine, Some(1.0));
    assert_eq!(orb.attack.damage["electricity"], 280.0);
    assert!(orb.attack.meter.is_some());
    let stug = spec("stug_incarnon").unwrap();
    assert_eq!(stug.attack.fire_rate, 2.5);
    assert_eq!(stug.attack.damage["corrosive"], 50.0, "attached damage, not zero launch damage");
    let coda = spec("coda_catabolyst").unwrap();
    let g = coda.attack.reload_grenade.as_ref().unwrap();
    assert_eq!((g.count, g.fan_deg), (3, 30.0));
    assert_eq!(base_panel("epitaph", false).charge_seconds, Some(0.36));
    assert_eq!(base_panel("efv_8_mars_alt", false).charge_seconds, Some(1.5));
}
