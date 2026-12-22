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
