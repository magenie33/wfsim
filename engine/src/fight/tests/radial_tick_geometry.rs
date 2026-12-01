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
        player: PlayerModel {
            world: Affine::IDENTITY,
            controller,
            bones: vec![Affine::IDENTITY],
            muzzle: mount.clone(),
            equipped_fire: None,
        },
        enemies,
        frame_seconds: 0.02,
        guided_updates: Vec::new(),
        clear_homing_visibility: false,
        cluster_cover: vec![],
            cluster_motion: Default::default(),
        camera: mount,
        reference_point: Vec3([0.; 3]),
        head_proxy: 1,
        body_proxy: 0,
        maximum_flight_seconds: 1.,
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
                bodies[0].debuffs.radial_ticks.extend([
                    pulse(gas, 5., 3., u8::MAX, 8., 50),
                    pulse(electric, 5., 3., 1, 5., 51),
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
                bodies[0]
                    .debuffs
                    .radial_ticks
                    .push(pulse(gas, 6., 3.3, 1, 7., 60));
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

#[test]
fn phantasma_multishot_uses_its_selected_cluster() {
    for id in ["phantasma_charged", "phantasma_prime_charged"] {
        let base = crate::model::WeaponBase::from_data(id, false, &[]);
        let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        let mut p = FightParams::from_panel(&panel, &crate::arena::Arena::training(2.0), &ArcaneFx::none());
        p.multishot = 2.0;
        p.body_parts = mono_body(1.0);
        p.target_at.y = 0.5;
        let mut scene = supplied_scene();
        scene.enemies.truncate(1);
        scene.enemies[0].world = translated(0.0, 0.0, 3.0);
        let target = std::sync::Arc::new(crate::scene::Scene::new(scene, 1).unwrap());
        for scene in [None, Some(target)] {
            p.scene_3d = scene;
            let rec = crate::fight::record(&p, 0x2301, 0.0, f64::INFINITY, 100_000, 0);
            let hits: Vec<_> = rec.events().iter().filter_map(|event| match &event.kind {
                Kind::Damage(row) if row.pellet.is_some() => Some(row.base),
                _ => None,
            }).collect();
            let count = |amount: f64| hits.iter().filter(|v| (**v - amount).abs() < 1e-6).count();
            let shots = count(803.0) / 2;
            assert!(shots > 0, "{id}: {hits:?}");
            if p.scene_3d.is_some() {
                let children: Vec<_> = rec.spatial_flights().iter()
                    .filter(|f| f.flight.entity == Some("cluster_child")).collect();
                let parents = rec.spatial_flights().iter().filter(|f| f.flight.entity.is_none() && !f.flight.detonations.is_empty()).count();
                assert_eq!(children.len(), 7 * parents / 2, "{id}: 5 ordinary and 2 additional children");
                for (index, amount) in [(0..5, 3.0), (5..7, 6.0)] {
                    let expected = children.chunks_exact(7).flat_map(|group| &group[index.clone()])
                        .filter(|child| child.flight.impacts.first().is_some_and(|h|
                            child.time + h.seconds < p.duration_seconds)).count();
                    assert_eq!(count(amount), expected, "{id}: independently arriving contacts");
                }
            } else {
                for (amount, per_shot) in [(3.0, 5), (18.0, 5), (6.0, 2), (36.0, 2)] {
                    assert_eq!(count(amount), per_shot * shots, "{id}: {hits:?}");
                }
            }
        }
    }
}

#[test]
fn short_holds_settle_the_parent_damage_and_debit_on_each_release() {
    let base = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(4.0);
    arena.clip_hold_seconds = Some(f64::from(8.0_f32 / 60.0));
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p.body_parts = mono_body(1.0);
    p.infinite_reserve = false;
    p.reserve_ammo = 0.0;
    let rec = crate::fight::record(&p, 45, 0., 4., 10000, 0);
    let hits: Vec<_> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(r) if !r.radial && r.pellet == Some(1) => Some((e.t, r.base)),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 4, "{hits:?}");
    let charge = crate::rules::clip_charge::ClipCharge::per_round(0.0909);
    for ((_, actual), rounds) in hits.iter().zip([11, 9, 7, 4]) {
        let sample = charge.sample(11, rounds, 1., 8. / 60.);
        assert!(
            (actual - 15. * f64::from(sample.multiplier)).abs() < 1e-3,
            "{hits:?}"
        );
    }
    assert!(
        (hits[1].0 - hits[0].0 - (0.5 + 8.0 / 60.0)).abs() < 1e-4,
        "{hits:?}"
    );
}

#[test]
fn compression_only_patches_matching_parent_resources() {
    for (id, additional_bonus) in [
        ("phantasma_charged", 3.84),
        ("phantasma_prime_charged", 0.0),
    ] {
        let base = crate::model::WeaponBase::from_data(id, false, &[]);
        let mut arena = crate::arena::Arena::training(4.);
        arena.tenno.state.aiming = true;
        let panel = crate::build::loadout::resolve_for(
            &base,
            &[],
            crate::model::StackPolicy::Emergent,
            &arena.tenno,
        );
        let mut fx = ArcaneFx::none();
        fx.compression_damage_per_m = 1.;
        let p = FightParams::from_panel(&panel, &arena, &fx);
        for (parent, bonus) in [
            (&p, 3.84),
            (
                p.additional_projectile.as_deref().unwrap(),
                additional_bonus,
            ),
        ] {
            assert!((parent.parent_compression_bonus - bonus).abs() < 1e-6);
            assert!((parent.radial.unwrap().radius_m - (4.8 - bonus)).abs() < 1e-6);
            assert_eq!(parent.compression_multiplier, 1.);
            assert_eq!(parent.cluster.unwrap().blast.radius_m, 2.);
        }
    }
}
