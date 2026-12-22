// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::space::Vec2;

#[test]
fn flare_groups_each_proc_and_refreshes_the_group() {
    let p = FightParams {
        arcane: arc("cascadia_flare"),
        ..flat_base()
    };
    let mut a = ArcRuntime::init(&p);
    let spec = &p.arcane.buffs[0];
    a.next_instance();
    for _ in 0..4 {
        a.bump_trigger(&p.arcane.buffs, ArcTrigger::HeatStatus, 0.);
    }
    assert_eq!(a.states[0].current(spec, 0.), 4);
    assert_eq!(4. * spec.per_stack, 0.48);
    a.bump_trigger(&p.arcane.buffs, ArcTrigger::HeatStatus, 9.9);
    assert_eq!(a.states[0].current(spec, 10.1), 5);
    assert_eq!(a.states[0].current(spec, 20.), 0);
}

#[test]
fn refill_truncates_each_kill_before_drawing() {
    for (cap, expected) in [(37., [1, 2, 3, 4, 5, 7]), (60., [1, 3, 5, 7, 9, 12])] {
        for (pct, n) in [0.03, 0.06, 0.09, 0.12, 0.15, 0.2]
            .into_iter()
            .zip(expected)
        {
            assert_eq!(super::super::state::refill_rounds(cap, pct), f64::from(n));
        }
    }
    assert_eq!(super::super::state::refill_rounds(100., 0.15), 15.);
}

#[test]
fn mutation_balances_kills_and_unique_grenade_victims() {
    for (hits, kill, expected) in [
        (0, false, 0.9),
        (1, false, 0.9),
        (2, false, 0.9),
        (3, false, 1.2),
        (1, true, 1.2),
        (3, true, 1.5),
    ] {
        let mut m = crate::fight::grenades::Mutation::default();
        for _ in 0..4 {
            m.on_kill(0.3, 3.);
        }
        m.on_fire();
        for i in 0..hits {
            m.record_radial_hit(i, 0);
            m.record_radial_hit(i, 0);
        }
        if kill {
            m.on_kill(0.3, 3.);
        }
        m.settle_check(0.3);
        assert!((m.bonus - expected).abs() < 1e-9);
    }
}

fn crowd(n: usize) -> (FightParams, Vec<Body>) {
    let mut p = flat_base();
    p.target_at = Vec2::new(0., 40.);
    p.others = (1..n)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: mono_body(1.),
            at: Vec2::new(i as f64, 40.),
        })
        .collect();
    let bodies = (0..n)
        .map(|i| Body {
            irradiate: Default::default(),
            state: TargetState::spawn(&p.foe, Vec2::new(i as f64, 40.)),
            debuffs: DebuffState::default(),
            fallen: false,
        })
        .collect();
    (p, bodies)
}

#[test]
fn spores_interleave_skip_duplicates_and_expire_assists() {
    let sp = WeaponBase::from_data("dual_coda_torxica", false, &[])
        .bespoke
        .unwrap()
        .spore_on_kill
        .unwrap();
    for (delay, buff, expected) in [(4.99, false, 4), (5., true, 6), (5.01, false, 0)] {
        let (p, mut bodies) = crowd(9);
        bodies[1].debuffs.spore_until = Some(20.);
        if buff {
            bodies[1].debuffs.spore_contact(sp, 0., false);
        }
        for body in &mut bodies[..2] {
            body.debuffs.spore_contact(sp, 0., true);
            body.debuffs.on_death(delay, Seat::WIELDER, None, &p.foe);
            body.fallen = true;
        }
        super::super::procs::drain_transfers(&mut bodies, &p, &mut RunResult::default());
        assert_eq!(
            bodies
                .iter()
                .filter(|b| b.debuffs.spore_until.is_some())
                .count(),
            expected
        );
    }
}

#[test]
fn microwave_refreshes_one_type_on_contact_without_an_ordinary_proc() {
    let mut foe = Foe::training_dummy();
    let mut db = DebuffState::default();
    db.microwave_contact(&foe, 100., 0.);
    db.microwave_contact(&foe, 100., 1.);
    db.prune(6.99, 1.);
    assert_eq!(db.distinct_statuses(), 1);
    db.prune(7., 1.);
    assert_eq!(db.distinct_statuses(), 0);
    foe.overguard_blocks_microwave = true;
    db.microwave_contact(&foe, 100., 8.);
    assert_eq!(db.distinct_statuses(), 0);
    foe.status_immunities = crate::rules::status::ORDINARY_DAMAGE_TYPES.to_vec();
    db.microwave_contact(&foe, 0., 9.);
    assert_eq!(db.distinct_statuses(), 0);
    let beam = WeaponBase::from_data("kuva_nukor", false, &[])
        .beam
        .unwrap();
    assert_eq!(
        (
            beam.chain_hops,
            beam.chain_range_m,
            beam.chain_damage_per_hop
        ),
        (2, 9., 0.5)
    );
    assert!(beam.chain_compounds);
    use crate::rules::chain::{resolve, Spec, Splash};
    for (x, expected) in [(-8., vec![1., 0.5, 0.25]), (16., vec![1., 0.5])] {
        let hits = resolve(
            &[Vec2::ORIGIN, Vec2::new(8., 0.), Vec2::new(x, 0.)],
            &[0],
            Splash {
                at: Vec2::ORIGIN,
                radius_m: 0.,
            },
            Spec {
                hops: beam.chain_hops,
                range_m: beam.chain_range_m,
                falloff: beam.chain_damage_per_hop,
                compounds: beam.chain_compounds,
                branching: beam.chain_branching,
            },
        );
        assert_eq!(hits.iter().map(|h| h.share).collect::<Vec<_>>(), expected);
    }
    assert_eq!(
        beam.chain_branching,
        crate::rules::chain::Branching::LastContact
    );
}

#[test]
fn profiles_separate_direct_duration_and_non_impact_reactions() {
    for id in ["epitaph_uncharged", "epitaph_prime_uncharged"] {
        let b = WeaponBase::from_data(id, false, &[]);
        let panel = crate::build::loadout::resolve(&b, &[], StackPolicy::Emergent);
        assert_eq!(panel.bespoke.unwrap().direct_extra_proc_seconds, 4.);
        assert_eq!(
            panel.radial.unwrap().forced_procs,
            crate::rules::damage::ForcedProcs::from_types([DamageType::Cold])
        );
    }
    let b = WeaponBase::from_data("onos_incarnon", false, &[]);
    let shot = &b.melee_profiles["power_shot"];
    assert_eq!(shot.forced_procs, [DamageType::Heat]);
    assert_eq!(shot.independent_procs, ["big_stagger"]);
}

#[test]
fn exit_reload_follows_source_and_draws_only_missing_ammo() {
    for id in [
        "gammacor_incarnon",
        "synoid_gammacor_incarnon",
        "sicarus_incarnon",
        "sicarus_prime_incarnon",
    ] {
        let b = WeaponBase::from_data(id, false, &[]);
        assert_eq!(
            b.bespoke.unwrap().reload_on_exit,
            id != "sicarus_prime_incarnon"
        );
    }
    for (mut reserve, expected) in [(0., 3.), (2., 5.), (9., 12.), (20., 12.)] {
        assert_eq!(
            3. + draw_from(&mut reserve, false, reload_draw(12., 3.)),
            expected
        );
    }
}

#[test]
fn cryogenic_centers_each_burst_on_a_surviving_puncture_victim() {
    for (rank, stacks) in [1, 1, 2, 2, 3, 3].into_iter().enumerate() {
        let fx = crate::data::arcanes::secondary("secondary_cryogenic")
            .unwrap()
            .fx(
                rank as u32,
                StackPolicy::Emergent,
                &[],
                crate::data::tenno::default_tenno(),
            );
        assert_eq!(fx.cold_bursts_on_puncture, stacks);
        assert_eq!(fx.cold_burst_radius_m, 10. + rank as f64);
    }
    for (count, kill) in [(1, false), (2, false), (1, true)] {
        let (mut p, _) = crowd(4);
        p.arcane = arc("secondary_cryogenic");
        p.others[2].at = Vec2::new(15.1, 40.);
        p.duration_seconds = 0.5;
        p.forced_procs = vec![DamageType::Puncture; count];
        if kill {
            p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
            p.damage = DamageVector::new().with(DamageType::Impact, 1e6);
        }
        let r = run_once(&p, &mut Rng::new(23));
        assert_eq!(r.procs, if kill { 0 } else { 10 * count as u32 });
    }
}

#[test]
fn direct_proc_time_precedes_duration_scaling() {
    for (id, ticks) in [
        ("epitaph_uncharged", 10),
        ("epitaph_prime_uncharged", 10),
        ("epitaph", 6),
        ("epitaph_prime", 6),
    ] {
        for factor in [1, 2] {
            let b = WeaponBase::from_data(id, false, &[]);
            let p = FightParams {
                bespoke: b.bespoke,
                status_duration_multiplier: f64::from(factor),
                fire_rate: 0.02,
                duration_seconds: 21.,
                dot_modified_base: Some(100.),
                ..bare(DamageType::Slash)
            };
            let r = run_once(&p, &mut Rng::new(11));
            assert_eq!(r.dot_ticks, ticks * factor, "{id}");
        }
    }
}

#[test]
fn spectra_ramps_per_target_without_ricochet() {
    let b = WeaponBase::from_data("spectra_vandal", false, &[]);
    assert!(b.ricochet.is_none());
    assert!(b.beam_ramp.unwrap().per_target);
    let mut clock = super::super::beam::BeamRamp::default();
    for (at, step, expected) in [
        (0., 0., 20.),
        (1. / 12., 1. / 12., 31.111111111),
        (0.3, 0.3 - 1. / 12., 60.),
        (0.6, 0.3, 100.),
    ] {
        assert!(
            (100. * clock.tick(at, step, b.beam_ramp_floor, b.beam_ramp) - expected).abs() < 1e-6
        );
    }
    for (delay, expected) in [(0.79, 100.), (0.81, 99.333333333)] {
        let mut cooled = clock;
        assert!(
            (100. * cooled.tick(0.6 + delay, 0., b.beam_ramp_floor, b.beam_ramp) - expected).abs()
                < 1e-6
        );
    }
    let mut targets = super::super::beam::TargetRamp::default();
    targets.hit(0, 0., 0.6, b.beam_ramp_floor, b.beam_ramp);
    assert_eq!(targets.hit(1, 1., 0., b.beam_ramp_floor, b.beam_ramp), 0.2);
}

#[test]
fn skull_shots_requires_head_and_expires_before_the_next_slow_shot() {
    for rank in 0..=3 {
        let card =
            crate::data::mods::at_rank(&format!("skull_shots@{rank}")).unwrap_or_else(|| {
                crate::data::mods::pool_for_weapon("viper")
                    .into_iter()
                    .find(|m| m.id == "skull_shots")
                    .unwrap()
            });
        let mut buff = card
            .effects
            .iter()
            .find_map(|e| match e {
                crate::model::ModEffect::GrantsStackingBuff(b) => Some(*b),
                _ => None,
            })
            .unwrap();
        assert_eq!(buff.duration, 0.5 * f64::from(rank + 1));
        buff.chance = 1.;
        for (head, weak, rate, free) in [
            (true, true, 4., true),
            (false, true, 4., false),
            (false, false, 4., false),
            (true, true, 0.4, false),
        ] {
            let mut parts = mono_body(1.);
            parts[0].is_head = head;
            parts[0].is_weak_point = weak;
            let p = FightParams {
                stacking_buffs: vec![buff],
                body_parts: parts,
                magazine_size: 3.,
                fire_rate: rate,
                duration_seconds: 10.,
                ..flat_base()
            };
            assert_eq!(
                run_once(&p, &mut Rng::new(4)).reloads == 0,
                free,
                "{head} {weak} {rate}"
            );
        }
    }
}

fn last_stacks(p: &FightParams, id: &str) -> u32 {
    let s = monte_carlo(p, 1, 3);
    let rep = replay(p, s.median_run.rng_state, 20);
    let i = rep.buffs_of(0).iter().position(|b| b.id == id).unwrap();
    u32::from(rep.frames.last().unwrap().stacks_of(0)[i])
}

#[test]
fn enervate_reads_the_launch_behavior() {
    for (id, count) in [("azima", 4), ("azima_alt", 0)] {
        let b = WeaponBase::from_data(id, false, &[]);
        let p = FightParams {
            bespoke: b.bespoke,
            arcane: arc("secondary_enervate"),
            duration_seconds: 3.9,
            ..flat_base()
        };
        assert_eq!(last_stacks(&p, "arcane:secondary_enervate"), count);
    }
}

#[test]
fn stormburst_counts_fresh_electricity_and_pierced_victims() {
    let b = WeaponBase::from_data(
        "furis",
        true,
        &["furis_evo1_incarnon_form", "furis_stormburst"],
    );
    let panel = crate::build::loadout::resolve(&b, &[], StackPolicy::Emergent);
    let p = FightParams::from_panel(
        &panel,
        &crate::arena::Arena::training(1.),
        &ArcaneFx::none(),
    );
    let buff = *p
        .stacking_buffs
        .iter()
        .find(|b| {
            b.trigger == crate::model::BuffTrigger::HitEnemyWithStatus(DamageType::Electricity)
        })
        .unwrap();
    assert_eq!(
        (buff.per_stack, buff.duration, buff.max_stacks),
        (0.4, 2., 3)
    );
    for n in 1..=4 {
        let (mut p, _) = crowd(n);
        for (i, other) in p.others.iter_mut().enumerate() {
            other.at = Vec2::new(0., 41. + i as f64);
        }
        p.stacking_buffs = vec![buff];
        p.forced_procs = vec![DamageType::Electricity];
        p.punch_through_m = 10.;
        p.duration_seconds = 0.9;
        assert_eq!(last_stacks(&p, buff.id), n.min(3) as u32);
    }
}

#[test]
fn one_pull_counts_heat_on_each_pellet_or_each_pierced_body() {
    for n in [1, 4] {
        let (mut p, _) = crowd(n);
        for (i, other) in p.others.iter_mut().enumerate() {
            other.at = Vec2::new(0., 41. + i as f64);
        }
        p.arcane = arc("cascadia_flare");
        p.forced_procs = vec![DamageType::Heat];
        p.multishot = 4. / n as f64;
        p.base_multishot = p.multishot;
        p.fire_rate = 0.1;
        p.duration_seconds = 6.5;
        p.punch_through_m = 10.;
        assert_eq!(last_stacks(&p, "arcane:cascadia_flare"), 4);
    }
}

#[test]
fn hemorrhage_rolls_once_per_impacted_victim_with_the_contact_duration() {
    let (mut p, _) = crowd(2);
    p.others[0].at = Vec2::new(0., 41.);
    p.bespoke = WeaponBase::from_data("epitaph_prime_uncharged", false, &[]).bespoke;
    p.punch_through_m = 10.;
    p.fire_rate = 0.02;
    p.duration_seconds = 20.5;
    p.status_duration_multiplier = 2.;
    p.dot_modified_base = Some(100.);
    p.proc_conversion = Some(crate::build::loadout::ProcConv {
        from: DamageType::Impact,
        to: DamageType::Slash,
        chance: 1.,
        low_rate_threshold: 2.5,
        low_rate_multiplier: 1.,
    });
    p.forced_procs = vec![DamageType::Impact; 2];
    let r = run_once(&p, &mut Rng::new(11));
    assert_eq!((r.procs, r.dot_ticks), (6, 40));
    let b = WeaponBase::from_data("onos_incarnon", false, &[]);
    p.forced_procs = b.melee_profiles["power_shot"].forced_procs.clone();
    let r = run_once(&p, &mut Rng::new(11));
    assert_eq!(r.procs, 2);
}
