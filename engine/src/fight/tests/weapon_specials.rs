// SPDX-License-Identifier: AGPL-3.0-or-later
use super::phase2_guns_orbs::{build_weapon_fight, strip_crit};
use super::*;
use crate::rules::space::Vec2;

fn neighbour(x: f64) -> crate::formation::FoeSpec {
    crate::formation::FoeSpec {
        id: String::new(),
        params: frail_target(TargetMode::InfiniteHealth, 0., 0.),
        body_parts: mono_body(1.),
        at: Vec2::new(x, 0.),
    }
}

#[test]
fn overspheres_use_the_ability_card_and_only_strike_other_bodies() {
    for id in ["corecracker", "corecracker_alt"] {
        let gun = build_weapon_fight(id, &[], &[], 1.);
        let mut p = FightParams {
            bespoke: gun.bespoke,
            summoned_by: gun.summoned_by,
            damage: DamageVector::new().with(DamageType::Impact, 100.),
            foe: frail_target(TargetMode::InstantRespawn, 0., 0.),
            fire_rate: 1.,
            duration_seconds: 0.5,
            ..flat_base()
        };
        let run = |p: &FightParams| run_once(p, &mut Rng::new(42));
        assert_eq!(run(&p).field_ticks, 0);
        p.others = vec![neighbour(31.)];
        assert_eq!(run(&p).field_ticks, 0);
        p.tenno.ability_range = 1.1;
        let r = run(&p);
        assert_eq!(r.field_ticks, 3, "{id}");
        assert_eq!(r.procs, 30);
        assert_eq!(r.sources.field, 22500.);
        p.tenno.summon_strength = Some(2.);
        assert_eq!(run(&p).sources.field, 45000.);
    }
}

#[test]
fn overspheres_scale_beam_count_and_do_not_chain_from_beam_kills() {
    let mut p = build_weapon_fight("corecracker", &[], &[], 0.4);
    p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
    p.others = vec![neighbour(2.), neighbour(4.)];
    p.others[0].params = p.foe.clone();
    p.multishot = 2.;
    let r = run_once(&p, &mut Rng::new(42));
    assert_eq!(r.field_ticks, (r.kills - 1) * 6);
    assert!(r.sources.field > 0.);
}

#[test]
fn returning_missiles_use_three_direct_contacts_per_round() {
    let mut p = build_weapon_fight("vondar_alt", &[], &[], 0.5);
    strip_crit(&mut p);
    p.status_chance = 0.;
    let r = run_once(&p, &mut Rng::new(42));
    assert_eq!(r.pellets, 18);
    assert_eq!(r.sources.direct, 18. * 240.);
    p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
    let r = run_once(&p, &mut Rng::new(42));
    assert!(r.pellets > 0 && r.pellets <= 6);
}

#[test]
fn archgun_charge_gates_triggers_and_radial_profiles() {
    for (id, trigger, reduction) in [
        ("cortege_alt", "semi_auto", 0.3),
        ("mausolon_charged", "charge", 0.4),
        ("morgha_alt", "semi_auto", 0.6),
    ] {
        let spec = crate::data::weapons::spec(id).unwrap();
        let form = spec.gauge_form.as_ref().unwrap();
        assert!(form.single_shot);
        assert_eq!(form.gauge.charge_on, "kills");
        assert_eq!(form.gauge.charges_to_fill, 5.);
        assert_eq!(spec.attack.trigger, trigger);
        let rad = build_weapon_fight(id, &[], &[], 1.).radial.unwrap();
        assert!((rad.falloff_at(rad.radius_m / 2.) - (1. - reduction / 2.)).abs() < 1e-6);
    }
    let slide = build_weapon_fight("valkyr_talons_slide", &[], &[], 1.);
    assert_eq!(slide.combo_script[0].hits, 6);
}

#[test]
fn glass_shotguns_gain_eighty_reserve_only_for_the_matching_frame() {
    use crate::model::{StackPolicy, WeaponBase};
    for (id, reserve) in [("astilla", 112.), ("astilla_prime", 120.)] {
        let base = WeaponBase::from_data(id, false, &[]);
        let mut t = crate::data::tenno::default_tenno().clone();
        for (frame, bonus) in [("gara", 80.), ("gara_prime", 80.), ("volt", 0.)] {
            t.id = frame.into();
            let p = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &t);
            assert_eq!(p.ammo_reserve, reserve + bonus);
        }
    }
}

#[test]
fn successful_glass_casts_gain_one_tier_even_in_a_crowd() {
    for id in ["shattered_lash", "shattered_lash_hold"] {
        let mut p = build_weapon_fight(id, &[], &[], 1.5);
        strip_crit(&mut p);
        p.status_chance = 0.;
        p.others = vec![neighbour(1.), neighbour(2.)];
        let boosted = run_once(&p, &mut Rng::new(42));
        p.combo_multiplies_damage = false;
        let flat = run_once(&p, &mut Rng::new(42));
        assert!((boosted.tally.effective() / flat.tally.effective() - 1.5).abs() < 1e-6, "{id}");
    }
}

#[test]
fn a_lethal_weapon_status_releases_an_oversphere_between_shots() {
    let gun = build_weapon_fight("corecracker", &[], &[], 1.);
    let mut p = FightParams {
        bespoke: gun.bespoke,
        summoned_by: gun.summoned_by,
        damage: DamageVector::new().with(DamageType::Electricity, 100.),
        dot_modified_base: Some(100.),
        status_chance: 1.,
        foe: frail_target(TargetMode::InstantRespawn, 0., 0.),
        others: vec![neighbour(8.)],
        fire_rate: 0.25,
        duration_seconds: 0.5,
        ..flat_base()
    };
    p.foe.base_health = 175.;
    assert_eq!(run_once(&p, &mut Rng::new(42)).kills, 0);
    p.duration_seconds = 1.5;
    let r = run_once(&p, &mut Rng::new(42));
    assert_eq!(r.kills, 1);
    assert_eq!(r.field_ticks, 3);
}

#[test]
fn syndicate_secondaries_and_forms_carry_their_innate_radial() {
    for (id, expected) in [
        ("rakta_cernos_uncharged", "blight"),
        ("rakta_ballistica", "blight"),
        ("rakta_ballistica_burst", "blight"),
        ("rakta_ballistica_incarnon", "blight"),
        ("sancti_castanas", "purity"),
        ("secura_dual_cestra", "sequence"),
        ("synoid_gammacor", "entropy"),
        ("synoid_gammacor_incarnon", "entropy"),
        ("telos_akbolto", "truth"),
        ("vaykor_marelok", "justice"),
    ] {
        let p = build_weapon_fight(id, &[], &[], 1.);
        assert_eq!(p.syndicate_radial.map(|s| s.id), Some(expected), "{id}");
    }
}
