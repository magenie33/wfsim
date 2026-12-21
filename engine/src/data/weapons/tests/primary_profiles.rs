use super::*;
use crate::model::{Spread, SpreadSampling};

#[test]
fn torid_incarnon_beam_and_transition_parameters_reach_base_panel() {
    let w = spec("torid_incarnon").unwrap();
    let p = base_panel("torid_incarnon", false);
    assert_eq!(w.attack.fire_rate, 8.0);
    let g = w.gauge_form.as_ref().unwrap();
    assert_eq!((g.transmute_in_seconds, g.transmute_out_seconds), (1.4, 0.6));
    assert!((p.base_reload - g.transmute_in_seconds - g.transmute_out_seconds).abs() < 1e-10);
    let beam = p.beam.unwrap();
    let ramp = beam.ramp.unwrap();
    assert_eq!((ramp.rise_seconds, ramp.cooldown_delay_seconds, ramp.cooldown_divisor), (0.6, 0.8, 2.0));
    assert_eq!(beam.range_m, 37.0);
    assert_eq!(beam.damage_radius_m, 2.3);
    assert_eq!(beam.chain_hops, 5);
    assert_eq!(beam.chain_range_m, 7.0);
    assert_eq!(beam.chain_damage_per_hop, 0.75);
    assert!(beam.chain_compounds);
    assert!(ramp.per_target);
}

#[test]
fn spread_sampler_respects_cone_bounds_and_planar_projection() {
    for horizontal_ratio in [0.5, 1.0] {
        for uniform in [false, true] {
            let spread = 6.0;
            let s = Spread { min_deg: spread, max_deg: spread, sampling: Some(SpreadSampling {
                horizontal_ratio,
                uniform,
                hip_min_deg: None, hip_max_deg: None,
            }) };
            for (i, &(az, r)) in [(0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.0)].iter().enumerate() {
                let (dev, phase) = s.sample(0.5, az, r, i as u32, 4);
                assert!(dev >= 0.0 && dev <= spread + 1e-6, "{dev} > {spread}");
                let slope = dev.to_radians().tan();
                let phi = phase * std::f64::consts::TAU;
                let (x, y, z) = (slope * phi.cos(), slope * phi.sin(), 1.0);
                let norm = x.hypot(y).hypot(z);
                for turn in [0.0_f64, 0.7, 2.1] {
                    let (fy, fx) = turn.sin_cos();
                    let muzzle = crate::rules::space::Vec2::new(0.3, -0.2);
                    let aim = crate::rules::space::Vec2::new(muzzle.x + fx, muzzle.y + fy);
                    let ray = [(fx * z - fy * x) / norm, (fy * z + fx * x) / norm, y / norm];
                    for (forward, sideways) in [(20.0, 0.0), (17.0, 4.0), (10.0, -8.0), (-5.0, 1.0)] {
                        let body = crate::rules::space::Vec2::new(muzzle.x + fx * forward - fy * sideways,
                            muzzle.y + fy * forward + fx * sideways);
                        let t = ((body.x - muzzle.x) * ray[0] + (body.y - muzzle.y) * ray[1]).max(0.0);
                        let expected = [muzzle.x + t * ray[0], muzzle.y + t * ray[1], (t * ray[2]).abs()];
                        let projected = crate::rules::space::detonation_of_miss(muzzle, aim, body, dev, phase);
                        assert!((projected.at.x - expected[0]).abs() < 5e-5);
                        assert!((projected.at.y - expected[1]).abs() < 5e-5);
                        assert!((projected.height_m - expected[2]).abs() < 5e-5);
                    }
                }
            }
        }
    }
}

#[test]
fn primary_accuracy_evolutions_apply_endpoint_reductions_and_aim_gate() {
    use crate::model::{StackPolicy, WeaponBase};
    for (weapon, evo, delta, aimed_only) in [
        ("boar", "boar_practiced_grip", -0.5, false),
        ("boar_prime", "boar_prime_practiced_grip", -0.5, false),
        ("soma", "soma_practiced_grip", -0.5, false),
        ("soma_prime", "soma_prime_practiced_grip", -0.5, false),
        ("felarx", "felarx_attuned_accuracy", -0.4, true),
    ] {
        let bare = WeaponBase::from_data(weapon, true, &[]);
        let evolved = WeaponBase::from_data(weapon, true, &[evo]);
        for aiming in [false, true] {
            let mut tenno = crate::data::tenno::default_tenno().clone();
            tenno.state.aiming = aiming;
            let plain = crate::build::loadout::resolve_for(&bare, &[], StackPolicy::Emergent, &tenno).spread.unwrap();
            let changed = crate::build::loadout::resolve_for(&evolved, &[], StackPolicy::Emergent, &tenno).spread.unwrap();
            let factor = if !aimed_only || aiming { 1.0 + delta } else { 1.0 };
            assert!((changed.min_deg - plain.min_deg * factor).abs() < 1e-10, "{evo}: aiming {aiming}");
            if !aiming {
                let hip = bare.spread.unwrap().sampling.unwrap().hip_min_deg.unwrap();
                assert_eq!(plain.min_deg, hip);
            }
        }
    }
}

#[test]
fn agile_executor_grants_ammo_efficiency_once_while_sliding_or_gliding() {
    use crate::model::{StackPolicy, WeaponBase};
    let weapon = WeaponBase::from_data("felarx", true, &["felarx_agile_executor"]);
    for sliding in [false, true] {
        for gliding in [false, true] {
            let mut tenno = crate::data::tenno::default_tenno().clone();
            tenno.state.sliding = sliding;
            tenno.state.aim_gliding = gliding;
            let panel = crate::build::loadout::resolve_for(&weapon, &[], StackPolicy::Emergent, &tenno);
            assert_eq!(panel.ammo_efficiency, if sliding || gliding { 0.5 } else { 0.0 });
        }
    }
}

#[test]
fn silent_running_feeds_the_same_noise_reduction_stat_as_hush() {
    use crate::model::{IndirectStat, StackPolicy, WeaponBase};
    for (weapon, evo) in [("vectis", "vectis_silent_running"), ("vectis_prime", "vectis_prime_silent_running")] {
        let evolved = WeaponBase::from_data(weapon, true, &[evo]);
        let panel = crate::build::loadout::resolve(&evolved, &[], StackPolicy::Emergent);
        assert!(panel.indirect.contains(&(IndirectStat::Noise, 1.0)));
    }
}

#[test]
fn scoped_projectile_trades_piercing_for_a_slower_viral_blast() {
    use crate::model::{StackPolicy, WeaponBase};
    let base = WeaponBase::from_data("komorex", true, &[]);
    let build = |aiming, zoom| {
        let mut tenno = crate::data::tenno::default_tenno().clone();
        tenno.state.aiming = aiming;
        tenno.state.scope_zoom = zoom;
        crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno)
    };
    let hip = build(false, 3.5);
    let low = build(true, 2.0);
    let high = build(true, 3.5);
    assert!(hip.radial.is_none() && low.radial.is_none());
    assert_eq!(hip.punch_through_m, 0.);
    assert_eq!(low.punch_through_m, 2.);
    assert_eq!(high.punch_through_m, 0.);
    assert_eq!(high.fire_rate * 4., low.fire_rate);
    assert_eq!(high.modified_base, low.modified_base * 2.);
    let blast = high.radial.unwrap();
    assert_eq!((blast.radius_m, blast.modified_base), (3.6, 106.));
    assert_eq!(high.ammo_conversion, 5.);
}

#[test]
fn merged_compression_keeps_the_two_modded_radii_in_their_own_brackets() {
    use crate::model::{StackPolicy, WeaponBase};
    for id in ["trumna_grenade", "trumna_prime_grenade"] {
        let base = WeaponBase::from_data(id, true, &[]);
        let pool = crate::data::mods::pool_for_weapon(id);
        let modded = pool.iter().find(|m| m.id == "primed_firestorm").unwrap();
        for mods in [vec![], vec![modded]] {
            let p = crate::build::loadout::resolve(&base, &mods, StackPolicy::Emergent);
            let compression = p.compression.unwrap();
            assert!((compression.primary_radius_lost_m - 1.28).abs() < 1e-9);
            let own_loss = if mods.is_empty() { 4.8 } else { 6.912 };
            assert!((compression.radius_lost_m - own_loss).abs() < 1e-6);
        }
    }
}

#[test]
fn only_the_held_release_with_sawblade_storm_has_the_rebound_blast() {
    use crate::model::{StackPolicy, WeaponBase};
    for (id, hold) in [("miter_quick", 0.025), ("miter", 0.75), ("miter_held", 1.75)] {
        for equipped in [false, true] {
            let perk = if equipped { &["miter_sawblade_storm"][..] } else { &[] };
            let base = WeaponBase::from_data(id, true, perk);
            let panel = crate::build::loadout::resolve(&base, &[], StackPolicy::Emergent);
            assert!((panel.charge_seconds.unwrap() - hold).abs() < 1e-6);
            let storm = equipped && id == "miter_held";
            assert_eq!(panel.radial.is_some(), storm);
            assert_eq!(panel.rebound_blast.is_some(), storm);
            if let Some(blast) = panel.radial {
                assert_eq!((blast.radius_m, blast.modified_base), (5., 1400.));
            }
        }
    }
}

#[test]
fn afentis_and_afentis_prime_radial_status_and_forced_procs() {
    use crate::data::weapons::DamageType;
    use crate::model::{StackPolicy, WeaponBase};
    let afentis = crate::build::loadout::resolve(&WeaponBase::from_data("afentis", true, &[]), &[], StackPolicy::Emergent);
    let r_base = afentis.radial.expect("afentis radial");
    assert!((r_base.status_chance - 0.24).abs() < 1e-6);

    let prime = crate::build::loadout::resolve(&WeaponBase::from_data("afentis_prime", true, &[]), &[], StackPolicy::Emergent);
    let r_prime = prime.radial.expect("afentis_prime radial");
    assert!((r_prime.status_chance - 0.30).abs() < 1e-6);
    let mut forced = [DamageType::Impact; DamageType::ALL.len()];
    let n = r_prime.forced_procs.fill(&mut forced);
    assert!(forced[..n].contains(&DamageType::Heat));
    assert!(!forced[..n].contains(&DamageType::Impact));
    assert!(r_prime.forced_procs.independent("big_stagger"));
}
