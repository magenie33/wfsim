// SPDX-License-Identifier: AGPL-3.0-or-later
use super::phase2_guns_orbs::{build_weapon_fight, strip_crit};
use super::*;
use crate::data::{mods, weapons::kitguns};
use crate::model::{StackPolicy, WeaponBase};

fn assembled(id: &str, grip: &str, loader: &str) -> WeaponBase {
    let a = kitguns::assembly_of(id, grip, loader).unwrap();
    WeaponBase::from_data_assembled(id, false, &[], Some(&a.into()))
}

#[test]
fn secondary_parts_price_each_packet_before_rounding() {
    let mut counts = (0, 0);
    for (grip, delta) in [
        ("gibber", -24.),
        ("ramble", -12.),
        ("ulnaris", 8.),
        ("lovetap", 24.),
        ("haymaker", 48.),
    ] {
        let t = assembled("tombfinger_secondary", grip, "arcroid");
        for (ty, base) in [
            (DamageType::Impact, 16.),
            (DamageType::Puncture, 9.),
            (DamageType::Radiation, 18.),
        ] {
            assert!((t.base_vector.get(ty) - base - delta / 3.).abs() < 1e-9);
        }
        assert!((t.base_vector.total() - 43. - delta).abs() < 1e-9);
        assert_eq!(t.radial.unwrap().base_vector.total(), 41. + delta);
        for l in kitguns::loaders() {
            let s = assembled("sporelacer_secondary", grip, &l.id);
            let cm = 3. + l.crit_multiplier;
            assert_eq!(s.base_crit_damage, cm);
            assert_eq!(s.radial.unwrap().base_crit_damage, cm);
            let c = s.cluster.unwrap();
            for (part, amount) in [(c.contact, 9.), (c.blast, 33.)] {
                assert_eq!(
                    (
                        part.base_crit_chance,
                        part.base_crit_damage,
                        part.base_vector.total()
                    ),
                    (0., 1., amount)
                );
            }
            counts.0 += 1;
            if l.magazine == "high" {
                assert_eq!(
                    assembled("rattleguts_secondary", grip, &l.id).magazine_size,
                    67.
                );
                counts.1 += 1;
            }
        }
    }
    assert_eq!(counts, (100, 25));
}

#[test]
fn flat_floor_precedes_damage_upgrades() {
    for (grip, base) in [("haymaker", 460.), ("gibber", 160.)] {
        let w = assembled("catchmoon_secondary", grip, "arcroid");
        let f = crate::model::Falloff::from_spec(w.falloff.as_ref().unwrap(), 1.);
        for (d, expected) in [(8., base), (12., base * 0.5), (16., 10.), (17., 10.)] {
            for scale in [1., 2.] {
                assert!(
                    (w.base_vector.total() * scale * f.factor(d) - expected * scale).abs() < 1e-9
                );
            }
        }
    }
}

#[test]
fn projectile_children_own_their_stats_and_curves() {
    let k = build_weapon_fight("kulstar", &[], &[], 1.);
    let r = k.radial.unwrap();
    let c = k.cluster.unwrap();
    assert_eq!(c.count, 3.);
    assert!((300. * r.falloff_at(2.) - 225.00745).abs() < 0.0001);
    assert_eq!(r.falloff_at(3.95), 0.);
    assert_eq!(c.blast.falloff_at(2.), 0.5);
    assert!((90. * c.blast.falloff_at(3.95) - 1.125).abs() < 1e-5);
    let children = WeaponBase::from_data("kulstar", false, &[])
        .cluster
        .unwrap();
    for p in [children.contact, children.blast] {
        assert_eq!(
            (p.base_crit_chance, p.base_crit_damage, p.base_status_chance),
            (0.1, 2., 0.1)
        );
    }
    for (id, cc, cd) in [
        ("aegrit", 0.37, 1.9),
        ("staticor", 0.14, 2.2),
        ("staticor_uncharged", 0.14, 2.2),
    ] {
        let p = WeaponBase::from_data(id, false, &[]).radial.unwrap();
        assert_eq!((p.base_crit_chance, p.base_crit_damage), (cc, cd));
    }
    for (id, chance) in [("kompressa", 0.3), ("kompressa_prime", 0.36)] {
        let p = build_weapon_fight(id, &[], &[], 1.);
        assert_eq!((p.base_multishot, p.base_status_chance), (4., chance));
        let r = p.radial.unwrap();
        assert_eq!(r.base_status_chance, 1.2);
        assert!((r.falloff_at(r.radius_m / 2.) - 0.5_f64.powf(0.2)).abs() < 1e-6);
    }
    for id in ["lex_incarnon", "lex_prime_incarnon"] {
        assert!(build_weapon_fight(id, &[], &[], 1.).forced_procs.is_empty());
    }
    for id in ["cyanex", "sporelacer_secondary"] {
        assert!(
            build_weapon_fight(id, &[], &[], 1.)
                .bespoke
                .unwrap()
                .ignore_headshot_bonus
        );
    }
}

#[test]
fn clouds_and_discs_count_each_carrier_once() {
    for (id, copies, ticks) in [
        ("pox", 1., 5),
        ("coda_pox", 1., 5),
        // Q93: 300 rays per disc. The planar contact circle subtends half a turn.
        ("azima_alt", 1., 150),
        ("azima_alt", 2., 300),
    ] {
        let mut p = build_weapon_fight(id, &[], &[], 13.);
        strip_crit(&mut p);
        p.multishot = copies;
        p.infinite_reserve = false;
        p.reserve_ammo = 0.;
        if id != "azima_alt" {
            p.magazine_size = 1.;
        } else {
            assert_eq!(p.flight_seconds(15.), 1.);
        }
        let r = run_once(&p, &mut Rng::new(7));
        assert_eq!(r.shots, 1, "{id}");
        assert_eq!(r.field_ticks, ticks, "{id} x{copies}");
    }
    let q = build_weapon_fight("quatz", &[], &[], 1.)
        .empty_reload_radial
        .unwrap();
    assert!(!q.takes_multishot && !q.forced_procs.is_empty());
    assert_eq!(q.status_chance, 0.);
    assert!((q.delay_seconds / 2.7 - 0.58582401).abs() < 1e-7);
    assert!(build_weapon_fight("grimoire_active", &[], &[], 1.)
        .orb
        .is_some());
}

#[test]
fn static_arsenal_matrix() {
    for (id, semi, aoe) in [
        ("onos", false, false),
        ("efv_8_mars", false, false),
        ("tombfinger_secondary", true, true),
        ("euphona_prime", true, false),
        ("pandero", false, false),
        ("pandero_prime", false, false),
        ("dual_toxocyst", false, false),
        ("laetum", false, true),
        ("vasto", false, false),
        ("vasto_prime", false, false),
    ] {
        let pool = mods::pool_for_weapon(id);
        let has = |name| pool.iter().any(|m| m.id == name);
        assert_eq!(
            (
                has("semi_pistol_cannonade"),
                has("energizing_shot"),
                has("eject_magazine")
            ),
            (semi, !aoe, !aoe),
            "{id}"
        );
    }
    let pool = mods::pool_for_weapon("kulstar");
    let card = pool.iter().find(|m| m.id == "synth_charge").unwrap();
    let capacity = mods::at_rank("slip_magazine@3").unwrap();
    let mut w = WeaponBase::from_data("kulstar", false, &[]);
    w.magazine_size = 5.;
    let adjusted = crate::build::loadout::resolve(&w, &[card, &capacity], StackPolicy::Emergent);
    assert_eq!((adjusted.magazine_size, adjusted.last_round_damage), (6., 2.));
    for size in [1., 5., 6., 7.] {
        let mut w = WeaponBase::from_data("kulstar", false, &[]);
        w.magazine_size = size;
        assert_eq!(
            crate::build::loadout::resolve(&w, &[card], StackPolicy::Emergent).last_round_damage,
            2.
        );
    }
}

#[test]
fn magnetic_death_pulse_scales_both_terms_and_stops_after_one_kill() {
    let w = WeaponBase::from_data("detron", false, &[]);
    let pool = mods::pool_for_weapon("detron");
    for rank in 0..=3 {
        let card = mods::at_rank(&format!("thermagnetic_shells@{rank}")).unwrap_or_else(|| {
            pool.iter()
                .find(|m| m.id == "thermagnetic_shells")
                .unwrap()
                .clone()
        });
        let a = crate::build::loadout::resolve(&w, &[&card], StackPolicy::Emergent)
            .acid_shells
            .unwrap();
        assert_eq!((a.flat_element, a.radius_m), (DamageType::Magnetic, 10.));
        assert!(
            (a.flat_damage + 1000. * a.health_fraction - 120. * f64::from(rank + 1)).abs() < 1e-6
        );
        let mut p = event_order::base(false, 2000., 0., 1000.);
        p.acid_shells = Some(a);
        event_order::add(&mut p, 6., 4., 10., 0.);
        event_order::add(&mut p, 12., 4., 10., 0.);
        assert_eq!(run_once(&p, &mut Rng::new(7)).kills, 2);
    }
}

#[test]
fn empty_reload_discharge_lands_during_the_animation() {
    for copies in [1., 2.] {
        for (duration, count) in [(1.5, 0), (1.8, 1)] {
            let mut p = build_weapon_fight("quatz", &[], &[], duration);
            p.magazine_size = 1.;
            p.multishot = copies;
            p.status_chance = 0.;
            p.base_status_chance = 0.;
            p.target_at = crate::rules::space::Vec2::new(0., 4.);
            p.player_at = crate::rules::space::Vec2::new(0., 0.);
            let r = run_once(&p, &mut Rng::new(7));
            assert_eq!(r.procs, count, "{copies} at {duration}");
            assert_eq!(r.sources.radial, 10. * f64::from(count));
        }
    }
}

#[test]
fn disc_clock_ramps_over_the_remaining_clip() {
    for (rounds, end, expected) in [(75, 11., 75), (150, 11., 72), (225, 28.6, 197)] {
        let mut clock = DiscClock {
            start: 0.,
            duration: f64::from(rounds) / 7.,
            rule: build_weapon_fight("azima_alt", &[], &[], 1.).bespoke.unwrap().turret_disc.unwrap(),
            due: 0.,
        };
        let mut t = 0.;
        let mut volleys = 0;
        while t < end && volleys < rounds {
            t = clock.advance(t, 6.);
            volleys += 1;
        }
        assert_eq!(volleys, expected);
    }
}

#[test]
fn seeker_native_direct_amount_and_grip_rounding() {
    // Q95 kitgun_chamber_grip_table, unmodded_seeker_bolt_base_amount.
    for (name, expected) in [
        ("sporelacer_secondary", [91.,9.,159.,261.,0.]),
        ("vermisplicer_secondary", [160.,149.,171.,182.,138.]),
        ("tombfinger_secondary", [94.,74.,110.,134.,62.]),
        ("catchmoon_secondary", [290.,208.,358.,460.,160.]),
        ("rattleguts_secondary", [84.,48.,123.,180.,30.]),
        ("gaze_secondary", [36.,33.,39.,42.,30.]),
    ] {
        for (grip, bolt) in ["ulnaris","ramble","lovetap","haymaker","gibber"].into_iter().zip(expected) {
            let rule = assembled(name, grip, "arcroid").seeker.unwrap();
            assert_eq!(modular::seeker_damage(rule, 0., 1., &mut Rng::new(1)), bolt, "{name} {grip}");
        }
    }
}
