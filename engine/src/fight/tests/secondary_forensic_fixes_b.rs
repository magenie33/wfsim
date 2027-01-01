// SPDX-License-Identifier: AGPL-3.0-or-later
use super::larkspur_and_tau4504::line_scene;
use super::*;
use crate::record::{Kind, Origin, Record};
use crate::rules::{geometry::Vec3, space::Vec2};

#[wfsim_gas_macro::metered]
fn body(p: &FightParams, i: usize) -> Body {
    let s = p.body(i).unwrap();
    Body {
        state: TargetState::spawn(s.params, s.at),
        debuffs: Default::default(),
        fallen: false,
        irradiate: Default::default(),
    }
}

#[test]
fn magnetic_break_keeps_tesla_but_cannot_charge_voltage() {
    for pool in [
        BrokenPool::Shield,
        BrokenPool::Overguard,
        BrokenPool::ShieldAndOverguard,
    ] {
        let mut p = flat_base();
        p.foe.base_overguard = 100000.;
        p.foe.base_shield = 100000.;
        p.arcane = arc("conjunction_voltage");
        let mut b = body(&p, 0);
        b.state.overguard = 0.;
        b.state.shield = 0.;
        b.debuffs.disrupt = vec![6.; 10];
        let mut a = ArcRuntime::init(&p);
        let mut g = GalStacks::default();
        let mut r = RunResult::default();
        let mut rec = Record::window(0., 5., 1000, 0);
        let mut rng = Rng::new(17);
        push_break_proc(
            &mut b.debuffs,
            Seat::WIELDER,
            &p,
            0.,
            pool,
            &p,
            &p.foe,
            &mut b.state,
            &mut g,
            &mut a,
            &mut r,
            &mut rec,
            &mut rng,
            0.,
            0,
        );
        process_ticks(
            &mut windows_for(&p),
            &mut b,
            &mut g,
            &mut a,
            1.1,
            &p,
            &p,
            &mut r,
            &mut rec,
            &mut rng,
            &p.foe,
            0,
        );
        assert!(r.dot_ticks > 0 && r.tally.effective() > 0.);
        assert_eq!(a.total(&p.arcane.buffs, ArcGrant::ReloadSpeed, 1.1), 0.);
        assert_eq!(a.total(&p.arcane.buffs, ArcGrant::Multishot, 1.1), 0.);
        let mit = b.debuffs.mitigation(1.1, 1., 0., 1.);
        settle_procs(
            &[DamageType::Electricity],
            Seat::WIELDER,
            1.1,
            0,
            InstanceScale {
                extra_proc_seconds: 0.,
                native_source: None,
                native_part: None,
                mb_live: 100.,
                crit_multiplier: 1.,
                part_factor: 1.,
                landing: Default::default(),
                attrition: 1.,
                xh_bracket: 1.,
                status_damage_live: 0.,
            },
            &mut b.debuffs,
            &mut g,
            &mut a,
            &mut b.state,
            &p,
            &p,
            &mit,
            &mut r,
            &mut rec,
            &mut rng,
            &p.foe,
            DEPTH_PROC,
        );
        assert!((a.total(&p.arcane.buffs, ArcGrant::ReloadSpeed, 1.1) - 0.015).abs() < 1e-7);
    }
}

#[wfsim_gas_macro::metered]
fn pair(x: f64) -> FightParams {
    let mut p = FightParams {
        target_at: Vec2::new(0., 5.),
        body_parts: BodyPart::humanoid(),
        scene_3d: Some(std::sync::Arc::new(
            line_scene(&[(0., 5.), (x, 5.)], None).with_shooting_policy(Some(0.), 0.),
        )),
        ..flat_base()
    };
    p.others.push(crate::formation::FoeSpec {
        id: "side".into(),
        params: p.foe.clone(),
        body_parts: p.body_parts.clone(),
        at: Vec2::new(x, 5.),
    });
    p
}

#[test]
fn redirected_orange_head_refreshes_frenzy_and_resets_enervate_without_charge() {
    let mut p = pair(3.);
    p.ricochet = Some(crate::model::Ricochet {
        bounces: 1,
        chance: 1.,
        range_m: 5.,
        headshot_chance: 1.,
        weakpoint_only: false,
        reflects_from_surfaces: false,
        damage_scale: 1.,
        walls_only: false,
    });
    p.others[0]
        .body_parts
        .iter_mut()
        .find(|p| p.is_head)
        .unwrap()
        .flat_crit_chance = 2.;
    p.frenzy = true;
    p.arcane = arc("secondary_enervate");
    p.duration_seconds = 5.95;
    p.bodyshot_crit_chance_multiplier = 0.;
    let mut rec = Record::window(0., 6., 5000, 0);
    let r = run_once_traced(&p, &mut Rng::new(3), None, &mut rec);
    assert!(rec.events().iter().any(
        |e| matches!(&e.kind,Kind::Damage(d) if d.origin==Origin::Own && !d.head && d.crit_tier==0)
    ));
    assert!(rec.events().iter().any(|e|matches!(&e.kind,Kind::Damage(d) if d.origin==Origin::Ricochet && d.head && d.crit_tier==2)));
    assert_eq!(
        (r.weakpoint_hits, r.headshots, r.headshots_on_others),
        (0, 0, 0)
    );
    assert!(r.shots > 10);
    let rep = replay(&p, monte_carlo(&p, 1, 3).median_run.rng_state, 20);
    let i = rep
        .buffs_of(0)
        .iter()
        .position(|b| b.id == "arcane:secondary_enervate")
        .unwrap();
    let stacks: Vec<_> = rep.frames.iter().map(|f| f.stacks_of(0)[i]).collect();
    assert!(stacks.windows(2).any(|w| w == [5, 0]), "{stacks:?}");
}

#[test]
fn both_transitions_price_static_and_live_arcane_reload() {
    for (id, bonus) in [("secondary_merciless", 0.3), ("conjunction_voltage", 0.6)] {
        let base = FightParams {
            body_parts: all_head(),
            magazine_size: 8.,
            ..flat_base()
        };
        let p = FightParams {
            arcane: arc_stacked(id),
            body_parts: all_head(),
            magazine_size: 1.,
            duration_seconds: 6.,
            cycle: Some(IncarnonCycle {
                starts_primed: false,
                base_form: Box::new(base),
                arms: Arms::Gauge {
                    charge_on: crate::model::ChargeOn::WeakpointHits,
                    charges_to_fill: 1,
                },
                ends: Ends::ChargeMagazine,
                transmute_out_seconds: 0.5,
                transmute_seconds: 1.,
                reload_bucket: 0.,
            }),
            ..flat_base()
        };
        let mut rec = Record::window(0., 6., 5000, 0);
        run_once_traced(&p, &mut Rng::new(3), None, &mut rec);
        let spans: Vec<_> = rec
            .events()
            .iter()
            .filter_map(|e| match e.kind {
                Kind::TransformStart {
                    seconds,
                    into_transmuted,
                } => Some((seconds, into_transmuted)),
                _ => None,
            })
            .collect();
        assert!(spans.len() >= 2, "{id}: {spans:?}");
        for (s, into) in spans {
            let raw = if into { 1. } else { 0.5 };
            assert!((s - raw / (1. + bonus)).abs() < 1e-6, "{id} {into} {s}");
        }
    }
}

#[wfsim_gas_macro::metered]
fn chain_echo(stacks: usize, x: f64, lethal: bool, on_resume: impl FnOnce(&mut [Body; 2])) -> bool {
    let mut p = pair(x);
    p.arcane = arc("secondary_irradiate");
    if lethal {
        p.others[0].params = frail_target(TargetMode::InstantRespawn, 0., 0.);
    }
    let mut bodies = [body(&p, 0), body(&p, 1)];
    bodies[1].debuffs.confusion = vec![20.; stacks];
    let mut a = ArcRuntime::init(&p);
    let mut gal = GalStacks::default();
    let mut r = RunResult::default();
    let mut rec = Record::window(0., 1., 1000, 0);
    let mut d = crate::rules::rng::Draws::new(42);
    let mut w = windows_for(&p);
    let vector = DamageVector::new().with(DamageType::Impact, 100.);
    let composition = TargetComposition {
        echo: None,
        vector,
        stage_mb: 100.,
        aimed_total: 100.,
        adaptive_enabled: false,
        displacement: Default::default(),
        chain_crit: None,
    };
    let inst = crate::rules::chain::Instance {
        target: 1,
        share: 1.,
        multishot: false,
        headshot: false,
        part_factor: 1.,
        status_part_factor: 1.,
        status_landing: 1.,
    };
    spread_hit(
        Seat::WIELDER,
        &mut w,
        &inst,
        &mut bodies[1],
        &p.body(1).unwrap(),
        100.,
        TypeShares::of(&vector),
        1.,
        0,
        1.,
        100.,
        0.,
        &[DamageType::Radiation],
        &composition,
        &p,
        &p,
        &mut gal,
        &mut a,
        &mut r,
        &mut rec,
        &mut d,
        0.,
        SpreadBy::Chain,
        false,
        true,
        p.co_base,
        None,
    );
    if !lethal {
        assert_eq!(bodies[1].debuffs.confusion.len(), 10);
    }
    let before = r.taken.by_body().0[1];
    on_resume(&mut bodies);
    irradiate::drain_echoes(
        Seat::WIELDER,
        &mut w,
        &mut bodies,
        &p,
        &p,
        &spread::SpreadGeometry::new(&p),
        &mut gal,
        &mut a,
        &mut r,
        &mut rec,
        &mut d,
        0.05,
    );
    assert_eq!(r.taken.by_body().0[1], before);
    r.taken.by_body().0[0] > 0.
}

#[test]
fn chain_requires_ten_before_the_hit_even_on_kill() {
    for lethal in [false, true] {
        assert!(!chain_echo(9, 3., lethal, |_| {}));
        assert!(chain_echo(10, 3., lethal, |_| {}));
    }
}

#[test]
fn echo_queries_live_host_and_recipient_on_resume() {
    assert!(!chain_echo(10, 3., false, |b| {
        b[0].debuffs.displacement = Some(displacement::Motion::stationary(Vec3([-6., 0., 0.]), 0.));
    }));
    assert!(chain_echo(10, 9., false, |b| {
        b[1].debuffs.displacement = Some(displacement::Motion::stationary(Vec3([-4., 0., 0.]), 0.));
    }));
    assert!(!chain_echo(10, 3., false, |b| {
        b[0].state.phase = Phase::Respawning { until: 5. };
    }));
}

#[test]
fn prone_recipient_can_reach_into_the_echo_at_the_same_root() {
    let reaches = |pose| {
        chain_echo(10, 3., false, |b| {
            b[0].debuffs.displacement =
                Some(displacement::Motion::stationary(Vec3([3., 0., -8.]), 0.));
            b[0].debuffs.frozen_until = Some(2.);
            b[0].debuffs.frozen_pose = pose;
        })
    };
    assert!(!reaches(0));
    assert!(reaches(2));
}
