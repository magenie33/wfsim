// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::build::loadout::resolve;
use crate::data::{
    mods::pool_for_weapon,
    weapons::{spec, ShotType},
};
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::{damage::ForcedProcs, space::Vec2};

#[test]
fn secondary_triggers_polarity_and_snare_flight() {
    for id in [
        "euphona_prime",
        "euphona_prime_buckshot",
        "pandero",
        "pandero_prime",
    ] {
        assert_eq!(spec(id).unwrap().attack.trigger, "semi_auto");
        assert_eq!(
            id.starts_with("euphona"),
            pool_for_weapon(id)
                .iter()
                .any(|m| m.id == "semi_pistol_cannonade"),
            "{id}"
        );
    }
    assert_eq!(spec("stubba").unwrap().polarities, ["madurai"]);
    assert_eq!(
        spec("scyotid_snare").unwrap().attack.shot_type,
        Some(ShotType::Projectile)
    );
    let snare = WeaponBase::from_data("scyotid_snare", false, &[]);
    assert_eq!(snare.projectile_speed_mps, Some(85.0));
    let flight = snare.ballistics.unwrap();
    assert_eq!(flight.initial_speed_mps, 85.0);
    assert_eq!(flight.gravity_multiplier, 0.33);
}

#[test]
fn forced_blast_procs_survive_zero_status_and_feed_hemorrhage() {
    for (id, ty) in [
        ("epitaph_uncharged", DamageType::Cold),
        ("efv_8_mars_alt", DamageType::Corrosive),
        ("sonicor", DamageType::Impact),
    ] {
        let base = WeaponBase::from_data(id, false, &[]);
        let mut blast = resolve(&base, &[], StackPolicy::Emergent).radial.unwrap();
        assert_eq!(blast.forced_procs, ForcedProcs::from_types([ty]));
        blast.status_chance = 0.;
        blast.base_status_chance = 0.;
        let mut p = radial_only(blast);
        let run = run_once(&p, &mut Rng::new(11));
        assert!(run.shots > 0);
        assert_eq!(run.procs, run.shots, "{id}");
        if id == "sonicor" {
            let mods = pool_for_weapon(id);
            let hemorrhage = mods.iter().find(|m| m.id == "hemorrhage").unwrap();
            p.proc_conversion =
                resolve(&base, &[hemorrhage], StackPolicy::Emergent).proc_conversion;
            p.fire_rate = 1.25;
            assert!(monte_carlo(&p, 16, 5).mean_dot_damage > 0.);
        }
    }
}

fn two_shots(crowd: bool, spatial: bool) -> FightParams {
    let mut p = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 100.),
        duration_seconds: 1.5,
        base_crit_chance: 0.,
        unmodded_crit_chance: 0.,
        arcane: ArcaneFx::none(),
        foe: Foe::training_dummy(),
        body_parts: mono_body(1.),
        target_at: Vec2::new(0., 10.),
        ..no_status()
    };
    if crowd {
        p.others.push(crate::formation::FoeSpec {
            id: "neighbor".into(),
            params: p.foe.clone(),
            body_parts: p.body_parts.clone(),
            at: Vec2::new(1., 10.),
        });
    }
    if spatial {
        let scene = super::larkspur_and_tau4504::line_scene(&[(0., 10.), (1., 10.)], None);
        p.scene_3d = Some(std::sync::Arc::new(scene));
    }
    p
}

#[test]
fn overwhelming_attrition_counts_each_plain_instance_once() {
    let base = WeaponBase::from_data("laetum_incarnon", true, &["laetum_overwhelming_attrition"]);
    let stacks = |crowd, spatial, sc, cc| {
        let mut p = two_shots(crowd, spatial);
        p.stacking_buffs = base.stacking_buffs.clone();
        // Expose duplicate arrivals even above the usual three-stack cap.
        p.stacking_buffs[0].max_stacks = 10;
        p.radial = Some(radial_of(sc, cc));
        let rec = record(&p, 0, 0., f64::INFINITY, 1000, 0);
        let hits: Vec<_> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if d.origin == crate::record::Origin::Own
                        && !d.radial
                        && e.subject == Some(0) =>
                {
                    Some(d.raw)
                }
                _ => None,
            })
            .collect();
        assert_eq!(hits.len(), 2, "{hits:?}");
        (hits[1] / hits[0] - 1.) / 4.
    };
    assert_eq!(stacks(false, false, 0., 0.), 2.);
    assert_eq!(stacks(true, false, 0., 0.), 3.);
    assert_eq!(stacks(true, false, 1., 0.), 1.);
    assert_eq!(stacks(true, false, 0., 1.), 1.);
    assert_eq!(stacks(true, true, 0., 0.), 3.);
}

#[test]
fn zylok_radial_co_uses_its_own_base_on_the_direct_target_only() {
    for (id, evo, numerator) in [
        ("zylok_incarnon", "zylok_precisions_payoff", 600.),
        (
            "zylok_prime_incarnon",
            "zylok_prime_precisions_payoff",
            700.,
        ),
    ] {
        let base = WeaponBase::from_data(id, true, &[evo]);
        let mut rad = resolve(&base, &[], StackPolicy::Emergent).radial.unwrap();
        rad.critical_inputs = None;
        rad.crit_chance = 0.;
        rad.base_crit_chance = 0.;
        rad.status_chance = 0.;
        rad.base_status_chance = 0.;
        rad.falloff_reduction = 0.;
        // The first explosion primes both bodies with the same status.
        rad.forced_procs = ForcedProcs::from_types([DamageType::Impact]);
        for spatial in [false, true] {
            let mut p = two_shots(true, spatial);
            p.radial = Some(rad);
            let damage = |p: &FightParams| {
                let run = run_once(p, &mut Rng::new(11));
                let taken = &run.taken.by_body().0;
                [taken[0], taken[1]]
            };
            let off = damage(&p);
            p.co_per_type = 1.;
            let on = damage(&p);
            assert!(off[1] > 0.);
            assert_eq!(on[1], off[1], "{id} spatial={spatial}");
            // Second shot adds the direct 100 and the radial numerator.
            assert!(
                (on[0] - off[0] - 100. - numerator).abs() < 0.01,
                "{id} spatial={spatial} {off:?} {on:?}"
            );
        }
    }
}

fn weapon_fight(id: &str, duration: f64) -> FightParams {
    let base = WeaponBase::from_data(id, false, &[]);
    let panel = resolve(&base, &[], StackPolicy::Emergent);
    let mut p = FightParams::from_panel(&panel, &crate::arena::Arena::training(duration), &ArcaneFx::none());
    p.target_at = Vec2::new(0., 10.);
    p.body_parts = mono_body(1.);
    p.spread = None;
    p
}

#[test]
fn sentinel_projectiles_keep_separate_contact_and_followup_clocks() {
    let mut dart = weapon_fight("multron", 1.4);
    assert_eq!(run_once(&dart, &mut Rng::new(7)).sources.radial, 0.);
    dart.duration_seconds = 2.;
    assert!(run_once(&dart, &mut Rng::new(7)).sources.radial > 0.);
    for (id, ticks) in [("stinger", 3), ("cryotra", 5)] {
        let mut p = weapon_fight(id, 6.);
        p.fire_rate = 0.1;
        let result = run_once(&p, &mut Rng::new(7));
        assert_eq!(result.shots, 1, "{id}");
        assert_eq!(result.field_ticks, ticks, "{id}");
        assert!(result.procs > 0, "{id}");
    }
}

#[test]
fn sentinel_chain_charge_and_missile_edges() {
    let beam = weapon_fight("tazicor", 1.).beam.unwrap();
    assert_eq!(beam.chain_hops, 3);
    assert_eq!(beam.chain_damage_per_hop, 0.5);
    let p = weapon_fight("vulcax", 0.9);
    assert_eq!(p.charge_seconds, Some(1.));
    assert_eq!(p.bespoke.unwrap().charge_input.unwrap().minimum_ratio, 0.4);
    for (id, edge) in [("helstrum", 0.75), ("vulcax", 0.5)] {
        let blast = weapon_fight(id, 1.).radial.unwrap();
        assert!((blast.falloff_at(blast.radius_m - 1e-6) - edge).abs() < 1e-5);
    }
}

#[test]
fn range_fuse_detonates_without_a_direct_hit() {
    for spatial in [false, true] {
        for z in [17., 22.] {
            let mut p = weapon_fight("sonicor", 0.7);
            p.target_at = Vec2::new(0., z);
            if spatial {
                p.scene_3d = Some(std::sync::Arc::new(super::larkspur_and_tau4504::line_scene(&[(0., z)], None)));
            }
            let result = run_once(&p, &mut Rng::new(17));
            assert_eq!(result.sources.direct, 0., "spatial={spatial} z={z} range={}", p.range_m);
            assert_eq!(result.sources.radial > 0., z == 17., "spatial={spatial} z={z}");
        }
    }
}

#[test]
fn marked_volleys_reach_separate_bodies() {
    for id in ["sepulcrum_lockon", "tenet_diplos_lock_on"] {
        for spatial in [false, true] {
            let mut p = weapon_fight(id, 0.75);
            p.others = two_shots(true, false).others;
            p.others[0].at = Vec2::new(6., 10.);
            if spatial {
                p.scene_3d = Some(std::sync::Arc::new(super::larkspur_and_tau4504::line_scene(&[(0., 10.), (6., 10.)], None)));
            }
            let r = run_once(&p, &mut Rng::new(4));
            let taken = &r.taken.by_body().0;
            assert!(taken[0] > 0. && taken[1] > 0., "{id} {spatial} {taken:?}");
        }
    }
}

#[test]
fn pistol_script_cards_show_each_rank() {
    for (id, step, max) in [("deadly_maneuvers", 100, 3), ("vile_discharge", 5000, 5)] {
        let card = crate::data::mods::desc_info(id).unwrap();
        for rank in 0..=max {
            assert!(card.at(rank).contains(&((rank + 1) * step).to_string()), "{}", card.at(rank));
        }
    }
    assert!(WeaponBase::from_data("tenet_detron_mag_burst", false, &[]).cannot_zoom);
}

#[test]
fn snare_keeps_its_direct_toxin_vector() {
    let base = WeaponBase::from_data("scyotid_snare", false, &[]);
    let pool = pool_for_weapon("scyotid_snare");
    let mods: Vec<_> = ["hornet_strike", "heated_charge", "seeker"].iter()
        .map(|id| pool.iter().find(|m| m.id == *id).unwrap()).collect();
    let panel = resolve(&base, &mods, StackPolicy::Emergent);
    assert_eq!(panel.damage.total(), 40.);
    assert_eq!(panel.damage.get(DamageType::Toxin), 40.);
    assert_eq!(panel.punch_through_m, 0., "snare projectile disallows punch-through mods");

    let primary = WeaponBase::from_data("scyotid", false, &[]);
    let primary_panel = resolve(&primary, &[mods[2]], StackPolicy::Emergent);
    assert!(primary_panel.punch_through_m > 0., "primary throw still accepts punch-through mods");
}

#[test]
fn darts_leave_one_tick_on_exit_and_three_where_they_stop() {
    let mut p = weapon_fight("coda_tysis", 3.);
    assert!(p.pins_corpses);
    p.fire_rate = 0.1;
    p.punch_through_m = 0.6;
    assert_eq!(run_once(&p, &mut Rng::new(1)).field_ticks, 1);
    p.others = two_shots(true, false).others;
    p.others[0].at = Vec2::new(0., 11.);
    assert_eq!(run_once(&p, &mut Rng::new(1)).field_ticks, 4);
}
