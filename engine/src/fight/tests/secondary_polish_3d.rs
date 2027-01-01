// SPDX-License-Identifier: AGPL-3.0-or-later
use super::larkspur_and_tau4504::line_scene;
use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::record::{Kind, Origin, Record};
use crate::rules::{geometry::Vec3, space::Vec2};

#[wfsim_gas_macro::metered]
fn packets(rec: &Record, origin: Origin) -> usize {
    rec.events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if d.origin == origin))
        .count()
}

#[wfsim_gas_macro::metered]
fn placed(id: &str, positions: &[(f64, f64)]) -> FightParams {
    let base = WeaponBase::from_data(id, false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(3.);
    arena.scene_3d = Some(std::sync::Arc::new(line_scene(positions, None)));
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p.tenno.knockdown_resistance = 0.;
    p.target_at = Vec2::new(positions[0].0, positions[0].1);
    p.body_parts = mono_body(1.);
    p.respawn_cooldown_seconds = 5.;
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
fn marks_follow_the_next_live_body_outside_the_initial_cone() {
    for id in ["sepulcrum_lockon", "tenet_diplos_lock_on"] {
        let mut p = placed(id, &[(0., 5.), (10., 1.)]);
        p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
        p.foe.base_health = 1.;
        p.radial = None;
        p.magazine_size = 60.;
        let r = run_once(&p, &mut Rng::new(4));
        assert_eq!(r.taken.touched(), 2, "{id} kills {}", r.kills);
    }
}

#[test]
fn reload_follows_flank_and_rejects_replaced_contact_but_keeps_blast() {
    for replaced in [false, true] {
        let p = placed("catabolyst", &[(0., 9.), (2., 1.)]);
        let mut rec = Record::window(0., 5., 200, 0);
        let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(1), &rec, &None);
        me.aimed_body = 1;
        f.bodies[0].state.phase = Phase::Respawning { until: 5. };
        f.entities.push(Entity::Volley(Volley {
            owner: me.seat,
            at: 0.,
            from_empty: true,
        }));
        process_entities(
            &mut f.entities,
            1e-6,
            &mut turn!(me, &p, &mut me.d),
            &mut f.r,
            &mut rec,
            &mut f.bodies,
        );
        let Entity::ReloadGrenade(g) = f.entities[0] else {
            panic!()
        };
        assert_eq!(g.contact_body, Some((1, f.bodies[1].state.generation)));
        if replaced {
            f.bodies[1].state.generation += 1;
        }
        process_entities(
            &mut f.entities,
            1.,
            &mut turn!(me, &p, &mut me.d),
            &mut f.r,
            &mut rec,
            &mut f.bodies,
        );
        assert_eq!(me.bespoke.stagger_events.len(), 1);
        // Direct grenade contact triggers Impact stagger; radial blast alone does not stagger survivors.
        assert_eq!(f.bodies[1].debuffs.displacement.is_some(), !replaced);
        assert_eq!(
            packets(&rec, Origin::ReloadGrenade),
            if replaced { 1 } else { 2 }
        );
    }
}

#[test]
fn mine_contacts_follow_only_the_original_generation_and_world_misses_stay_put() {
    for id in ["aegrit", "talons", "castanas", "sancti_castanas"] {
        let p = placed(id, &[(0., 2.)]);
        assert_eq!(p.sticky_grenade_chance, 1.);
        let scene = p.scene_3d.as_ref().unwrap();
        let mut rec = Record::window(0., 5., 200, 0);
        let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &rec, &None);
        let start = scene.body_aabb_center(0);
        let hit = scene
            .contact_impact(
                start.along(Vec3([0., 0., -1.]), 2.),
                Vec3([0., 0., 1.]),
                4.,
                0.,
                &[true],
            )
            .unwrap();
        let mut mine = PlantedMine::new(
            p.radial.unwrap(),
            OrbCentre::Spatial(hit.point),
            false,
            0.,
            None,
            None,
        );
        let ground = mine;
        mine.attach(scene, &hit, &f.bodies[0], 0.);
        f.bodies[0].debuffs.displacement =
            Some(displacement::Motion::stationary(Vec3([1., 0., 0.]), 0.));
        let moved = OrbCentre::Spatial(hit.point.along(Vec3([1., 0., 0.]), 1.));
        assert!(mine.center(&p, &f.bodies, 1.).within_distance(moved, 1e-6));
        assert!(
            ground
                .center(&p, &f.bodies, 1.)
                .within_distance(ground.at, 1e-6)
        );
        f.bodies[0].state.generation += 1;
        assert!(
            mine.center(&p, &f.bodies, 1.)
                .within_distance(ground.at, 1e-6)
        );
        f.bodies[0].state.generation -= 1;
        me.bespoke.live_mines.push(mine);
        detonate_manual_alt_fire(
            1.,
            me.seat,
            &mut me.bespoke,
            &mut me.windows,
            &me.field_ctx,
            &mut me.bar,
            &mut me.enervate,
            &mut me.gal,
            &mut me.arc,
            &p,
            &p,
            &mut f.r,
            &mut rec,
            &mut me.d,
            &mut f.bodies,
        );
        assert_eq!(me.bespoke.stagger_events.len(), 1, "{id}");
        assert!(f.r.effective_damage() > 0.);
        assert_eq!(
            displacement::live_offset(&f.bodies[0], 1.2),
            Vec3([1., 0., 0.]),
            "{id}"
        );
    }
}

#[test]
fn thrown_fan_has_distinct_paths_and_no_contact_detonation() {
    for id in ["aegrit", "talons"] {
        let mut p = placed(id, &[(0., 10.), (-4., 10.), (4., 10.)]);
        p.multishot = 3.;
        p.duration_seconds = 0.48;
        let mut rec = Record::window(0., 1., 100, 0);
        run_once_traced(&p, &mut Rng::new(3), None, &mut rec);
        let paths = rec.spatial_flights();
        assert!(paths.len() >= 3, "{id} {}", paths.len());
        let x = paths[0].flight.direction.0[0];
        assert!(paths.iter().any(|v| v.flight.direction.0[0] < x));
        assert!(paths.iter().any(|v| v.flight.direction.0[0] > x));
        assert!(paths.iter().all(|v| v.flight.radial_impacts.is_empty()));
    }
}

#[test]
fn burst_origin_and_spores_use_live_positions_at_distinct_times() {
    let p = placed("zymos", &[(0., 10.), (31., 10.), (-5., 10.)]);
    let mut rec = Record::window(0., 5., 200, 0);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(2), &rec, &None);
    f.bodies[0].debuffs.displacement =
        Some(displacement::Motion::stationary(Vec3([20., 0., 0.]), 0.));
    f.entities.push(Entity::Embed(EmbedState::new(
        me.seat,
        p.embed.unwrap(),
        0,
        0.,
        true,
        0,
        1.,
        1.,
        0,
    )));
    process_entities(
        &mut f.entities,
        1.2,
        &mut turn!(me, &p, &mut me.d),
        &mut f.r,
        &mut rec,
        &mut f.bodies,
    );
    assert_eq!(packets(&rec, Origin::Embed), 1);
    f.bodies[0].state.phase = Phase::Respawning { until: 5. };
    f.bodies[0].debuffs.displacement = None;
    process_entities(
        &mut f.entities,
        2.,
        &mut turn!(me, &p, &mut me.d),
        &mut f.r,
        &mut rec,
        &mut f.bodies,
    );
    assert_eq!(packets(&rec, Origin::Embed), 6);
    assert_eq!(f.r.taken.touched(), 2);
}

#[test]
fn point_blank_burst_stops_before_second_rocket() {
    for id in ["akarius", "akarius_prime"] {
        let mut p = placed(id, &[(0., 2.)]);
        p.duration_seconds = 0.2;
        let r = run_once(&p, &mut Rng::new(7));
        assert_eq!(r.shots, 1, "{id}");
        assert!(r.downtime_seconds > 0.);
        let (_, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &Record::off(), &None);
        me.ammo.rounds_this_mag = 1;
        me.next_t = 0.12;
        let loaded = me.ammo.loaded;
        me.bespoke.stagger_events.push((0.13, 1.));
        displacement::settle_self_stagger(&mut me);
        assert_eq!(me.ammo.rounds_this_mag, 1);
        me.bespoke.stagger_events.push((0.08, 1.));
        displacement::settle_self_stagger(&mut me);
        assert_eq!(me.ammo.rounds_this_mag, 2);
        assert_eq!(me.ammo.loaded, loaded);
        assert_eq!(me.next_t, 1.13);
        p.radial_impulse = None;
        assert_eq!(run_once(&p, &mut Rng::new(7)).shots, 2);
    }
}

#[test]
fn pull_only_field_moves_unguarded_targets_before_detonation() {
    let p = placed(
        "tenet_plinx_charged",
        &[(0., 10.), (5., 10.), (-5., 10.), (8., 10.)],
    );
    let rule = p.bespoke.as_ref().unwrap().attraction_field.unwrap();
    let blast = p.radial.unwrap();
    assert_eq!(
        (rule.radius_m, rule.pulse_seconds, blast.delay_seconds),
        (6., Some(0.1), 0.8)
    );
    let mut rec = Record::window(0., 5., 200, 0);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &rec, &None);
    f.bodies[2].state.overguard = 100.;
    let mut part = lingering_of(&blast, None);
    part.tick_rate = 10.;
    f.entities.push(Entity::Cloud(FieldState {
        attack: modular::Attack::Ordinary,
        disc: None,
        carrier: None,
        corpse_motion: None,
        attraction: Some(rule),
        attached_host: None,
        evolution: false,
        co_host: None,
        glass_recipient: None,
        expires_at: Some(blast.delay_seconds),
        owner: me.seat,
        next_tick: 0.,
        ticks_left: u32::MAX,
        part,
        damage_multiplier: 1.,
        center: Some(p.scene_3d.as_ref().unwrap().body_aabb_center(0)),
    }));
    process_entities(
        &mut f.entities,
        1.,
        &mut turn!(me, &p, &mut me.d),
        &mut f.r,
        &mut rec,
        &mut f.bodies,
    );
    assert!(displacement::live_offset(&f.bodies[1], 0.8).0[0] < -4.);
    assert!(
        f.bodies[2..]
            .iter()
            .all(|b| b.debuffs.displacement.is_none())
    );
    assert_eq!(f.r.field_ticks, 0);
}

#[test]
fn manual_blast_uses_wall_contact_instead_of_the_reticle_target() {
    for id in ["aegrit", "talons"] {
        let positions = [(0., 15.), (1.5, 2.)];
        let mut p = placed(id, &positions);
        p.scene_3d = Some(std::sync::Arc::new(line_scene(&positions, Some(2.5))));
        // Hold the reticle on the distant target even though the bystander is nearer.
        p.respawn_cooldown_seconds = 0.;
        p.max_live_projectiles = Some(1);
        p.magazine_size = 1.;
        p.reserve_ammo = 0.;
        p.infinite_reserve = false;
        let mut rec = Record::window(0., 3., 300, 0);
        let r = run_once_traced(&p, &mut Rng::new(3), None, &mut rec);
        let flight = &rec.spatial_flights()[0].flight;
        assert!(flight.impacts.is_empty(), "{id} {:?}", flight.impacts);
        assert!((flight.stopped_at.unwrap().0[2] - 2.5).abs() < 1e-5);
        assert!(r.sources.radial > 0., "{id}");
        assert_eq!(r.taken.touched(), 1);
        assert!(r.downtime_seconds > 0.);
    }
}

#[test]
fn pull_on_contact_reduces_delayed_blast_falloff_without_extra_ticks() {
    let mut p = placed("tenet_plinx_charged", &[(0., 10.), (5., 10.)]);
    p.duration_seconds = 2.;
    let pulled = run_once(&p, &mut Rng::new(1));
    p.bespoke.as_mut().unwrap().attraction_field = None;
    let fixed = run_once(&p, &mut Rng::new(1));
    assert_eq!(pulled.field_ticks, 0);
    assert_eq!(pulled.taken.touched(), 2);
    assert!(
        pulled.sources.radial > fixed.sources.radial,
        "{} vs {}",
        pulled.sources.radial,
        fixed.sources.radial
    );
}

#[test]
fn q97_survivor_radial_impulse_never_staggers_and_resist_push_pull_skips() {
    // Non-lethal ordinary radial impulse without Impact/forced CC never staggers or displaces a survivor.
    let mut p = placed("laetum_incarnon", &[(0., 10.)]);
    assert!(p.radial_impulse.is_some());
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.foe = Foe::training_dummy();
    p.duration_seconds = 0.8;
    let r = run_once(&p, &mut Rng::new(11));
    assert!(r.sources.radial > 0.0);

    // Pull-trigger and Stormpath pull skip any target flagged `resist_push_pull`.
    let mut resist_input = line_scene(&[(0., 5.), (0., 6.)], None).input().clone();
    resist_input.enemies[0].enemy_id = Some("thrax_centurion".into());
    resist_input.enemies[1].enemy_id = Some("crewman".into());
    let resist_scene = std::sync::Arc::new(crate::scene::Scene::new(resist_input, 2).unwrap());
    let mut p2 = placed("tenet_plinx_charged", &[(0., 5.), (0., 6.)]);
    p2.scene_3d = Some(std::sync::Arc::clone(&resist_scene));
    let (mut f2, _) = open(&p2, Seat::WIELDER, &mut Rng::new(5), &Record::off(), &None);
    displacement::apply_pull_trigger(&mut f2.bodies, Some(&resist_scene), Vec3([0., 1., 1.]), 10., 0.5, None, 0.1);
    assert!(f2.bodies[0].debuffs.displacement.is_none());
    assert!(f2.bodies[1].debuffs.displacement.is_some());
    displacement::apply_stormpath_pull(&mut f2.bodies[0], &resist_scene, 0, Vec3([0., 1., 1.]), 0.1);
    assert!(f2.bodies[0].debuffs.displacement.is_none());
}

#[test]
fn dead_gas_cloud_aggregates_per_stack_brackets_and_head_origin_part() {
    let mut d = crate::fight::debuffs::DebuffState::default();
    let first = crate::fight::dot::Dot {
        vip_slot: 0,
        expiry: 6.0,
        owner: Seat::WIELDER,
        native_part: None,
        native_group: std::num::NonZeroU16::new(1),
        next_tick: 1.2,
        ticks_left: 5,
        cause: u32::MAX,
        retained: crate::model::StoredStatusSeed::supplied(100.0),
        proc_base: 100.0,
        landing: crate::fight::dot::ProcLanding { factor: 3.0, head: true, weak_point: true },
        bracket: 2.0,
        depth: 1,
        unit: 10.0,
        dtype: DamageType::Gas,
        ignores_armor: false,
        seed: u32::MAX,
    };
    let second = crate::fight::dot::Dot {
        retained: crate::model::StoredStatusSeed::supplied(50.0),
        proc_base: 50.0,
        bracket: 4.0,
        next_tick: 1.8,
        expiry: 8.0,
        ..first
    };
    d.push_dot(first);
    d.push_dot(second);
    d.on_death(1.0, Seat::WIELDER, None, &Foe::training_dummy());
    assert_eq!(d.corpse_clouds.len(), 1);
    let (pulse, expiry) = d.corpse_clouds[0];
    // Per-stack bracket sum + single accumulator unit from first stack: 100*2 + 10*2 + 50*4 = 420.
    assert!((pulse.base_damage - 420.0).abs() < 1e-9, "got {}", pulse.base_damage);
    assert!((pulse.at - 1.2).abs() < 1e-9, "earliest tick preserved: {}", pulse.at);
    assert_eq!(pulse.origin_part, 1, "headshot Gas keeps head origin part");
    assert!((expiry - 7.0).abs() < 1e-9);
}
