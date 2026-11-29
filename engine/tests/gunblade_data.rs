// SPDX-License-Identifier: AGPL-3.0-or-later
use wfsim_engine::data::weapons;
use wfsim_engine::model::{FormKind, MeleeEventKind};

#[test]
fn gunblade_heavies_use_ranged_profiles_and_firing_markers() {
    type GunbladeCase<'a> = (&'a str, f64, f64, f64, f64, &'a [(&'a str, f64)]);
    let cases: &[GunbladeCase<'_>] = &[
        ("redeemer", 10.0, 0.1, 1.8, 0.066, &[("blast", 30.0)]),
        ("redeemer_prime", 10.0, 0.24, 2.2, 0.09, &[("blast", 80.0)]),
        ("sarpa", 1.0, 0.14, 2.0, 0.28, &[("impact", 3.5), ("puncture", 10.5), ("slash", 21.0)]),
        ("stropha", 1.0, 0.3, 2.4, 0.14, &[("impact", 700.0)]),
        ("vastilok", 9.0, 0.19, 1.7, 0.1033, &[("impact", 8.97), ("puncture", 10.35), ("slash", 49.68)]),
    ];
    for &(id, multishot, crit_chance, crit_multiplier, status_chance, damage) in cases {
        let heavy_id = format!("{id}_heavy");
        let heavy = weapons::all().iter().find(|w| w.id == heavy_id).unwrap();
        assert_eq!(heavy.form_kind(), FormKind::Heavy, "{id}");
        assert_eq!(heavy.group(), id);
        let attack = &heavy.attack;
        assert!(attack.spends_combo, "{id}");
        assert!(attack.follow_through.is_none(), "{id} shoots instead of sweeping");
        assert_eq!(attack.range_m.as_ref().unwrap().metres(), if id == "stropha" { 17.0 } else { 300.0 });
        assert_eq!(attack.multishot, multishot, "{id}");
        assert_eq!(attack.status_chance, status_chance, "{id}");
        assert_eq!(attack.crit_chance, crit_chance, "{id}");
        assert_eq!(attack.crit_multiplier, crit_multiplier, "{id}");
        for &(name, amount) in damage {
            assert_eq!(attack.damage[name], amount, "{id} {name}");
        }
        let script = &attack.combo_script;
        let shots_per_input = if id == "sarpa" { 5 } else { 1 };
        assert_eq!(script.len(), 2 * shots_per_input);
        assert_eq!(script.iter().filter(|h| h.ends_input()).count(), 2);
        for input in 0..2 {
            let first = &script[input * shots_per_input];
            assert!(first.hit_delay_seconds.unwrap() > 0.0, "{id}");
            for (n, shot) in script[input * shots_per_input..(input + 1) * shots_per_input].iter().enumerate() {
                assert!(matches!(shot.event_timing.unwrap().kind, MeleeEventKind::Ranged));
                assert!(shot.multiplier > 0.0, "{id}");
                assert_eq!(shot.combo_points, 0.0);
                assert_eq!(shot.impact_multiplier, 1.25);
                assert_eq!(shot.puncture_multiplier, 1.25);
                assert_eq!(shot.slash_multiplier, 1.25);
                if n > 0 {
                    assert!((shot.hit_delay_seconds.unwrap() - 0.05).abs() < 1e-10);
                }
            }
        }
    }
}

#[test]
fn stropha_heavy_keeps_its_projectile_rules() {
    let heavy = weapons::all().iter().find(|w| w.id == "stropha_heavy").unwrap();
    assert_eq!(heavy.headshot_multiplier, Some(1.0));
    assert!(heavy.attack.infinite_body_punch_through);
    assert_eq!(heavy.attack.projectile_speed_mps, Some(120.0));
    assert_eq!(heavy.attack.multishot, 1.0);
}
