// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::fight::procs::AreaProcs;
use crate::{
    formation::FoeSpec,
    record::{Kind, Origin, Record},
    rules::space::Vec2,
};
use DamageType::{Corrosive, Electricity, Impact, Toxin};

fn foe(hp: f64, og: f64) -> Foe {
    let mut f = frail_target(
        if hp == 0. {
            TargetMode::InfiniteHealth
        } else {
            TargetMode::InstantRespawn
        },
        0.,
        og,
    );
    f.base_health = if hp == 0. { 1e9 } else { hp };
    f
}

pub(super) fn add(p: &mut FightParams, x: f64, y: f64, hp: f64, og: f64) {
    p.others.push(FoeSpec {
        id: format!("n{}", p.others.len()),
        params: foe(hp, og),
        body_parts: mono_body(1.),
        at: Vec2::new(x, y),
    });
}

pub(super) fn base(tox: bool, dmg: f64, dot: f64, hp: f64) -> FightParams {
    FightParams {
        damage: DamageVector::new().with(Impact, dmg),
        dot_modified_base: Some(dot),
        multishot: 1.,
        fire_rate: 0.5,
        duration_seconds: 1.5,
        foe: foe(hp, 0.),
        target_at: Vec2::new(0., 4.),
        player_at: Vec2::new(0., 0.),
        ..if tox { bare(Toxin) } else { flat_base() }
    }
}

fn acid(radius_m: f64) -> crate::model::AcidShells {
    crate::model::AcidShells {
        single_pulse: false,
        blast_and_stagger: false,
        flat_element: Corrosive,
        flat_damage: 450.,
        health_fraction: 0.45,
        radius_m,
    }
}

fn damage(rec: &Record) -> impl Iterator<Item = (f64, Option<u16>, &crate::record::Damage)> {
    rec.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) => Some((e.t, e.subject, d.as_ref())),
        _ => None,
    })
}

fn traced(p: FightParams, end: f64) -> (Record, RunResult) {
    let mut rec = Record::window(0., end, 10000, 0);
    let r = run_once_traced(&p, &mut Rng::new(7), None, &mut rec);
    (rec, r)
}

#[test]
fn takedown_counts_only_field_ticks_before_discharge() {
    use crate::data::abilities::{resolve, AbilityPick, Caster};
    for (delay, expected) in [(0.75, 70.), (1.1, 50.)] {
        let mut p = base(false, 100., 100., 0.);
        p.duration_seconds = 2.5;
        p.fire_rate = 0.25;
        let picks = [AbilityPick {
            id: "takedown",
            duration_seconds: Some(3.),
            strength: Some(1.),
            element: None,
        }];
        p.abilities = resolve(&picks, &Caster::default(), "rifle", "primary");
        let mut field = cloud(crate::model::FieldStacking::Stack);
        field.first_tick_delay_seconds = delay;
        p.lingering = Some(field);
        let (rec, r) = traced(p, 2.5);
        let beams: Vec<_> = damage(&rec)
            .filter(|(_, _, d)| d.origin == Origin::Takedown)
            .map(|(_, _, d)| d.effective)
            .collect();
        // The second packet holds one field tick in either case, with no new shot.
        assert_eq!(r.shots, 1);
        assert_eq!(beams, [expected, 20.], "first field tick at {delay}");
        assert_eq!(r.sources.takedown, expected + 20.);
    }
}

#[test]

fn corpse_chain_keeps_the_lethal_tick_time() {
    let mut total = None;
    for end in [1.5, 2.] {
        let mut p = base(true, 10., 400., 50.);
        p.acid_shells = Some(acid(10.));
        for i in 1..10 {
            add(&mut p, i as f64 * 7., 4., 50., 0.)
        }
        let (rec, r) = traced(p, end);
        assert_eq!(r.kills, 19);
        assert_eq!(
            *total.get_or_insert(r.tally.effective()),
            r.tally.effective()
        );
        let times: Vec<_> = damage(&rec)
            .filter(|(_, _, d)| d.origin == Origin::Splash)
            .map(|(t, _, _)| t)
            .collect();
        assert_eq!(times, vec![1.; 18]);
    }
}

#[test]

fn fields_follow_time_across_seats() {
    let field = |t, d| {
        let mut p = base(false, 1., 1., 50.);
        p.duration_seconds = 1.;
        let mut f = cloud(crate::model::FieldStacking::Stack);
        f.damage.set(Toxin, d);
        f.modified_base = d;
        f.duration_seconds = 1.;
        f.first_tick_delay_seconds = t;
        f.takes_condition_overload = false;
        p.lingering = Some(f);
        p
    };
    for (a, b) in [(0.75, 0.25), (0.25, 0.75)] {
        let (rec, r) = traced(
            field(a, if a > 0.5 { 45. } else { 10. })
                .and_also(field(b, if b > 0.5 { 45. } else { 10. })),
            1.,
        );
        assert_eq!(r.kills, 1);
        let hits: Vec<_> = damage(&rec)
            .filter(|(_, _, d)| d.origin == Origin::Field)
            .map(|(t, _, d)| (t, d.combatant.0, d.killed))
            .collect();
        let first = usize::from(a > b);
        assert_eq!(hits, [(0.25, first, false), (0.75, 1 - first, true)]);
    }
}

#[test]

fn toxin_uses_the_applying_seats_faction() {
    for m in [1., 2.] {
        let mut p = base(false, 10., 100., 0.);
        p.faction_multiplier = m;
        let (rec, _) = traced(p.and_also(base(true, 10., 100., 0.)), 1.5);
        let hits: Vec<_> = damage(&rec)
            .filter(|(_, _, d)| d.origin == Origin::Status)
            .map(|(t, _, d)| (t, d.combatant.0, d.effective))
            .collect();
        assert_eq!(hits, [(1., 1, 51.)]);
    }
}

#[test]

fn simultaneous_toxin_ticks_keep_distinct_owners_during_fire_and_at_the_end() {
    for rate in [0.5, 1.0, 2.0] {
        let mut a = base(true, 10., 100., 0.);
        let mut b = a.clone();
        a.faction_multiplier = 2.;
        a.fire_rate = rate;
        b.fire_rate = rate;
        let (rec, _) = traced(a.and_also(b), 1.5);
        let hits: Vec<_> = damage(&rec)
            .filter(|(_, _, d)| d.origin == Origin::Status)
            .map(|(t, _, d)| (t, d.combatant.0, d.effective))
            .collect();
        assert_eq!(hits, [(1., 0, 201.), (1., 1, 51.)], "rate {rate}");
    }
}

#[test]

fn chain_hits_the_respawn_after_lethal_toxin() {
    for rate in [0.5, 0.8] {
        let mut p = base(true, 40., 400., 0.);
        add(&mut p, 2., 4., 50., 0.);
        p.fire_rate = rate;
        p.beam = Some(crate::model::BeamGeometry {
            ramp: None,
            range_m: 20.,
            damage_radius_m: 0.,
            radius_takes_multishot: false,
            chain_hops: 1,
            chain_range_m: 3.,
            chain_damage_per_hop: 1.,
            chain_compounds: false,
            chain_branching: crate::rules::chain::Branching::Serial,
            chain_takes_multishot: false,
            chain_nodes_have_radius: false,
            beams_count: 1,
            beams_acquire_deg: 0.,
            beams_range_m: 20.,
        });
        let (rec, _) = traced(p, 1.5);
        let hits: Vec<_> = damage(&rec)
            .filter(|(_, b, _)| *b == Some(1))
            .map(|(t, _, d)| (t, d.origin, d.killed))
            .collect();
        let mut expected = vec![(0., Origin::Chain, false), (1., Origin::Status, true)];
        if rate > 0.5 {
            expected.push((1.25, Origin::Chain, false));
        }
        assert_eq!(hits, expected);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Corpse,
    Host,
    Survivor,
    Break,
    Expiry,
    Expired,
}

#[test]

fn respawn_gets_a_new_corpse_explosion() {
    crowd(Case::Corpse)
}

#[test]

fn dead_host_stops_pulsing() {
    crowd(Case::Host);
    crowd(Case::Survivor)
}

#[test]

fn break_pays_its_first_pulse_before_the_next_kill() {
    crowd(Case::Break)
}

#[test]

fn early_arc_sees_magnetic_before_expiry() {
    crowd(Case::Expiry);
    crowd(Case::Expired)
}

// A pulses into B. Only B reaches C. D can kill B later without
// reaching C, so a hit on C identifies a consequence of B's state.

fn crowd(case: Case) {
    use Case::*;
    let mut total = None;
    for split in [false, true] {
        let mut p = base(false, 10., 100., 0.);
        p.duration_seconds = 2.;
        p.target_at = Vec2::new(-100., 0.);
        p.player_at = Vec2::new(0., -5.);
        add(&mut p, 0., 0., 0., 0.);
        add(
            &mut p,
            2.,
            0.,
            match case {
                Corpse => 50.,
                Host | Survivor => 100000.,
                _ => 1000.,
            },
            match case {
                Break => 100.,
                Expiry | Expired => 10000.,
                _ => 0.,
            },
        );
        add(&mut p, 4., 0., 0., 0.);
        if !matches!(case, Host | Survivor) {
            add(&mut p, -0.5, 0., 0., 0.);
        }
        if case == Corpse {
            p.acid_shells = Some(acid(3.))
        }
        let mut bodies: Vec<Body> = (0..p.body_count())
            .map(|i| {
                let b = p.body(i).unwrap();
                starting_conditions::spawn(b.params, b.at)
            })
            .collect();
        let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(
            &p.body_positions(),
            3.,
        ));
        let mut r = RunResult::default();
        let mut rec = Record::window(0., 2.1, 10000, 0);
        let mut rng = Rng::new(7);
        let (_, mut actor) = open(&p, Seat::WIELDER, &mut rng, &rec, &None);
        macro_rules! advance {
            ($t:expr) => {{
                timeline::advance_status(
                    std::slice::from_mut(&mut actor),
                    &mut bodies,
                    &mut area,
                    $t,
                    &mut r,
                    &mut rec,
                );
            }};
        }
        macro_rules! seed {
            ($i:expr,$dt:expr,$at:expr,$mb:expr) => {{
                let b = &mut bodies[$i];
                let part = mono_body(1.).remove(0);
                let mit = b.debuffs.mitigation($at, 1., 0., 1.);
                settle_procs(
                    &[$dt],
                    Seat::WIELDER,
                    $at,
                    $i,
                    InstanceScale {
                        extra_proc_seconds: 0.,
                        native_source: None,
                        native_part: None,
                        mb_live: $mb,
                        crit_multiplier: 1.,
                        part_factor: 1.,
                        landing: ProcLanding::at(1., &part),
                        attrition: 1.,
                        xh_bracket: 1.,
                        status_damage_live: 0.,
                    },
                    &mut b.debuffs,
                    &mut actor.gal,
                    &mut actor.arc,
                    &mut b.state,
                    &p,
                    &p,
                    &mit,
                    &mut r,
                    &mut rec,
                    &mut rng,
                    p.body($i).unwrap().params,
                    DEPTH_PROC,
                );
            }};
        }
        let pulse = |at, base_damage| RadialTick {
            owner: Seat::WIELDER,
            dtype: Electricity,
            at,
            base_damage,
            radius_m: 3.,
            origin_part: 0,
            head_landing: 1.,
            cause: 0,
            no_corpse_explosion: false,
            non_weapon: false,
            origin_offset: None,
            host_generation: Some(0),
        };
        if matches!(case, Host | Survivor) {
            seed!(1, Electricity, 0.25, 4000.);
            advance!(0.5);
            seed!(2, Electricity, 0.75, 10.);
            advance!(1.);
            if case == Host {
                bodies[2].state.health = 100.;
            }
            if split {
                advance!(1.5)
            }
            advance!(2.);
        } else {
            if case == Break {
                bodies[2].state.overguard = 10.;
                bodies[2].debuffs.disrupt = vec![1.5; 10];
            }
            if matches!(case, Expiry | Expired) {
                seed!(2, Toxin, 0., 10.);
                bodies[2].debuffs.disrupt = vec![0.6; 10];
            }
            bodies[1].debuffs.radial_ticks.push(pulse(
                if case == Expired { 0.75 } else { 0.25 },
                if case == Corpse { 1000. } else { 20. },
            ));
            if !matches!(case, Expiry | Expired) {
                bodies[4].debuffs.radial_ticks.push(pulse(0.75, 100000.));
            }
            if split {
                advance!(0.5);
            }
            advance!(1.25);
        }

        let times = |origin| {
            damage(&rec)
                .filter(|(t, b, d)| {
                    *b == Some(3)
                        && d.origin == origin
                        && (!matches!(case, Host | Survivor) || *t >= 1.)
                })
                .map(|(t, _, _)| t)
                .collect::<Vec<_>>()
        };
        match case {
            Corpse => {
                assert_eq!(r.kills, 2);
                assert_eq!(times(Origin::Splash), [0.25, 0.75]);
            }
            Survivor => {
                assert_eq!(r.kills, 0);
                assert_eq!(times(Origin::Status), [1.75]);
            }
            Expired => assert_eq!(bodies[2].state.overguard, 9974.),
            Host => {
                assert_eq!(r.kills, 1);
                assert!(times(Origin::Status).is_empty());
            }
            Break => {
                assert_eq!(r.kills, 1);
                assert_eq!(times(Origin::Status), [0.25]);
            }
            Expiry => {
                assert_eq!(bodies[2].state.overguard, 9909.);
                let hits: Vec<_> = damage(&rec)
                    .filter(|(_, b, _)| *b == Some(2))
                    .map(|(t, _, d)| (t, d.effective))
                    .collect();
                assert_eq!(hits, [(0.25, 85.), (1., 6.)]);
            }
        }
        assert_eq!(
            *total.get_or_insert(r.tally.effective()),
            r.tally.effective()
        );
    }
}

#[test]

fn simultaneous_pulses_use_each_owners_faction() {
    let mut p = base(false, 10., 100., 0.);
    p.target_at = Vec2::new(-100., 0.);
    add(&mut p, 0., 0., 0., 0.);
    add(&mut p, 2., 0., 0., 0.);
    let mut other = p.clone();
    other.faction_multiplier = 2.;
    let mut rec = Record::window(0., 1., 1000, 0);
    let mut rng = Rng::new(7);
    let (fight, a) = open(&p, Seat::WIELDER, &mut rng, &rec, &None);
    let (_, b) = open(&other, Seat(1), &mut rng, &rec, &None);
    let mut bodies = fight.bodies;
    PendingEvents::bind(&mut bodies);
    for owner in [Seat(0), Seat(1)] {
        bodies[1].debuffs.queue_radial_tick(RadialTick {
            owner,
            dtype: Electricity,
            at: 0.25,
            base_damage: 20.,
            radius_m: 3.,
            origin_part: 0,
            head_landing: 1.,
            cause: 0,
            no_corpse_explosion: false,
            non_weapon: false,
            origin_offset: None,
            host_generation: Some(0),
        });
    }
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(
        &p.body_positions(),
        3.,
    ));
    timeline::advance_status(
        &mut [a, b],
        &mut bodies,
        &mut area,
        1.,
        &mut RunResult::default(),
        &mut rec,
    );
    let hits: Vec<_> = damage(&rec)
        .filter(|(_, b, _)| *b == Some(2))
        .map(|(_, _, d)| (d.combatant.0, d.effective))
        .collect();
    assert_eq!(hits, [(0, 20.), (1, 40.)]);
}
