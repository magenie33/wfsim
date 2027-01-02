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

fn placed(id: &str, duration: f64, positions: &[(f64, f64)], spatial: bool) -> FightParams {
    let mut p = weapon_fight(id, duration);
    p.target_at = Vec2::new(positions[0].0, positions[0].1);
    for &(x, z) in &positions[1..] {
        p.others.push(crate::formation::FoeSpec {
            id: "neighbor".into(),
            params: p.foe.clone(),
            body_parts: p.body_parts.clone(),
            at: Vec2::new(x, z),
        });
    }
    if spatial {
        p.scene_3d = Some(std::sync::Arc::new(super::larkspur_and_tau4504::line_scene(
            positions, None,
        )));
    }
    p
}

#[test]
fn snare_one_carrier_prunes_by_range_and_ignores_weapon_bonuses() {
    let mut positions = vec![(0., 10.)];
    positions.extend((1..=12).map(|i| (f64::from(i), 10.)));
    positions.push((22., 10.));
    for spatial in [false, true] {
        for (ms, expected) in [(1., 8), (1.5, 12), (2., 13)] {
            let mut p = placed("scyotid_snare", 0.42, &positions, spatial);
            p.multishot = ms;
            p.base_damage_bonus = 5.;
            let r = run_once(&p, &mut Rng::new(7));
            assert_eq!(r.pellets, 1);
            assert_eq!(r.field_ticks, expected);
            assert_eq!(r.sources.field, 320. * f64::from(expected));
            assert_eq!(r.taken.touched(), expected as usize);
        }
    }
}

#[test]
fn snare_bind_respects_overguard_and_motion_clock() {
    use crate::rules::geometry::Vec3;
    let p = placed("scyotid_snare", 4., &[(0., 10.), (10., 10.)], true);
    let rule = p.bespoke.as_ref().unwrap().snare.unwrap();
    let (mut fight, _) = open(
        &p,
        Seat::WIELDER,
        &mut Rng::new(7),
        &crate::record::Record::off(),
        &None,
    );
    let b = &mut fight.bodies[1];
    b.state.overguard = 10.;
    displacement::bind(b, Vec3([-10., 0., 0.]), rule, 1.);
    assert!(b.debuffs.displacement.is_none() && b.debuffs.stunned_until <= 1.);
    b.state.overguard = 0.;
    displacement::bind(b, Vec3([-10., 0., 0.]), rule, 1.);
    assert_eq!(b.debuffs.stunned_until, 4.);
    assert_eq!(displacement::live_offset(b, 1.375).0[0], -5.);
    assert_eq!(displacement::live_offset(b, 1.75).0[0], -10.);
}

#[test]
fn locks_obey_distinct_target_caps_and_stack_count() {
    let positions: Vec<_> = (0..10).map(|i| (f64::from(i) * 1.1, 10.)).collect();
    for spatial in [false, true] {
        for (id, hits) in [("sepulcrum_lockon", 5), ("tenet_diplos_lock_on", 16)] {
            let mut p = placed(id, 1.24, &positions, spatial);
            p.radial = None;
            p.magazine_size = 64.;
            p.fire_rate = if hits == 5 { 0.5 } else { 1. };
            let r = run_once(&p, &mut Rng::new(4));
            assert_eq!(r.pellets, hits, "{id} {spatial}");
            assert_eq!(r.taken.touched(), if hits == 5 { 5 } else { 8 });
            assert_eq!(r.headshots, 0);
        }
    }
}

#[test]
fn locks_hold_to_outer_cone_and_drop_replacements() {
    use crate::rules::geometry::Vec3;
    let p = placed("ocucor", 2., &[(0., 10.), (2., 10.)], true);
    let (mut fight, mut me) = open(
        &p,
        Seat::WIELDER,
        &mut Rng::new(7),
        &crate::record::Record::off(),
        &None,
    );
    let scene = p.scene_3d.as_ref().unwrap();
    let target = scene.beam_center(1);
    me.tendril.count = 1;
    let mut count = |angle: f64, bodies: &[Body]| {
        let (s, c) = libm::sincos(angle.to_radians());
        let eye = target.minus(Vec3([0., 0., 10.]));
        spatial::beam::retain_locks(
            scene,
            eye,
            eye,
            Vec3([s, 0., c]),
            &p,
            &mut me.tendril,
            bodies,
            &[true, true],
            &[true, false],
        )
        .len()
    };
    for (angle, n) in [(50., 0), (39., 1), (59., 1), (61., 0), (39., 1)] {
        assert_eq!(count(angle, &fight.bodies), n);
    }
    fight.bodies[1].state.generation += 1;
    assert_eq!(count(50., &fight.bodies), 0);
}

#[test]
fn return_sweep_and_local_blast_do_not_redirect_to_body_zero() {
    use crate::rules::geometry::Vec3;
    for spatial in [false, true] {
        for id in ["cantare", "riot_848"] {
            let p = placed(id, 1., &[(6., 10.), (0., 10.), (0., 5.), (0.8, 10.)], spatial);
            let (fight, _) = open(
                &p,
                Seat::WIELDER,
                &mut Rng::new(7),
                &crate::record::Record::off(),
                &None,
            );
            let point = p.scene_3d.as_ref().map_or(Vec3([0., 0., 10.]), |s| s.beam_center(1));
            let round = Lodged {
                host: 1,
                generation: 0,
                point,
                offset: Vec3([0.; 3]),
                shot_seq: 1,
                instance: 0,
                last_multiplier: 3.,
            };
            let mut events = vec![];
            recall(&p, Seat::WIELDER, 0.2, round, &fight.bodies, &mut events);
            assert_eq!(events.len(), 2, "{id} {spatial}");
            assert_eq!(events[0].due(), Some(0.2));
            if id == "cantare" {
                assert!((0.25..0.29).contains(&events[1].due().unwrap()));
                events.clear();
                let mut bodies = fight.bodies;
                bodies[1].state.generation += 1;
                recall(&p, Seat::WIELDER, 0.2, round, &bodies, &mut events);
                assert_eq!(events.len(), 1);
                assert!(events[0].due().unwrap() > 0.2);
            } else {
                assert_eq!(events[1].due(), Some(0.2));
                let mut rounds = vec![];
                for instance in 0..40 {
                    Lodged { instance, ..round }.store(p.reload_return.unwrap(), &mut rounds);
                }
                assert_eq!(rounds.len(), 32);
            }
        }
    }
}

#[test]
fn remote_damage_precedes_reload_completion() {
    for id in ["cantare", "riot_848"] {
        for spatial in [false, true] {
            let mut p = placed(id, 0.8, &[(0., 5.), (0.8, 5.)], spatial);
            p.magazine_size = 1.;
            p.reload_seconds = 2.;
            p.infinite_reserve = true;
            // Isolate the reload multiplier from per-victim falloff, crit and proc rolls.
            if let Some(crate::build::loadout::ResolvedReloadReturn::EmbeddedBlast { explosion, .. }) = &mut p.reload_return {
                explosion.crit_chance = 0.;
                explosion.status_chance = 0.;
                explosion.falloff_reduction = 0.;
                explosion.falloff_exponent = None;
            }
            let r = run_once(&p, &mut Rng::new(7));
            if id == "cantare" {
                assert!(r.crit_tier_sum >= 3);
            } else {
                assert!(r.sources.radial > 0. && r.taken.touched() == 2);
                p.last_round_damage = 2.;
                let boosted = run_once(&p, &mut Rng::new(7));
                assert!((boosted.sources.radial - 3. * r.sources.radial).abs() < 0.01,
                    "spatial={spatial}, base={}, boosted={}", r.sources.radial, boosted.sources.radial);
            }
        }
    }
}

#[test]
fn spinning_trace_stops_at_first_live_intersection() {
    use crate::rules::geometry::Vec3;
    for spatial in [false, true] {
        let p = placed("azima_alt", 1., &[(0., 5.), (0., 10.), (3., 5.)], spatial);
        let (fight, _) = open(
            &p,
            Seat::WIELDER,
            &mut Rng::new(7),
            &crate::record::Record::off(),
            &None,
        );
        let scene = p.scene_3d.as_deref();
        let start = scene.map_or(Vec3([0.; 3]), |s| s.beam_center(0).minus(Vec3([0., 0., 5.])));
        let first = |alive: bool| {
            carriers::first(
                scene,
                &fight.bodies,
                &[alive, true, true],
                start,
                Vec3([0., 0., 1.]),
                40.,
            )
        };
        assert_eq!(first(true).unwrap().0, 0);
        assert_eq!(first(false).unwrap().0, 1);
    }
}

#[test]
fn disc_crowd_budget_is_per_projectile() {
    let mut p = placed(
        "azima_alt",
        13.,
        &[(0., 5.), (1., 5.), (-1., 5.), (0., 7.), (0., 3.)],
        true,
    );
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    let ticks = |p: &FightParams| run_once(p, &mut Rng::new(7)).field_ticks;
    let single = ticks(&p);
    assert!((1..=300).contains(&single), "{single}");
    p.multishot = 2.;
    // The discs roll independent contacts and can stagger bodies into or out of later rays.
    let double = ticks(&p);
    assert!(double > single && double <= 600, "{single}, {double}");
}

#[test]
fn azima_disc_deploys_on_floor_without_terminal_blast() {
    let mut p = placed("azima_alt", 13., &[(2., 5.)], true);
    assert!(p.radial.is_none());
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    let r = run_once(&p, &mut Rng::new(7));
    assert!(r.field_ticks > 0, "floor-deployed disc should still fire rotating rays");
}
