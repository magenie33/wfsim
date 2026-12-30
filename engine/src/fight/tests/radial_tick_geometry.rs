// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::fight::target_state::Phase;
use crate::fight::tests::{all_head, mono_body, windows_for};
use crate::formation::FoeSpec;
use crate::model::{Controller, EnemyModel, Mount, Placement, PlayerModel, RadialProxy, Scene3d};
use crate::record::{Event, Kind, Record};
use crate::rules::{
    geometry::{Affine, Proxy, Shape},
    space::Vec2,
};

fn translated(x: f64, y: f64, z: f64) -> Affine {
    let mut transform = Affine::IDENTITY;
    transform.0[3] = x;
    transform.0[7] = y;
    transform.0[11] = z;
    transform
}

fn supplied_scene() -> Scene3d {
    let controller = Controller {
        height: 2.5,
        radius: 0.5,
        skin: 0.,
        scale: 1.,
    };
    let mount = Mount {
        bone: 0,
        local: translated(0., 1.5, 0.),
    };
    let enemies = [0., 3.25, 1.25, -3.250000002]
        .into_iter()
        .enumerate()
        .map(|(i, x)| EnemyModel {
            in_rift: false,
            enemy_id: None,
            world: translated(x, 0., 10.),
            controller,
            proxies: [(0, 0.5), (1, 2.)]
                .into_iter()
                .map(|(part, y)| Proxy {
                    cache_index: usize::from(part),
                    bone_token: 0,
                    part,
                    shape: Shape::Sphere {
                        radius: if i == 3 { 0.5 } else { 0.25 },
                    },
                    world: translated(0., y, 0.),
                    ray_enabled: true,
                })
                .collect(),
            radial_proxy: (i == 1 || i == 3).then_some(RadialProxy {
                local: translated(0., 2., 0.),
                shape: Shape::Sphere { radius: 0.25 },
            }),
            steering_center: Vec3([0., 1.25, 0.]),
            candidate_anchor: Vec3([0., 2., 0.]),
        })
        .collect();
    Scene3d {
        recoil: None,
        player_travel: None,
        cover: Vec::new(),
        inkblot_hits: Vec::new(),
        health_orbs: Vec::new(),
        player: PlayerModel {
            world: Affine::IDENTITY,
            controller,
            bones: vec![Affine::IDENTITY],
            muzzle: mount.clone(),
            reload_throw_bone: None,
            equipped_fire: None,
        },
        enemies,
        frame_seconds: 0.02,
        guided_updates: Vec::new(),
        clear_homing_visibility: false,
        camera: mount,
        reference_point: Vec3([0.; 3]),
        head_proxy: 1,
        body_proxy: 0,
        maximum_flight_seconds: 1.,
        projectile_wall_half_extents_m: None,
        ballistic_target_velocities_mps: Vec::new(),
        incoming_fire: Vec::new(),
        reticle_updates: Vec::new(),
        placement: Placement::Supplied,
        preselected_target: None,
    }
}

fn pulse(
    dtype: DamageType,
    at: f64,
    radius_m: f64,
    origin_part: u8,
    head_landing: f64,
    cause: u32,
) -> RadialTick {
    RadialTick {
        owner: Seat::WIELDER,
        dtype,
        at,
        base_damage: 10.,
        radius_m,
        origin_part,
        head_landing,
        cause,
        no_corpse_explosion: false,
        non_weapon: false,
        origin_offset: None,
        host_generation: Some(0),
    }
}

fn deliver(reuse: bool) -> (Vec<Event>, u64, u64, u32) {
    let input = supplied_scene();
    let scene = Arc::new(Scene::new(input.clone(), 4).unwrap());
    let origin = scene.body_part_origin(0, 1);
    assert_eq!(
        scene.distance_to_radial_body(origin, 1).to_bits(),
        3.0f64.to_bits()
    );
    assert!(scene.distance_to_radial_body(origin, 3) > 3. + 1e-9);
    assert!(scene.distance_to_body(origin, 3) < 3.);
    assert_eq!(scene.nearest_part_to(scene.body_part_origin(0, 6), 2), 0);

    let at = |i| {
        let Vec3([x, _, z]) = scene.root(i);
        Vec2::new(x, z)
    };
    let foe = Foe {
        base_health: 1e6,
        mode: TargetMode::InfiniteHealth,
        ..Foe::training_dummy()
    };
    let mut p = FightParams {
        foe: foe.clone(),
        target_at: at(0),
        body_parts: all_head(),
        others: (1..4)
            .map(|i| FoeSpec {
                id: i.to_string(),
                params: foe.clone(),
                body_parts: all_head(),
                at: at(i),
            })
            .collect(),
        scene_3d: Some(Arc::clone(&scene)),
        ..FightParams::default()
    };
    let mut bodies: Vec<_> = (0..4)
        .map(|i| Body {
            state: TargetState::spawn(&foe, at(i)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        })
        .collect();
    let mut area = AreaProcs::new(scene.build_3d_neighbours());
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = Record::window(0., 10., 1000, 0);
    let mut rng = Rng::new(9);
    let electric = DamageType::Electricity;
    let gas = DamageType::Gas;
    for batch in 0..4 {
        match batch {
            0 => bodies[0].debuffs.radial_ticks.extend([
                pulse(gas, 2., 3.3, 1, 3., 20),
                pulse(electric, 1., 3., 1, 2., 10),
            ]),
            1 => {
                bodies[2].state.phase = Phase::Spectral;
                p.others[0].body_parts = mono_body(1.);
                bodies[0].debuffs.radial_ticks.extend([
                    pulse(gas, 3., 3.3, 1, 4., 30),
                    pulse(electric, 4., 3., 0, 8., 40),
                ]);
            }
            2 => {
                bodies[2].state.phase = Phase::Physical;
                p.others[0].body_parts = all_head();
                bodies[0].state.generation += 1;
                let g0 = bodies[0].state.generation;
                bodies[0].debuffs.radial_ticks.extend([
                    RadialTick { host_generation: Some(g0), ..pulse(gas, 5., 3., u8::MAX, 8., 50) },
                    RadialTick { host_generation: Some(g0), ..pulse(electric, 5., 3., 1, 5., 51) },
                ]);
                bodies[2]
                    .debuffs
                    .radial_ticks
                    .push(pulse(gas, 5., 3., 1, 6., 52));
            }
            _ => {
                let mut moved = input.clone();
                moved.enemies[1].world.0[7] += 4.;
                p.scene_3d = Some(Arc::new(Scene::new(moved, 4).unwrap()));
                let g0 = bodies[0].state.generation;
                bodies[0]
                    .debuffs
                    .radial_ticks
                    .push(RadialTick { host_generation: Some(g0), ..pulse(gas, 6., 3.3, 1, 7., 60) });
            }
        }
        if !reuse {
            area.radial_geometry.clear();
        }
        drain_area_procs(
            &mut w,
            &mut bodies,
            &p,
            &p,
            &mut area,
            &mut gal,
            &mut arc,
            &mut r,
            &mut rec,
            7.,
            &mut rng,
        );
    }
    if reuse {
        assert_eq!(area.radial_geometry.len(), 2);
        assert_eq!(area.radial_geometry[0].origins[0].len(), 3);
    }
    (
        rec.events().to_vec(),
        rng.state(),
        r.tally.effective().to_bits(),
        r.dot_ticks,
    )
}

#[test]
fn radial_tick_geometry_reuse_preserves_order_damage_and_live_recipient_state() {
    let mut warm = deliver(true);
    let mut cold = deliver(false);
    for (warm_event, cold_event) in warm.0.iter_mut().zip(&mut cold.0) {
        if let (Kind::Damage(warm_damage), Kind::Damage(cold_damage)) =
            (&mut warm_event.kind, &mut cold_event.kind)
        {
            // Unknown status expiries are NaN. Compare countdown bits before
            // handing the rest of each event to PartialEq.
            let countdown_bits = |damage: &mut crate::record::Damage| {
                std::mem::take(&mut damage.debuffs)
                    .into_iter()
                    .map(|(stacks, expiry)| (stacks, expiry.to_bits()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(countdown_bits(warm_damage), countdown_bits(cold_damage));
        }
    }
    assert_eq!(warm, cold);
    let rows: Vec<_> = warm
        .0
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) => Some((
                e.cause.unwrap(),
                e.subject.unwrap(),
                d.head,
                d.effective.to_bits(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        [
            (10, 2, true, 20.0f64.to_bits()),
            (10, 1, true, 20.0f64.to_bits()),
            (20, 2, true, 30.0f64.to_bits()),
            (20, 1, true, 30.0f64.to_bits()),
            (20, 3, true, 30.0f64.to_bits()),
            (30, 1, false, 10.0f64.to_bits()),
            (30, 3, true, 40.0f64.to_bits()),
            (50, 2, false, 10.0f64.to_bits()),
            (51, 2, true, 50.0f64.to_bits()),
            (51, 1, true, 50.0f64.to_bits()),
            (52, 0, true, 60.0f64.to_bits()),
            (52, 1, true, 60.0f64.to_bits()),
            (60, 2, true, 70.0f64.to_bits()),
            (60, 3, true, 70.0f64.to_bits()),
        ]
    );
    assert_eq!(warm.3, rows.len() as u32);
}

// An empty poll must leave delayed ticks and marks from other seats observable.
#[test]
fn pending_events_survive_death_and_drain_only_the_selected_seat() {
    let p = FightParams::default();
    let mut bodies = vec![starting_conditions::spawn(&p.foe, p.target_at)];
    let events = PendingEvents::bind(&mut bodies);
    assert!(PendingEvents::take_area(&bodies));
    assert!(PendingEvents::take_toxin(&bodies));
    assert!(!events.area_due(&bodies, 0.));
    assert!(!PendingEvents::take_area(&bodies));
    let db = &mut bodies[0].debuffs;
    db.queue_toxin_burst((Seat(1), 0., 1));
    db.queue_toxin_burst((Seat::WIELDER, 0., 3));
    db.corpse_clouds.push((pulse(DamageType::Gas, 2., 3., 0, 1., 42), 4.));
    db.on_death(0., Seat::WIELDER, None, &p.foe);
    assert!(!events.area_due(&bodies, 1.));
    assert!(events.area_due(&bodies, 2.));
    let mut draws = crate::rules::rng::Draws::new(257);
    let mut live = Vec::new();
    make_toxin_bursts(Seat::WIELDER, &p, &p, 0., &mut draws, &mut bodies, &mut live);
    assert_eq!(bodies[0].debuffs.pending_toxin_bursts, [(Seat(1), 0., 1)]);
    make_toxin_bursts(Seat(1), &p, &p, 0., &mut draws, &mut bodies, &mut live);
    assert!(bodies[0].debuffs.pending_toxin_bursts.is_empty());
    assert!(!PendingEvents::take_toxin(&bodies));
}

fn area_pair() -> (FightParams, Vec<Body>, AreaProcs) {
    let p = FightParams {
        others: vec![FoeSpec {
            id: "other".into(),
            params: Foe::training_dummy(),
            body_parts: mono_body(1.),
            at: Vec2::new(1., 0.),
        }],
        target_at: Vec2::new(0., 0.),
        ..FightParams::default()
    };
    let bodies = (0..p.body_count()).map(|i| {
        let spec = p.body(i).unwrap();
        starting_conditions::spawn(spec.params, spec.at)
    }).collect::<Vec<_>>();
    let area = AreaProcs::new(crate::rules::space::Neighbours::build_within(&p.body_positions(), 10.));
    (p, bodies, area)
}

#[test]
fn delayed_clouds_rearm_the_next_area_drain() {
    let (p, mut bodies, mut area) = area_pair();
    let events = PendingEvents::bind(&mut bodies);
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = Record::off();
    let mut rng = Rng::new(7);
    bodies[0].debuffs.corpse_clouds.push((pulse(DamageType::Gas, 2., 3., 0, 1., 42), 4.));
    for (at, expected) in [(0., 0), (1., 0), (2., 1), (2., 1), (3., 2), (4., 2)] {
        drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, at, &mut rng);
        assert_eq!(r.dot_ticks, expected);
    }
    assert!(!events.area_due(&bodies, 5.));
    assert!(!PendingEvents::take_area(&bodies));
    bodies[1].debuffs.queue_radial_tick(pulse(DamageType::Electricity, 6., 3., 0, 1., 52));
    assert!(events.area_due(&bodies, 6.));
}

#[test]
fn area_poll_preserves_pulses_for_other_seats_and_later_instants() {
    let (p, mut bodies, mut area) = area_pair();
    let events = PendingEvents::bind(&mut bodies);
    let mut r = RunResult::default();
    let later = 1.0_f64.next_up();
    for (seat, at) in [(Seat(1), 1.), (Seat(0), later), (Seat(0), 1.)] {
        bodies[1].debuffs.queue_radial_tick(RadialTick {
            owner: seat,
            ..pulse(DamageType::Electricity, at, 3., 0, 1., 52)
        });
    }
    for (seat, at, expected) in [(Seat(0), 1., 1), (Seat(1), 1., 2), (Seat(0), later, 3)] {
        assert!(events.area_due(&bodies, at));
        drain_area_for(
            &mut windows_for(&p), &mut bodies, &p, &p, &mut area, &mut GalStacks::default(),
            &mut ArcRuntime::init(&p), &mut r, &mut Record::off(), at, &mut Rng::new(7), Some(seat),
        );
        assert_eq!(r.dot_ticks, expected);
        assert_eq!(events.area_due(&bodies, 1.), expected == 1);
    }
    assert!(!events.area_due(&bodies, later));
}

#[test]
fn area_poll_preserves_a_future_blast_until_its_timestamp() {
    let (p, mut bodies, mut area) = area_pair();
    let events = PendingEvents::bind(&mut bodies);
    bodies[0].debuffs.queue_area_hit(AreaHit {
        at: 1., owner: Seat::WIELDER, damage: 10., radius_m: 5.,
        shares: TypeShares::single(DamageType::Blast), linear_falloff: false,
        blast_xh_bracket: 0., blast_and_stagger: false, corpse_explosion: false,
        origin_offset: crate::rules::geometry::Vec3([0.; 3]),
    });
    let mut rec = Record::window(0., 2., 100, 0);
    for at in [0.5, 1.5] {
        assert!(events.area_due(&bodies, 1.));
        drain_area_procs(
            &mut windows_for(&p), &mut bodies, &p, &p, &mut area, &mut GalStacks::default(),
            &mut ArcRuntime::init(&p), &mut RunResult::default(), &mut rec, at, &mut Rng::new(7),
        );
        assert_eq!(bodies[0].debuffs.area_hit.is_empty(), at >= 1.);
    }
    assert!(!events.area_due(&bodies, 2.));
    let times: Vec<_> = rec.events().iter()
        .filter(|e| matches!(e.kind, Kind::Damage(_)))
        .map(|e| e.t)
        .collect();
    assert_eq!(times, [1.]);
}

#[test]
fn respawned_body_in_same_slot_takes_lingering_corpse_gas_cloud_damage() {
    let (p, mut bodies, mut area) = area_pair();
    let _events = PendingEvents::bind(&mut bodies);
    // Simulate body 0 dying (generation bumps 0 -> 1) and leaving a corpse Gas cloud at slot 0.
    bodies[0].state.generation += 1;
    bodies[0].debuffs.corpse_clouds.push((
        RadialTick {
            host_generation: None,
            origin_offset: Some(crate::rules::geometry::Vec3([0.; 3])),
            ..pulse(DamageType::Gas, 1.0, 3.0, 0, 1.0, 99)
        },
        2.5,
    ));
    let mut rec = Record::window(0.0, 3.0, 100, 0);
    drain_area_procs(
        &mut windows_for(&p),
        &mut bodies,
        &p,
        &p,
        &mut area,
        &mut GalStacks::default(),
        &mut ArcRuntime::init(&p),
        &mut RunResult::default(),
        &mut rec,
        1.5,
        &mut Rng::new(7),
    );
    let subjects: Vec<_> = rec
        .events()
        .iter()
        .filter_map(|e| matches!(e.kind, Kind::Damage(_)).then_some(e.subject?))
        .collect();
    assert!(
        subjects.contains(&0) && subjects.contains(&1),
        "lingering corpse Gas cloud must damage respawned body 0 as well as neighbour 1: {subjects:?}"
    );
}
