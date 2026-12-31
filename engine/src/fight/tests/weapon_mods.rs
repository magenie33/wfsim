// SPDX-License-Identifier: AGPL-3.0-or-later
use super::phase2_guns_orbs::{build_weapon_fight, strip_crit};
use super::*;
use crate::data::mods::{at_rank, pool_for_weapon, ranked_id};
use crate::model::{ModEffect, StackPolicy, WeaponBase};
use crate::rules::{rng::Draws, space::Vec2, status::HitProcs};

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-5, "{actual} != {expected}");
}

fn ranked(weapon: &str, id: &str, rank: u32, max: u32) -> crate::model::ModDef {
    if rank == max {
        pool_for_weapon(weapon)
            .into_iter()
            .find(|m| m.id == id)
            .unwrap()
    } else {
        at_rank(&ranked_id(id, rank, max)).unwrap()
    }
}

#[test]
fn pistol_rank_tables_include_both_endpoints() {
    for rank in 0..=5 {
        let step = f64::from(rank + 1);
        let range = ranked("akjagara", "range_advantage", rank, 5);
        let [ModEffect::BaseDamageIfNoEnemyWithin { bonus, metres }] = range.effects.as_slice()
        else {
            panic!()
        };
        close(*bonus, 0.5 * step);
        close(*metres, 10.);
        let pain = ranked("athodai", "pain_points", rank, 5);
        let [ModEffect::GrantsStackingBuff(b)] = pain.effects.as_slice() else {
            panic!()
        };
        close(b.per_stack, 0.1 * step);
        assert_eq!((b.duration, b.max_stacks), (5., 10));
        assert_eq!(b.decay, crate::model::BuffDecay::AllAtOnce);
        let coils = ranked("efv_8_mars", "prototype_shock_coils", rank, 5);
        assert!(matches!(
            coils.effects.last(),
            Some(ModEffect::IndependentStatusProc(
                DamageType::Electricity,
                0.2
            ))
        ));
    }
    for rank in 0..=3 {
        let step = f64::from(rank + 1);
        let truth = ranked("viper", "stinging_truth", rank, 3);
        let [ModEffect::FlatBaseMagazine(clip), ModEffect::SyndicateRadial {
            syndicate: "truth",
            amount,
        }] = truth.effects.as_slice()
        else {
            panic!()
        };
        close(*clip, 10. * step);
        close(*amount, 0.25 * step);
    }
}

#[test]
fn pain_points_requires_primary_weakpoint_hits_and_expires_as_a_group() {
    for id in [
        "athodai",
        "athodai_prime",
        "athodai_alt",
        "athodai_prime_alt",
    ] {
        let mut p = build_weapon_fight(id, &["pain_points"], &[], 2.);
        strip_crit(&mut p);
        p.status_chance = 0.;
        p.body_parts = all_head();
        let compare = |p: &FightParams| {
            let mut bare = p.clone();
            bare.stacking_buffs.clear();
            run_once(p, &mut Rng::new(11)).sources.direct
                - run_once(&bare, &mut Rng::new(11)).sources.direct
        };
        if id.ends_with("_alt") {
            assert!(p.stacking_buffs.is_empty());
            close(compare(&p), 0.);
        } else {
            assert!(compare(&p) > 0., "{id}");
            p.fire_rate = 0.16;
            p.duration_seconds = 13.;
            close(compare(&p), 0.);
            p.body_parts = mono_body(1.);
            p.fire_rate = 5.;
            close(compare(&p), 0.);
        }
    }
}

#[test]
fn independent_electric_roll_survives_combination_and_scales_with_status() {
    use DamageType::Electricity;
    let mut p = build_weapon_fight(
        "efv_8_mars",
        &["prototype_shock_coils", "heated_charge", "sure_shot"],
        &[],
        12.,
    );
    close(p.damage.get(Electricity), 0.);
    let (ty, base, chance) = p.independent_status_proc.unwrap();
    assert_eq!(ty, Electricity);
    close(base, 0.2);
    close(chance, 0.38);
    p.status_chance = 0.;
    assert!(run_once(&p, &mut Rng::new(17)).sources.status[Electricity as usize] > 0.);
    let mut d = Draws::new(88);
    for (bonus, expected) in [(0., 0.38), (1., 0.58)] {
        let mut count = 0;
        for _ in 0..4000 {
            let mut hit = HitProcs::from_slice(&[Electricity]);
            packet_extras(&p, 0, &[], &mut d, &mut hit, bonus);
            count += hit.len() - 1;
        }
        assert!((count as f64 / 4000. - expected).abs() < 0.03);
    }
}

#[test]
fn magnetic_strike_requires_applied_impact_at_any_rate() {
    use DamageType::{Impact, Magnetic};
    for rank in 0..=3 {
        let m = ranked("adarza_claws", "magnetic_strike", rank, 3);
        let [ModEffect::ProcConversion { chance, .. }] = m.effects.as_slice() else {
            panic!()
        };
        close(*chance, 0.25 * f64::from(rank + 1));
    }
    let p = build_weapon_fight("adarza_claws", &["magnetic_strike"], &[], 1.);
    let mut d = Draws::new(7);
    for rate in [1., 5.] {
        for (initial, immune, expected) in [
            (&[Impact][..], &[][..], &[Impact, Magnetic][..]),
            (&[Impact], &[Impact], &[Impact]),
            (&[Impact], &[Magnetic], &[Impact]),
            (&[], &[], &[]),
        ] {
            let mut hit = HitProcs::from_slice(initial);
            roll_proc_conversion(&p, &mut d, rate, immune, &mut hit);
            assert_eq!(&hit[..], expected);
        }
    }
}

#[test]
fn entropy_spike_adds_fixed_blast_on_impact() {
    let mut p = build_weapon_fight("bolto", &["entropy_spike"], &[], 12.);
    let b = p.impact_explosion.unwrap();
    close(b.chance, 0.2);
    close(b.part.damage.get(DamageType::Blast), 250.);
    close(b.part.radius_m, 10.);
    assert!(b.part.fixed_damage);
    let with = monte_carlo(&p, 8, 17).mean_damage;
    p.impact_explosion = None;
    assert!(with > monte_carlo(&p, 8, 17).mean_damage);
}

#[test]
fn combustion_beam_has_linear_falloff_and_does_not_chain_on_direct_kills() {
    let base = WeaponBase::from_data("amprex", false, &[]);
    for rank in 0..=5 {
        let m = ranked("amprex", "combustion_beam", rank, 5);
        let a = crate::build::loadout::resolve(&base, &[&m], StackPolicy::Emergent)
            .acid_shells
            .unwrap();
        assert_eq!(
            (a.flat_element, a.radius_m, a.health_fraction, a.single_pulse),
            (DamageType::Blast, 18., 0., true)
        );
        close(a.flat_damage, 100. * f64::from(rank + 1));
        let mut p = event_order::base(false, 2000., 0., 1000.);
        p.acid_shells = Some(a);
        // Body 1 dies to the direct hit and blasts body 2 (at 9 m, 50% falloff)
        // for 0.5 * flat_damage; body 2 dies but ExplodeOnKill.lua (IsA AvatarType)
        // prevents its corpse blast from chaining onto body 3 at 12 m.
        event_order::add(&mut p, 9., 4., a.flat_damage * 0.45, 0.);
        event_order::add(&mut p, -12., 4., a.flat_damage * 0.45, 0.);
        event_order::add(&mut p, -19., 4., 1., 0.);
        event_order::add(&mut p, 20., 4., 1., 0.);
        assert_eq!(run_once(&p, &mut Rng::new(7)).kills, 2);
    }
}

#[test]
fn jahu_caps_shields_without_healing_and_respects_player_range() {
    let mut p = build_weapon_fight("grimoire", &["jahu_canticle"], &[], 1.);
    let (share, radius) = p.strip_on_kill_in_range.unwrap();
    p.player_at = Vec2::new(0., 0.);
    p.target_at = Vec2::new(0., 4.);
    p.foe.base_shield = 1000.;
    event_order::add(&mut p, 49., 0., 0., 0.);
    event_order::add(&mut p, 51., 0., 0., 0.);
    let mut bodies = (0..3)
        .map(|_| Body {
            state: TargetState::spawn(&p.foe, p.target_at),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        })
        .collect::<Vec<_>>();
    let max = bodies[0].state.max_shield;
    assert!(max > 0.);
    bodies[1].state.shield = max / 2.;
    let mut seen = StripKills::default();
    strip_in_range(&p, &mut bodies, &mut seen, 2, share, radius);
    close(bodies[0].state.shield, max * 0.9025);
    close(bodies[1].state.max_shield, max * 0.9025);
    close(bodies[1].state.shield, max / 2.);
    close(bodies[1].debuffs.canticle_strip(), 0.0975);
    close(bodies[2].state.max_shield, max);
    p.foe.mode = TargetMode::InstantRespawn;
    let state = &mut bodies[0].state;
    assert!(
        state
            .finish(
                &p.foe,
                1.,
                0.,
                state.shield,
                state.health,
                Default::default(),
                false
            )
            .killed
    );
    close(state.shield, max);
    strip_in_range(&p, &mut bodies, &mut seen, 3, share, radius);
    close(bodies[0].state.max_shield, max);
    close(bodies[1].state.max_shield, max * 0.9025 * 0.95);
}

#[test]
fn ballista_measure_extends_direct_range_and_falloff_only() {
    let p = build_weapon_fight("corvas", &["ballista_measure"], &[], 1.);
    close(p.range_m, 360.);
    let f = p.falloff.unwrap();
    close(f.start_m, 72.);
    close(f.end_m, 144.);
    for id in ["larkspur", "mausolon"] {
        let bare = build_weapon_fight(id, &[], &[], 1.);
        let p = build_weapon_fight(id, &["ballista_measure"], &[], 1.);
        close(p.range_m, bare.range_m * 1.2);
        if let Some(r) = bare.radial {
            close(p.radial.unwrap().radius_m, r.radius_m);
        }
    }
}

#[test]
fn lower_rank_pistol_cards_reach_the_fight() {
    use crate::arena::Arena;
    use crate::build::loadout::resolve;
    let mut arena = Arena::training(1.);
    let base = WeaponBase::from_data("akjagara", false, &[]);
    let card = ranked("akjagara", "range_advantage", 1, 5);
    let panel = resolve(&base, &[&card], StackPolicy::Emergent);
    for (distance, expected) in [(9., 0.), (11., 1.)] {
        arena.target_at = Vec2::new(0., distance);
        let fight = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        close(fight.compression_base_damage, expected);
    }
    let base = WeaponBase::from_data("viper", false, &[]);
    let card = ranked("viper", "stinging_truth", 1, 3);
    let panel = resolve(&base, &[&card], StackPolicy::Emergent);
    let fight = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    close(fight.magazine_size, base.magazine_size + 20.);
    assert!(fight.syndicate_radial.is_some());
}
