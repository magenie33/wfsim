// SPDX-License-Identifier: AGPL-3.0-or-later
use super::larkspur_and_tau4504::line_scene;
use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::record::{Kind, Origin, Record};
use crate::rules::space::Vec2;

#[wfsim_gas_macro::metered]
fn gun(id: &str, positions: &[(f64, f64)]) -> FightParams {
    let base = WeaponBase::from_data(id, false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(3.);
    arena.scene_3d = Some(std::sync::Arc::new(line_scene(positions, None)));
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p.target_at = Vec2::new(positions[0].0, positions[0].1);
    p.body_parts = mono_body(1.);
    p.foe.base_health = 1e12;
    p.spread = None;
    p.fire_rate = 0.05;
    for &(x, z) in &positions[1..] {
        p.others.push(crate::formation::FoeSpec {
            id: "neighbor".into(),
            params: p.foe.clone(),
            body_parts: p.body_parts.clone(),
            at: Vec2::new(x, z),
        });
    }
    p
}

#[test]
fn pile_growth_and_saturated_child_budget() {
    for (id, two) in [("stug", 0.76), ("stug_incarnon", 1.27)] {
        let b = gun(id, &[(0., 5.)]).blob.unwrap();
        assert_eq!(b.radius_at(1), 0.3);
        assert!((b.radius_at(2) - two).abs() < 1e-9);
        assert_eq!(b.radius_at(b.cap), 2.8);
    }
    let rule = gun("stug_incarnon", &[(0., 5.)])
        .bespoke
        .unwrap()
        .blob_children
        .unwrap();
    assert_eq!(
        (rule.cap, rule.radius, rule.terminal_multiplier),
        (70, 1.5, 1.)
    );
    for (live, expected) in [
        (0, [2, 2, 3, 4, 5]),
        (66, [2, 2, 2, 3, 4]),
        (67, [2, 2, 2, 2, 3]),
        (68, [2; 5]),
        (69, [1; 5]),
        (70, [0; 5]),
    ] {
        assert_eq!(
            [1, 2, 3, 4, 5].map(|n| BlobFragment::count(rule, n, 5, live)),
            expected
        );
    }
}

#[test]
fn child_blast_reads_live_crit_and_advances_once_per_explosion() {
    let mut p = gun("stug_incarnon", &[(0., 5.), (0.5, 5.), (4., 5.)]);
    p.arcane.enervate_rank = Some(0);
    let center = p.scene_3d.as_ref().unwrap().body_aabb_center(0);
    let mut rec = Record::window(0., 4., 200, 0);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(1), &rec, &None);
    me.enervate.as_ref().unwrap().seed(20, &mut me.bar);
    for (at, terminal, expected) in [(0.1, false, 0.), (0.2, true, 0.1)] {
        let event = BlobFragment {
            owner: me.seat,
            at,
            center,
            terminal,
        };
        event.settle(
            &mut turn!(me, &p, &mut me.d),
            &mut f.r,
            &mut rec,
            &mut f.bodies,
        );
        assert!((me.bar.total_contributions().flat_crit_chance - expected).abs() < 1e-6);
    }
    let hits: Vec<_> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.origin == Origin::Blob => Some(d),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 4);
    assert!(hits.iter().all(|d| d.radial));
    assert!(hits[..2].iter().all(|d| d.crit_tier >= 2));
    assert!(hits[2..].iter().all(|d| d.crit_tier < 2));
    assert_eq!(hits[0].base, hits[2].base);
}

#[test]
fn primary_blast_curve_survives_all_secondary_grips() {
    let id = "sporelacer_secondary";
    for grip in ["gibber", "ramble", "ulnaris", "lovetap", "haymaker"] {
        let a = crate::data::weapons::kitguns::assembly_of(id, grip, "arcroid").unwrap();
        let base = WeaponBase::from_data_assembled(id, false, &[], Some(&a.into()));
        let p = crate::build::loadout::resolve(&base, &[], StackPolicy::Emergent);
        let blast = p.radial.unwrap();
        assert_eq!(blast.falloff_exponent, Some(0.5));
        assert_eq!(blast.falloff_reduction, 1.);
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            assert!((blast.falloff_at(t * blast.radius_m) - (1.0_f64 - t).sqrt()).abs() < 1e-6);
        }
        assert_eq!(p.cluster.unwrap().blast.falloff_exponent, Some(0.2));
    }
}

#[test]
fn expanding_waves_clear_near_flanks_before_reaching_full_span() {
    for id in [
        "ballistica_incarnon",
        "ballistica_prime_incarnon",
        "rakta_ballistica_incarnon",
    ] {
        let p = gun(id, &[(0., 10.)]);
        let wave = p.ballistics.unwrap().wave_resize.unwrap();
        assert_eq!(p.projectile_width_m, 0.);
        for (z, hit) in [(2., false), (4., false), (8., true), (12., true)] {
            let s = line_scene(&[(0., z), (2.4, z)], None);
            let path = s.trace_for_form(
                None,
                false,
                0.,
                0.,
                p.projectile_speed_mps,
                None,
                0.,
                true,
                false,
                p.projectile_width_m,
                Some(wave),
                80.,
                &[true, true],
                None,
            );
            assert!(path.impacts.iter().any(|h| h.body == 0));
            assert_eq!(path.impacts.iter().any(|h| h.body == 1), hit, "{id} {z}");
        }
    }
}

#[test]
fn avatar_seek_spends_only_one_of_two_reflections() {
    for id in ["angstrum_incarnon", "prisma_angstrum_incarnon"] {
        let p = gun(id, &[(0., 6.), (2., 9.), (4., 12.)]);
        let b = p.ballistics.unwrap();
        assert_eq!((b.avatar_bounces, b.max_bounces), (1, 2));
        let r = run_once(&p, &mut Rng::new(4));
        assert_eq!(r.shots, 1);
        assert_eq!(r.taken.touched(), 2, "{id}");
    }
}

#[test]
fn avatar_crossings_never_schedule_child_damage() {
    let p = gun("stug_incarnon", &[(0., 5.), (0., 5.)]);
    let scene = p.scene_3d.as_ref().unwrap();
    let mut rec = Record::window(0., 6., 200, 0);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &rec, &None);
    f.entities.push(Entity::Pile(BlobPile {
        owner: me.seat,
        part: p.blob.unwrap(),
        contact: BlobContact {
            body: 0,
            spot: 0,
            head: false,
            weakpoint: false,
            critical_head: false,
            base_form: false,
            generation: f.bodies[0].state.generation,
            head_bracket: 1.,
            center: Some(scene.body_aabb_center(0)),
        },
        stacks: 5,
        fuse_at: 0.1,
        next_tick: 1.,
    }));
    process_entities(
        &mut f.entities,
        0.100001,
        &mut turn!(me, &p, &mut me.d),
        &mut f.r,
        &mut rec,
        &mut f.bodies,
    );
    let flights = rec.spatial_flights();
    assert_eq!(flights.len(), 5);
    assert!(flights.iter().any(|s| !s.flight.impacts.is_empty()));
    let blasts: usize = flights.iter().map(|s| s.flight.detonations.len()).sum();
    assert_eq!(
        f.entities
            .iter()
            .filter(|e| matches!(e, Entity::Fragment(_)))
            .count(),
        blasts
    );
    assert_eq!(
        f.entities
            .iter()
            .filter(|e| matches!(e, Entity::Fragment(x) if x.terminal))
            .count(),
        5
    );
}
