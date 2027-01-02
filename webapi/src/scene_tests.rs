// SPDX-License-Identifier: AGPL-3.0-or-later
use serde_json::{json, Value};
use wfsim_engine::{
    fight,
    record::{Kind, Record},
    rules::{geometry::Vec3, math::Portable},
    scene::Scene,
};
#[path = "../../tests/fixtures/geometry/scene.rs"]
mod fixture;
#[path = "../../tests/fixtures/geometry/equipped.rs"]
mod equipped;

fn request(weapon: &str, rows: usize, aligned: bool) -> Value {
    let mut scene = fixture::scene(1, rows, false, false, false);
    if aligned {
        align(&mut scene, rows * rows);
    }
    json!({"weapon":weapon,"mode":"base","mods":[],"enemy":"corrupted_heavy_gunner","level":225,
        "duration":2.,"runs":2,"headshot_pct":100,"arcane":"none","seed":7,"infinite_ammo":true,
        "formation":fixture::formation(&scene),"scene_3d":scene})
}

fn align(scene: &mut Value, count: usize) {
    let s = Scene::new(serde_json::from_value(scene.clone()).unwrap(), count).unwrap();
    let f = s.trace(
        true,
        0.,
        0.,
        Some(100.),
        None,
        0.,
        false,
        false,
        0.,
        100.,
        &vec![true; count],
        None,
    );
    let view = f.aim_target.minus(f.camera).normalized().unwrap();
    let at = s.camera().along(view, 3.);
    for (axis, i) in [3, 7, 11].iter().enumerate() {
        scene["player"]["bones"][48][i] = json!(at.0[axis]);
    }
}

fn params(v: &Value) -> fight::FightParams {
    crate::simulate::ready(v, false)
        .unwrap_or_else(|e| panic!("{e}"))
        .params
}
fn record(p: &fight::FightParams) -> Record {
    fight::record(p, 7, 0., 10., 20000, 0)
}
fn direct(rec: &Record) -> Vec<(u16, bool)> {
    rec.events()
        .iter()
        .filter_map(|e| match (&e.kind, e.subject) {
            (Kind::Damage(d), Some(i)) if !d.radial && d.part.is_some() => Some((i, d.head)),
            _ => None,
        })
        .collect()
}

#[test]
fn head_intent_does_not_override_homing_contact_or_gauge() {
    let mut p = params(&request("akarius_prime", 1, true));
    p.spread = None;
    let homing = record(&p);
    p.homing = None;
    let straight = record(&p);
    assert!(!direct(&homing).is_empty());
    assert!(direct(&homing).iter().all(|(_, head)| !*head));
    assert!(direct(&straight).iter().all(|(_, head)| *head));
    let mut cycle = request("laetum", 1, false);
    cycle["mode"] = json!("cycle");
    cycle["duration"] = json!(15.);
    cycle["headshot_pct"] = json!(0);
    let low = record(&params(&cycle));
    assert!(direct(&low).iter().all(|(_, head)| !*head));
    assert!(!low
        .events()
        .iter()
        .any(|e| matches!(e.kind, Kind::TransformEnd { transmuted: true })));
    cycle["gauge_charging_headshots"] = json!(true);
    let high = record(&params(&cycle));
    assert!(direct(&high).iter().any(|(_, head)| *head));
    assert!(
        high.events()
            .iter()
            .any(|e| matches!(e.kind, Kind::TransformEnd { transmuted: true })),
        "actual head contacts must fill the gauge"
    );
}

#[test]
fn a_delayed_incarnon_hit_cannot_charge_the_next_cycle() {
    let mut input = request("laetum", 1, false);
    input["mode"] = json!("cycle");
    input["duration"] = json!(18.);
    input["scene_3d"]["placement"] = json!({"kind":"center_distance","distance":10.});
    let mut p = params(&input);
    // Put a head hit from the outgoing magazine inside the return animation.
    p.spread = None;
    p.projectile_speed_mps = Some(20.);
    p.magazine_size = 4.;
    p.multishot = 12.;
    let base = &mut p.cycle.as_mut().unwrap().base_form;
    base.spread = None;
    base.multishot = 6.;

    for spatial in [true, false] {
        if !spatial {
            p.scene_3d = None;
        }
        let rec = fight::record(&p, 7, 0., 18., 20000, 0);
        let events = rec.events();
        let origin = |cause| {
            events.iter().find(|e| Some(e.id) == cause && matches!(e.kind, Kind::Strike { .. }))
        };
        let return_start = events.iter().find(|e| {
            matches!(e.kind, Kind::TransformStart { into_transmuted: false, .. })
        }).expect("the first magazine runs out");
        let return_end = events.iter().find(|e| {
            matches!(e.kind, Kind::TransformEnd { transmuted: false })
        }).expect("the first return completes");
        assert!(events.iter().any(|e| {
            return_start.t < e.t && e.t < return_end.t
                && matches!(&e.kind, Kind::Damage(d) if d.head && !d.radial)
                && origin(e.cause).is_some_and(|shot| shot.weapon.transmuted)
        }), "an in-flight Incarnon round still hits during the return, spatial={spatial}");
        let next_entry = events.iter().find(|e| {
            e.t > return_start.t
                && matches!(e.kind, Kind::TransformStart { into_transmuted: true, .. })
        }).expect("the base shots fill the next gauge");
        let shot = origin(next_entry.cause).expect("the hit that fills the next gauge");
        assert!(!shot.weapon.transmuted && shot.t >= return_end.t,
            "only a base shot after the return can fill the gauge, spatial={spatial}");
    }
}

#[test]
fn laetum_cycle_switches_between_its_equipped_muzzles() {
    let mut input = request("laetum", 1, false);
    input["mode"] = json!("cycle");
    input["duration"] = json!(18.);
    equipped::equip(&mut input["scene_3d"], "laetum");
    let mut p = params(&input);
    p.magazine_size = 4.;
    p.spread = None;
    let base = &mut p.cycle.as_mut().unwrap().base_form;
    base.spread = None;
    base.multishot = 6.;

    let rec = fight::record(&p, 7, 0., 18., 20000, 0);
    let mut base_muzzle = None;
    let mut incarnon_muzzle = None;
    let mut returned = false;
    for row in rec.spatial_flights() {
        let shot = rec.events().iter().find(|e| Some(e.id) == row.shot).unwrap();
        let fire = serde_json::to_value(row.flight.fire_origin).unwrap();
        let (attachment, muzzle) = if shot.weapon.transmuted {
            (1, &mut incarnon_muzzle)
        } else {
            returned |= incarnon_muzzle.is_some();
            (0, &mut base_muzzle)
        };
        assert_eq!(fire["attachment"], attachment);
        assert_eq!(*muzzle.get_or_insert(row.flight.muzzle), row.flight.muzzle);
    }
    assert!(returned, "the recorded cycle must fire again after returning to base");
    assert_ne!(base_muzzle.unwrap(), incarnon_muzzle.unwrap());

    let fire = &mut input["scene_3d"]["player"]["equipped_fire"];
    fire["round_order_by_form"]["incarnon"][0]["attachment"] = json!(2);
    assert!(crate::fight::parse_fight(&input).is_err());
}

#[test]
fn a_penetrated_enemy_uses_its_own_collision_part_and_damage_ledger() {
    let mut v = request("laetum", 1, true);
    let mut rear = v["scene_3d"]["enemies"][0].clone();
    rear["world"][11] = json!(8.);
    rear["world"][7] = json!(0.9);
    v["scene_3d"]["enemies"].as_array_mut().unwrap().push(rear);
    v["scene_3d"]["placement"] = json!({"kind":"supplied"});
    v["formation"] = fixture::formation(&v["scene_3d"]);
    let mut control = params(&v);
    control.spread = None;
    assert!(direct(&record(&control)).iter().all(|&(i, _)| i == 0));
    v["mods"] = json!(["seeker"]);
    let mut p = params(&v);
    assert!(p.projectile_reverse_query && p.punch_through_m > 0.);
    p.spread = None;
    let rec = record(&p);
    let hits = direct(&rec);
    assert!(hits.contains(&(0, true)), "{hits:?}");
    assert!(hits.contains(&(1, false)), "{hits:?}");
    assert!(
        !hits.contains(&(1, true)),
        "rear body must not inherit the first head contact"
    );
    let mut rng = wfsim_engine::rules::rng::Rng::new(7);
    let result = fight::run_once(&p, &mut rng);
    assert!(result.taken.by_body().0[0] > 0. && result.taken.by_body().0[1] > 0.);
    assert!(rec.spatial_flights().iter().any(|f| {
        let h = &f.flight.impacts;
        h.len() == 2 && h[0].material > 0. && h[0].seconds < h[1].seconds
    }));
}

#[test]
fn equipped_rounds_use_the_selected_attachment_without_rotating_the_eye_basis() {
    let mut v = request("akarius_prime", 5, false);
    v["duration"] = json!(6.);
    v["scene_3d"] = fixture::scene(1, 5, false, false, true);
    equipped::equip(&mut v["scene_3d"], "akarius_prime");
    let mut p = params(&v);
    p.spread = None;
    let first = record(&p);
    let again = record(&p);
    let flights = first.spatial_flights();
    assert!(flights.len() >= 12);
    assert_eq!(serde_json::to_value(flights).unwrap(), serde_json::to_value(again.spatial_flights()).unwrap());
    for (i, row) in flights.iter().take(12).enumerate() {
        let trace = &row.flight;
        let fire = serde_json::to_value(trace.fire_origin).unwrap();
        assert_eq!(fire["attachment"], i % 2);
        assert_eq!(fire["cursor"], (i / 2) % 5);
        assert_eq!(fire["profile"], 0);
        assert_eq!(trace.aim_target, flights[0].flight.aim_target);
        let toward = trace.aim_target.minus(trace.muzzle).normalized().unwrap();
        assert!((1. - trace.direction.normalized().unwrap().dot(toward)).abs() < 1e-12);
        assert_eq!(trace.basis_origin, flights[0].flight.basis_origin);
        assert_ne!(trace.basis_origin, trace.muzzle);
        assert_eq!(trace.muzzle.0[0].is_sign_positive(), i % 2 == 0);
    }
    assert_ne!(flights[0].flight.muzzle, flights[2].flight.muzzle);
    assert_ne!(flights[0].flight.direction, flights[1].flight.direction);
    assert_eq!(flights[0].flight.muzzle, flights[10].flight.muzzle);
}

#[test]
fn a_miss_never_detonates_on_the_nominal_target() {
    let mut v = request("akarius_prime", 5, false);
    v["scene_3d"]["player"]["bones"][48][3] = json!(100.);
    let mut p = params(&v);
    p.homing = None;
    p.spread = None;
    p.range_m = 1.;
    let rec = record(&p);
    assert!(rec
        .events()
        .iter()
        .any(|e| matches!(e.kind, Kind::Strike { .. })));
    assert!(!rec
        .events()
        .iter()
        .any(|e| matches!(e.kind, Kind::Damage(_))));
    assert!(rec
        .spatial_flights()
        .iter()
        .all(|f| f.flight.impacts.is_empty()));
}

#[test]
fn parse_refuses_an_incomplete_scene_and_projects_controller_contact() {
    let mut v = request("laetum", 5, false);
    v["scene_3d"]["placement"] = json!({"kind":"contact"});
    let f = crate::fight::parse_fight(&v).unwrap_or_else(|e| panic!("{e}"));
    assert!((f.arena.target_at.y - 0.7825).abs() < 1e-6);
    assert_eq!(f.arena.others.len(), 24);
    let foreign=crate::registry::enemies().into_iter().find(|enemy|enemy.target_params(225,true,false,
        wfsim_engine::target::TargetMode::InstantRespawn).is_ok_and(|target|target.faction!=f.arena.target.faction)).expect("a second combat faction");
    let mut mixed=v.clone();mixed["formation"][0]["enemy"]=json!(foreign.id);
    assert!(crate::simulate::ready(&mixed, false).is_ok(), "mixed-faction 3D crowd resolves per-body faction bracket");
    v["scene_3d"]["enemies"].as_array_mut().unwrap().pop();
    assert!(crate::fight::parse_fight(&v).is_err());
}

#[test]
fn five_meter_head_intent_uses_the_standing_player_and_the_actual_muzzle() {
    let mut v = request("akarius_prime", 5, false);
    equipped::equip(&mut v["scene_3d"], "akarius_prime");
    let equipment = v["scene_3d"]["player"]["equipped_fire"].take();
    let scene = v["scene_3d"].as_object_mut().unwrap();
    scene.insert("player".into(), json!({"equipped_fire":equipment}));
    scene.remove("camera");
    scene.remove("reference_point");
    let p = params(&v);
    let scene = p.scene_3d.as_ref().unwrap();
    assert_eq!(scene.input().player.bones.len(), 83);
    assert_eq!(scene.input().player.controller.height, 1.5);
    assert_eq!(scene.root(0).0, [0., 0., 5.]);
    assert_eq!(scene.camera().0, [0., 1.8, -3.]);

    let enemy = &scene.input().enemies[0];
    let head = enemy.proxies.iter().find(|p| p.cache_index == scene.input().head_proxy).unwrap();
    let center = enemy.world.compose(head.world).point(wfsim_engine::rules::geometry::Vec3([0.; 3]));
    let rec = record(&p);
    let flights = rec.spatial_flights();
    assert!(flights.len() > 2);
    for row in flights {
        let flight = &row.flight;
        assert_eq!(flight.head_anchor, center);
        let aim = flight.aim_target.minus(flight.camera).normalized().unwrap();
        let wanted = center.minus(flight.camera).normalized().unwrap();
        assert!((1. - aim.dot(wanted)).abs() < 1e-12);
        assert_ne!(flight.muzzle, flight.basis_origin);
        assert!(flight.fire_origin.is_some());
    }
    assert!(flights.iter().any(|row| row.flight.impacts.iter().any(|hit| hit.part != 1)));

    v["scene_3d"].as_object_mut().unwrap().remove("player");
    let without_equipment = params(&v);
    assert_eq!(without_equipment.scene_3d.as_ref().unwrap().camera().0, [0., 1.8, -3.]);
}

#[test]
fn the_source_default_preset_runs_and_records_the_five_by_five_arena() {
    let mut v = request("akarius_prime", 5, false);
    v["scene_3d"] = json!({
        "preset":"source_default",
        "placement":{"kind":"center_distance","distance":5.}
    });
    let result = crate::simulate::simulate_json(&v);
    assert_eq!(result["ok"], true, "{result}");
    v["run"] = result["run"].clone();
    let log = crate::log::log_json(&v);
    let actors = log["scene_3d"]["actors"].as_array().unwrap();
    assert_eq!(actors.len(), 25);
    assert_eq!(actors[0]["root"], json!([0.,0.,5.]));
    let flights = log["scene_3d"]["flights"].as_array().unwrap();
    assert!(flights.len() >= 2);
    let first = &flights[0]["flight"];
    let second = &flights[1]["flight"];
    assert_eq!(first["fire_origin"]["attachment"], 0);
    assert_eq!(second["fire_origin"]["attachment"], 1);
    assert_ne!(first["muzzle"], second["muzzle"]);
    assert_eq!(first["head_anchor"], second["head_anchor"]);
    assert!(flights.iter().any(|row| row["flight"]["steering_target"].is_number()));

    v["scene_3d"]["placement"] = json!({"kind":"contact"});
    let fight = crate::fight::parse_fight(&v).unwrap();
    assert!((fight.arena.target_at.y - 0.7825).abs() < 1e-6);
    assert_eq!(fight.arena.others.len(), 24);
}

#[test]
fn standing_head_aim_centers_the_shotgun_pattern_at_contact_and_five_metres() {
    let mut v = request("hek", 1, false);
    v["aiming"] = json!(true);
    v["target_at"] = json!([0., 5.]);
    for kind in ["contact", "center_distance"] {
        v["scene_3d"] = json!({"preset":"source_default", "placement":{"kind":kind}});
        if kind == "center_distance" {
            v["scene_3d"]["placement"]["distance"] = json!(5.);
        }
        let mut p = params(&v);
        for zero_spread in [false, true] {
            if zero_spread {
                p.spread = None;
            }
            let recorded = record(&p);
            let flights = recorded.spatial_flights();
            let first_shot = flights[0].shot;
            let first: Vec<_> = flights.iter().take_while(|f| f.shot == first_shot).collect();
            assert_eq!(first.len(), 7);
            for trace in first {
                let flight = &trace.flight;
                assert!(flight.aim_target.minus(flight.head_anchor).length() < 1e-6);
                let impact = flight.impacts.first().expect("a pellet reaches the aimed enemy");
                assert_eq!(impact.body, 0);
                if kind == "center_distance" {
                    assert_eq!(impact.part, 1);
                }
            }
        }
    }
}

#[test]
fn accuracy_on_hit_narrows_only_later_emissions_in_the_standing_scene() {
    let mut v = request("hek", 1, false);
    v["aiming"] = json!(true);
    v["scene_3d"] = json!({
        "preset": "source_default",
        "placement": {"kind": "center_distance", "distance": 5.}
    });
    v["mods"] = json!(["vicious_spread"]);
    let control = record(&params(&v));
    v["mods"] = json!(["vicious_spread", "narrow_barrel"]);
    let equipped = record(&params(&v));
    let plain = control.spatial_flights();
    let narrowed = equipped.spatial_flights();
    assert!(plain.len() >= 14 && narrowed.len() >= 14);
    assert!(narrowed[..7].iter().any(|row| !row.flight.impacts.is_empty()));
    for (a, b) in plain[..7].iter().zip(&narrowed[..7]) {
        assert_eq!(a.shot, b.shot);
        assert_eq!(a.flight.direction, b.flight.direction);
    }
    let deviation = |row: &wfsim_engine::scene::FlightTrace| {
        let flight = &row.flight;
        let forward = flight.aim_target.minus(flight.muzzle).normalized().unwrap();
        let dir = flight.direction.normalized().unwrap();
        1.0 - forward.dot(dir)
    };
    assert!(plain[7..14].iter().zip(&narrowed[7..14]).all(|(a, b)| deviation(a) > deviation(b)));
}

#[test]
fn cernos_prime_launches_its_declared_fan_on_the_first_release() {
    let mut v = request("cernos_prime", 1, false);
    v["mode"] = json!("charged");
    v["aiming"] = json!(true);
    v["scene_3d"] = json!({
        "preset": "source_default",
        "placement": {"kind": "center_distance", "distance": 5.}
    });
    let result = record(&params(&v));
    let flights = result.spatial_flights();
    assert!(flights.len() >= 3);
    for (row, expected) in flights[..3].iter().zip([1.433333, 0.133333, 1.7]) {
        let flight = &row.flight;
        let forward = flight.aim_target.minus(flight.muzzle).normalized().unwrap();
        let dir = flight.direction.normalized().unwrap();
        assert!((forward.dot(dir).clamp(-1.0, 1.0).acos_portable().to_degrees() - expected).abs() < 1e-4);
    }
}

#[test]
fn coda_bubonico_emits_added_multishot_as_independent_rounds() {
    let mut v = request("coda_bubonico", 1, false);
    v["aiming"] = json!(true);
    v["scene_3d"] = json!({
        "preset": "source_default",
        "placement": {"kind": "center_distance", "distance": 5.}
    });
    let mut p = params(&v);
    p.multishot = 14.;
    let recorded = record(&p);
    let flights = recorded.spatial_flights();
    let first = flights[0].shot;
    assert_eq!(flights.iter().take_while(|row| row.shot == first).count(), 14);
    for (index, row) in flights[..14].iter().enumerate() {
        assert!(flights[..index].iter().all(|other| other.flight.direction != row.flight.direction));
    }
}

#[test]
fn a_standing_scene_resolves_the_enemy_and_reports_a_reference_muzzle() {
    let mut v = request("laetum", 1, false);
    v["enemy"] = json!("demolisher_devourer");
    v["target_at"] = json!([5., 0.]);
    v["scene_3d"] = json!({"preset":"source_default","enemy_yaw_deg":90.,
        "placement":{"kind":"center_distance","distance":10.}});
    let fight = crate::fight::parse_fight(&v).unwrap();
    let scene = fight.arena.scene_3d.unwrap();
    assert_eq!(scene.root(0).0, [10., 0., 0.]);
    assert_eq!(scene.camera().0, [-3., 1.8, 0.]);
    assert_eq!(scene.input().head_proxy, 11);
    assert_eq!(scene.input().enemies[0].proxies.len(), 15);
    assert!(scene.input().enemies[0].world.0[10] > 1.);

    v["enemy"] = json!("crewman");
    let crewman_fight = crate::fight::parse_fight(&v).unwrap();
    let crewman_scene = crewman_fight.arena.scene_3d.unwrap();
    assert_eq!(crewman_scene.input().enemies[0].proxies.len(), 10);
    v["enemy"] = json!("demolisher_devourer");
    v["weapon"] = json!("braton");
    let log = crate::log::log_json(&v);
    assert_eq!(log["ok"], true, "{log}");
    assert_eq!(log["scene_3d"]["emitter"], "attachment");
    v["weapon"] = json!("verglas_prime");
    let carrier_fight = crate::fight::parse_fight(&v).unwrap();
    let carrier_scene = carrier_fight.arena.scene_3d.unwrap();
    assert!((carrier_scene.input().player.controller.scale - 0.75).abs() < 1e-6);
    assert!(carrier_scene.muzzle().0[1] > 1.8);
}

#[test]
fn the_standing_scene_uses_nataruks_declared_bow_and_arrow_origin() {
    let mut v = request("nataruk_perfect", 1, false);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"center_distance","distance":5.}});
    let p = params(&v);
    let fire = p.scene_3d.as_ref().unwrap().input().player.equipped_fire.as_ref().unwrap();
    assert_eq!(fire.attachments[0].mount.bone, 17);
    assert_eq!(fire.attachments[0].bones.len(), 1);
    let log = crate::log::log_json(&v);
    assert_eq!(log["ok"], true, "{log}");
    assert_eq!(log["scene_3d"]["emitter"], "attachment");
    let flights = log["scene_3d"]["flights"].as_array().unwrap();
    assert!(!flights.is_empty());
    assert!(flights.iter().all(|row| row["flight"]["fire_origin"].is_object()));
}

#[test]
fn a_variant_inherits_the_declared_hand_mount_transform() {
    let mut v = request("hek", 1, false);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"center_distance","distance":5.}});
    let mount = |v: &Value| {
        let p = params(v);
        p.scene_3d.unwrap().input().player.equipped_fire.as_ref().unwrap().attachments[0].mount.clone()
    };
    let base = mount(&v);
    v["weapon"] = json!("vaykor_hek");
    let variant = mount(&v);
    assert_eq!(variant.bone, 48);
    assert_eq!(variant.local.0, base.local.0);
    assert!(variant.local.0[1].abs() > 0.08);
}

#[test]
fn all_retained_acolyte_poses_resolve_standing_weak_point_hits() {
    let mut v = request("laetum", 1, false);
    v["target_at"] = json!([0., 5.]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    for enemy in ["angst", "malice", "mania", "misery", "torment", "violence"] {
        v["enemy"] = json!(enemy);
        let mut p = params(&v);
        p.spread = None;
        let scene = p.scene_3d.as_ref().unwrap();
        let body = &scene.input().enemies[0];
        assert_eq!(body.proxies.len(), 10);
        assert_eq!(body.controller.scale, 1.1);
        let head = &body.proxies[scene.input().head_proxy];
        assert_eq!(head.part, 1);
        assert_eq!(body.candidate_anchor, head.world.point(Vec3([0.; 3])));
        assert!(direct(&record(&p)).contains(&(0, true)), "{enemy}");
    }
}

#[test]
fn standing_melee_uses_the_height_of_the_posed_targets() {
    let mut v = request("magistar", 1, false);
    v["target_at"] = json!([0., 1.5]);
    let mut input = v["scene_3d"].clone();
    input["placement"] = json!({"kind":"supplied"});
    input["enemies"][0]["world"][11] = json!(1.5);
    v["scene_3d"] = input;
    let on_floor = record(&params(&v));
    assert!(on_floor.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial)));
    assert!(on_floor
        .spatial_flights()
        .iter()
        .any(|f| f.flight.entity == Some("melee_sweep_3d") && !f.flight.impacts.is_empty()));
    v["scene_3d"]["enemies"][0]["world"][7] = json!(8.);
    let raised = record(&params(&v));
    assert!(!raised.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial)));
    v["scene_3d"]["enemies"][0]["world"][7] = json!(20.);
    let above_slam = record(&params(&v));
    assert!(!above_slam.events().iter().any(|e| matches!(&e.kind, Kind::Damage(_))));
}

#[test]
fn a_declared_single_iteration_pair_alternates_its_posed_mounts() {
    let mut v = request("akbolto_prime", 1, false);
    v["target_at"] = json!([0., 5.]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let replay = record(&params(&v));
    let flights = replay.spatial_flights();
    let origins = flights.iter().take(4)
        .map(|row| serde_json::to_value(row.flight.fire_origin).unwrap()["attachment"].clone())
        .collect::<Vec<_>>();
    assert_eq!(origins, [json!(0), json!(1), json!(0), json!(1)]);
    assert_ne!(flights[0].flight.muzzle, flights[1].flight.muzzle);
}

#[test]
fn standing_sources_select_form_profiles_and_cycle_their_sockets() {
    let mut v = request("dera", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["target_at"] = json!([0., 5.]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    for (form, attachment, profile) in [("base", 0, 0), ("incarnon", 1, 1)] {
        v["form"] = json!(form);
        let replay = record(&params(&v));
        let f = replay.spatial_flights();
        assert!(f.len() >= 3);
        for (shot, row) in f.iter().take(3).enumerate() {
            let fire = serde_json::to_value(row.flight.fire_origin).unwrap();
            assert_eq!(fire["attachment"], attachment);
            assert_eq!(fire["profile"], profile);
            assert_eq!(fire["cursor"], shot % 2);
        }
        assert_ne!(f[0].flight.muzzle, f[1].flight.muzzle);
        assert_eq!(f[0].flight.muzzle, f[2].flight.muzzle);
    }
}

#[test]
fn latron_family_first_direct_contact_follows_the_reticle_in_the_standard_scene() {
    for weapon in ["latron", "latron_prime", "latron_wraith"] {
        for form in ["base", "incarnon"] {
            for (aim, part) in [(0, 0), (100, 1)] {
                let v = json!({"weapon":weapon, "form":form, "mods":[], "duration":1,
                    "enemy":"corrupted_heavy_gunner", "weakpoint_aim_pct":aim,
                    "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5}}});
                let replay = record(&params(&v));
                let flight = &replay.spatial_flights()[0].flight;
                let hit = flight.impacts.first().expect("first projectile contacts the single target");
                assert!(flight.muzzle.minus(flight.basis_origin).length() > 0.1);
                let on_ray = flight.basis_origin.along(flight.direction, hit.travel);
                assert!(on_ray.minus(hit.point).length() < 1e-5, "{weapon}/{form}: contact off the eye ray");
                assert_eq!(hit.part, part, "{weapon}/{form}: aimed body part");
                assert_eq!(direct(&replay).first(), Some(&(0, part == 1)), "{weapon}/{form}: first direct damage");
            }
        }
    }
}

#[test]
fn a_rebound_projectile_can_damage_a_body_from_expiry_without_direct_contact() {
    let mut v = request("latron_prime", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["form"] = json!("incarnon");
    v["target_at"] = json!([0., 5.]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let mut p = params(&v);
    p.spread = None;
    p.projectile_speed_mps = Some(8.);
    let fuse = p.rebound_blast.as_mut().unwrap();
    fuse.start_life_on_impact = false;
    fuse.lifetime_seconds = 0.4;
    let replay = record(&p);
    let trace = replay.spatial_flights().first().unwrap();
    let [expiry] = trace.flight.detonations.as_slice() else { panic!("one expiry") };
    assert!(expiry.expired && trace.flight.impacts.is_empty());
    assert_eq!(expiry.seconds, 0.4);
    assert!(trace.flight.radial_impacts.iter().any(|hit| hit.body == 0));
    assert!(replay.events().iter().any(|e| e.t == trace.time + expiry.seconds
        && e.subject == Some(0) && matches!(&e.kind, Kind::Damage(d) if d.radial)));
}

#[test]
fn a_single_direct_beam_uses_the_posed_contact_and_its_physical_range() {
    let mut v = request("spectra_vandal", 1, false);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"center_distance","distance":5.}});
    let rec = record(&params(&v));
    assert!(direct(&rec).iter().any(|&(actor, _)| actor == 0));
    assert!(rec.spatial_flights().iter().any(|trace| !trace.flight.impacts.is_empty()));
    v["scene_3d"]["placement"]["distance"] = json!(100.);
    let rec = record(&params(&v));
    assert!(direct(&rec).is_empty());
    assert!(!rec.spatial_flights().is_empty());
}

#[test]
fn torids_first_spatial_cloud_tick_lands_with_contact() {
    let mut v = request("torid", 1, false);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"center_distance","distance":5.}});
    v["duration"] = json!(10.);
    let mut p = params(&v);
    p.spread = None;
    p.fire_rate = 0.08;
    let replay = record(&p);
    let impacts: Vec<_> = replay.events().iter().filter_map(|event| match &event.kind {
        Kind::Damage(hit) if event.subject == Some(0) => Some((event.t, hit.origin)),
        _ => None,
    }).collect();
    use wfsim_engine::record::Origin;
    let contact = impacts.iter().find(|(_, origin)| *origin == Origin::Own).unwrap().0;
    let ticks: Vec<_> = impacts.iter().filter(|(_, origin)| *origin == Origin::Field).map(|(time, _)| *time).collect();
    assert_eq!(ticks.len(), 10, "{impacts:?}");
    for (i, tick) in ticks.into_iter().enumerate() {
        assert!((tick - contact - i as f64).abs() < 1e-9);
    }
}

#[test]
fn torids_spatial_sphere_seeds_separate_chains_without_paying_the_direct_hit_twice() {
    let mut v = request("torid", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["form"] = json!("incarnon");
    v["duration"] = json!(0.1);
    v["target_at"] = json!([0., 5.]);
    v["formation"] = json!([
        {"id":"near","at":[1.2,5.]},
        {"id":"far","at":[4.,5.]},
        {"id":"outer","at":[9.,5.]},
    ]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let mut p = params(&v);
    p.spread = None;
    let replay = record(&p);
    let trace = replay.spatial_flights().first().expect("Torid beam tick");
    let [direct] = trace.flight.impacts.as_slice() else { panic!("one direct contact") };
    assert_eq!(direct.body, 0);
    assert_eq!(trace.flight.beam_endpoint, Some(direct.point));
    use wfsim_engine::scene::BeamContactKind::{Chain, Radius};
    let recipients = &trace.flight.beam_contacts;
    let caught: Vec<_> = recipients.iter().filter(|s| s.kind == Radius).map(|s| s.impact.body).collect();
    assert_eq!(caught, [1]);
    let links: Vec<_> = recipients.iter().filter(|s| s.kind == Chain).collect();
    // Each primary seed (direct 0 and radius 1) spawns an independent chain tree.
    assert_eq!(links.len(), 6);
    assert_eq!((links[0].impact.body, links[0].share), (1, 0.75));
    assert_eq!((links[1].impact.body, links[1].share), (2, 0.5625));
    assert_eq!((links[2].impact.body, links[2].share), (3, 0.421875));
    assert_eq!((links[3].impact.body, links[3].share), (0, 0.75));
    assert_eq!((links[4].impact.body, links[4].share), (2, 0.5625));
    assert_eq!((links[5].impact.body, links[5].share), (3, 0.421875));
    assert!(replay.events().iter().any(|e| e.t == trace.time && e.subject == Some(3)
        && matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Chain)));
}

#[test]
fn boars_spatial_acquisition_and_chains_reach_nine_distinct_bodies() {
    let mut v = request("boar_prime", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["form"] = json!("incarnon");
    v["headshot_pct"] = json!(0);
    v["target_at"] = json!([0., 10.]);
    v["formation"] = json!((0..5).flat_map(|row| {
        (-2..=2).filter(move |&column| row != 0 || column != 0)
            .map(move |column| json!({
                "id": format!("rank{row}-{column}"),
                "at": [f64::from(column) * 1.15, 10. + f64::from(row) * 1.15],
            }))
    }).collect::<Vec<_>>());
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let replay = record(&params(&v));
    let beam = &replay.spatial_flights().first().expect("Boar beam tick").flight;
    let acquired = beam.beam_contacts.iter()
        .filter(|c| c.kind == wfsim_engine::scene::BeamContactKind::Acquired).count();
    let reached: std::collections::BTreeSet<_> = beam.impacts.iter().map(|h| h.body)
        .chain(beam.beam_contacts.iter().map(|c| c.impact.body)).collect();
    assert_eq!(acquired, 2);
    assert_eq!(reached.len(), 9);
}

#[test]
fn a_companion_uses_the_supplied_carrier_muzzle() {
    let mut v = request("verglas_prime", 1, false);
    v["target_at"] = json!([0., 5.]);
    v["scene_3d"] = json!({"preset":"source_default","carrier":{
        "player":{
            "world":[1,0,0,1.2,0,1,0,2.45,0,0,1,-0.65],
            "controller":{"height":0.3,"radius":0.18,"skin":0.005,"scale":1.0},
            "bones":[[1,0,0,0,0,1,0,0,0,0,1,0]],
            "muzzle":{"bone":0,"local":[1,0,0,0,0,1,0,0.1,0,0,1,0.15]}
        },
        "camera":{"bone":0,"local":[1,0,0,0,0,1,0,0.5,0,0,1,0]},
        "reference_point":[1.2,2.65,-0.65]
    }});
    let replay = record(&params(&v));
    let path = &replay.spatial_flights().first().expect("carrier beam").flight;
    assert!(path.muzzle.minus(wfsim_engine::rules::geometry::Vec3([1.2, 2.55, -0.5])).length() < 1e-12);
    assert_eq!(path.impacts[0].body, 0);
}

#[test]
fn stugs_pile_uses_its_actual_host_and_carries_the_impact_clock() {
    let mut v = request("stug", 1, false);
    v["target_at"] = json!([0., 8.]);
    v["formation"] = json!([{"id":"front","at":[0., 5.]}]);
    v["duration"] = json!(8.);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let mut p = params(&v);
    p.spread = None;
    p.fire_rate = 0.08;
    let replay = record(&p);
    let trace = replay.spatial_flights().first().expect("Stug round");
    let hit = trace.flight.impacts.first().expect("Stug attachment");
    assert_eq!(hit.body, 1);
    let ticks: Vec<_> = replay.events().iter().filter(|event| event.subject == Some(1)
        && matches!(&event.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Blob))
        .map(|e| e.t).collect();
    assert_eq!(ticks.len(), 3, "{ticks:?}");
    for (elapsed, tick) in [0., 1., p.blob.unwrap().lifespan_seconds].into_iter().zip(ticks) {
        assert!((tick - trace.time - hit.seconds - elapsed).abs() < 1e-9);
    }
}

#[test]
fn grimoire_alt_fire_deploys_a_posed_orb_and_resolves_its_fuse() {
    let mut v = request("grimoire", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["form"] = json!("alt_fire");
    v["target_at"] = json!([0., 3.]);
    v["formation"] = json!([{"id":"rear","at":[0.,13.]}]);
    v["headshot_pct"] = json!(0);
    v["duration"] = json!(8.);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let mut p = params(&v);
    p.fire_rate = 0.08;
    let replay = record(&p);
    let trace = replay.spatial_flights().iter().find(|t| t.flight.entity == Some("orb")).unwrap();
    let damages: Vec<_> = replay.events().iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Orb => Some((e.t, d.radial, e.subject)),
            _ => None,
        }).collect();
    assert!(trace.flight.muzzle.0[1] > 0.);
    assert!(damages.iter().any(|&(t, radial, actor)| t > trace.time && !radial && actor == Some(0)), "{damages:?}");
    assert!(damages.iter().any(|&(t, radial, actor)| t > trace.time && radial && actor == Some(1)), "{damages:?}");
}

#[test]
fn dual_toxocysts_redirect_hits_a_different_posed_body() {
    let mut v = request("dual_toxocyst", 1, false);
    v.as_object_mut().unwrap().remove("mode");
    v["form"] = json!("incarnon");
    v["target_at"] = json!([0., 5.]);
    v["formation"] = json!([{"id":"near","at":[2.,5.]},{"id":"far","at":[0.,12.]}]);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let replay = record(&params(&v));
    let first = &replay.spatial_flights().first().expect("Toxocyst round").flight;
    assert_eq!(first.impacts[0].body, 0);
    assert_eq!(first.redirects[0].body, 1);
    assert!(replay.events().iter().any(|e| e.subject == Some(1)
        && matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Ricochet)));
}

#[test]
fn irradiate_overlaps_the_near_actor_and_excludes_the_victim() {
    let mut v = request("laetum", 1, false);
    v["arcane"] = json!(["secondary_irradiate"]);
    v["target_at"] = json!([0., 5.]);
    v["formation"] = json!([{"id":"near","at":[2.,5.]},{"id":"far","at":[10.,5.]}]);
    v["duration"] = json!(10.);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    let mut p = params(&v);
    assert!(p.arcane.echo_share > 0.);
    p.spread = None;
    p.forced_procs = vec![wfsim_engine::rules::damage::DamageType::Radiation];
    let replay = record(&p);
    let recipients: Vec<_> = replay.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Echo => e.subject,
        _ => None,
    }).collect();
    assert!(!recipients.is_empty());
    assert!(recipients.iter().all(|&body| body == 1), "{recipients:?}");
}

#[test]
fn a_scene_search_winner_replays_under_the_same_models() {
    let mut v = request("laetum", 5, true);
    v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
    v["mods"] = json!({"hornet_strike":"search","seeker":"search","pistol_acuity":"search"});
    v["strategy"] = json!("quick");
    v["modes"] = json!({"base":"fixed"});
    v["arcane"] = json!(["none"]);
    v["build_min"] = json!(1);
    v["build_size"] = json!(1);
    v["candidate_runs"] = json!(2);
    v["finalists"] = json!(2);
    let plan = crate::parse_optimize(&v).unwrap_or_else(|e| panic!("{e}"));
    let out = crate::run_optimize(
        plan,
        &wfsim_optimizer::FunnelState::default(),
        |_, _| {},
        None,
    );
    assert_eq!(out["ok"], true, "{out}");
    let rows = out["results"].as_array().unwrap();
    assert!(!rows.is_empty());
    for row in rows {
        assert_eq!(row["replay"]["scene_3d"], v["scene_3d"]);
        let replay = crate::simulate::simulate_json(&row["replay"]);
        assert_eq!(row["kill_progress"], replay["score"]);
        assert_eq!(row["dps"], replay["dps"]);
    }
}

#[test]
fn standard_placement_matches_the_weapon_class() {
    for (weapon, expected) in [("laetum", 10.0), ("magistar", 0.7825)] {
        let mut input = request(weapon, 1, false);
        input["scene_3d"] = json!({"preset": "source_standard"});
        let fight = crate::fight::parse_fight(&input).unwrap();
        let arena = fight.arena;
        let distance = arena.target_at.distance(arena.player_at);
        assert!((distance - expected).abs() < 1e-6, "{weapon}: {distance}");
    }
}

#[test]
fn deliberate_misses_fire_but_never_land() {
    let mut input = request("laetum", 1, false);
    input["scene_3d"] = json!({"preset": "source_standard"});
    input["weakpoint_aim_pct"] = json!(100);
    input["miss_pct"] = json!(100);
    let misses = record(&params(&input));
    assert!(misses.events().iter().any(|e| matches!(e.kind, Kind::Strike { .. })));
    assert!(misses.events().iter().any(|e| matches!(e.kind, Kind::Miss { reason: "scenario miss" })));
    assert!(!misses.spatial_flights().is_empty());
    assert!(misses.spatial_flights().iter().all(|f| f.flight.impacts.is_empty()));
    input["miss_pct"] = json!(0);
    let shots = record(&params(&input));
    assert!(shots.spatial_flights().iter().any(|f| !f.flight.impacts.is_empty()));
}

#[test]
fn official_rulers_resolve_3d_for_every_weapon_class() {
    use wfsim_engine::board::benchmarks;
    for ruler in benchmarks::all() {
        let scenario = serde_json::to_value(&ruler.scenario).unwrap();
        for (weapon, is_melee) in [
            ("braton", false), ("laetum", false), ("imperator", false),
            ("verglas", false), ("magistar", true), ("adarza_claws", true),
        ] {
            let mut request = benchmarks::scenario_for(&scenario, weapon);
            request["weapon"] = json!(weapon);
            assert_eq!(request["miss_pct"], 0, "{}", ruler.id);
            assert_eq!(request["weakpoint_aim_pct"], request["headshot_pct"], "{}", ruler.id);
            let arena = crate::fight::parse_fight(&request)
                .unwrap_or_else(|e| panic!("{} {weapon}: {e}", ruler.id)).arena;
            assert!(arena.scene_3d.is_some());
            let distance = arena.player_at.distance(arena.target_at);
            assert!(if is_melee { distance < 1. } else { (distance - 10.).abs() < 1e-6 },
                "{} {weapon}: {distance}", ruler.id);
            request["runs"] = json!(1);
            request["duration"] = json!(1);
            let outcome = crate::simulate::simulate_json(&request);
            assert_eq!(outcome["ok"], true, "{} {weapon}: {}", ruler.id, outcome["error"]);
        }
    }
}

#[test]
fn standard_scene_replays_an_additional_wielder_with_the_reference_mount() {
    let mut input = request("laetum", 1, false);
    input["scene_3d"] = json!({"preset": "source_standard"});
    input["also_acting"] = json!([{"weapon": "torid", "mode": "base", "mods": []}]);
    let p = params(&input);
    assert!(p.scene_3d.as_ref().unwrap().input().player.equipped_fire.is_some());
    assert!(p.also_acting[0].scene_3d.as_ref().unwrap().input().player.equipped_fire.is_none());
    assert_eq!(crate::simulate::simulate_json(&input)["ok"], true);
    assert_eq!(crate::log::log_json(&input)["ok"], true);
}

#[test]
fn floor_aim_selects_another_actor_or_an_empty_point_in_3d() {
    let mut input = request("braton", 1, false);
    input["scene_3d"] = json!({"preset":"source_standard","placement":{"kind":"supplied"}});
    input["player_at"] = json!([0, 0]);
    input["target_at"] = json!([0, 5]);
    input["formation"] = json!([{"id":"right","at":[3,5]}]);
    input["weakpoint_aim_pct"] = json!(100);
    input["aim_at"] = json!([3,5]);
    let mut p = params(&input);
    p.spread = None;
    let hit = record(&p);
    assert!(hit.spatial_flights().iter().any(|row| row.flight.impacts.iter().any(|i| i.body == 1)));
    assert!(hit.spatial_flights().iter().all(|row| row.flight.impacts.iter().all(|i| i.body != 0)));
    input["aim_at"] = json!([20,5]);
    let mut p = params(&input);
    p.spread = None;
    let miss = record(&p);
    assert!(!miss.spatial_flights().is_empty());
    assert!(miss.spatial_flights().iter().all(|row| row.flight.impacts.is_empty()));
}

#[test]
fn spatial_crowd_status_ticks_settle_during_the_fight_not_at_the_end() {
    let mut input = request("torid", 1, false);
    input.as_object_mut().unwrap().remove("mode");
    input["form"] = json!("incarnon");
    input["mods"] = json!(["hellfire"]);
    input["duration"] = json!(6.0);
    input["target_at"] = json!([0., 5.]);
    input["formation"] = json!([
        {"id": "near", "at": [1.5, 5.]},
        {"id": "chain", "at": [4.5, 5.]},
    ]);
    input["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let mut p = params(&input);
    p.spread = None;
    p.status_chance = 1.0;
    let replay = record(&p);
    let mut max_t = 0.0_f64;
    let mut crowd_ticks = 0usize;
    let mut max_lag = 0.0_f64;
    for e in replay.events() {
        let lag = (max_t - e.t).max(0.0);
        max_lag = max_lag.max(lag);
        max_t = max_t.max(e.t);
        if e.subject.is_some_and(|b| b > 0)
            && matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Status)
        {
            crowd_ticks += 1;
        }
    }
    assert!(crowd_ticks > 0, "chained/radius targets must tick Heat DoTs in 3D");
    assert!(
        max_lag < 1.5,
        "crowd DoT ticks must settle during the fight instead of dumping at end: max_lag={max_lag:.2}s"
    );
}

#[test]
fn torid_3d_chains_land_on_body_without_head_crit_or_headshot_rate_dilution() {
    let mut input = request("torid", 1, false);
    input.as_object_mut().unwrap().remove("mode");
    input["form"] = json!("incarnon");
    input["mods"] = json!(["primary_acuity", "vital_sense"]);
    input["headshot_pct"] = json!(100);
    input["weakpoint_aim_pct"] = json!(100);
    input["duration"] = json!(1.0);
    input["target_at"] = json!([0., 5.]);
    input["formation"] = json!([
        {"id": "near", "at": [1.5, 5.]},
        {"id": "chain", "at": [4.5, 5.]},
    ]);
    input["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let mut p = params(&input);
    p.spread = None;
    let body_cd = p.crit_multiplier;
    p.base_crit_chance = 1.0;
    p.unmodded_crit_chance = 1.0;
    if let Some(inputs) = p.critical_inputs.as_mut() {
        inputs.set_supplied_chance(1.0, 1.0);
    }
    let replay = record(&p);
    let own_hits: Vec<_> = replay.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Own => Some(d),
        _ => None,
    }).collect();
    let chain_hits: Vec<_> = replay.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Chain => Some(d),
        _ => None,
    }).collect();
    assert!(!own_hits.is_empty() && !chain_hits.is_empty());
    assert!(own_hits.iter().all(|d| d.head && d.crit_damage > body_cd * 1.5));
    assert!(
        chain_hits.iter().all(|d| !d.head && d.crit_damage <= body_cd + 1e-6),
        "chain and radius hits must use body crit without 2x headshot crit or Acuity weakpoint CC"
    );
    let sim = crate::simulate::simulate_json(&input);
    assert_eq!(sim["ok"], true, "{sim}");
    let hs = sim["headshot_rate"].as_f64().unwrap_or(0.0);
    assert!(
        (hs - 1.0).abs() < 1e-6,
        "radius seeds must not dilute reported headshot_rate: {hs}"
    );
}

#[test]
fn standard_scene_raises_aim_pose_and_fixes_boar_and_ignis_beams() {
    let mut torid = request("torid", 1, false);
    torid["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.}});
    let std_muzzle = record(&params(&torid)).spatial_flights()[0].flight.muzzle;
    assert!(std_muzzle.0[1] > 1.4, "standard aim pose should raise rifle muzzle to shoulder height: {std_muzzle:?}");
    torid["scene_3d"]["preset"] = json!("source_default");
    let raw_muzzle = record(&params(&torid)).spatial_flights()[0].flight.muzzle;
    assert!(raw_muzzle.0[1] < 0.5, "source_default keeps SGEO-01 bind pose unchanged: {raw_muzzle:?}");

    let mut boar = request("boar_prime", 5, false);
    boar.as_object_mut().unwrap().remove("mode");
    boar["form"] = json!("incarnon");
    boar["headshot_pct"] = json!(100);
    boar["weakpoint_aim_pct"] = json!(100);
    boar["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.}});
    let boar_rec = record(&params(&boar));
    let boar_beam = &boar_rec.spatial_flights()[0].flight;
    let acquired = boar_beam.beam_contacts.iter()
        .filter(|c| c.kind == wfsim_engine::scene::BeamContactKind::Acquired)
        .count();
    let chains = boar_beam.beam_contacts.iter()
        .filter(|c| c.kind == wfsim_engine::scene::BeamContactKind::Chain)
        .count();
    let reached: std::collections::BTreeSet<_> = boar_beam.impacts.iter().map(|h| h.body)
        .chain(boar_beam.beam_contacts.iter().map(|c| c.impact.body))
        .collect();
    assert_eq!(acquired, 2, "Boar Incarnon reticle cone must acquire 2 extra beams at 5m head aim");
    assert_eq!(chains, 6, "each of the 3 primary beams chains independently for 2 hops");
    assert_eq!(reached.len(), 7);

    let mut ignis = request("ignis_wraith", 1, false);
    ignis["enemy"] = json!("thrax_centurion");
    ignis["target_at"] = json!([0., 5.]);
    ignis["formation"] = json!([{"id": "side", "at": [2.0, 5.]}]);
    ignis["headshot_pct"] = json!(100);
    ignis["weakpoint_aim_pct"] = json!(100);
    ignis["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let ignis_rec = record(&params(&ignis));
    let ignis_beam = &ignis_rec.spatial_flights()[0].flight;
    let radius_hits: Vec<_> = ignis_beam.beam_contacts.iter()
        .filter(|c| c.kind == wfsim_engine::scene::BeamContactKind::Radius)
        .map(|c| c.impact.body)
        .collect();
    assert_eq!(radius_hits, [1], "Ignis Wraith 3m sphere must anchor on struck enemy rather than open sky");
}

#[test]
fn sentinel_weakpoint_aim_is_clamped_to_zero_in_3d() {
    let mut input = request("verglas_prime", 1, false);
    input["headshot_pct"] = json!(100);
    input["weakpoint_aim_pct"] = json!(100);
    input["duration"] = json!(3.0);
    input["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.}});
    let sim = crate::simulate::simulate_json(&input);
    assert_eq!(sim["ok"], true, "{sim}");
    assert_eq!(sim["headshot_rate"].as_f64().unwrap(), 0.0);
}

#[test]
fn dual_toxocyst_3d_ricochets_keep_headshot_rate_intact() {
    let mut input = request("dual_toxocyst", 1, false);
    input.as_object_mut().unwrap().remove("mode");
    input["form"] = json!("incarnon");
    input["headshot_pct"] = json!(100);
    input["weakpoint_aim_pct"] = json!(100);
    input["duration"] = json!(2.0);
    input["target_at"] = json!([0., 5.]);
    input["formation"] = json!([{"id": "side", "at": [2.0, 5.]}]);
    input["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let mut p = params(&input);
    p.spread = None;
    let replay = record(&p);
    assert!(replay.events().iter().any(|e| e.subject == Some(1)
        && matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Ricochet)));
    let sim = crate::simulate::simulate_json(&input);
    assert_eq!(sim["ok"], true, "{sim}");
    assert!((sim["headshot_rate"].as_f64().unwrap() - 1.0).abs() < 1e-6);
}

#[test]
fn missed_non_homing_aoe_projectile_detonates_on_floor() {
    let mut input = request("kuva_tonkor", 1, false);
    input["enemy"] = json!("angst");
    input["target_at"] = json!([1.5, 22.]);
    input["aim_at"] = json!([0., 2.]);
    input["headshot_pct"] = json!(0);
    input["weakpoint_aim_pct"] = json!(0);
    input["duration"] = json!(1.0);
    input["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let mut p = params(&input);
    p.spread = None;
    let replay = record(&p);
    let flight = &replay.spatial_flights()[0].flight;
    assert!(flight.impacts.is_empty(), "off-body shot should miss direct contact");
    assert!(!flight.detonations.is_empty(), "downward miss should record floor detonation");
    assert!(
        flight.radial_impacts.iter().any(|h| h.body == 0),
        "floor detonation within blast radius should catch nearby body: {:?}",
        flight.detonations
    );
}

#[test]
fn drakgoon_charged_and_kompressa_match_between_2d_and_3d() {
    let mut drak3 = request("kuva_drakgoon", 1, false);
    drak3.as_object_mut().unwrap().remove("mode");
    drak3["form"] = json!("charged");
    drak3["valence_element"] = json!("heat");
    drak3["valence_bonus"] = json!(0.6);
    drak3["duration"] = json!(10.0);
    drak3["runs"] = json!(20);
    drak3["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.}});
    let mut drak2 = drak3.clone();
    drak2.as_object_mut().unwrap().remove("scene_3d");
    drak2.as_object_mut().unwrap().remove("weakpoint_aim_pct");
    let d3 = crate::simulate::simulate_json(&drak3)["dps"].as_f64().unwrap();
    let d2 = crate::simulate::simulate_json(&drak2)["dps"].as_f64().unwrap();
    assert!((d3 / d2 - 1.0).abs() < 0.1, "kuva_drakgoon charged 3D/2D mismatch: {d3} vs {d2}");

    let mut komp3 = request("kompressa", 1, false);
    komp3["enemy"] = json!("thrax_centurion");
    komp3["duration"] = json!(10.0);
    komp3["runs"] = json!(20);
    komp3["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.}});
    let mut komp2 = komp3.clone();
    komp2.as_object_mut().unwrap().remove("scene_3d");
    komp2.as_object_mut().unwrap().remove("weakpoint_aim_pct");
    let base3 = crate::simulate::simulate_json(&komp3)["dps"].as_f64().unwrap();
    let base2 = crate::simulate::simulate_json(&komp2)["dps"].as_f64().unwrap();
    assert!((base3 / base2 - 1.0).abs() < 0.15, "kompressa base 3D/2D mismatch: {base3} vs {base2}");
    komp3["mods"] = json!(["galvanized_diffusion", "lethal_torrent"]);
    komp2["mods"] = json!(["galvanized_diffusion", "lethal_torrent"]);
    let mod3 = crate::simulate::simulate_json(&komp3)["dps"].as_f64().unwrap();
    let mod2 = crate::simulate::simulate_json(&komp2)["dps"].as_f64().unwrap();
    assert!((mod3 / mod2 - 1.0).abs() < 0.15, "kompressa modded 3D/2D mismatch: {mod3} vs {mod2}");
    assert!(mod3 > base3 * 2.5 && mod2 > base2 * 2.5, "kompressa radial must scale with multishot");
}

#[test]
fn shotgun_vendetta_respects_5m_distance_in_3d() {
    let run = |dist_m: f64, arcane: Option<&str>| {
        let mut input = request("boar_prime", 1, false);
        input["level"] = json!(20);
        input["eximus"] = json!(false);
        input["steel_path"] = json!(false);
        input["duration"] = json!(15.0);
        input["runs"] = json!(6);
        input["seed"] = json!(11);
        input["scene_3d"] = json!({
            "preset": "source_standard",
            "placement": {"kind": "center_distance", "distance": dist_m}
        });
        if let Some(id) = arcane {
            input["arcane"] = json!([id]);
            input["arcane_rank"] = json!([5]);
        }
        crate::simulate::simulate_json(&input)
    };

    let near_with = run(5.0, Some("shotgun_vendetta"));
    let near_bare = run(5.0, None);
    assert_eq!(near_with["ok"], true, "{near_with}");
    assert!(
        near_with["kills"].as_f64().unwrap() > 0.0,
        "must score kills at 5 m: {near_with}"
    );
    assert!(
        near_with["dps"].as_f64().unwrap() > near_bare["dps"].as_f64().unwrap() * 2.0,
        "at 5 m in 3D, Shotgun Vendetta must activate: dps {} vs {}",
        near_with["dps"],
        near_bare["dps"]
    );

    let far_with = run(10.0, Some("shotgun_vendetta"));
    let far_bare = run(10.0, None);
    assert_eq!(far_with["ok"], true, "{far_with}");
    assert!(
        far_with["kills"].as_f64().unwrap() > 0.0,
        "must score kills at 10 m so the distance gate is exercised: {far_with}"
    );
    assert!(
        (far_with["dps"].as_f64().unwrap() - far_bare["dps"].as_f64().unwrap()).abs() < 1e-6
            && (far_with["kills"].as_f64().unwrap() - far_bare["kills"].as_f64().unwrap()).abs() < 1e-9,
        "at 10 m in 3D, Shotgun Vendetta must stay inactive: with {} vs bare {}",
        far_with["dps"],
        far_bare["dps"]
    );
}

#[test]
fn source_default_resolves_box_and_normal_hit_proxies() {
    let mut babau_contact = request("laetum", 1, false);
    babau_contact["enemy"] = json!("techrot_babau");
    babau_contact["eximus"] = json!(false);
    babau_contact["scene_3d"] = json!({"preset": "source_default"});
    let babau_scene = params(&babau_contact).scene_3d.unwrap();
    assert!((babau_scene.root(0).0[2] - 1.47).abs() < 1e-4, "babau contact z={:?}", babau_scene.root(0));

    let enemies = [
        "angst", "corrupted_heavy_gunner", "crewman", "demolisher_devourer",
        "legacyte", "malice", "mania", "misery", "techrot_babau",
        "thrax_centurion", "torment", "violence",
    ];
    for enemy in enemies {
        let mut v = request("laetum", 1, false);
        v["enemy"] = json!(enemy);
        v["eximus"] = json!(false);
        v["target_at"] = json!([0., 5.]);
        v["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
        let mut p = params(&v);
        p.spread = None;
        let scene = p.scene_3d.as_ref().unwrap();
        if enemy == "techrot_babau" {
            assert_eq!(scene.input().enemies[0].proxies.len(), 24);
            assert_eq!(scene.input().head_proxy, 2);
        }
        if enemy == "crewman" {
            assert!(matches!(
                scene.input().enemies[0].proxies[0].shape,
                wfsim_engine::rules::geometry::Shape::Box { .. }
            ));
        }
        if enemy == "legacyte" {
            let proxies = &scene.input().enemies[0].proxies;
            assert!(matches!(proxies[0].shape, wfsim_engine::rules::geometry::Shape::Box { .. }));
            assert_eq!(proxies[0].part, 1);
            assert_eq!(proxies[10].part, 0, "mTreatHeadshotAsNormalHit suppresses headshot part");
            assert_eq!(proxies[11].part, 0, "mTreatHeadshotAsNormalHit suppresses headshot part");
        }
        assert!(direct(&record(&p)).contains(&(0, true)), "{enemy} head hit");
    }
}

#[test]
fn hokra_standing_profiles_receive_direct_fire_at_ten_metres() {
    for (enemy, count) in [
        ("hokra_zef", 31), ("hokra_sten", 32), ("hokra_skoth", 28),
        ("hokra_ruuv", 24), ("hokra_vekk", 30),
    ] {
        let mut v = request("laetum", 1, false);
        v["enemy"] = json!(enemy);
        v["target_at"] = json!([0., 10.]);
        v["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
        let mut p = params(&v);
        p.spread = None;
        let scene = p.scene_3d.as_ref().unwrap();
        assert_eq!(scene.input().enemies[0].proxies.len(), count, "{enemy}");
        let weakpoint = p.foe.body_part_for_proxy(0, &p.body_parts).unwrap();
        assert!(weakpoint.is_weak_point && !weakpoint.is_head && weakpoint.radial_preserves_crit);
        assert_eq!(weakpoint.flat_crit_chance, 1.);
        assert_eq!(weakpoint.crit_damage_multiplier, Some(2.));
        let face = p.foe.body_part_for_proxy(scene.input().head_proxy, &p.body_parts).unwrap();
        assert!(face.is_head && face.is_weak_point && !face.radial_preserves_crit);
        assert_eq!(face.multiplier, 3.);
        assert_eq!(face.crit_damage_multiplier, Some(2.));
        // The first surface on a ray aimed at a weakpoint can be a body proxy.
        assert!(direct(&record(&p)).iter().any(|&(i, _)| i == 0), "{enemy}");
    }
}

#[test]
fn hokra_control_8_standing_10m_rays_and_magnetic_break_match_native() {
    use wfsim_engine::rules::geometry::{self as query, Vec3};
    type RayCase = (&'static str, [f64; 3], usize, f64, usize, f64, [f64; 3], [f64; 3], usize, f64);
    let cases: &[RayCase] = &[
        ("hokra_zef", [0.000169, 5.730941, 10.665437], 25, 9.4038, 25, 9.7614, [0.000169, 5.730941, 13.665437], [0., 0., -1.], 28, 1.7215),
        ("hokra_zef", [0.000063, 4.659050, 9.570029], 25, 9.1925, 1, 9.7095, [0.000063, 4.659050, 6.570029], [0., 0., 1.], 25, 2.6224),
        ("hokra_zef", [0.0, 2.747545, 9.55], 9, 8.8872, 8, 8.9835, [0.0, 2.747545, 6.55], [0., 0., 1.], 8, 2.3372),
        ("hokra_sten", [0.000190, 5.932318, 10.542905], 25, 9.7890, 25, 9.8956, [0.000190, 5.932318, 13.542905], [0., 0., -1.], 29, 2.3089),
        ("hokra_sten", [0.000063, 4.659050, 9.570029], 25, 9.1925, 1, 9.7095, [0.000063, 4.659050, 6.570029], [0., 0., 1.], 25, 2.6224),
        ("hokra_sten", [0.0, 2.747545, 9.55], 8, 8.8872, 8, 8.9835, [0.0, 2.747545, 6.55], [0., 0., 1.], 8, 2.3372),
        ("hokra_skoth", [0.000108, 5.110225, 9.653937], 24, 9.1015, 24, 9.6950, [0.000108, 5.110225, 6.653937], [0., 0., 1.], 24, 2.4475),
        ("hokra_skoth", [0.000243, 6.466794, 10.130642], 27, 9.7732, 27, 10.7627, [0.000243, 6.466794, 13.130642], [0., 0., -1.], 27, 2.6426),
        ("hokra_skoth", [0.0, 2.747545, 9.55], 7, 8.8872, 7, 8.9835, [0.0, 2.747545, 6.55], [0., 0., 1.], 7, 2.3372),
        ("hokra_ruuv", [0.000095, 4.978887, 9.925737], 18, 8.8790, 18, 9.3401, [0.000095, 4.978887, 6.925737], [0., 0., 1.], 18, 1.9533),
        ("hokra_ruuv", [0.000243, 6.466794, 10.130642], 23, 9.7732, 23, 10.7627, [0.000243, 6.466794, 13.130642], [0., 0., -1.], 23, 2.6426),
        ("hokra_ruuv", [0.0, 2.747545, 9.55], 7, 8.8872, 7, 8.9835, [0.0, 2.747545, 6.55], [0., 0., 1.], 7, 2.3372),
        ("hokra_vekk", [0.000010, 4.104037, 9.773987], 0, 9.4140, 0, 9.7296, [0.000010, 4.104037, 6.773987], [0., 0., 1.], 0, 2.6400),
        ("hokra_vekk", [0.000063, 4.659050, 9.570029], 28, 8.9555, 1, 9.7095, [0.000063, 4.659050, 6.570029], [0., 0., 1.], 28, 2.3855),
        ("hokra_vekk", [0.0, 2.747545, 9.55], 8, 8.8872, 8, 8.9835, [0.0, 2.747545, 6.55], [0., 0., 1.], 8, 2.3372),
    ];
    for enemy in ["hokra_zef", "hokra_sten", "hokra_skoth", "hokra_ruuv", "hokra_vekk"] {
        let mut v = request("laetum", 1, false);
        v["enemy"] = json!(enemy);
        v["target_at"] = json!([0., 10.]);
        v["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
        let p = params(&v);
        assert_eq!(p.foe.magnetic_break_proxy.map(|m| m.weakness), Some(1.), "{enemy}");
        let model = &p.scene_3d.as_ref().unwrap().input().enemies[0];
        let world_proxies: Vec<query::Proxy> = model.proxies.iter().map(|pr| query::Proxy {
            world: model.world.compose(pr.world),
            ..pr.clone()
        }).collect();
        let cast = |orig: [f64; 3], dir: [f64; 3]| -> (usize, f64) {
            let d = Vec3(dir);
            let len = d.length();
            let dir_n = Vec3([dir[0] / len, dir[1] / len, dir[2] / len]);
            let ray = query::Ray {
                origin: Vec3(orig), direction: dir_n, maximum: 100., previous_best: 100., excluded_parts: 0,
            };
            match query::refine(0, &world_proxies, ray, query::Gate::Active) {
                query::Refinement::Contact(c) => (c.cache_index, c.distance),
                other => panic!("{enemy} ray miss: {other:?}"),
            }
        };
        for &(who, center, lvl_idx, lvl_d, eye_idx, eye_d, d3_o, d3_dir, d3_idx, d3_d) in cases.iter().filter(|c| c.0 == enemy) {
            let sym_leg = |got: usize, want: usize| {
                got == want || (center[0] == 0. && (got == want + 1 || want == got + 1))
            };
            let (i1, dist1) = cast([center[0], center[1], 0.], [0., 0., 1.]);
            assert!(sym_leg(i1, lvl_idx), "{who} lvl got {i1} want {lvl_idx}");
            assert!((dist1 - lvl_d).abs() < 2e-3, "{who} lvl d={dist1} want={lvl_d}");
            let (i2, dist2) = cast([0., 1.6, 0.], [center[0], center[1] - 1.6, center[2]]);
            assert!(sym_leg(i2, eye_idx), "{who} eye got {i2} want {eye_idx}");
            assert!((dist2 - eye_d).abs() < 2e-3, "{who} eye d={dist2} want={eye_d}");
            let (i3, dist3) = cast(d3_o, d3_dir);
            assert!(sym_leg(i3, d3_idx), "{who} dir3 got {i3} want {d3_idx}");
            assert!((dist3 - d3_d).abs() < 2e-3, "{who} dir3 d={dist3} want={d3_d}");
        }
    }
}

#[test]
fn warframe_hand_overrides_companion_seats_and_archgun_kitgun_mounts_resolve() {
    let muzzle_of = |warframe: &str, weapon: &str| {
        let mut v = request(weapon, 1, false);
        v["wielder"] = json!({"frame": warframe});
        v["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 5.}});
        let p = params(&v);
        let rec = record(&p);
        rec.spatial_flights()[0].flight.muzzle
    };
    let excal_left = muzzle_of("excalibur", "akarius_prime");
    let chroma_left = muzzle_of("chroma_prime", "akarius_prime");
    // Akarius Prime round 0 is right hand (same), round 1 is left hand (shifted on Chroma Prime).
    let mut v_chroma = request("akarius_prime", 1, false);
    v_chroma["wielder"] = json!({"frame": "chroma_prime"});
    v_chroma["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 5.}});
    let chroma_flights = record(&params(&v_chroma)).spatial_flights().to_vec();
    let mut v_excal = request("akarius_prime", 1, false);
    v_excal["wielder"] = json!({"frame": "excalibur"});
    v_excal["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 5.}});
    let excal_flights = record(&params(&v_excal)).spatial_flights().to_vec();
    assert_eq!(chroma_left.0, excal_left.0);
    assert!((chroma_flights[1].flight.muzzle.minus(excal_flights[1].flight.muzzle).length() - 0.1599).abs() < 0.002);

    let excal_laetum = muzzle_of("excalibur", "laetum");
    let narin_laetum = muzzle_of("narin", "laetum");
    assert!((narin_laetum.minus(excal_laetum).length() - 0.00786).abs() < 0.001);

    // Archgun atmospheric heavy mount and modular Kitgun barrel mount.
    for weapon in ["mausolon", "cortege", "dual_decurion", "gaze_secondary", "vermisplicer_primary"] {
        let mut v = request(weapon, 1, false);
        v["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 5.}});
        let log = crate::log::log_json(&v);
        assert_eq!(log["ok"], true, "{weapon}: {log}");
        assert_eq!(log["scene_3d"]["emitter"], "attachment", "{weapon}");
    }

    // Autonomous companion seat acting alongside the player in 3D.
    let mut with_companion = request("laetum", 1, false);
    with_companion["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 5.}});
    with_companion["also_acting"] = json!([{"weapon": "verglas_prime", "mods": ["serration"]}]);
    let sim = crate::simulate::simulate_json(&with_companion);
    assert_eq!(sim["ok"], true, "{sim}");
    assert_eq!(sim["combatants"].as_array().unwrap().len(), 2);

    // Laetum Incarnon ignores Seeker (`AllowPuncture = 0`), while base form accepts it.
    let mut inc = request("laetum", 1, false);
    inc["mods"] = json!(["seeker"]);
    assert!(params(&inc).punch_through_m > 0.0);
    inc["mode"] = json!("transformed");
    assert_eq!(params(&inc).punch_through_m, 0.0);
}

#[test]
fn negative_accuracy_mods_apply_flat_weapon_overrides_and_fork_3d_beams() {
    let resolved_min = |weapon: &str, mods: &[&str], aiming: bool| {
        let v = json!({
            "weapon": weapon,
            "mode": "base",
            "mods": mods,
            "aiming": aiming,
        });
        let entrant = crate::simulate::Entrant::new(&v, false).unwrap();
        let refs = entrant.seat(mods).unwrap();
        let (panel, _) = entrant.params(&refs).unwrap();
        panel.spread.map_or(0.0, |s| s.min_deg)
    };

    assert!((resolved_min("ignis_wraith", &["heavy_caliber"], true) - 2.97).abs() < 1e-4);
    assert!((resolved_min("flux_rifle", &["heavy_caliber"], true) - 5.94).abs() < 1e-4);
    assert!((resolved_min("coda_synapse", &["heavy_caliber"], true) - 6.93).abs() < 1e-4);
    assert!((resolved_min("ferrox", &["heavy_caliber"], true) - 13.97).abs() < 1e-4);
    let torid_base = resolved_min("torid", &[], true);
    assert!((resolved_min("torid", &["heavy_caliber"], true) - torid_base - 35.97).abs() < 1e-4);
    assert!((resolved_min("kuva_ogris", &["heavy_caliber"], true) - 57.97).abs() < 2.0);
    assert!((resolved_min("ocucor", &["magnum_force"], true) - 22.0).abs() < 1e-4);
    assert!((resolved_min("atomos", &["magnum_force"], true) - 15.7).abs() < 1e-4);
    assert!(resolved_min("boar_prime", &["vicious_spread"], false) > 0.0);
    assert!((resolved_min("phantasma_prime", &["vicious_spread"], true) - 30.0).abs() < 2.0);
    assert!((resolved_min("dread", &["split_flights"], true) - resolved_min("dread", &[], true)).abs() < 1e-4);
    assert!((resolved_min("cernos_prime", &["split_flights"], true) - resolved_min("cernos_prime", &[], true)).abs() < 1e-4);

    // Boar Incarnon [0, 0] remains strictly 0.0 deg under Vicious Spread.
    let mut boar_inc = request("boar_prime", 1, false);
    boar_inc["mode"] = json!("transformed");
    boar_inc["mods"] = json!(["vicious_spread"]);
    assert_eq!(params(&boar_inc).spread.map_or(0.0, |s| s.min_deg), 0.0);

    // Forked piercing beam: Coda Synapse + Heavy Caliber + Split Chamber emits multiple distinct rays per tick.
    let mut syn = request("coda_synapse", 1, false);
    syn["mods"] = json!(["heavy_caliber", "split_chamber"]);
    syn["target_at"] = json!([0., 12.]);
    syn["formation"] = json!([
        {"id": "left", "at": [-0.8, 12.]},
        {"id": "right", "at": [0.8, 12.]},
    ]);
    syn["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
    let syn_rec = record(&params(&syn));
    let first_tick = syn_rec.spatial_flights()[0].time;
    let tick_rays: Vec<_> = syn_rec.spatial_flights().iter().take_while(|f| (f.time - first_tick).abs() < 1e-9).collect();
    assert!(tick_rays.len() >= 2, "multishot + Heavy Caliber must fork into >= 2 rays");
    assert_ne!(tick_rays[0].flight.direction, tick_rays[1].flight.direction);

    // Torid Incarnon + Heavy Caliber + Split Chamber in a 7-enemy cluster:
    // diverging rays hitting separated targets/spheres spawn independent 5-hop chain trees.
    let mut torid = request("torid", 1, false);
    torid["mode"] = json!("transformed");
    torid["mods"] = json!(["heavy_caliber", "split_chamber", "vigilante_armaments"]);
    torid["duration"] = json!(2.0);
    torid["target_at"] = json!([0., 14.]);
    torid["formation"] = json!([
        {"id": "e1", "at": [-2.2, 14.]},
        {"id": "e2", "at": [2.2, 14.]},
        {"id": "e3", "at": [-4.0, 14.]},
        {"id": "e4", "at": [4.0, 14.]},
        {"id": "e5", "at": [-1.2, 16.5]},
        {"id": "e6", "at": [1.2, 16.5]},
    ]);
    torid["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
    let modded = params(&torid);
    let envelope = modded.spread.unwrap();
    torid["mods"] = json!(["split_chamber", "vigilante_armaments"]);
    let bare = params(&torid).spread.unwrap();
    assert!((envelope.min_deg - bare.min_deg - 35.97).abs() < 1e-4);
    assert!((envelope.max_deg - bare.max_deg - 35.97).abs() < 1e-4);
    let torid_rec = record(&modded);
    // Verify at least one tick spawns > 5 chain contacts (multiple independent 5-hop chain trees on the same tick!).
    let max_chains_in_tick = torid_rec
        .spatial_flights()
        .iter()
        .map(|f| {
            f.flight
                .beam_contacts
                .iter()
                .filter(|c| c.kind == wfsim_engine::scene::BeamContactKind::Chain)
                .count()
        })
        .max()
        .unwrap_or(0);
    assert!(
        max_chains_in_tick > 5,
        "diverging Torid Incarnon rays in a cluster must spawn multiple 5-hop chain trees on one tick (got max {max_chains_in_tick})"
    );
}

#[test]
fn beam_spread_regimes_and_nonbeam_multishot_subregimes_resolve_in_3d() {
    let off_axis_deg = |flight: &wfsim_engine::scene::Flight| {
        let forward = flight.aim_target.minus(flight.muzzle).normalized().unwrap();
        let dir = flight.direction.normalized().unwrap();
        forward.dot(dir).clamp(-1.0, 1.0).acos_portable().to_degrees()
    };

    // 1. Regime B (Smoothed): Glaxion + Heavy Caliber + Split Chamber starts at 0 deg on tick 0,
    //    then diverges smoothly on subsequent ticks.
    let mut glax = request("glaxion", 1, false);
    glax["mods"] = json!(["heavy_caliber", "split_chamber"]);
    glax["duration"] = json!(0.5);
    glax["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 10.}});
    let glax_rec = record(&params(&glax));
    let glax_flights = glax_rec.spatial_flights();
    let t0 = glax_flights[0].time;
    let tick0: Vec<_> = glax_flights.iter().take_while(|f| (f.time - t0).abs() < 1e-9).collect();
    let tick1: Vec<_> = glax_flights
        .iter()
        .skip(tick0.len())
        .take_while(|f| (f.time - glax_flights[tick0.len()].time).abs() < 1e-9)
        .collect();
    assert!(tick0.len() >= 2 && tick1.len() >= 2);
    assert!(tick0.iter().all(|f| off_axis_deg(&f.flight) < 1e-4));
    assert!(tick1.iter().any(|f| off_axis_deg(&f.flight) > 0.01));
    assert_ne!(tick1[0].flight.direction, tick1[1].flight.direction);

    // 2. Regime C (ChildQuat): Phantasma Prime splays 6 child beams at ~1.80 deg even unmodded,
    //    and Vicious Spread (+30 deg) fans sub-beams onto corridor flanks.
    let mut phan = request("phantasma_prime", 1, false);
    phan["duration"] = json!(0.2);
    phan["target_at"] = json!([0., 12.]);
    phan["formation"] = json!([
        {"id": "flank_l", "at": [-1.8, 12.]},
        {"id": "flank_r", "at": [1.8, 12.]},
    ]);
    phan["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "supplied"}});
    let phan_unmod = record(&params(&phan));
    let p_t0 = phan_unmod.spatial_flights()[0].time;
    let p_rays0: Vec<_> = phan_unmod.spatial_flights().iter().take_while(|f| (f.time - p_t0).abs() < 1e-9).collect();
    assert_eq!(p_rays0.len(), 6);
    assert!(p_rays0.iter().all(|f| (off_axis_deg(&f.flight) - 1.8027).abs() < 0.02));
    phan["mods"] = json!(["vicious_spread", "hells_chamber"]);
    phan["duration"] = json!(1.0);
    let phan_wide = record(&params(&phan));
    assert!(phan_wide.spatial_flights().iter().any(|f| f.flight.impacts.iter().any(|h| h.body > 0)));

    // 3. Regime D (Fan): Phage converges from ~31.85 deg off-axis on tick 0 down below 1 deg after 0.6s.
    let mut phage = request("phage", 1, false);
    phage["duration"] = json!(0.8);
    phage["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 10.}});
    let phage_rec = record(&params(&phage));
    let phage_first = off_axis_deg(&phage_rec.spatial_flights()[0].flight);
    let phage_last_t = phage_rec.spatial_flights().last().unwrap().time;
    let phage_last = phage_rec
        .spatial_flights()
        .iter()
        .find(|f| (f.time - phage_last_t).abs() < 1e-9 && f.round == 0)
        .map(|f| off_axis_deg(&f.flight))
        .unwrap();
    assert!((phage_first - 31.853).abs() < 0.1, "phage tick 0 off-axis: {phage_first}");
    assert!(phage_last < 1.0, "phage converged off-axis: {phage_last}");
    phage["aiming"] = json!(false);
    let hip = record(&params(&phage));
    assert!(hip.spatial_flights().iter().filter(|f| f.round == 0)
        .all(|f| (off_axis_deg(&f.flight) - phage_first).abs() < 0.1));

    // 4. Non-beam MultishotAmmoSpread (Kuva Bramma) & First-Iteration Pinpoint (Nataruk Perfect).
    let mut bramma = request("kuva_bramma", 1, false);
    bramma["mode"] = json!("charged");
    bramma["mods"] = json!(["split_chamber"]);
    bramma["aiming"] = json!(true);
    bramma["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 10.}});
    let bramma_rec = record(&params(&bramma));
    let b_shot = bramma_rec.spatial_flights()[0].shot;
    let b_arrows: Vec<_> = bramma_rec.spatial_flights().iter().take_while(|f| f.shot == b_shot).collect();
    assert!(b_arrows.len() >= 2);
    assert!(off_axis_deg(&b_arrows[0].flight) < 1e-4, "arrow 0 unmodded is pinpoint");
    assert!(off_axis_deg(&b_arrows[1].flight) > 0.05, "extra arrow uses MultishotMinSpread=20 deg");

    let mut nataruk = request("nataruk_perfect", 1, false);
    nataruk["mode"] = json!("charged");
    nataruk["mods"] = json!(["split_chamber", "heavy_caliber"]);
    nataruk["aiming"] = json!(true);
    nataruk["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 10.}});
    let nat_rec = record(&params(&nataruk));
    let n_shot = nat_rec.spatial_flights()[0].shot;
    let n_arrows: Vec<_> = nat_rec.spatial_flights().iter().take_while(|f| f.shot == n_shot).collect();
    assert!(n_arrows.len() >= 2);
    assert!(off_axis_deg(&n_arrows[0].flight) < 1e-4, "IgnoreSpreadOnFirstFireIteration keeps arrow 0 pinpoint");
    assert!(off_axis_deg(&n_arrows[1].flight) > 0.01, "extra arrow scatters");

    // 5. MultishotUseConeAngle (Morgha Alt-Fire + Dual Rounds): round 0 straight, extra rounds yaw-fanned.
    let mut morgha = request("morgha", 1, false);
    morgha["scene_3d"] = json!({"preset": "source_default", "placement": {"kind": "center_distance", "distance": 10.}});
    let morgha_arena = crate::fight::parse_fight(&morgha).unwrap().arena;
    let morgha_base = wfsim_engine::model::WeaponBase::from_data("morgha_alt", false, &[]);
    let morgha_panel = wfsim_engine::build::loadout::resolve(
        &morgha_base,
        &[],
        wfsim_engine::model::StackPolicy::Emergent,
    );
    let mut morgha_p = wfsim_engine::fight::FightParams::from_panel(
        &morgha_panel,
        &morgha_arena,
        &wfsim_engine::data::arcanes::ArcaneFx::none(),
    );
    morgha_p.multishot = 3.0;
    let m_rec = record(&morgha_p);
    let m_shot = m_rec.spatial_flights()[0].shot;
    let m_rounds: Vec<_> = m_rec.spatial_flights().iter().take_while(|f| f.shot == m_shot).collect();
    assert_eq!(m_rounds.len(), 3);
    assert!(off_axis_deg(&m_rounds[0].flight) < 1e-4);
    assert!((off_axis_deg(&m_rounds[1].flight) - 12.5).abs() < 0.05);
    assert!((off_axis_deg(&m_rounds[2].flight) - 12.5).abs() < 0.05);

    // 6. Split Flights excludes duelistbow (Nunchasa).
    let nunchasa_sf = json!({"weapon": "nunchasa", "mods": ["split_flights"]});
    assert!(crate::simulate::ready(&nunchasa_sf, false).is_err());

    // 7. Split multishot preserves Origin::Own on pellet 0 and Origin::Multishot on extra pellets.
    let mut laetum_ms = request("laetum", 1, false);
    laetum_ms["enemy"] = json!("crewman");
    laetum_ms["level"] = json!(1);
    laetum_ms["eximus"] = json!(false);
    laetum_ms["mods"] = json!(["hornet_strike", "barrel_diffusion"]);
    laetum_ms["scene_3d"] = json!({"preset": "source_standard"});
    let laetum_rec = record(&params(&laetum_ms));
    let origins: Vec<_> = laetum_rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) => Some(d.origin),
            _ => None,
        })
        .collect();
    assert!(origins.contains(&wfsim_engine::record::Origin::Own));
    assert!(origins.contains(&wfsim_engine::record::Origin::Multishot));
}

#[test]
fn melee_3d_sweeps_resolve_headshots_whips_range_follow_through_and_locomotion() {
    // 1. Nikana Prime + Blind Justice (block combo) naturally intersects a human-scale posed 3D head proxy
    //    at contact, earning 3D melee headshots without any probabilistic headshot_pct setting.
    let nikana = json!({
        "weapon": "nikana_prime",
        "mode": "block",
        "mods": ["blind_justice", "true_steel"],
        "enemy": "crewman",
        "level": 225,
        "duration": 4.0,
        "runs": 1,
        "headshot_pct": 0,
        "arcane": "none",
        "seed": 7,
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "contact"}},
    });
    let nikana_p = params(&nikana);
    let nikana_rec = record(&nikana_p);
    assert!(
        nikana_rec
            .events()
            .iter()
            .any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial && d.head)),
        "3D Blind Justice sweep must register genuine head-proxy hits at contact"
    );

    // 2. IgnoreHeadshotBonus exemptions (Sun & Moon, Stropha, Sampotes, Nepheri, Tenet Agendus, Corufell Prime)
    //    suppress 3D melee headshot multipliers even when rays strike the head capsule.
    for wid in ["sun_and_moon", "stropha", "sampotes", "nepheri", "tenet_agendus"] {
        let base = wfsim_engine::model::WeaponBase::from_data(wid, false, &[]);
        assert!(
            base.melee_sweep.is_some_and(|s| s.ignore_headshot_bonus),
            "{wid} must carry ignore_headshot_bonus"
        );
    }
    let sun_moon = json!({
        "weapon": "sun_and_moon",
        "mode": "base",
        "mods": ["mountains_edge"],
        "enemy": "thrax_centurion",
        "level": 225,
        "duration": 4.0,
        "runs": 1,
        "headshot_pct": 100,
        "arcane": "none",
        "seed": 7,
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "contact"}},
    });
    let sm_rec = record(&params(&sun_moon));
    assert!(sm_rec.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial)));
    assert!(
        !sm_rec.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if d.head)),
        "ignore_headshot_bonus melees must never pay headshot multipliers"
    );

    // 3. Deforming 18-bone whip (Secura Lecta + Coiling Viper) reaches a 6.0 m target in 3D,
    //    whereas a stationary unmodded dagger at 6.0 m misses until Primed Reach / forward lunge closes in.
    let whip = json!({
        "weapon": "secura_lecta",
        "mode": "base",
        "mods": ["coiling_viper"],
        "enemy": "corrupted_heavy_gunner",
        "level": 100,
        "duration": 3.0,
        "runs": 1,
        "arcane": "none",
        "seed": 7,
        "target_at": [0.0, 6.0],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let whip_rec = record(&params(&whip));
    assert!(
        whip_rec.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial)),
        "18-bone whip crack must reach 6.0 m in 3D"
    );

    // 4. Two-segment +Range scaling: Primed Reach (+3.0 m) extends 3D blade sweep to hit a 6.0 m target
    //    on the opening strike where unmodded blade reach falls short.
    let skana_far = |mods: Value| {
        json!({
            "weapon": "prisma_skana",
            "mode": "base",
            "mods": mods,
            "enemy": "corrupted_heavy_gunner",
            "level": 100,
            "duration": 0.6,
            "runs": 1,
            "arcane": "none",
            "seed": 7,
            "target_at": [0.0, 6.0],
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
        })
    };
    let unmod_hits = record(&params(&skana_far(json!(["crimson_dervish"]))))
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial))
        .count();
    let reach_hits = record(&params(&skana_far(json!(["crimson_dervish", "primed_reach"]))))
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial))
        .count();
    assert_eq!(unmod_hits, 0, "unmodded Crimson Dervish opener must miss at 6.0 m");
    assert!(reach_hits > 0, "Primed Reach (+3.0 m) must extend Seg2 capsule to hit at 6.0 m");

    // 5. Full-Motion + CCT Stop locomotion: forward combo lunges across a 5.0 m gap to land hits
    //    while clamping cleanly at the enemy's horizontal CCT contact surface.
    let forward_lunge = json!({
        "weapon": "prisma_skana",
        "mode": "forward",
        "mods": ["crimson_dervish"],
        "enemy": "thrax_centurion",
        "level": 100,
        "duration": 3.0,
        "runs": 1,
        "arcane": "none",
        "seed": 7,
        "target_at": [0.0, 5.0],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let lunge_rec = record(&params(&forward_lunge));
    assert!(
        lunge_rec.events().iter().any(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial)),
        "forward combo root motion must close a 5.0 m gap in 3D"
    );

    // 6. Multi-target 3D FollowThrough decays exponentially across a crowd while slide spins keep 1.0.
    let crowd = |mode: &str, stance_mods: Value| {
        json!({
            "weapon": "magistar",
            "mode": mode,
            "mods": stance_mods,
            "enemy": "corrupted_heavy_gunner",
            "level": 225,
            "duration": 2.0,
            "runs": 1,
            "arcane": "none",
            "seed": 7,
            "target_at": [0.0, 1.0],
            "formation": [
                {"id": "left", "at": [-0.9, 1.1]},
                {"id": "right", "at": [0.9, 1.1]},
            ],
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
        })
    };
    let swing_rec = record(&params(&crowd("base", json!(["crushing_ruin", "primed_reach"]))));
    assert!(
        swing_rec
            .events()
            .iter()
            .any(|e| matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::FollowThrough)),
        "3D multi-target melee sweep must emit FollowThrough hits on secondary actors"
    );

    // 7. Dark Split-Sword carries both Heavy Blade and Dual Swords 3D sweep profiles.
    let dss_base = wfsim_engine::model::WeaponBase::from_data("dark_split_sword", false, &[]);
    assert!(!std::ptr::eq(
        dss_base.melee_sweep.unwrap(),
        dss_base.melee_sweep_dual.unwrap()
    ));

    // 8. Every melee entry in the catalog binds a 3D sweep profile and companion claws stay separate.
    let mut melee_bound = 0usize;
    for spec in wfsim_engine::data::weapons::all() {
        let assembly = crate::weapon_options::assembly_of(&json!({}), &spec.id);
        let base = wfsim_engine::data::weapons::base_panel_assembled(
            &spec.id,
            false,
            assembly.as_ref(),
        );
        if spec.rules_slot() == "melee" {
            assert!(base.melee_sweep.is_some(), "{} missing 3D melee sweep profile", spec.id);
            melee_bound += 1;
        } else {
            assert!(base.melee_sweep.is_none(), "non-melee {} must not bind Tenno melee sweep", spec.id);
        }
    }
    assert!(melee_bound >= 1705, "expected >= 1705 bound Tenno/Exalted melee forms, got {melee_bound}");
}

#[test]
fn unified_3d_closure_covers_all_weapons_thrown_glaives_ranged_melee_companions_and_dynamic_targets() {
    // 1. Zero reference_weapons fallbacks across the entire firearm catalog + Deconstructor carriers.
    let choices = crate::scene_profiles::source_default_choices();
    let refs = choices["reference_weapons"].as_array().expect("reference_weapons array");
    assert!(
        refs.is_empty(),
        "expected 0 reference-mount fallback firearms, got {}: {:?}",
        refs.len(),
        refs
    );
    for carrier_w in ["verglas_prime", "deconstructor", "deconstructor_prime"] {
        let mut req = request(carrier_w, 1, false);
        req["scene_3d"] = json!({"preset": "source_standard"});
        let p = params(&req);
        assert!(p.scene_3d_error().is_none(), "{carrier_w} must resolve in 3D");
    }

    // 2. SourceStandard Aim-IK + Regime 1 CameraBasis achieves contact headshots (no SGEO-01 hip-drop miss).
    let mut contact_gun = json!({
        "weapon": "soma_prime",
        "mods": [],
        "enemy": "corrupted_heavy_gunner",
        "level": 225,
        "duration": 1.0,
        "runs": 1,
        "headshot_pct": 100.0,
        "arcane": "none",
        "seed": 11,
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "contact"}},
    });
    let contact_res = wfsim_engine::fight::run_once(&params(&contact_gun), &mut wfsim_engine::rules::rng::Rng::new(11));
    assert!(
        contact_res.headshots > 0,
        "Regime 1 CameraBasis + Aim-IK must land headshots at 0.7825m contact, got {}",
        contact_res.headshots
    );

    // WaveProjectile IgnoreHeadShotBonus suppresses headshots in 3D even at 100% head aim.
    contact_gun["weapon"] = json!("steflos");
    contact_gun["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 4.0}});
    let steflos_res = wfsim_engine::fight::run_once(&params(&contact_gun), &mut wfsim_engine::rules::rng::Rng::new(11));
    assert!(steflos_res.hits > 0 && steflos_res.headshots == 0, "Steflos WaveProjectile must ignore headshot bonus in 3D");

    // 3. Thrown Glaive 3D: heavy recall detonation + Volatile Rebound 3D bounce-seek across a crowd.
    let glaive_det = json!({
        "weapon": "glaive_prime",
        "mode": "charged_throw_detonate",
        "mods": ["killing_blow", "amalgam_organ_shatter"],
        "enemy": "corrupted_heavy_gunner",
        "level": 100,
        "duration": 3.0,
        "runs": 1,
        "arcane": "none",
        "seed": 7,
        "target_at": [0.0, 5.0],
        "formation": [{"id": "b1", "at": [1.5, 5.5]}, {"id": "b2", "at": [-1.5, 5.5]}],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let gp = params(&glaive_det);
    assert!(gp.scene_3d_error().is_none());
    let grec = record(&gp);
    assert!(
        grec.spatial_flights().iter().any(|f| f.flight.entity == Some("glaive_3d")),
        "thrown glaive must emit glaive_3d spatial trace"
    );
    let gres = wfsim_engine::fight::run_once(&gp, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(gres.sources.radial > 0.0, "3D heavy-recall glaive detonation must deal radial damage");

    let xoris_bounce = json!({
        "weapon": "xoris",
        "mode": "throw",
        "mods": ["volatile_rebound"],
        "enemy": "corrupted_heavy_gunner",
        "level": 50,
        "duration": 3.0,
        "runs": 1,
        "arcane": "none",
        "seed": 5,
        "target_at": [0.0, 4.0],
        "formation": [{"id": "b1", "at": [1.8, 5.2]}, {"id": "b2", "at": [-1.4, 6.0]}],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let xres = wfsim_engine::fight::run_once(&params(&xoris_bounce), &mut wfsim_engine::rules::rng::Rng::new(5));
    assert!(
        xres.taken.by_body().0.iter().take(3).filter(|&&v| v > 0.0).count() >= 2,
        "3D Volatile Rebound glaive must bounce across multiple 3D enemies"
    );

    // 4. Ranged Melee 3D: Redeemer Prime heavy shotgun pellets + Stropha shockwave.
    let redeemer_req = json!({
        "weapon": "redeemer_prime",
        "mode": "heavy",
        "mods": ["bullet_dance", "killing_blow"],
        "enemy": "corrupted_heavy_gunner",
        "level": 100,
        "duration": 3.0,
        "runs": 1,
        "headshot_pct": 100.0,
        "arcane": "none",
        "seed": 9,
        "target_at": [0.0, 4.0],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let rrec = record(&params(&redeemer_req));
    assert!(
        rrec.spatial_flights().iter().filter(|f| f.flight.entity == Some("ranged_melee_3d")).count() >= 10,
        "Redeemer Prime heavy shot must trace individual 3D ranged_melee_3d pellets"
    );

    // 5. Zero feature refusals: Sobek + Acid Shells, Guided Penetration + Speed, and Mixed-Faction Bane.
    let sobek_req = json!({
        "weapon": "sobek",
        "mods": ["acid_shells", "primed_point_blank", "hells_chamber"],
        "enemy": "crewman",
        "level": 10,
        "duration": 2.0,
        "runs": 1,
        "arcane": "none",
        "seed": 3,
        "target_at": [0.0, 3.0],
        "formation": [{"id": "near", "enemy": "crewman", "at": [1.5, 3.2]}],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let sobek_p = params(&sobek_req);
    assert!(sobek_p.scene_3d_error().is_none(), "Sobek + Acid Shells must run in 3D");
    let sobek_res = wfsim_engine::fight::run_once(&sobek_p, &mut wfsim_engine::rules::rng::Rng::new(3));
    assert!(sobek_res.taken.by_body().0[1] > 0.0, "3D Acid Shells corpse blast must damage 3D neighbour");

    let akarius_req = json!({
        "weapon": "akarius_prime",
        "mods": ["seeker", "lethal_momentum"],
        "enemy": "corrupted_heavy_gunner",
        "level": 100,
        "duration": 2.0,
        "runs": 1,
        "arcane": "none",
        "seed": 4,
        "target_at": [0.0, 6.0],
        "formation": [{"id": "behind", "at": [0.0, 8.5]}],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let ak_p = params(&akarius_req);
    assert!(ak_p.scene_3d_error().is_none(), "guided penetration and speed mods must run in 3D");
    let ak_rec = record(&ak_p);
    assert!(!ak_rec.spatial_flights().is_empty());

    // Mixed-faction 3D crowd with Bane of Orokin: Corrupted neighbour takes Bane multiplier while Techrot does not.
    let mixed_base = |with_bane: bool| {
        json!({
            "weapon": "torid",
            "mode": "transformed",
            "mods": if with_bane { json!(["bane_of_orokin"]) } else { json!([]) },
            "enemy": "techrot_babau",
            "level": 225,
            "duration": 0.5,
            "runs": 1,
            "arcane": "none",
            "seed": 17,
            "target_at": [0.0, 5.0],
            "formation": [{"id": "orokin_buddy", "enemy": "corrupted_heavy_gunner", "at": [1.5, 5.2]}],
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
        })
    };
    let res_plain = wfsim_engine::fight::run_once(&params(&mixed_base(false)), &mut wfsim_engine::rules::rng::Rng::new(17));
    let res_bane = wfsim_engine::fight::run_once(&params(&mixed_base(true)), &mut wfsim_engine::rules::rng::Rng::new(17));
    assert!(
        (res_bane.taken.by_body().0[0] - res_plain.taken.by_body().0[0]).abs() < 1e-6,
        "Techrot primary target must not receive Bane of Orokin: plain={:?} bane={:?}",
        &res_plain.taken.by_body().0[..2],
        &res_bane.taken.by_body().0[..2]
    );
    assert!(
        res_bane.taken.by_body().0[1] > res_plain.taken.by_body().0[1] * 1.25,
        "Corrupted secondary target must receive Bane of Orokin in mixed-faction 3D scene"
    );

    // 6. Companion Beast Claws 3D + 13.5m 3D hip pickup + Overguard/CC dynamic enemy rules.
    let claw_req = json!({
        "weapon": "adarza_claws",
        "mods": ["swipe", "assassin_posture"],
        "enemy": "corrupted_heavy_gunner",
        "level": 80,
        "duration": 2.5,
        "runs": 1,
        "arcane": "none",
        "seed": 6,
        "target_at": [0.0, 3.0],
        "formation": [{"id": "adj", "at": [0.8, 3.1]}],
        "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
    });
    let claw_p = params(&claw_req);
    assert!(claw_p.scene_3d_error().is_none());
    let claw_rec = record(&claw_p);
    assert!(
        claw_rec.spatial_flights().iter().any(|f| f.flight.entity == Some("beast_melee_3d")),
        "Beast Claws must emit beast_melee_3d 3D sweep trace"
    );

    // 3D hip pickup reach (`13.5m` Vacuum/Fetch).
    let mut pickup_p = params(&sobek_req);
    pickup_p.pickup_range_m = 13.5;
    assert!(pickup_p.drop_is_in_reach(wfsim_engine::rules::space::Vec2::new(0.0, 3.0)));
    assert!(!pickup_p.drop_is_in_reach(wfsim_engine::rules::space::Vec2::new(0.0, 20.0)));

    // Dynamic CC gate: Demolisher is CC-immune at Overguard == 0, while Heavy Gunner takes Knockdown at Overguard == 0 and blocks it under Overguard > 0.
    let slam_cc = |enemy: &str, eximus: bool| {
        json!({
            "weapon": "fragor_prime",
            "mode": "base",
            "mods": ["crushing_ruin", "primed_fury", "lasting_sting"],
            "enemy": enemy,
            "eximus": eximus,
            "level": 225,
            "duration": 4.5,
            "runs": 1,
            "arcane": "none",
            "seed": 12,
            "target_at": [0.0, 1.2],
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}},
        })
    };
    let has_kd = |req: &serde_json::Value| {
        let out = crate::log::log_json(req);
        let Some(kd_idx) = out["debuffs"].as_array().and_then(|arr| arr.iter().position(|v| v == "knockdown")) else {
            return false;
        };
        out["events"].as_array().is_some_and(|evs| {
            evs.iter().any(|ev| {
                ev["debuffs"]
                    .as_array()
                    .and_then(|dbs| dbs.get(kd_idx))
                    .and_then(|pair| pair[0].as_u64())
                    .unwrap_or(0)
                    > 0
            })
        })
    };
    assert!(has_kd(&slam_cc("corrupted_heavy_gunner", false)), "Heavy Gunner without Overguard must take Knockdown in 3D");
    assert!(!has_kd(&slam_cc("demolisher_devourer", false)), "CC-immune Demolisher must block Knockdown in 3D");
    assert!(!has_kd(&slam_cc("corrupted_heavy_gunner", true)), "Active Overguard on Eximus must block Knockdown in 3D");
}

#[test]
fn wave_projectile_resize_sweeps_flanking_targets_in_3d() {
    let mut plasmor = request("arca_plasmor", 1, false);
    plasmor["target_at"] = json!([0., 18.]);
    plasmor["formation"] = json!([
        {"id": "flank_left", "at": [-1.2, 18.]},
        {"id": "flank_right", "at": [1.2, 18.]},
        {"id": "far_side", "at": [6.0, 18.]}
    ]);
    plasmor["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
    let mut p = params(&plasmor);
    p.spread = None;
    let rec = record(&p);
    let hit_bodies: std::collections::BTreeSet<usize> = rec
        .spatial_flights()
        .first()
        .expect("first wave flight")
        .flight
        .impacts
        .iter()
        .map(|h| h.body)
        .collect();
    assert!(
        hit_bodies.contains(&0) && hit_bodies.contains(&1) && hit_bodies.contains(&2),
        "growing horizontal wave capsule at 18 m must sweep both +/-1.2 m flankers: {hit_bodies:?}"
    );
    assert!(!hit_bodies.contains(&3), "6 m bystander stays outside wave span");
}

#[test]
fn radial_electricity_and_gas_resolve_neighbour_part_by_3d_nearest_proxy() {
    // Host A at (0, 18) is unoccluded in front of the player at (0, 0).
    // Neighbours at 2.0 m from A:
    // - behind_b at (0, 20) faces A directly, so its HEAD proxy is closest to A's HEAD.
    // - side_b at (2, 18) and front_offset_b at (1.2, 16.4) expose arm/backpack proxies.
    let make_req = |headshot_pct: u32| {
        let mut req = request("braton_prime", 1, false);
        req["headshot_pct"] = json!(headshot_pct);
        req["duration"] = json!(1.5);
        req["target_at"] = json!([0.0, 18.0]);
        req["formation"] = json!([
            {"id": "behind_b", "at": [0.0, 20.0]},
            {"id": "side_b", "at": [2.0, 18.0]},
            {"id": "front_offset_b", "at": [1.2, 16.4]},
        ]);
        req["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "supplied"}});
        req
    };

    let base_p = params(&make_req(100));
    let scene = base_p.scene_3d.as_ref().expect("3D scene compiled");
    // Direct 3D geometry check: A's HEAD origin picks HEAD (1) for behind_b and non-HEAD for
    // side/front neighbours, while A's TORSO (0) and ANY_PART (6) pick non-HEAD (0% head rate)
    // for every level-ground neighbour.
    let head_origin = scene.body_part_origin(0, 1);
    let torso_origin = scene.body_part_origin(0, 0);
    let any_origin = scene.body_part_origin(0, 6);
    let from_head: Vec<u8> = (1..=3).map(|j| scene.nearest_part_to(head_origin, j)).collect();
    let from_torso: Vec<u8> = (1..=3).map(|j| scene.nearest_part_to(torso_origin, j)).collect();
    let from_any: Vec<u8> = (1..=3).map(|j| scene.nearest_part_to(any_origin, j)).collect();
    assert_eq!(from_head[0], 1, "behind_b facing A must expose HEAD to A's HEAD: {from_head:?}");
    assert!(
        from_head[1] != 1 && from_head[2] != 1,
        "side and front-offset neighbours must expose non-HEAD parts: {from_head:?}"
    );
    assert!(
        from_torso.iter().all(|&part| part != 1),
        "A's TORSO origin must yield 0% neighbour HEAD on level ground: {from_torso:?}"
    );
    assert!(
        from_any.iter().all(|&part| part != 1),
        "Magnetic-break ANY_PART origin must yield 0% neighbour HEAD on level ground: {from_any:?}"
    );

    // End-to-end 3D fight check for BOTH Electricity and Gas:
    // - Only host A (body 0) is hit directly by the shot.
    // - HEAD origin -> deterministic head landing matches `nearest_part_to(head_origin, j) == 1`.
    // - TORSO origin -> 0% neighbour head landings for both Electricity and Gas.
    for dtype in [
        wfsim_engine::rules::damage::DamageType::Electricity,
        wfsim_engine::rules::damage::DamageType::Gas,
    ] {
        for (headshot_pct, expected_parts) in [(100u32, &from_head), (0u32, &from_torso)] {
            let mut p = params(&make_req(headshot_pct));
            p.status_chance = 0.0;
            p.forced_procs = vec![dtype];
            p.spread = None;
            p.fire_rate = 1.0;
            p.magazine_size = 1.0;
            p.reload_seconds = 20.0;
            let rec = record(&p);
            assert!(
                direct(&rec).iter().all(|&(subj, _)| subj == 0),
                "only host A (body 0) should take direct bullet hits: {:?}",
                direct(&rec)
            );
            for (idx, &expected_part) in expected_parts.iter().enumerate() {
                let subj = (idx + 1) as u16;
                let ticks: Vec<bool> = rec
                    .events()
                    .iter()
                    .filter_map(|e| match &e.kind {
                        Kind::Damage(d)
                            if e.subject == Some(subj)
                                && d.origin == wfsim_engine::record::Origin::Status
                                && d.dtype == dtype =>
                        {
                            Some(d.head)
                        }
                        _ => None,
                    })
                    .collect();
                assert!(
                    !ticks.is_empty(),
                    "{dtype:?} hs={headshot_pct} body={subj}: expected radial status ticks"
                );
                let expect_head = expected_part == 1;
                assert!(
                    ticks.iter().all(|&is_head| is_head == expect_head),
                    "{dtype:?} hs={headshot_pct} body={subj}: expected head={expect_head} (part={expected_part}), got {ticks:?}"
                );
            }
        }
    }
}

#[test]
fn exalted_weapons_and_vinquibus_bayonet_simulate_cleanly_in_3d() {
    for weapon in [
        "vinquibus_melee",
        "exalted_blade",
        "desert_wind",
        "iron_staff",
        "shadow_claws",
        "diwata",
        "whipclaw",
        "landslide",
        "blade_storm",
        "shattered_lash",
        "peacemaker",
        "dex_pixia",
        "artemis_bow",
        "balefire_charger",
        "glory_on_high",
        "noctua",
        "neutralizer",
        "lizzie",
    ] {
        let mut req = request(weapon, 1, false);
        req["scene_3d"] = json!({"preset": "source_standard"});
        req["runs"] = json!(1);
        req["duration"] = json!(2);
        let outcome = crate::simulate::simulate_json(&req);
        assert_eq!(outcome["ok"], true, "{weapon} 3D simulation failed: {}", outcome["error"]);
    }

    let mut bay = request("vinquibus_melee", 1, false);
    bay["mode"] = json!("block");
    bay["mods"] = json!(["harrowing_spire"]);
    bay["scene_3d"] = json!({"preset": "source_standard"});
    bay["runs"] = json!(1);
    bay["duration"] = json!(2);
    let out = crate::simulate::simulate_json(&bay);
    assert_eq!(out["ok"], true, "vinquibus_melee block GunbladeGunshot 3D failed: {}", out["error"]);
}

#[test]
fn spatial_bow_pulse_grants_frostbite_before_the_delayed_blast() {
    for weapon in ["lenz", "prisma_lenz"] {
        check(weapon, 0, &[0, 1]);
        check(weapon, 1, &[0, 0, 1, 1]);
    }

    fn check(weapon: &str, multishot: u32, expected: &[u64]) {
        let mut v = json!({
            "weapon":weapon, "enemy":"thrax_centurion", "level":9999, "steel_path":true,
            "arcane":["primary_frostbite"], "headshot_pct":100, "infinite_ammo":true,
            "extra_stats":{"status_chance":-1,"multishot":multishot},
            "formation":[{"at":[2,5]},{"at":[30,5]}], "target_at":[0,5],
            "scene_3d":{"preset":"source_default","placement":{"kind":"center_distance","distance":5}},
            "run":[0,17], "duration":4
        });
        let log = crate::log::log_json(&v);
        assert_eq!(log["ok"], true, "{log}");
        let hits: Vec<_> = log["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "damage").collect();
        let first = hits[0]["t"].as_f64().unwrap();
        let bodies_at = |dt: f64, dtype: &str| {
            let mut bodies: Vec<_> = hits.iter().filter(|e| e["type"] == dtype &&
                (e["t"].as_f64().unwrap() - first - dt).abs() < 0.002)
                .map(|e| e["body"].as_u64().unwrap()).collect();
            bodies.sort();
            bodies
        };
        assert_eq!(bodies_at(0.0, "cold"), expected, "{weapon} impact pulse");
        assert_eq!(bodies_at(1.3, "blast"), expected, "{weapon} delayed blast");
        v["duration"] = json!(first + 0.3);
        v["runs"] = json!(1);
        v["replay"] = json!(true);
        let sim = crate::simulate::simulate_json(&v);
        assert_eq!(sim["replay"]["stacks"][0][0].as_array().unwrap().last().unwrap(), expected.len());
    }
}

#[test]
fn projectile_range_gates_only_the_guaranteed_impact_at_each_3d_contact() {
    use wfsim_engine::rules::damage::DamageType;
    for (weapon, mode, reach) in [
        ("quellor", "alternate", 18.), ("fulmin", "semi_auto", 9.), ("fulmin_prime", "semi_auto", 9.),
        ("catchmoon_primary", "base", 9.), ("catchmoon_secondary", "base", 9.),
        ("arca_plasmor", "base", 14.), ("tenet_arca_plasmor", "base", 29.),
    ] {
        for (distance, expected) in [(reach - 3.0, true), (reach + 5.0, false)] {
            let input = json!({"weapon":weapon, "mode":mode, "enemy":"thrax_centurion", "level":9999,
                "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":distance}},
                "extra_stats":{"status_chance":-1}, "duration":4, "runs":1});
            let mut p = params(&input);
            p.spread = None;
            let r = record(&p);
            let hit = r.events().iter().find_map(|e| match &e.kind {
                Kind::Damage(d) if !d.radial => Some(d), _ => None,
            }).unwrap_or_else(|| panic!("{weapon}: expected direct contact at {distance}"));
            let travel = r.spatial_flights()[0].flight.impacts[0].travel;
            assert_eq!(travel <= reach, expected, "{weapon} contact at {travel}");
            assert_eq!(hit.procs.contains(&DamageType::Impact), expected, "{weapon} at {travel}");
        }
    }
}

#[test]
fn embedded_darts_and_bubbles_keep_their_fuse_at_every_recipient() {
    for weapon in ["zhuge_prime", "zakti", "zakti_prime", "kompressa", "kompressa_prime"] {
        let mut p = params(&json!({"weapon":weapon, "enemy":"thrax_centurion","level":9999,
            "formation":[{"at":[1,5]}],"target_at":[0,5],
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},
            "duration":4,"runs":1}));
        p.spread = None;
        let r = record(&p);
        let mut contacts = std::collections::BTreeMap::new();
        let mut bursts = std::collections::BTreeMap::new();
        for e in r.events() {
            if let Kind::Damage(d) = &e.kind {
                if let (Some(cause),Some(_)) = (e.cause, d.pellet) {
                    let key = cause;
                    if d.radial {
                        bursts.entry((key,e.t.to_bits())).or_insert_with(Vec::new).push(e.subject);
                    } else { contacts.entry(key).or_insert(e.t); }
                }
            }
        }
        let mut delays = Vec::new();
        for ((key, time), hits) in bursts {
            let Some(at) = contacts.get(&key) else { continue };
            let delay = f64::from_bits(time) - at;
            assert!(hits.contains(&Some(0)) && hits.contains(&Some(1)), "{weapon} shared recipient clock: {hits:?}");
            if weapon.starts_with("zakti") { assert!((delay - 1.0).abs() < 1e-8); }
            else if weapon == "zhuge_prime" { assert!((delay - 0.6).abs() < 1e-8); }
            else { assert!((0.6..=0.800001).contains(&delay)); }
            delays.push(delay);
        }
        assert!(!delays.is_empty(), "{weapon} fuse never settled");
        if weapon.starts_with("kompressa") {
            assert!(delays.windows(2).any(|d| (d[0]-d[1]).abs() > 1e-4), "{weapon} distinct timers");
        }
    }
}

#[test]
fn gunco_from_the_projectile_reaches_only_the_direct_radial_recipient() {
    use wfsim_engine::rules::damage::{DamageType,ForcedProcs};
    let mut p = params(&json!({"weapon":"trumna","mode":"base","enemy":"thrax_centurion","level":9999,
        "target_at":[0,5],"formation":[{"at":[1,5]}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},"duration":4}));
    p.spread = None;
    p.forced_procs = vec![DamageType::Cold];
    p.radial.as_mut().unwrap().forced_procs = ForcedProcs::from_names(["cold"]);
    let read = |r: Record, body| r.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.radial && e.subject == Some(body) => Some((e.t, d.raw)),
        _ => None,
    }).collect::<Vec<_>>();
    let control = record(&p);
    let direct_control = read(control, 0);
    let splash_control = read(record(&p), 1);
    p.co_per_type = 1.0;
    let direct = read(record(&p), 0);
    let splash = read(record(&p), 1);
    assert!(direct.len() > 1 && splash.len() > 1);
    assert!(direct.iter().zip(&direct_control).any(|(a,b)| a.0 == b.0 && a.1 > b.1));
    assert_eq!(splash, splash_control);
}

#[test]
fn earned_burst_primary_can_fire_in_a_3d_cycle_without_a_precharged_gauge() {
    let v = json!({"weapon":"higasa", "mode":"cycle","enemy":"thrax_centurion","level":9999, "runs":1,"duration":4,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.}}});
    let result = crate::simulate::simulate_json(&v);
    assert!(result["shots"].as_f64().unwrap() > 0.0 && result["dps"].as_f64().unwrap() > 0.0, "{result}");
}

#[test]
fn free_flying_orbs_can_damage_nearby_bodies_without_a_direct_hit() {
    let v = json!({"weapon":"mutalist_quanta","mode":"alternate","enemy":"thrax_centurion","level":9999,
        "duration":12,"runs":1,"target_at":[0,5],"formation":[{"at":[0,30]}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let p = params(&v);
    let stream = record(&p);
    assert!(stream.events().iter().any(|e| e.subject == Some(0)
        && matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Orb && d.raw > 0.0)));
    assert!(!stream.events().iter().any(|e| e.subject == Some(1) && matches!(&e.kind, Kind::Damage(_))));
}

#[test]
fn embedded_cloud_co_counts_status_on_its_host_and_excludes_neighbour_ticks() {
    use wfsim_engine::{record::Origin, rules::damage::{DamageType, ForcedProcs}};
    for weapon in ["pox","mutalist_cernos","torid"] {
        let mut p = params(&json!({"weapon":weapon,"mode":"base","enemy":"thrax_centurion","level":9999,
            "target_at":[0,5],"formation":[{"at":[1,5]}],
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},"duration":6}));
        p.spread = None;
        p.forced_procs = vec![DamageType::Cold];
        let field = p.lingering.as_mut().expect("field on the primary attack");
        field.forced_procs = ForcedProcs::from_names(["cold"]);
        let amounts = |p: &fight::FightParams| {
            let mut damage = [0.0; 2];
            for e in record(p).events() {
                if let (Some(index), Kind::Damage(hit)) = (e.subject, &e.kind) {
                    if hit.origin == Origin::Field { damage[usize::from(index)] += hit.raw; }
                }
            }
            damage
        };
        let bare = amounts(&p);
        p.co_per_type = 1.0;
        let boosted = amounts(&p);
        assert!(bare[0] > 0.0 && bare[1] > 0.0, "{weapon} {bare:?}");
        assert!(boosted[0] > bare[0], "{weapon} host");
        assert_eq!(boosted[1],bare[1], "{weapon} splash");
    }
}

#[test]
fn both_timed_bows_keep_three_distinct_release_profiles_in_combat() {
    for (weapon, mode, speed, cc) in [
        ("cinta", "base", 80., 0.20),
        ("cinta", "alternate", 120., 0.36),
        ("cinta", "perfect_release", 50., 0.20),
        ("nataruk_perfect", "base", 80., 0.60),
        ("nataruk_perfect", "alternate", 140., 0.20),
        ("nataruk_perfect", "full_draw", 70., 0.50),
    ] {
        let p = params(&json!({"weapon":weapon, "mode":mode,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.}},
            "duration":5,"enemy":"thrax_centurion","level":9999}));
        assert_eq!(p.projectile_speed_mps, Some(speed), "{weapon} {mode}");
        assert!((p.unmodded_crit_chance - cc).abs() < 1e-6);
        assert!(!direct(&record(&p)).is_empty(), "{weapon} {mode}");
    }
}

#[test]
fn direct_kill_cloud_reaches_only_nearby_survivors() {
    let mut p = params(&json!({"weapon":"purgator_1","mode":"base","enemy":"crewman","level":1,
        "target_at":[0,5],"formation":[{"at":[2,5]},{"at":[10,5]}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},
        "duration":4,"runs":1}));
    p.foe.base_shield = 0.;
    p.foe.base_health = 1.;
    p.spread = None;
    p.status_chance = 0.;
    p.fire_rate = 0.08;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    let killed = run(&p);
    assert!(killed.kills > 0);
    assert!(killed.taken.by_body().0[1] > 0.);
    assert_eq!(killed.taken.by_body().0[2], 0.);
    p.foe.base_health = 1e9;
    assert_eq!(run(&p).taken.by_body().0[1], 0.);
}

#[test]
fn reserve_recovery_requires_penetration_but_only_one_target() {
    let mut v = request("braton", 1, true);
    v["mods"] = json!(["metal_auger"]);
    v["evolutions"] = json!(["braton_gunsmoke_pick_up"]);
    let mut p = params(&v);
    p.spread = None;
    let spec = p.bespoke.as_mut().unwrap();
    assert_eq!(spec.reserve_on_pierce, Some((0.2,0.1)));
    spec.reserve_on_pierce = Some((1.,0.1));
    p.reserve_ammo = 7.;
    p.magazine_size = 2.;
    p.infinite_reserve = false;
    p.reload_seconds = 0.2;
    p.duration_seconds = 8.;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(run(&p).shots > 9);
    p.punch_through_m = 0.;
    assert_eq!(run(&p).shots, 9);
}

#[test]
fn a_cube_that_stops_short_uses_the_contact_blast_on_expiry() {
    for weapon in ["quanta", "quanta_vandal", "tenet_quanta"] {
        let mut p = params(&json!({"weapon":weapon,"mode":"alternate",
            "enemy":"thrax_centurion","level":9999,"duration":10.,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":16.5}}}));
        p.spread = None;
        p.fire_rate = 0.05;
        let rec = record(&p);
        let hits: Vec<_> = rec.events().iter().filter_map(|e| match &e.kind {
            Kind::Damage(d) => Some((e.t, d.origin)), _ => None,
        }).collect();
        assert!(hits.iter().any(|(t,o)| (*t - 9.).abs() < 0.01 && *o == wfsim_engine::record::Origin::Orb),
            "{weapon} {hits:?} {:?}", rec.spatial_flights().first().map(|f| (&f.flight.muzzle, &f.flight.impacts)));
        assert!(hits.iter().all(|(t,_)| *t >= 9.));
    }
}

#[test]
fn radial_proc_time_is_added_before_duration_mods_and_does_not_extend_direct_procs() {
    use wfsim_engine::rules::damage::{DamageType, ForcedProcs};
    let mut p = params(&json!({"weapon":"coda_bubonico","mode":"alternate",
        "enemy":"corrupted_heavy_gunner","level":9999, "duration":35.,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.}}}));
    p.spread = None;
    p.burst = None;
    p.fire_rate = 0.01;
    p.status_chance = 0.;
    p.radial.as_mut().unwrap().status_chance = 0.;
    p.forced_procs = vec![DamageType::Slash];
    p.radial.as_mut().unwrap().forced_procs = ForcedProcs::from_names(["toxin"]);
    for (mult, direct_ticks, radial_ticks) in [(1., 6, 15), (2., 12, 30)] {
        p.status_duration_multiplier = mult;
        let r = fight::record(&p, 7, 0., 35., 20000, 0);
        let ticks = |dtype| r.events().iter().filter(|e| matches!(&e.kind, Kind::Damage(d)
            if d.origin == wfsim_engine::record::Origin::Status && d.dtype == dtype)).count();
        assert_eq!(ticks(DamageType::Slash), direct_ticks);
        assert_eq!(ticks(DamageType::Toxin), radial_ticks);
    }
}

#[test]
fn a_partial_magazine_pays_for_one_weaker_grenade() {
    let mut p = params(&json!({"weapon":"tenet_tetra","mode":"alternate","enemy":"crewman","level":9999,
        "duration":8,"scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.}}}));
    p.infinite_reserve = false;
    p.reserve_ammo = p.magazine_size / 2.;
    p.spread = None;
    p.base_crit_chance = 0.;
    p.status_chance = 0.;
    let rad = p.radial.as_mut().unwrap();
    rad.crit_chance = 0.;
    rad.status_chance = 0.;
    let r = record(&p);
    for radial in [false, true] {
        let hits: Vec<_> = r.events().iter().filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.radial == radial && d.pellet.is_some() => Some(d.base), _ => None
        }).collect();
        assert_eq!(hits.len(), 2, "{radial} {hits:?}");
        assert!((hits[1] * 2. - hits[0]).abs() < 1e-5, "{radial} {hits:?}");
    }
}

#[test]
fn a_single_projectile_must_reach_three_bodies_for_the_ammo_window() {
    for (rear_count, opens) in [(1, false), (2, true)] {
        let mut v = request("felarx", 1, true);
        for i in 0..rear_count {
            let mut rear = v["scene_3d"]["enemies"][0].clone();
            rear["world"][11] = json!(8. + i as f64 * 1.5);
            rear["world"][7] = json!(0.9);
            v["scene_3d"]["enemies"].as_array_mut().unwrap().push(rear);
        }
        v["scene_3d"]["placement"] = json!({"kind":"supplied"});
        v["formation"] = fixture::formation(&v["scene_3d"]);
        v["evolutions"] = json!(["felarx_ruptured_plentitude"]);
        let mut p = params(&v);
        p.spread = None;
        p.reserve_ammo = 0.;
        p.infinite_reserve = false;
        p.duration_seconds = 12.;
        let shots = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7)).shots;
        assert_eq!(f64::from(shots) > p.magazine_size, opens, "{rear_count} rear targets: {shots} shots");
    }
}

#[test]
fn a_wave_stops_at_the_room_wall_and_the_reflected_wave_can_hit_the_same_body() {
    let trace = |weapon: &str, wall: f64| {
        let mut p = params(&json!({"weapon":weapon,"mode":"base","enemy":"thrax_centurion","level":9999,
            "scene_3d":{"preset":"source_standard","projectile_wall_half_extents_m":[20.,wall],
                "placement":{"kind":"center_distance","distance":6.}},"headshot_pct":0,"duration":2,"runs":1}));
        p.spread = None;
        p.fire_rate = 0.05;
        record(&p)
    };
    assert!(direct(&trace("arca_plasmor", 3.)).is_empty());
    assert_eq!(direct(&trace("arca_plasmor", 8.)).len(), 1);
    let bounced = trace("tenet_arca_plasmor", 8.);
    let impacts = &bounced.spatial_flights()[0].flight.impacts;
    assert!(impacts.len() >= 2 && impacts[0].body == impacts[1].body, "{impacts:?}");
    assert!(impacts[1].seconds > impacts[0].seconds);
}

#[test]
fn signature_mode_switch_keeps_the_battery_and_uses_the_holders_animation() {
    for weapon in ["fulmin", "fulmin_prime"] {
        for (frame, seconds) in [("volt", 1.), ("wisp", 0.5), ("wisp_prime", 0.5)] {
            let p = params(&json!({"weapon":weapon,"form":"base","wielder":{"frame":frame},
                "apl":[{"action":{"do":"switch_mode","form":"semi_auto"},"when":{"if":"always"}}]}));
            let toggle = p.toggle.as_ref().unwrap();
            assert_eq!(toggle.switch_seconds, seconds);
            assert!(toggle.other.battery.is_some() && p.battery.is_some());
        }
    }
}

#[test]
fn health_fed_reload_draws_from_the_wielder_and_headshots_can_restore_it() {
    for weapon in ["hema","coda_hema"] {
        let input = |pct| json!({"weapon":weapon,"enemy":"corrupted_heavy_gunner","level":9999,
            "eximus":false,"steel_path":false,"wf_health":400,"headshot_pct":pct,"duration":12,"runs":1,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.}}});
        let run = |pct| {
            let mut p = params(&input(pct));
            p.magazine_size = 3.;
            p.spread = None;
            p.foe.base_shield = 0.;
            p.foe.base_overguard = 0.;
            p.foe.base_armor = 0.;
            fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7))
        };
        let body = run(0);
        assert!(body.incoming.reload_health_paid >= 20.);
        assert_eq!(body.incoming.headshot_health_restored, 0.);
        let head = run(100);
        assert!(head.incoming.headshot_health_restored > 0., "{weapon}: heads {} paid {} damage {}", head.headshots, head.incoming.reload_health_paid, head.health_damage);
        assert!(head.incoming.headshot_health_restored <= head.incoming.reload_health_paid);
    }
}

#[test]
fn holstered_refill_spends_reserve_and_never_fires_a_reload_trigger() {
    for id in [
        "javlok",
        "ferrox",
        "tenet_ferrox",
        "scourge",
        "scourge_prime",
        "afentis",
        "afentis_prime",
    ] {
        let spear = params(&json!({"weapon":id, "mode":"base", "holster_to_refill":true}));
        assert_eq!(spear.holstered_reload_fraction, 0.33, "{id}");
    }
    for (weapon, perk) in [("dera","dera_evolved_autoloader"),("dera_vandal","dera_vandal_evolved_autoloader"),
        ("felarx","felarx_evolved_autoloader")] {
        let mut p = params(&json!({"weapon":weapon,"mode":"base","evolutions":[perk],"holster_to_refill":true,
            "enemy":"corrupted_heavy_gunner","level":9999,"duration":15,"runs":1}));
        assert_eq!(p.holstered_reload_fraction, 0.5);
        p.magazine_size = 4.;
        p.infinite_reserve = false;
        p.reserve_ammo = 4.;
        p.spread = None;
        let ran = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
        assert_eq!(ran.shots, 8, "{weapon}");
        assert_eq!(ran.reloads, 0);
        assert!(ran.downtime_seconds >= 2.);
        p.tenno.state.holster_to_refill = false;
        let normal = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
        assert!(normal.reloads > 0);
    }
}

#[test]
fn a_manual_reload_changes_the_chamber_for_future_projectiles() {
    let mut p = params(&json!({"weapon":"felarx","mode":"base","evolutions":["felarx_dual_mode_chamber"],
        "enemy":"corrupted_heavy_gunner","level":9999,"duration":30,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":8.}}}));
    p.magazine_size = 1.;
    p.spread = None;
    let r = fight::record(&p, 7, 0., 30., 20000, 0);
    let mut shots = std::collections::BTreeMap::new();
    for f in r.spatial_flights() {
        if let Some(hit) = f.flight.impacts.first() {
            shots.entry(f.shot).or_insert(hit.travel / hit.seconds);
        }
    }
    let speeds: Vec<_> = shots.into_values().take(3).collect();
    assert_eq!(speeds.len(), 3);
    assert!((speeds[1] - 2.0 * speeds[0]).abs() < 1e-6 && (speeds[2] - speeds[0]).abs() < 1e-6, "{speeds:?}");
}

#[test]
fn innate_syndicate_radial_uses_affinity_and_each_bodys_distance_from_the_wielder() {
    for (id, effect) in [("vaykor_hek","justice"), ("synoid_simulor","entropy"),
        ("telos_boltor","truth"), ("sancti_tigris","purity"), ("secura_penta","sequence"),
        ("rakta_cernos","blight")] {
        let p = params(&json!({"weapon":id,"mode":"base","enemy":"crewman","level":1,"duration":4}));
        assert_eq!(p.syndicate_radial.unwrap().id, effect);
    }
    let mut p = params(&json!({"weapon":"vaykor_hek","mode":"base","enemy":"crewman","level":1,
        "target_at":[0,5],"formation":[{"at":[4,5]},{"at":[30,5]}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},"duration":6.}));
    p.foe.base_health = 1.;
    p.foe.base_shield = 0.;
    p.foe.base_affinity = 3000.;
    p.spread = None;
    let r = record(&p);
    let damaged = |index| r.events().iter().any(|e| e.subject == Some(index) &&
        matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Arcane));
    assert!(damaged(0) && damaged(1) && !damaged(2));
}

#[test]
fn a_ballistic_burst_can_miss_a_target_crossing_the_original_sightline() {
    for weapon in ["bubonico", "coda_bubonico"] {
        let shoot = |velocity| {
            let mut p = params(&json!({"weapon":weapon,"mode":"alternate","enemy":"crewman","level":9999,
                "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":8.},
                    "ballistic_target_velocities_mps":[[velocity,0.,0.]]},"duration":3}));
            p.spread = None;
            p.burst = None;
            p.fire_rate = 0.05;
            record(&p)
        };
        assert!(!direct(&shoot(0.)).is_empty(), "{weapon} static");
        let moving = shoot(30.);
        assert!(direct(&moving).is_empty(), "{weapon} moving");
    }
}

#[test]
fn a_spore_sac_detonates_at_three_distinct_ballistic_contacts() {
    let mut p = params(&json!({"weapon":"sporelacer_primary","enemy":"crewman","level":9999,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":5.},
            "projectile_wall_half_extents_m":[8.,8.]},"duration":5}));
    p.spread = None;
    p.fire_rate = 0.05;
    let r = record(&p);
    let det = &r.spatial_flights()[0].flight.detonations;
    assert_eq!(det.len(), 3, "{det:?}");
    assert!(det.windows(2).all(|pair| pair[0].seconds < pair[1].seconds &&
        pair[0].point != pair[1].point));
}

#[test]
fn remote_detonation_uses_the_arrows_flight_time_and_position() {
    let run = |delay: f64| {
        let mut p = params(&json!({"weapon":"kuva_bramma","enemy":"crewman","level":9999,
            "airborne_detonation_seconds":delay,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":12.}},
            "duration":4}));
        p.spread = None;
        record(&p)
    };
    let midair = run(0.12);
    let air = &midair.spatial_flights()[0].flight;
    assert!(air.impacts.is_empty());
    assert!((air.detonations[0].seconds - 0.12).abs() < 1e-8);
    let normal = run(0.);
    let impact = &normal.spatial_flights()[0].flight.detonations[0];
    assert!(impact.body.is_some() && impact.seconds > air.detonations[0].seconds);
}

#[test]
fn extending_beam_spends_ammo_before_its_first_distant_contact() {
    let first = |distance| {
        let mut p = params(&json!({"weapon":"vermisplicer_primary","enemy":"corrupted_heavy_gunner","level":9999,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":distance}},
            "duration":3.}));
        p.spread = None;
        let r = record(&p);
        let fired = r.events().iter().find(|e| matches!(e.kind, Kind::Strike { .. })).unwrap();
        let hit = r.events().iter().find(|e| matches!(&e.kind, Kind::Damage(d) if d.pellet.is_some())).unwrap();
        assert!(hit.t > fired.t && hit.weapon.magazine < p.magazine_size as u32);
        hit.t
    };
    assert!(first(14.) > first(5.));
}

#[test]
fn an_exploding_arrow_ends_at_first_contact_and_its_fixed_blast_reaches_bystanders() {
    for w in ["attica","zhuge"] {
        let mut p = params(&json!({"weapon":w,"mods":["thunderbolt","serration","metal_auger"],
            "enemy":"corrupted_heavy_gunner","level":9999,"duration":5.,
            "formation":[{"at":[0.,22.]},{"at":[6.,20.]}],"target_at":[0.,20.],
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
        let effect = p.impact_explosion.as_mut().unwrap();
        assert!((effect.chance - 0.30).abs() < 1e-5);
        assert_eq!((effect.part.modified_base, effect.part.radius_m), (250.,10.));
        effect.chance = 1.;
        p.spread = None;
        p.fire_rate = 0.05;
        let r = record(&p);
        let direct = direct(&r);
        assert!(!direct.is_empty() && direct.iter().all(|(i,_)| *i == 0), "{w}: {direct:?}");
        for i in 0..3 {
            assert!(r.events().iter().any(|e| e.subject == Some(i) &&
                matches!(&e.kind, Kind::Damage(d) if d.radial && d.base == 250.)), "{w}: body {i}");
        }
    }
    let no_effect = params(&json!({"weapon":"zhuge_prime","mods":["thunderbolt"]}));
    assert!(no_effect.impact_explosion.is_none());
}

#[test]
fn adhesive_fuse_delays_the_blast_without_delaying_the_direct_hit() {
    for w in ["tonkor","ogris","kuva_ogris"] {
        let compare = |cards: &[&str]| {
            let mut p = params(&json!({"weapon":w,"mods":cards,"enemy":"crewman","level":9999,
                "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":12.}},
                "duration":8.}));
            p.spread = None;
            p.fire_rate = 0.05;
            let r = record(&p);
            let first = |radial| r.events().iter().find(|e| matches!(&e.kind, Kind::Damage(d)
                if d.pellet.is_some() && d.radial == radial)).unwrap().t;
            (first(false), first(true))
        };
        let without = compare(&[]);
        let sticky = compare(&["adhesive_blast"]);
        assert!((without.0 - sticky.0).abs() < 1e-8);
        assert!((sticky.1 - without.1 - 4.0).abs() < 1e-8);
    }
}

#[test]
fn enemy_fire_can_intercept_a_rocket_only_while_it_crosses_the_shot_segment() {
    for weapon in ["ogris", "kuva_ogris"] {
        let mut v = json!({"weapon":weapon,"enemy":"crewman","level":9999,"duration":4,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":25.}}});
        let run = |v: &Value| {
            let mut p = params(v);
            p.spread = None;
            p.fire_rate = 0.1;
            record(&p)
        };
        let bare = run(&v);
        let trace = &bare.spatial_flights()[0];
        let hit = trace.flight.impacts[0];
        let point = trace.flight.muzzle.along(trace.flight.direction, hit.travel * 0.5).0;
        let time = trace.time + hit.seconds * 0.5;
        v["scene_3d"]["incoming_fire"] = json!([{"at":time,"from":[point[0]-3.,point[1],point[2]],
            "to":[point[0]+3.,point[1],point[2]],"radius_m":0.1}]);
        let stopped = run(&v);
        let path = &stopped.spatial_flights()[0].flight;
        assert!(path.impacts.is_empty());
        assert!((path.detonations[0].seconds - hit.seconds * 0.5).abs() < 1e-6);
        v["scene_3d"]["incoming_fire"][0]["at"] = json!(time + 1.);
        assert!(!direct(&run(&v)).is_empty());
    }
}

#[test]
fn aiming_steers_and_slows_the_rocket_while_a_miss_expires_at_six_seconds() {
    let run = |distance, aiming, updates| {
        let mut p = params(&json!({"weapon":"tenet_envoy","aiming":aiming,"enemy":"crewman","level":9999,
            "duration":8,"scene_3d":{"preset":"source_standard","reticle_updates":updates,
                "placement":{"kind":"center_distance","distance":distance}}}));
        p.spread = None;
        p.fire_rate = 0.05;
        record(&p)
    };
    let aimed = run(24., true, json!([]));
    let hip = run(24., false, json!([]));
    assert!(aimed.spatial_flights()[0].flight.impacts[0].seconds > hip.spatial_flights()[0].flight.impacts[0].seconds);
    let miss = run(300., true, json!([{"at":0.11,"point":[300.,30.,200.]}]));
    let path = &miss.spatial_flights()[0].flight;
    assert!(path.impacts.is_empty());
    let det = &path.detonations[0];
    assert!(det.expired && (det.seconds - 6.).abs() < 1e-8 && det.point.0[0] > 20.);
}

#[test]
fn release_ratio_selects_the_native_charge_projectile_or_an_unfired_input() {
    let at = |weapon, pct| params(&json!({"weapon":weapon,"enemy":"crewman","level":9999,
        "charge_release_pct":pct,"duration":5}));
    for ratio in [20., 32.] {
        let p = at("lanka", ratio);
        assert!(!record(&p).events().iter().any(|e| matches!(e.kind, Kind::Strike { .. })));
    }
    for (pct, speed) in [(40.,200.), (75.,200.), (100.,250.)] {
        let p = at("lanka", pct);
        assert!((p.charge_seconds.unwrap() - pct / 100.).abs() < 1e-6);
        assert_eq!(p.projectile_speed_mps, Some(speed));
        assert!(!direct(&record(&p)).is_empty());
    }
    assert!(direct(&record(&at("daikyu", 99.))).is_empty());
    assert!(!direct(&record(&at("daikyu", 100.))).is_empty());
}

#[test]
fn tapping_a_charge_fed_magazine_costs_more_rounds_as_it_empties() {
    for id in ["phantasma","phantasma_prime"] {
        let mut p = params(&json!({"weapon":id,"mode":"alternate","charge_release_pct":0.,
            "enemy":"crewman","level":9999,"duration":15}));
        assert_eq!(p.ammo_cost, 2.);
        p.magazine_size = 22.;
        p.reserve_ammo = 0.;
        p.infinite_reserve = false;
        let r = fight::record(&p, 7, 0., 15., 20000, 0);
        let remaining: Vec<_> = r.events().iter().filter(|e| matches!(e.kind, Kind::Strike { .. }))
            .map(|e| e.weapon.magazine).collect();
        assert_eq!(remaining, [20,18,16,13,10,6,0], "{id}");
    }
}

#[test]
fn lightning_fires_after_three_failures_and_ends_with_the_third_strike() {
    use wfsim_engine::record::Origin;
    let run_case = |formation: Value| {
        let mut v = json!({
            "weapon": "vadarya_prime", "enemy": "corrupted_heavy_gunner", "level": 9999,
            "target_at": [0., 5.], "duration": 12., "infinite_ammo": true,
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}}
        });
        if !formation.is_null() {
            v["formation"] = formation;
        }
        let mut p = params(&v);
        let rule = p.bespoke.as_mut().unwrap().lightning_chain.as_mut().unwrap();
        assert_eq!((rule.chance, rule.max_failures), (0.70, 3));
        rule.chance = 0.;
        rule.chain_chance = 1.;
        p.spread = None;
        let r = fight::record(&p, 7, 0., 12., 20000, 0);
        let damage: Vec<_> = r.events().iter().filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.pellet.is_some() => Some((e.t, d.origin, e.subject.unwrap())),
            _ => None,
        }).collect();
        let contacts: Vec<_> = damage.iter().filter(|(_, o, _)| *o == Origin::Own).map(|(t, _, _)| *t).collect();
        let strikes: Vec<_> = damage.iter().filter(|(_, o, _)| *o == Origin::Chain).map(|(t, _, s)| (*t, *s)).collect();
        (contacts, strikes)
    };
    // Single target: hop 1 lands on the struck body, hop 2 has no other target.
    let (contacts, strikes) = run_case(Value::Null);
    assert!(contacts.len() >= 4 && !strikes.is_empty(), "{contacts:?} {strikes:?}");
    assert!((strikes[0].0 - contacts[3] - 0.5).abs() < 1e-6);
    assert_eq!(strikes.len(), contacts.len() / 4);
    // Neighbor beyond 10 m: still stops after hop 1.
    let (far_contacts, far_strikes) = run_case(json!([{"at": [12., 5.]}]));
    assert!(far_contacts.len() >= 4 && far_strikes.len() == far_contacts.len() / 4);
    // Neighbor within 10 m: chains across distinct bodies and allows hop 3 back to hop 1.
    let (near_contacts, near_strikes) = run_case(json!([{"at": [5., 5.]}]));
    assert!(near_contacts.len() >= 4 && near_strikes.len() >= 3, "{near_strikes:?}");
    for ((at, _), delay) in near_strikes.iter().zip([0.5, 0.8, 1.0]) {
        assert!((at - near_contacts[3] - delay).abs() < 1e-6);
    }
    assert_ne!(near_strikes[0].1, near_strikes[1].1);
    assert_ne!(near_strikes[1].1, near_strikes[2].1);
    assert_eq!(near_strikes[0].1, near_strikes[2].1);
    assert!(near_strikes.len() <= 3 * (near_contacts.len() / 4));
}

#[test]
fn angstrum_volley_accelerates_in_3d_and_spends_the_charged_rounds() {
    for id in ["angstrum", "prisma_angstrum"] {
        let mut p = params(&json!({
            "weapon": id, "enemy": "corrupted_heavy_gunner", "level": 9999,
            "target_at": [0., 9.], "duration": 1.2,
            "scene_3d": {"preset": "source_standard", "placement": {"kind": "supplied"}}
        }));
        p.spread = None;
        let r = record(&p);
        let first_direct = r.events().iter().find_map(|e| match &e.kind {
            Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Own && !d.radial => Some(e.t),
            _ => None,
        }).unwrap();
        assert!((0.36..=0.45).contains(&first_direct), "{id}: 9m 3D flight expected ~0.40s, got {first_direct}");
        // Single 3-round volley launches 3 rockets and empties the 3-round clip.
        assert_eq!(r.spatial_flights().len(), 3, "{id}: full 3-round volley launches 3 rockets");
        let after_shot = r.events().iter().find(|e| matches!(e.kind, Kind::Strike { .. })).unwrap();
        assert_eq!(after_shot.weapon.magazine, 0, "{id}: 3-round volley empties magazine");
    }
}

#[test]
fn a_cold_pulse_can_slow_a_crossing_target_without_pinning_it_to_the_delayed_blast() {
    let recipients = |speed| {
        let mut p = params(&json!({"weapon":"lenz","enemy":"corrupted_heavy_gunner","level":9999,
            "target_at":[0.,5.],"formation":[{"at":[1.0,5.]}],
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"},
                "ballistic_target_velocities_mps":[[0.,0.,0.],[speed,0.,0.]]},"duration":5.}));
        p.spread = None;
        p.fire_rate = 0.05;
        let r = record(&p);
        let hit = |ty| r.events().iter().any(|e| e.subject == Some(1)
            && matches!(&e.kind, Kind::Damage(d) if d.radial && d.dtype == ty));
        use wfsim_engine::rules::damage::DamageType;
        (hit(DamageType::Cold), hit(DamageType::Blast))
    };
    assert_eq!(recipients(6.), (true, true));
    assert_eq!(recipients(18.), (true, false));
}

#[test]
fn aiming_blocks_frontal_projectiles_and_charges_the_single_shot_gauge() {
    let hits: Vec<_> = (0..13).map(|i| json!({"at":i as f64+0.2,"damage":35.0,"blocking":false,
        "projectile":true,"source_body":0})).collect();
    let mut v = json!({"weapon":"higasa","mode":"cycle","enemy":"thrax_centurion","level":9999,
        "target_at":[0,5],"formation":[{"at":[0,-5]}],"duration":16,"runs":1,
        "incoming_hits":hits,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let run = |v: &Value| {
        let mut p = params(v);
        p.magazine_size = 10000.;
        if let Some(c) = p.cycle.as_mut() { c.base_form.magazine_size = 10000.; }
        fight::run_once(&p,&mut wfsim_engine::rules::rng::Rng::new(42))
    };
    let frontal = run(&v);
    assert!(frontal.incoming.blocked > 0. && frontal.transforms > 0 && frontal.kills == 0, "{:?} {}", frontal.incoming, frontal.transforms);
    let mut attempt = v.clone();
    attempt["apl"] = json!([{"action":{"do":"attempt_alt_fire"},"when":{"if":"always"}}]);
    let drained = run(&attempt);
    assert!(drained.incoming.blocked > 0. && drained.kills == 0);
    assert_eq!(drained.transforms, 0, "repeated partial releases must spend the charge without firing");
    for h in v["incoming_hits"].as_array_mut().unwrap() { h["source_body"] = json!(1); }
    let back = run(&v);
    assert_eq!(back.incoming.blocked,0.);
    assert_eq!(back.transforms,0);
}

#[test]
fn ink_blast_culls_once_per_life_and_uses_no_reserve() {
    let mut p = params(
        &json!({"weapon":"enkaus","mode":"alternate","enemy":"corrupted_heavy_gunner",
        "level":1,"duration":10,"infinite_ammo":false,"target_at":[0.,6.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    assert!(p.infinite_reserve);
    p.spread = None;
    p.foe.base_armor = 0.;
    p.foe.base_shield = 0.;
    p.foe.base_overguard = 0.;
    p.foe.base_health = 100.;
    p.foe.level = p.foe.base_level;
    let culls = |p: &fight::FightParams| {
        record(p)
            .events()
            .iter()
            .filter(|e| {
                matches!(&e.kind, Kind::Damage(d) if d.crit_tier == 6 && d.crit_damage == 1.
            && d.dtype == wfsim_engine::rules::damage::DamageType::Corrosive)
            })
            .count()
    };
    assert!(
        culls(&p) > 0,
        "a wounded stained enemy receives a separate culling strike"
    );
    p.foe.mode = wfsim_engine::target::TargetMode::InfiniteHealth;
    assert_eq!(culls(&p), 0);
}

#[test]
fn switching_from_an_ink_grenade_to_the_beam_preserves_ammo_on_stained_targets() {
    let mut p = params(
        &json!({"weapon":"enkaus","mode":"alternate","enemy":"corrupted_heavy_gunner",
        "level":9999,"duration":18,"infinite_ammo":false,"target_at":[0.,6.],
        "apl":[{"action":{"do":"switch_mode","form":"base"},"when":{"if":"magazine_at_most","pct":0.75}}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.spread = None;
    let mut plain = p.clone();
    plain.bespoke.as_mut().unwrap().ink_on_blast_seconds = 0.;
    plain.bespoke.as_mut().unwrap().ink_puddle_seconds = 0.;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    let (with, without) = (run(&p), run(&plain));
    assert!(
        with.shots > without.shots && with.reloads < without.reloads,
        "stained {}/{} control {}/{}",
        with.shots,
        with.reloads,
        without.shots,
        without.reloads
    );
}

#[test]
fn rifle_headshots_charge_the_independently_modded_bayonet() {
    let mut v = json!({"weapon":"vinquibus","mode":"base","target_at":[0.,1.5],"enemy":"corrupted_heavy_gunner",
        "level":9999,"runs":1,"duration":10.,"headshot_pct":100.,
        "apl":[{"action":{"do":"switch_mode","form":"neutral"},"when":{"if":"precision_at_least","stacks":2}}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let p = params(&v);
    let bare = p.toggle.as_ref().unwrap().other.damage.total();
    v["carried_melee"] = json!({"weapon":"vinquibus_melee","mods":["pressure_point"]});
    let mut p = params(&v);
    assert!(p.toggle.as_ref().unwrap().other.damage.total() > bare);
    p.spread = None;
    let mut control = p.clone();
    control
        .toggle
        .as_mut()
        .unwrap()
        .other
        .bespoke
        .as_mut()
        .unwrap()
        .melee_precision_bonus = 0.;
    let total = |p: &fight::FightParams| {
        record(p)
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) => Some(d.effective),
                _ => None,
            })
            .sum::<f64>()
    };
    assert!(
        total(&p) > total(&control),
        "earned precision must change the melee hit"
    );
}

#[test]
fn returning_to_the_rifle_spends_ferocity_instead_of_ammunition() {
    let mut p = params(&json!({"weapon":"vinquibus","mode":"base","target_at":[0.,1.5],
        "enemy":"corrupted_heavy_gunner","level":1,"duration":24.,"headshot_pct":100.,
        "apl":[{"action":{"do":"switch_mode","form":"neutral"},"when":{"if":"precision_at_least","stacks":2}},
        {"action":{"do":"switch_mode","form":"base"},"when":{"if":"ferocity_at_least","stacks":4}}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    p.spread = None;
    let c = p.toggle.as_mut().unwrap();
    c.other.foe.base_health = 5.;
    c.other.foe.base_armor = 0.;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    let with = run(&p);
    p.toggle
        .as_mut()
        .unwrap()
        .other
        .bespoke
        .as_mut()
        .unwrap()
        .ferocity_on_melee_kill = 0;
    let without = run(&p);
    assert!(
        with.headshots > without.headshots && with.kills > 0,
        "the bayonet kill sends the wielder back to the rifle"
    );
}

#[test]
fn amalgam_arrow_recovery_requires_a_reachable_used_arrow() {
    let mut p = params(&json!({"weapon":"daikyu","mods":["amalgam_daikyu_target_acquired"],
        "enemy":"corrupted_heavy_gunner","level":9999,"infinite_ammo":false,"duration":18.,"target_at":[0.,6.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    assert_eq!(p.arrow_recovery, 0.6);
    p.arrow_recovery = 1.;
    p.spread = None;
    p.reserve_ammo = 2.;
    p.pickup_range_m = f64::INFINITY;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(run(&p).shots > 2);
    p.pickup_range_m = 0.;
    assert_eq!(run(&p).shots, 2);
}

#[test]
fn furis_life_steal_uses_weapon_hits_and_missing_health_in_both_forms() {
    let mut request = json!({"weapon":"furis","mode":"base","mods":["winds_of_purity"],
        "evolutions":["furis_evo1_incarnon_form"],"enemy":"corrupted_heavy_gunner",
        "level":200,"duration":6.0,"headshot_pct":100,"wf_health":100000.0,
        "wf_shield":0.0,"wf_armor":0.0,"target_at":[0.,2.],
        "incoming_hits":[{"at":0.,"damage":50000.,"blocking":false}]});
    let run = |v: &Value| fight::run_once(&params(v), &mut wfsim_engine::rules::rng::Rng::new(7));
    for mode in ["base", "cycle"] {
        request["mode"] = json!(mode);
        for rank in 0..=3 {
            request["mods"] = json!([wfsim_engine::data::mods::ranked_id("winds_of_purity", rank, 3)]);
            let rate = f64::from(((rank + 1) as f32) * 0.05_f32);
            let r = run(&request);
            assert!(r.sources.direct > 0.);
            if mode == "cycle" {
                assert!(r.transforms > 0);
            }
            assert!((r.incoming.weapon_health_restored - r.sources.direct * rate).abs()
                < 1e-5 * r.sources.direct, "{mode} rank {rank}");
        }
    }
    request["incoming_hits"] = json!([]);
    let full = run(&request);
    assert_eq!(full.incoming.weapon_health_restored, 0.);
    let rate = params(&request).weapon_life_steal;
    assert!(full.incoming.overhealing > 0.);
    assert!((full.incoming.overhealing - full.sources.direct * rate).abs() < 1e-6);
    request["incoming_hits"] = json!([{"at":0.,"damage":1.,"blocking":false}]);
    let capped = run(&request);
    assert!(capped.incoming.weapon_health_restored > 0.);
    assert!((capped.incoming.overhealing + capped.incoming.weapon_health_restored
        - capped.sources.direct * rate).abs() < 1e-6);
    assert!((capped.incoming.weapon_health_restored - capped.incoming.health_damage).abs() < 1e-8);
    request["mods"] = json!([]);
    assert_eq!(run(&request).incoming.weapon_health_restored, 0.);
}

#[test]
fn furis_purity_surge_heals_separately_from_weapon_hits() {
    let mut p = params(&json!({"weapon":"furis","mode":"base","mods":["winds_of_purity"],
        "enemy":"corrupted_heavy_gunner","level":1,"duration":6.0,"distance":0.,
        "wf_health":100000.,"wf_shield":0.,"wf_armor":0.,
        "incoming_hits":[{"at":0.,"damage":80000.,"blocking":false}]}));
    p.foe.base_affinity = 10000.;
    p.foe.base_health = 1.;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(r.sources.syndicate > 0.);
    assert!(r.incoming.syndicate_health > 0.);
    assert!((r.incoming.weapon_health_restored - p.weapon_life_steal * r.sources.direct).abs() < 1e-6);
}

#[test]
fn furis_incarnon_sweep_and_falloff_use_the_firing_profile() {
    for (id, width, floor) in [("furis", 2. * f64::from(0.24_f32), 0.52),
        ("mk1_furis", 0., 47. / 60.)] {
        let p = params(&json!({"weapon":id, "form":"incarnon"}));
        assert_eq!(p.projectile_width_m, width);
        assert_eq!(p.range_m, 16.);
        let curve = p.falloff.unwrap();
        assert_eq!(curve.factor(10.), 1.);
        assert!((curve.factor(11.) - (5_f64 / 6.).max(floor)).abs() < 1e-9);
        assert!((curve.factor(16.) - floor).abs() < 1e-9);
    }
}

#[test]
fn furis_beam_deploys_before_a_distant_contact_in_both_arenas() {
    let mut request = json!({"weapon":"furis","form":"incarnon","duration":2.0,
        "enemy":"corrupted_heavy_gunner","level":9999,"distance":10.});
    for spatial in [false, true] {
        if spatial {
            request["scene_3d"] = json!({"preset":"source_standard",
                "placement":{"kind":"center_distance","distance":10.0}});
        }
        let mut p = params(&request);
        p.spread = None;
        let rec = record(&p);
        let fired = rec.events().iter().find(|e| matches!(e.kind, Kind::Strike { .. })).unwrap();
        let hit = rec.events().iter().find(|e| matches!(&e.kind, Kind::Damage(d) if d.pellet.is_some())).unwrap();
        assert!(hit.t > fired.t);
    }
}

#[test]
fn furis_projectile_speed_moves_falloff_and_keeps_the_beam_reach() {
    let request = json!({"weapon":"furis","form":"incarnon","evolutions":["furis_evo1_incarnon_form"],
        "duration":1.0,"distance":12.0,"headshot_pct":0.0,"enemy":"corrupted_heavy_gunner","level":9999});
    let beam = |mods: Value| {
        let mut v = request.clone();
        v["mods"] = mods;
        v["rivens"] = json!([{"name":"slow","spec":{"bonuses":[
            {"id":"magazine_capacity","roll":1.0},{"id":"ammo_maximum","roll":1.0}],
            "malus":{"id":"projectile_speed","roll":1.0},"rank":8}}]);
        let mut p = params(&v);
        p.spread = None;
        p
    };
    let bare = beam(json!([]));
    let fast = beam(json!(["lethal_momentum"]));
    let slow = beam(json!(["riven:slow"]));
    let damage = |p: &fight::FightParams| record(p).events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Own => Some(d.raw),
        _ => None,
    }).sum::<f64>();
    let close = |a: f64, b: f64| assert!((a-b).abs() < 1e-5 * b.abs().max(1.), "{a} versus {b}");
    let base_hit = damage(&fast);
    assert!(base_hit > 0.);
    close(fast.falloff.unwrap().start_m, 14.);
    close(fast.falloff.unwrap().end_m, 22.4);
    assert!(slow.falloff.unwrap().start_m < 10.);
    close(damage(&bare), base_hit * (1. - 2. / 6.));
    close(damage(&slow), base_hit * 0.52);
    for mut p in [bare, fast, slow] {
        assert_eq!(p.range_m, 16.);
        p.target_at.y += 5.;
        assert_eq!(damage(&p), 0.);
    }
}

#[test]
fn furis_spatial_hits_apply_falloff_at_the_actual_contact_distance() {
    use wfsim_engine::record::{Factor, Layer};
    for mods in [json!([]), json!(["lethal_momentum"])] {
        let mut p = params(&json!({"weapon":"furis","form":"incarnon","mods":mods,
            "enemy":"corrupted_heavy_gunner","level":9999,"duration":1.,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"center_distance","distance":13.0}}}));
        p.spread = None;
        let rec = record(&p);
        let travel = rec.spatial_flights().iter()
            .find_map(|f| f.flight.impacts.first().map(|hit| hit.travel)).unwrap();
        assert!(travel > 10. && travel < 14., "contact at {travel}");
        let hit = rec.events().iter().find_map(|e| match &e.kind {
            Kind::Damage(d) if d.pellet.is_some() => Some(d), _ => None,
        }).unwrap();
        let applied = hit.layers.iter().find_map(|l| match l {
            Layer::Mul { factor: Factor::DamageFalloff, value, .. } => Some(*value), _ => None,
        }).unwrap_or(1.);
        let expected = if mods.as_array().unwrap().is_empty() {
            (1. - (travel - 10.) / 6.).max(0.52)
        } else {
            1.
        };
        assert!((applied - expected).abs() < 1e-6, "{travel} m: applied {applied}, expected {expected}");
    }
}

#[test]
fn a_carried_bow_grants_life_steal_to_one_handed_nikanas() {
    let mut v = json!({"weapon":"nikana","carried_primary":{"weapon":"daikyu_prime",
        "mods":["amalgam_daikyu_target_acquired@0"]},"target_at":[0.,1.5],"duration":8.,
        "wf_health":2000.,"wf_shield":0.,"wf_armor":0.,"enemy":"corrupted_heavy_gunner","level":10,
        "incoming_hits":[{"at":0.,"damage":1000.,"blocking":false}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    for id in ["nikana", "sepfahn_one_handed"] {
        v["weapon"] = json!(id);
        let p = params(&v);
        assert_eq!(p.tenno.carried_life_steal, 0.005);
        let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
        assert!(r.incoming.melee_health_restored > 0.);
    }
    v["weapon"] = json!("tatsu");
    assert_eq!(params(&v).tenno.carried_life_steal, 0.);
}

#[test]
fn a_harpoon_reels_a_living_target_into_later_three_dimensional_shots() {
    for id in ["harpak", "paracyst"] {
        let mut p = params(
            &json!({"weapon":id,"mode":"alternate","target_at":[0.,10.],"level":9999,
            "enemy":"corrupted_heavy_gunner","duration":6.,"runs":1,"headshot_pct":0.,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
        );
        assert!(p.bespoke.as_ref().unwrap().harpoon.is_some());
        assert!(
            p.scene_3d.as_ref().unwrap().can_apply_knockdown(0),
            "fixture must allow knockdown"
        );
        p.foe.eximus = false;
        p.foe.base_overguard = 0.;
        p.foe.ancient_protector_aura = false;
        p.spread = None;
        let run = |p: &fight::FightParams| {
            let r = record(p);
            let distances: Vec<_> = r
                .spatial_flights()
                .iter()
                .filter_map(|f| f.flight.impacts.first().map(|hit| hit.travel))
                .collect();
            let ticks = r
                .events()
                .iter()
                .filter(|e| {
                    matches!(&e.kind, Kind::Damage(row)
                if row.origin == wfsim_engine::record::Origin::Field)
                })
                .count();
            (distances, ticks)
        };
        let (hits, ticks) = run(&p);
        assert!(
            hits.len() >= 2 && hits.iter().copied().fold(f64::INFINITY, f64::min) < hits[0] - 3.,
            "{id} {hits:?}"
        );
        if id == "paracyst" {
            assert!(ticks > 0);
        }
        p.foe.base_overguard = 1e8;
        let (protected, _) = run(&p);
        assert!(protected.iter().all(|d| *d >= hits[0] - 2.), "{protected:?}");
    }
}

#[test]
fn tendrils_draw_an_outer_body_into_the_delayed_blast_only_without_overguard() {
    let mut p = params(&json!({"weapon":"proboscis_cernos", "target_at":[0.,10.],
        "enemy":"corrupted_heavy_gunner","level":9999,"duration":5.,
        "formation":[{"at":[8.,10.]}],"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.others[0].params.eximus = false;
    p.others[0].params.base_overguard = 0.;
    p.others[0].params.ancient_protector_aura = false;
    p.spread = None;
    p.fire_rate = 0.1;
    let hits = |p: &fight::FightParams| {
        let r = record(p);
        let mut contact = None;
        let mut ticks = Vec::new();
        let mut explosions = Vec::new();
        for e in r.events() {
            if let Kind::Damage(d) = &e.kind {
                if e.subject == Some(0) && d.origin == wfsim_engine::record::Origin::Own && contact.is_none() {
                    contact = Some(e.t);
                }
                if e.subject == Some(1) {
                    if d.origin == wfsim_engine::record::Origin::Field {
                        ticks.push(e.t);
                    } else if d.radial {
                        explosions.push(e.t);
                    }
                }
            }
        }
        (contact.unwrap(), ticks, explosions)
    };
    let (contact, ticks, blasts) = hits(&p);
    let first_arrow_ticks: Vec<_> = ticks.iter().copied().filter(|&t| t < blasts[0] + 1e-6).collect();
    assert_eq!(first_arrow_ticks.len(), 2, "ticks {ticks:?} blasts {blasts:?}");
    assert!(!blasts.is_empty(), "ticks {ticks:?} blasts {blasts:?}");
    assert!((first_arrow_ticks[0] - contact - 2. / 3.).abs() < 1e-6, "tick 1 at +2/3 s: {first_arrow_ticks:?} vs {contact}");
    assert!((first_arrow_ticks[1] - contact - 4. / 3.).abs() < 1e-6, "tick 2 at +4/3 s: {first_arrow_ticks:?} vs {contact}");
    assert!((blasts[0] - contact - 1.7).abs() < 1e-6, "blast at +1.7 s: {blasts:?} vs {contact}");
    p.others[0].params.base_overguard = 1e8;
    let (_, protected, blasts) = hits(&p);
    assert!(!protected.is_empty() && blasts.is_empty());
}

#[test]
fn primary_augments_resolve_their_rank_and_supported_fire_mode() {
    let build = |id, mode, card| params(&json!({"weapon":id,"mode":mode,"mods":[card]}));
    for (id, max) in [("tetra", 6), ("prisma_tetra", 6), ("tenet_tetra", 6)] {
        let p = build(id, "base", "kinetic_ricochet");
        assert_eq!(p.ricochet.unwrap().bounces, max);
        assert_eq!(build(id, "base", "kinetic_ricochet@0").ricochet.unwrap().bounces, 1);
    }
    assert!(build("tenet_tetra", "alternate", "kinetic_ricochet").ricochet.is_none());
    let flak = build("drakgoon", "base", "fomorian_accelerant");
    let plain = params(&json!({"weapon":"drakgoon","mode":"base"}));
    assert_eq!(flak.ricochet.unwrap().bounces, plain.ricochet.unwrap().bounces + 4);
    assert!(build("convectrix", "base", "efficient_beams").consume_ammo_only_on_hit);
    let scoped = build("vulkar", "base", "meticulous_aim@0");
    assert_eq!(scoped.bodyshot_damage_bonus, -0.075);
    let p = build("harpak", "alternate", "exposing_harpoon@1");
    assert!(p
        .stacking_buffs
        .iter()
        .any(|b| b.trigger == wfsim_engine::model::BuffTrigger::ReelTarget && (b.per_stack - 1.3).abs() < 1e-9));
}

#[test]
fn a_speargun_can_throw_its_empty_magazine_once_before_reloading() {
    let mut p = params(
        &json!({"weapon":"javlok","mode":"base","infinite_ammo":false,"duration":20.,
        "apl":[{"action":{"do":"switch_mode","form":"alt_fire"},"when":{"if":"cannot_fire"}}],
        "target_at":[0.,7.],"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.magazine_size = 1.;
    p.reserve_ammo = 0.;
    p.toggle.as_mut().unwrap().other.magazine_size = 1.;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(2));
    assert_eq!((r.shots, r.reloads), (2, 0));
}

#[test]
fn supplied_travel_moves_the_muzzle_on_the_simulation_clock() {
    let mut p = params(
        &json!({"weapon":"telos_boltor","mode":"base","duration":2.,"target_at":[0.,5.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"},
        "player_travel":{"velocity_mps":[1.,0.,0.],"parkour":true}}}),
    );
    p.spread = None;
    p.foe.base_affinity = 0.;
    let r = record(&p);
    let paths = r.spatial_flights();
    assert!(paths.len() > 2);
    let dx = paths[2].flight.muzzle.0[0] - paths[0].flight.muzzle.0[0];
    let dt = paths[2].time - paths[0].time;
    assert!((dx - dt).abs() < 0.001, "{dx} vs {dt}");
}

#[test]
fn mites_choose_distinct_nearby_targets_and_ignore_multishot() {
    let formation: Vec<_> = (1..8).map(|i| json!({"at":[(i as f64-4.)*0.5,10.]})).collect();
    let mut value = json!({"weapon":"coda_bassocyst","mode":"alternate","target_at":[0.,10.],"formation":formation,
        "duration":9.,"enemy":"corrupted_heavy_gunner","level":9999,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let mut p = params(&value);
    p.magazine_size = 4.;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    let base = record(&p);
    let first = base.spatial_flights().first().unwrap();
    let reached = first
        .flight
        .impacts
        .iter()
        .map(|hit| hit.body)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(reached.len(), 6);
    assert_eq!(first.flight.impacts.len(), 6);
    let result = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(result.procs >= 6 * 2 * 7);
    value["mods"] = json!(["hells_chamber"]);
    let modded = record(&params(&value));
    assert_eq!(modded.spatial_flights()[0].flight.impacts.len(), 6);
    value["formation"] = json!([]);
    value["target_at"] = json!([0., 40.]);
    assert_eq!(
        fight::run_once(&params(&value), &mut wfsim_engine::rules::rng::Rng::new(7)).shots,
        0
    );
}

#[test]
fn a_mercyable_target_triggers_an_execution_and_repositions_the_next_shot() {
    let mut p = params(
        &json!({"weapon":"coda_bassocyst","mode":"alternate","target_at":[0.,10.],
        "duration":10.,"enemy":"corrupted_heavy_gunner","level":5,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.foe.mercy_eligible = true;
    p.foe.eximus = false;
    p.foe.base_armor = 0.;
    p.foe.base_health = 1100.;
    p.foe.base_shield = 0.;
    p.foe.base_overguard = 0.;
    p.foe.ancient_protector_aura = false;
    p.foe.level = p.foe.base_level;
    let log = record(&p);
    assert!(log
        .events()
        .iter()
        .any(|e| matches!(&e.kind, Kind::Damage(d) if d.dtype == wfsim_engine::rules::damage::DamageType::Cinematic)));
    assert!(log.spatial_flights().iter().any(|f| f.flight.muzzle.0[2] > 5.));
}

#[test]
fn a_health_funded_magazine_uses_the_real_amount_paid_and_refreshes_crit() {
    let mut v = json!({"weapon":"hema","mods":["necrophagic_vigor"],"enemy":"corrupted_heavy_gunner",
        "level":9999,"duration":10.,"wf_health":1000.,"target_at":[0.,5.],"headshot_pct":0.,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let mut p = params(&v);
    p.magazine_size = 3.;
    p.spread = None;
    p.infinite_reserve = false;
    p.reserve_ammo = 3.;
    let boosted = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(boosted.incoming.reload_health_paid, 500.);
    v["mods"] = json!([]);
    let mut q = params(&v);
    q.magazine_size = 3.;
    q.spread = None;
    q.infinite_reserve = false;
    q.reserve_ammo = 3.;
    let plain = fight::run_once(&q, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(boosted.effective_damage() > plain.effective_damage());
}

#[test]
fn cumulative_gorgon_hits_interrupt_an_attack_only_after_twenty_contacts() {
    let mut p = params(
        &json!({"weapon":"gorgon","mode":"base","mods":["metamorphic_magazine"],"enemy":"corrupted_heavy_gunner",
        "level":9999,"target_at":[0.,5.],"duration":5.,"incoming_hits":[{"at":2.,"blocking":false,"damage":50.,"source_body":0}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.spread = None;
    p.fire_rate = 20.;
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.status_chance = 0.;
    p.base_status_chance = 0.;
    p.foe.status_immunities = wfsim_engine::rules::damage::DamageType::ALL.to_vec();
    p.foe.ancient_protector_aura = false;
    let baseline = fight::record(&p, 12, 0., 5., 20000, 0);
    let twentieth = baseline
        .events()
        .iter()
        .filter(|e| {
            matches!(&e.kind, Kind::Damage(d)
        if d.pellet.is_some() && !d.radial)
        })
        .nth(19)
        .expect("twenty landed pellets");
    p.tenno.incoming_hits[0].at = twentieth.t + 0.01;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(12));
    assert!(r.pellets >= 20);
    assert_eq!(r.incoming.wielder, 0.);
    p.bespoke.as_mut().unwrap().petrify_hits = None;
    assert_eq!(
        fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(12))
            .incoming
            .wielder,
        50.
    );
}

#[test]
fn three_status_contacts_restore_health_to_the_bow_wielder() {
    let mut p = params(
        &json!({"weapon":"paris_prime","mods":["bhisaj_bal@0"],"target_at":[0.,5.],
        "wf_health":1000.,"wf_armor":0.,"wf_shield":0.,"enemy":"corrupted_heavy_gunner","level":9999,"duration":12.,
        "incoming_hits":[{"at":0.,"damage":500.,"blocking":false}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.spread = None;
    p.status_chance = 3.;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(12));
    assert!(r.incoming.status_health_restored > 0.);
    assert!(r.incoming.status_health_restored <= f64::from(r.pellets / 3) * 50.);
}

#[test]
fn a_lethal_weakpoint_replaces_the_remaining_rebound_path_at_contact() {
    let mut v = request("latron_prime", 1, true);
    v["evolutions"] = json!(["latron_prime_evo1_incarnon_form"]);
    v["mode"] = json!("cycle");
    let mut p = params(&v);
    assert!(p.rebound_blast.is_some());
    p.cycle = None;
    p.spread = None;
    p.foe.base_health = 1.;
    p.foe.level = p.foe.base_level;
    p.foe.eximus = false;
    p.foe.base_armor = 0.;
    p.foe.base_shield = 0.;
    p.foe.base_overguard = 0.;
    p.foe.ancient_protector_aura = false;
    p.foe.mode = wfsim_engine::target::TargetMode::InstantRespawn;
    p.duration_seconds = 4.;
    let r = record(&p);
    assert!(
        r.spatial_flights()
            .iter()
            .any(|f| f.flight.entity == Some("corpse_rebound") && f.flight.direction == Vec3([0., 1., 0.])),
        "a killed head redirects upward"
    );
    p.foe.mode = wfsim_engine::target::TargetMode::InfiniteHealth;
    assert!(!record(&p)
        .spatial_flights()
        .iter()
        .any(|f| f.flight.entity == Some("corpse_rebound")));
}

#[test]
fn cover_blocks_the_corpse_explosion_between_two_nearby_enemies() {
    let v = json!({"weapon":"sobek","mods":["acid_shells"],"target_at":[0.,8.],"formation":[{"at":[3.,8.]}],
        "duration":4.,"enemy":"corrupted_heavy_gunner","level":1,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let damage = |v: &Value| {
        let mut p = params(v);
        p.spread = None;
        p.foe.base_health = 1.;
        p.foe.level = p.foe.base_level;
        p.foe.eximus = false;
        p.foe.base_overguard = 0.;
        p.foe.ancient_protector_aura = false;
        p.foe.base_shield = 0.;
        p.foe.base_armor = 0.;
        let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
        r.taken.by_body().0[1]
    };
    assert!(damage(&v) > 0.);
    let mut blocked = v;
    blocked["scene_3d"]["cover"] = json!([{"center":[1.5,1.,8.],"half_extents":[0.1,3.,3.]}]);
    assert_eq!(damage(&blocked), 0.);
}

#[test]
fn incendiary_grenades_convert_both_packets_and_their_patch_applies_heat() {
    let mut p = params(
        &json!({"weapon":"secura_penta","mode":"base","mods":["napalm_grenades"],
        "enemy":"corrupted_heavy_gunner","level":9999,"duration":8.,"target_at":[0.,5.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    use wfsim_engine::rules::damage::DamageType;
    assert_eq!(p.damage.get(DamageType::Heat), 325.);
    assert_eq!(p.radial.unwrap().damage.get(DamageType::Heat), 325.);
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.spread = None;
    p.magazine_size = 1.;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    p.status_chance = 0.;
    p.radial.as_mut().unwrap().status_chance = 0.;
    let result = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(4));
    assert_eq!(result.shots, 1);
    assert!(
        result.procs > 0 && result.sources.status[DamageType::Heat as usize] > 0.,
        "{}",
        result.procs
    );
}

#[test]
fn tether_grenades_use_the_ranked_target_limit_and_pass_through_enemies() {
    let mut v = json!({"weapon":"penta","mode":"base","mods":["tether_grenades@0"],
        "enemy":"corrupted_heavy_gunner","level":9999,"duration":12.,"target_at":[0.,8.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let small = params(&v);
    assert!(matches!(
        small.bespoke.as_ref().unwrap().grenade_payload,
        Some(wfsim_engine::model::GrenadePayload::Tether {
            targets: 2,
            radius_m: 4.
        })
    ));
    v["mods"] = json!(["tether_grenades"]);
    let mut p = params(&v);
    assert!(matches!(
        p.bespoke.as_ref().unwrap().grenade_payload,
        Some(wfsim_engine::model::GrenadePayload::Tether {
            targets: 5,
            radius_m: 9.
        })
    ));
    p.spread = None;
    p.magazine_size = 1.;
    p.reserve_ammo = 0.;
    p.infinite_reserve = false;
    let r = record(&p);
    assert!(r.spatial_flights()[0].flight.impacts.is_empty());
    assert!(r.spatial_flights()[0].flight.detonations.iter().any(|d| !d.expired));
    v["mods"] = json!(["tether_grenades", "napalm_grenades"]);
    assert!(crate::simulate::ready(&v, false).is_err());
}

#[test]
fn the_corpse_carried_by_a_bolt_damages_a_rear_target_until_it_hits_cover() {
    let mut value = json!({"weapon":"harpak","mode":"base","target_at":[0.,6.],"formation":[{"at":[0.,8.]}],
        "enemy":"corrupted_heavy_gunner","level":1,"duration":6.,"headshot_pct":0.,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let hits = |v: &Value| {
        let mut p = params(v);
        p.foe.eximus = false;
        p.foe.base_health = 1.;
        p.foe.base_overguard = 0.;
        p.foe.base_armor = 0.;
        p.foe.base_shield = 0.;
        p.foe.ancient_protector_aura = false;
        p.foe.level = p.foe.base_level;
        p.spread = None;
        let r = record(&p);
        r.events()
            .iter()
            .filter(|e| {
                e.subject == Some(1)
                    && matches!(&e.kind,Kind::Damage(d)
            if d.origin==wfsim_engine::record::Origin::CorpseCollision)
            })
            .count()
    };
    assert!(hits(&value) > 0);
    value["scene_3d"]["cover"] = json!([{"center":[0.,1.,7.],"half_extents":[3.,3.,0.15]}]);
    assert_eq!(hits(&value), 0);
}

#[test]
fn an_external_inkblot_contact_feeds_the_beam_until_it_expires() {
    let mut v = json!({"weapon":"enkaus","mode":"base","duration":12.,"target_at":[0.,6.],"enemy":"corrupted_heavy_gunner",
        "level":9999,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let run = |v: &Value| {
        let mut p = params(v);
        p.spread = None;
        p.magazine_size = 4.;
        fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7))
    };
    let plain = run(&v);
    v["scene_3d"]["inkblot_hits"] = json!([{"at":0.,"body":0}]);
    let inked = run(&v);
    assert!(inked.shots > plain.shots && inked.reloads < plain.reloads);
    v["scene_3d"]["inkblot_hits"] = json!([{"at":0.,"body":2}]);
    assert!(crate::simulate::ready(&v, false).is_err());
}

#[test]
fn a_grounded_support_spear_changes_cadence_and_a_body_hit_impales_instead() {
    for (id, radius) in [("afentis", 5.), ("afentis_prime", 10.)] {
        let mut v = json!({"weapon":id,"mode":"alternate","duration":12.,"target_at":[0.,12.],
            "aim_at":[0.,2.],"enemy":"corrupted_heavy_gunner","level":9999,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
        let run = |v: &Value| fight::run_once(&params(v), &mut wfsim_engine::rules::rng::Rng::new(7));
        assert_eq!(params(&v).bespoke.as_ref().unwrap().support_spear_radius, radius);
        let boosted = run(&v);
        v["aim_at"] = json!([12., 12.]);
        let distant = run(&v);
        assert!(
            boosted.shots > distant.shots,
            "{id}: inside {} outside {}",
            boosted.shots,
            distant.shots
        );
        v["aim_at"] = Value::Null;
        v["eximus"] = json!(false);
        v["incoming_hits"] = json!([{"at":1.5,"damage":20.,"blocking":false,"source_body":0}]);
        let mut p = params(&v);
        p.foe.eximus = false;
        p.foe.base_overguard = 0.;
        p.foe.ancient_protector_aura = false;
        assert_eq!(
            fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7))
                .incoming
                .wielder,
            0.
        );
    }
}

#[test]
fn the_miter_destroys_a_projector_and_the_next_blade_can_cross_its_bubble() {
    let mut p = params(
        &json!({"weapon":"miter","mode":"base","mods":["neutralizing_justice"],"duration":8.,
        "enemy":"nullifier_crewman","target_at":[0.,12.],"headshot_pct":0.,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.foe.mode = wfsim_engine::target::TargetMode::InfiniteHealth;
    p.spread = None;
    p.bespoke.as_mut().unwrap().destroy_shield_projector = 1.;
    let r = record(&p);
    assert_eq!(
        r.events()
            .iter()
            .filter(|e| matches!(
                e.kind,
                Kind::Miss {
                    reason: "Nullifier projector destroyed"
                }
            ))
            .count(),
        1
    );
    assert!(!direct(&r).is_empty());
    p.bespoke.as_mut().unwrap().destroy_shield_projector = 0.;
    let ordinary = record(&p);
    assert!(ordinary.events().iter().any(|e| matches!(
        e.kind,
        Kind::Miss {
            reason: "Nullifier bubble blocked the projectile"
        }
    )));
}

#[test]
fn the_magazine_burst_uses_its_own_ranked_clock_and_returns_rounds_to_reserve() {
    for id in ["grakata", "prisma_grakata"] {
        let mut p = params(
            &json!({"weapon":id,"mode":"magazine_burst","mods":["wild_frenzy","speed_trigger"],
            "duration":5.,"enemy":"crewman","target_at":[0.,4.],"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
        );
        p.foe.eximus = false;
        p.foe.base_health = 1.;
        p.foe.level = p.foe.base_level;
        p.foe.base_shield = 0.;
        p.foe.base_overguard = 0.;
        p.foe.ancient_protector_aura = false;
        p.infinite_reserve = false;
        p.reserve_ammo = 5.;
        p.magazine_size = 5.;
        p.spread = None;
        let row = record(&p);
        let shots = row.spatial_flights();
        assert!(shots.len() > 10, "{id}: {}", shots.len());
        assert!((shots[1].time - shots[0].time - 0.0125).abs() < 1e-6, "{id} intervals");
    }
}

#[test]
fn an_airborne_weapon_kill_spawns_an_electric_trap_on_the_floor() {
    let mut p = params(&json!({"weapon":"lanka","mode":"charged","mods":["voltage_sequence"],
        "target_at":[0.,6.],"enemy":"corrupted_heavy_gunner","duration":5.,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    p.foe.base_health = 1.;
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.foe.ancient_protector_aura = false;
    p.foe.base_armor = 0.;
    p.foe.base_shield = 0.;
    p.foe.level = p.foe.base_level;
    p.spread = None;
    p.foe.flying = true;
    let a = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(a.sources.field > 0. && a.kills > 0);
    p.foe.flying = false;
    let b = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(b.sources.field, 0.);
}

#[test]
fn a_dagger_can_strip_base_armor_from_the_carried_rifles_augment() {
    let mut v = json!({"weapon":"heat_dagger","mode":"neutral","carried_primary":{"weapon":"argonak",
        "mods":["amalgam_argonak_metal_auger"]},"target_at":[0.,1.5],"enemy":"corrupted_heavy_gunner","level":500,
        "duration":10.,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let p = params(&v);
    assert_eq!(p.tenno.carried_dagger_strip, 6.);
    let damage =
        |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7)).effective_damage();
    let stripped = damage(&p);
    v["carried_primary"] = Value::Null;
    assert!(stripped >= damage(&params(&v)));
    v["weapon"] = json!("nikana");
    v["carried_primary"] = json!({"weapon":"argonak","mods":["amalgam_argonak_metal_auger"]});
    assert_eq!(params(&v).tenno.carried_dagger_strip, 0.);
}

#[test]
fn a_buckshot_kill_refills_the_magazine_and_a_discharge_recharges_on_distinct_contacts() {
    let mut value = json!({"weapon":"efv_5_jupiter","mode":"alternate","mods":["overpressured_rounds"],"duration":8.,
        "target_at":[0.,1.],"enemy":"crewman","level":1,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let easy = |p: &mut fight::FightParams| {
        p.foe.eximus = false;
        p.foe.base_overguard = 0.;
        p.foe.ancient_protector_aura = false;
        p.foe.base_shield = 0.;
        p.foe.base_health = 1.;
        p.foe.base_armor = 0.;
        p.foe.level = p.foe.base_level;
        p.spread = None;
    };
    let mut p = params(&value);
    easy(&mut p);
    p.magazine_size = 30.;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(run(&p).shots > 2);
    value["weapon"] = json!("battacor");
    value["mode"] = json!("cycle");
    value["mods"] = json!(["sentient_barrage"]);
    let p = params(&value);
    assert!(p.infinite_body_punch_through && p.radial.is_none());
    assert_eq!(p.bespoke.unwrap().recharge_critical, 3.);
}

#[test]
fn a_weakpoint_kill_adds_both_combined_elements_to_following_rifle_shots() {
    let mut p = params(&json!({"weapon":"ax_52","mods":["biotic_rounds"],"headshot_pct":100.,
        "duration":6.,"target_at":[0.,6.],"enemy":"crewman","level":1,
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    p.spread = None;
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.foe.ancient_protector_aura = false;
    p.foe.base_health = 1.;
    p.foe.base_shield = 0.;
    p.foe.level = p.foe.base_level;
    use wfsim_engine::rules::damage::DamageType;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(r.kills > 1);
    assert!(
        r.sources.direct_by_type[DamageType::Viral as usize] > 0.
            && r.sources.direct_by_type[DamageType::Magnetic as usize] > 0.
    );
}

#[test]
fn shooting_one_orb_restores_its_value_once_even_across_multiple_pellets() {
    let mut v = json!({"weapon":"braton","mode":"base","mods":["mending_shot"],"enemy":"corrupted_heavy_gunner",
        "target_at":[0.,8.],"wf_health":1000.,"wf_armor":0.,"wf_shield":0.,"duration":3.,
        "incoming_hits":[{"at":0.,"damage":500.,"blocking":false}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}});
    let mut p = params(&v);
    p.spread = None;
    let r = record(&p);
    let path = &r.spatial_flights()[0].flight;
    v["scene_3d"]["health_orbs"] = json!([{"position":path.muzzle.along(path.direction,2.).0,"health":50.}]);
    let mut p = params(&v);
    p.spread = None;
    p.multishot = 3.;
    let out = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!((out.incoming.orb_health - 105.).abs() < 1e-6);
    assert_eq!(out.incoming.overhealing, 0.);
    v["incoming_hits"] = json!([]);
    let mut full = params(&v);
    full.spread = None;
    let out = fight::run_once(&full, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(out.incoming.orb_health, 0.);
    assert_eq!(out.incoming.overhealing, 0.);
}

#[test]
fn a_sniper_weakpoint_kill_restores_the_equipped_rank_of_energy() {
    let mut p = params(
        &json!({"weapon":"vulkar","mode":"base","mods":["sharpshooter@0"],"wf_energy":500.,"wf_energy_pct":0.,
        "enemy":"crewman","level":1,"duration":2.,"headshot_pct":100.,"target_at":[0.,6.],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.spread = None;
    p.foe.base_health = 1.;
    p.foe.base_shield = 0.;
    p.foe.base_overguard = 0.;
    p.foe.eximus = false;
    p.foe.ancient_protector_aura = false;
    p.foe.level = p.foe.base_level;
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(r.kills > 0 && r.incoming.weakpoint_energy >= 5.);
}

#[test]
fn syndicate_affinity_uses_the_slain_unit_in_a_mixed_formation() {
    let mut p = params(
        &json!({"weapon":"telos_boltor","mode":"base","enemy":"crewman","level":1,"target_at":[-4.,8.],
        "formation":[{"at":[4.,8.],"enemy":"corrupted_heavy_gunner","level":1}],"aim_at":[4.,8.],
        "duration":5.,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.foe.base_affinity = 0.;
    p.spread = None;
    let target = &mut p.others[0].params;
    target.base_affinity = 2500.;
    target.eximus = false;
    target.base_overguard = 0.;
    target.ancient_protector_aura = false;
    target.base_health = 1.;
    target.base_armor = 0.;
    target.base_shield = 0.;
    target.level = target.base_level;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(run(&p).sources.syndicate > 0.);
    p.others[0].params.base_affinity = 0.;
    assert_eq!(run(&p).sources.syndicate, 0.);
}

#[test]
fn saw_disarm_suppresses_ranged_hits_from_the_affected_individual() {
    let mut p = params(
        &json!({"weapon":"panthera","mode":"alternate","mods":["disarming_purity"],"enemy":"crewman",
        "target_at":[0.,2.],"level":9999,"duration":6.,"incoming_hits":[{"at":3.,"damage":50.,"blocking":false,"projectile":true,"source_body":0}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.foe.mode = wfsim_engine::target::TargetMode::InfiniteHealth;
    p.foe.eximus = false;
    p.foe.base_overguard = 0.;
    p.foe.ancient_protector_aura = false;
    p.foe.status_immunities = wfsim_engine::rules::damage::DamageType::ALL.to_vec();
    p.spread = None;
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(8));
    p.bespoke.as_mut().unwrap().disarm_on_hit = 1.;
    assert_eq!(run(&p).incoming.wielder, 0.);
    p.bespoke.as_mut().unwrap().disarm_on_hit = 0.;
    assert_eq!(run(&p).incoming.wielder, 50.);
}

#[test]
fn a_discharge_piercing_three_targets_can_fund_the_next_discharge() {
    let mut v = request("battacor", 1, true);
    v["mode"] = json!("cycle");
    v["mods"] = json!(["sentient_barrage"]);
    v["duration"] = json!(12.);
    let template = v["scene_3d"]["enemies"][0].clone();
    for z in [8., 10.] {
        let mut rear = template.clone();
        rear["world"][11] = json!(z);
        rear["world"][7] = json!(0.9);
        v["scene_3d"]["enemies"].as_array_mut().unwrap().push(rear);
    }
    v["scene_3d"]["placement"] = json!({"kind":"supplied"});
    v["formation"] = fixture::formation(&v["scene_3d"]);
    let mut p = params(&v);
    p.spread = None;
    let easy = |p: &mut fight::FightParams| {
        p.foe.base_health = 1.;
        p.foe.eximus = false;
        p.foe.base_overguard = 0.;
        p.foe.base_shield = 0.;
        p.foe.base_armor = 0.;
        p.foe.ancient_protector_aura = false;
        p.foe.level = p.foe.base_level;
    };
    easy(&mut p);
    if let Some(c) = p.cycle.as_mut() {
        easy(&mut c.base_form);
        c.base_form.spread = None;
    }
    let run = |p: &fight::FightParams| fight::run_once(p, &mut wfsim_engine::rules::rng::Rng::new(7));
    let augmented = run(&p);
    p.bespoke.as_mut().unwrap().recharge_critical = 0.;
    let ordinary = run(&p);
    assert!(
        augmented.transforms > ordinary.transforms,
        "{} vs {}",
        augmented.transforms,
        ordinary.transforms
    );
}

#[test]
fn coda_reload_throws_from_the_hand_in_three_directions() {
    let mut req = request("coda_catabolyst", 1, false);
    req["duration"] = json!(10.);
    req["mods"] = json!(["synth_charge", "critical_mutation"]);
    req["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"center_distance","distance":8.}});
    let p = params(&req);
    let scene = p.scene_3d.as_ref().unwrap();
    let player = &scene.input().player;
    let hand = player.world.compose(player.bones[player.reload_throw_bone.unwrap()]).point(Vec3([0.; 3]));
    let rec = record(&p);
    let throws: Vec<_> = rec.spatial_flights().iter()
        .filter(|trace| trace.flight.entity == Some("reload_grenade")).collect();
    assert!(throws.len() >= 3);
    for trace in &throws[..3] {
        assert_eq!(trace.time, throws[0].time);
        assert_eq!(trace.flight.muzzle, hand);
        assert!(!trace.flight.detonations.is_empty());
    }
    let facing = |i: usize| {
        let [x, _, z] = throws[i].flight.direction.0;
        x.atan2_portable(z).to_degrees()
    };
    for i in [0, 2] {
        let offset = (facing(i) - facing(1) + 180.).rem_euclid(360.) - 180.;
        assert!((offset.abs() - 15.).abs() < 1e-6);
    }
}

fn machete_sweep_scene(hz: f64, distances: &[f64]) -> fight::FightParams {
    let extra: Vec<_> = distances[1..].iter().map(|z| json!({"at":[0.,z],"enemy":"corrupted_heavy_gunner","level":200})).collect();
    let mut p = params(&json!({"weapon":"nami_solo","mode":"heavy","evolutions":[],
        "enemy":"corrupted_heavy_gunner","level":200,"duration":2.,"target_at":[0.,distances[0]],
        "formation":extra,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}));
    if let Some(cycle) = p.cycle.take() { p = *cycle.base_form; }
    p.stacking_buffs.clear();
    let mut scene = p.scene_3d.as_ref().unwrap().input().clone();
    scene.frame_seconds = 1./hz;
    // R69 supplies unit-scale posed target proxies at the stated world Z.
    for target in &mut scene.enemies {
        for axis in [0, 1, 2, 4, 5, 6, 8, 9, 10] {
            target.world.0[axis] /= f64::from(target.controller.scale);
        }
        target.controller.scale = 1.;
    }
    p.scene_3d = Some(std::sync::Arc::new(Scene::new(scene, distances.len()).unwrap()));
    p
}

#[test]
fn machete_heavy_charge_and_sweep_share_the_scene_frame_clock() {
    for (hz, distance, expected) in [(60., 0.7825, 59./60.), (60., 1.5, 1.), (1000., 1.5, 0.996)] {
        let p = machete_sweep_scene(hz, &[distance]);
        let rec = record(&p);
        let times: Vec<_> = rec.events().iter().filter_map(|e| match &e.kind {
            Kind::Damage(d) if !d.radial && d.pellet.is_some() => Some(e.t), _ => None,
        }).collect();
        assert!(times.len() >= 3 && (times[0] - expected).abs() < 1e-5, "{hz} Hz, {distance} m: {times:?}");
    }
}

#[test]
fn machete_contacts_use_each_recipients_frame_and_follow_through() {
    use wfsim_engine::record::Origin;
    use wfsim_engine::rules::damage::DamageType;
    let hits = |zs: &[f64], end| {
        let mut p = machete_sweep_scene(60., zs);
        p.duration_seconds = end;
        p.critical_inputs = None;
        p.base_crit_chance = 0.;
        p.follow_through = Some(0.7);
        p.forced_procs = vec![DamageType::Impact];
        record(&p).events().iter().filter_map(|e| match (&e.kind, e.subject) {
            (Kind::Damage(d), Some(body)) if !d.radial && d.pellet.is_some() =>
                Some((body, e.t, d.raw, d.origin, d.procs.contains(&DamageType::Impact))), _ => None,
        }).collect::<Vec<_>>()
    };
    for zs in [&[1.5, 2.][..], &[2., 1.5], &[1.5, 1.5], &[2., 0.7825, 1.5]] {
        let got = hits(zs, 1.1);
        assert_eq!(got.len(), zs.len(), "{got:?}");
        for (ordinal, &(body, at, raw, origin, applied_impact)) in got.iter().enumerate() {
            assert!(applied_impact);
            let solo = hits(&[zs[body as usize]], 1.1);
            assert_eq!(solo.len(), 1);
            assert!((at - solo[0].1).abs() < 1e-6);
            assert!((raw - solo[0].2 * [1., 0.7, 0.49][ordinal]).abs() < 0.01, "{got:?} {solo:?}");
            assert_eq!(origin, if ordinal == 0 { Origin::Own } else { Origin::FollowThrough });
        }
        assert_ne!(got[0].0, got[1].0);
        if zs[0] != zs[1] {
            assert!(got[0].1 < got[1].1);
            assert_eq!(hits(zs, (got[0].1 + got[1].1) / 2.).len(), 1);
        }
    }
}

#[test]
fn report_tracks_ammo_spent_recoil_clamp_and_ocucor_tendril_range() {
    let sim = |weapon: &str, mods: &[&str], arcane: Option<&str>| {
        let mut req = json!({
            "weapon": weapon,
            "mods": mods,
            "enemy": "corrupted_heavy_gunner",
            "level": 9999,
            "steel_path": true,
            "duration": 10.0,
            "runs": 2,
            "replay": true,
            "scene_3d": {"preset": "source_standard"}
        });
        if let Some(a) = arcane {
            req["arcane"] = json!([a]);
            req["arcane_rank"] = json!([5]);
        }
        crate::simulate::simulate_json(&req)
    };

    let base_grakata = sim("prisma_grakata", &[], None);
    assert_eq!(base_grakata["ok"], true);
    let spent = base_grakata["ammo_spent"].as_f64().unwrap();
    assert!(spent > 50.0, "expected real ammo pool spend, got {spent}");
    assert_eq!(base_grakata["combatants"][0]["ammo_spent"].as_f64().unwrap(), spent);
    let kpi_last = base_grakata["replay"]["kpi"]["ammo_spent"][0]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_f64()
        .unwrap();
    assert!(kpi_last > 50.0, "expected replay ammo_spent series, got {kpi_last}");

    let base_rec = base_grakata["recoil"]["deg_per_s"].as_f64().unwrap();
    assert!(base_rec > 10.0, "expected Prisma Grakata pull-down rate > 10 deg/s, got {base_rec}");
    let dh_grakata = sim("prisma_grakata", &[], Some("primary_deadhead"));
    let dh_rec = dh_grakata["recoil"]["deg_per_s"].as_f64().unwrap();
    assert!((dh_rec - base_rec * 0.5).abs() < 0.3, "Deadhead -50% recoil: {base_rec} -> {dh_rec}");

    let clamped = sim("prisma_grakata", &["stabilizer"], Some("primary_deadhead"));
    assert_eq!(clamped["recoil"]["deg_per_s"].as_f64().unwrap(), 0.0);
    assert_eq!(clamped["recoil"]["yaw_deg"].as_f64().unwrap(), 0.0);
    let stab_only = sim("prisma_grakata", &["stabilizer"], None);
    assert_eq!(stab_only["dps"], base_grakata["dps"], "compensated aim keeps hit rate untouched");

    let fulmin = sim("fulmin_prime", &[], None);
    assert_eq!(fulmin["ammo_spent"].as_f64().unwrap(), 0.0, "battery weapons spend 0 reserve rounds");

    let melee = sim("magistar", &["killing_blow"], None);
    assert!(melee["ammo_spent"].is_null() && melee["recoil"].is_null());

    let ocucor_panel = crate::panel::panel_json(&json!({
        "weapon": "ocucor",
        "mods": ["ruinous_extension"],
    }));
    let rows = ocucor_panel["forms"][0]["stats"].as_array().unwrap();
    assert_eq!(rows[0]["key"], "weakness_bonus");
    let cov_row = rows.iter().find(|r| r["key"] == "attack_coverage").expect("attack_coverage row on Ocucor");
    assert_eq!(cov_row["base"], "Up to 5 targets · 20 m + 4×20 m tendrils (40°)");
    assert_eq!(cov_row["final"], "Up to 5 targets · 28 m + 4×28 m tendrils (40°)");
    assert_eq!(cov_row["diagram"]["base"]["tendrils"]["range_m"], 20.0);
    assert_eq!(cov_row["diagram"]["final"]["tendrils"]["range_m"], 28.0);
    assert_eq!(cov_row["sources"][0]["mod"], "Ruinous Extension");
    assert_eq!(cov_row["sources"][0]["value"], "+8m");
    let tendril_row = rows.iter().find(|r| r["key"] == "tendrils").expect("tendrils row on Ocucor");
    assert_eq!(tendril_row["base"], "4 (20 m, 40°)");
    assert_eq!(tendril_row["final"], "4 (28 m, 40°)");

    let ocucor_sim = sim("ocucor", &["ruinous_extension"], None);
    assert_eq!(ocucor_sim["attack_range"]["range_m"], 28.0);
    assert_eq!(ocucor_sim["attack_range"]["tendrils"]["max"], 4);
    assert_eq!(ocucor_sim["attack_range"]["tendrils"]["range_m"], 28.0);
    assert_eq!(
        ocucor_sim["attack_range"]["summary"],
        "Up to 5 targets · 28 m + 4×28 m tendrils (40°)"
    );

    let akarius_panel = crate::panel::panel_json(&json!({
        "weapon": "akarius_prime",
        "mods": ["fulmination"],
    }));
    let ak_cov = akarius_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(ak_cov["base"], "Blast R 7.8 m");
    assert!(ak_cov["final"].as_str().unwrap().starts_with("Blast R 9."));
    assert_eq!(ak_cov["sources"][0]["mod"], "Fulmination");

    let braton_panel = crate::panel::panel_json(&json!({
        "weapon": "braton_prime",
        "mods": ["primed_shred"],
    }));
    let br_cov = braton_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(br_cov["base"], "Single-target");
    assert_eq!(br_cov["final"], "Pierce 2.2 m");
    assert_eq!(br_cov["sources"][0]["mod"], "Primed Shred");

    let nukor_panel = crate::panel::panel_json(&json!({
        "weapon": "kuva_nukor",
        "mods": ["ruinous_extension"],
    }));
    let nk_cov = nukor_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(nk_cov["base"], "Up to 3 targets · 29 m + 2×9 m chain");
    assert_eq!(nk_cov["final"], "Up to 3 targets · 37 m + 2×9 m chain");

    let zymos_panel = crate::panel::panel_json(&json!({
        "weapon": "zymos",
        "mods": [],
    }));
    let zy_cov = zymos_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(zy_cov["final"], "Blast R 3.3 m · +5×R 3 m spores");

    let melee_panel = crate::panel::panel_json(&json!({
        "weapon": "magistar",
        "mods": ["primed_reach"],
    }));
    let ml_cov = melee_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert!(ml_cov["base"].as_str().unwrap().starts_with("Sweep "));
    assert_ne!(ml_cov["base"], ml_cov["final"]);
    assert_eq!(ml_cov["sources"][0]["mod"], "Primed Reach");
    assert!(br_cov["diagram"]["final"]["ray_width"].is_null());
    assert!(cov_row["diagram"]["final"]["ray_width"].is_null());

    // Wide plasma wave (`arca_plasmor` + `fatal_acceleration`): 0.6 -> 5.2 m capsule width,
    // projectile speed extends reach and full-expansion distance with source attribution.
    let arca_panel = crate::panel::panel_json(&json!({
        "weapon": "arca_plasmor",
        "mods": ["fatal_acceleration"],
    }));
    let arca_cov = arca_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert!(
        arca_cov["final"].as_str().unwrap().contains("Width 0.6→5.2 m"),
        "expected expanding wave width on Arca Plasmor: {}",
        arca_cov["final"]
    );
    assert_eq!(arca_cov["diagram"]["base"]["ray_width"]["start_m"], 0.6);
    assert_eq!(arca_cov["diagram"]["base"]["ray_width"]["end_m"], 5.2);
    assert_eq!(arca_cov["diagram"]["base"]["ray_width"]["grow_m"], 30.0);
    assert_eq!(arca_cov["diagram"]["base"]["ray_width"]["reach_m"], 30.0);
    assert_eq!(arca_cov["diagram"]["final"]["ray_width"]["reach_m"], 42.0);
    assert_eq!(arca_cov["diagram"]["final"]["ray_width"]["grow_m"], 42.0);
    assert_eq!(arca_cov["sources"][0]["mod"], "Fatal Acceleration");

    // Lex Prime base ray (`null` width) vs Incarnon plasma wave (`0.6 -> 6 m`, grows over 12 m).
    let lex_panel = crate::panel::panel_json(&json!({
        "weapon": "lex_prime",
        "evolutions": ["lex_evo1_incarnon_form"],
    }));
    let lex_base_cov = lex_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    let lex_inc_cov = lex_panel["forms"][1]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert!(lex_base_cov["diagram"]["final"]["ray_width"].is_null());
    assert_eq!(lex_inc_cov["diagram"]["final"]["ray_width"]["start_m"], 0.6);
    assert_eq!(lex_inc_cov["diagram"]["final"]["ray_width"]["end_m"], 6.0);
    assert_eq!(lex_inc_cov["diagram"]["final"]["ray_width"]["grow_m"], 12.0);
    assert_eq!(lex_inc_cov["diagram"]["final"]["ray_width"]["reach_m"], 28.0);
    assert!(lex_inc_cov["final"].as_str().unwrap().contains("Width 0.6→6 m"));

    // Constant-width thick beam (`furis` Incarnon: 0.48 m) and focusing beam (`onos` Incarnon: 6.8 -> 0.2 m).
    let furis_panel = crate::panel::panel_json(&json!({
        "weapon": "furis",
        "evolutions": ["furis_evo1_incarnon_form"],
    }));
    let furis_inc_cov = furis_panel["forms"][1]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(furis_inc_cov["diagram"]["final"]["ray_width"]["start_m"], 0.48);
    assert_eq!(furis_inc_cov["diagram"]["final"]["ray_width"]["end_m"], 0.48);
    assert_eq!(furis_inc_cov["final"], "10–16 m · Width 0.48 m");

    // Readonly Riven IDs (`riven:readonly:%5B...`) render human Riven names on `/api/panel`,
    // never leaking the URL-encoded JSON payload into stat attribution rows.
    let ro_id = "readonly:%5B%22furis-pistol%22%2C%7B%22bonuses%22%3A%5B%7B%22id%22%3A%22critical_damage%22%2C%22roll%22%3A1.1%7D%2C%7B%22id%22%3A%22toxin%22%2C%22roll%22%3A1.1%7D%2C%7B%22id%22%3A%22weak_point_damage%22%2C%22roll%22%3A1.1%7D%5D%2C%22malus%22%3A%7B%22id%22%3A%22status_duration%22%2C%22roll%22%3A1.05%7D%2C%22rank%22%3A8%2C%22polarity%22%3A%22madurai%22%7D%5D";
    let riven_panel = crate::panel::panel_json(&json!({
        "weapon": "furis",
        "mods": [format!("riven:{ro_id}")],
        "rivens": [{
            "id": ro_id,
            "name": "",
            "spec": {
                "bonuses": [
                    { "id": "critical_damage", "roll": 1.1 },
                    { "id": "toxin", "roll": 1.1 },
                    { "id": "weak_point_damage", "roll": 1.1 }
                ],
                "malus": { "id": "status_duration", "roll": 1.05 },
                "rank": 8,
                "polarity": "madurai"
            }
        }]
    }));
    let riven_dump = serde_json::to_string(&riven_panel).unwrap();
    assert!(
        !riven_dump.contains("riven:readonly:") && !riven_dump.contains("readonly:%5B"),
        "panel JSON must not leak raw readonly riven URI into source labels: {riven_dump}"
    );
    assert!(
        riven_dump.contains("Furis "),
        "unnamed readonly riven should resolve to generated Furis Riven title: {riven_dump}"
    );

    let onos_panel = crate::panel::panel_json(&json!({
        "weapon": "onos",
        "evolutions": ["onos_evo1_incarnon_form"],
    }));
    let onos_inc_cov = onos_panel["forms"][1]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(onos_inc_cov["diagram"]["final"]["ray_width"]["focus_initial_m"], 6.8);
    assert_eq!(onos_inc_cov["diagram"]["final"]["ray_width"]["end_m"], 0.2);
    assert!(onos_inc_cov["final"].as_str().unwrap().contains("Width 6.8→0.2 m"));

    // Melee weapon with ranged energy wave (`exalted_blade`: 3 m capsule span + 2×0.2 m endcaps = 3.4 m).
    let eb_panel = crate::panel::panel_json(&json!({
        "weapon": "exalted_blade",
        "mods": [],
    }));
    let eb_cov = eb_panel["forms"][0]["stats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "attack_coverage")
        .unwrap();
    assert_eq!(eb_cov["diagram"]["final"]["ray_width"]["end_m"], 3.4);
    assert_eq!(eb_cov["diagram"]["final"]["ray_width"]["reach_m"], 40.0);
    assert!(eb_cov["final"].as_str().unwrap().contains("Width 3.4 m"));
}

#[test]
fn five_by_five_tau_impact_pull_respawn_melee_vortex_and_weakpoint_pose_tracking() {
    use wfsim_engine::board::benchmarks;

    let ruler = benchmarks::all()
        .iter()
        .find(|r| r.id == "standard_multi_target")
        .expect("standard_multi_target");
    let ruler_scenario = serde_json::to_value(&ruler.scenario).unwrap();

    // 1. Official 5x5 (3 m spacing, 10 m ranged distance) formation with Corrupted Heavy Gunners:
    // Compare Braton Prime + Gas (`infected_clip` + `hellfire`) + `sensate_rounds` + `crash_course` (`TauImpact`)
    // against `sensate_rounds` + `piercing_caliber` (`TauPuncture`, identical neutral 1.0x resistance).
    // Killing Body 0 with `TauImpact` pulls up to 8 surrounding 5x5 enemies (6..15 m) onto the 0.5 m shell
    // right into the Gas cloud & punch-through line, then respawns dead enemies back at their original 5x5 slots.
    let make_5x5_gun = |ips_mod: &str, enemy: &str| -> serde_json::Value {
        let mut req = benchmarks::scenario_for(&ruler_scenario, "braton_prime");
        req["weapon"] = json!("braton_prime");
        req["mods"] = json!([
            "serration",
            "split_chamber",
            "sensate_rounds",
            ips_mod,
            "infected_clip",
            "hellfire",
            "rifle_aptitude",
            "primed_shred"
        ]);
        req["enemy"] = json!(enemy);
        req["eximus"] = json!(false);
        if let Some(arr) = req["formation"].as_array_mut() {
            for entry in arr {
                entry["eximus"] = json!(false);
            }
        }
        req["level"] = json!(60);
        req["steel_path"] = json!(false);
        req["duration"] = json!(18.0);
        req["runs"] = json!(8);
        req["seed"] = json!(42);
        req
    };
    let tau_imp_chg = crate::simulate::simulate_json(&make_5x5_gun("crash_course", "corrupted_heavy_gunner"));
    let tau_punc_chg = crate::simulate::simulate_json(&make_5x5_gun("piercing_caliber", "corrupted_heavy_gunner"));
    assert_eq!(tau_imp_chg["ok"], true, "{tau_imp_chg}");
    assert_eq!(tau_punc_chg["ok"], true, "{tau_punc_chg}");
    let kpm_imp = tau_imp_chg["score"].as_f64().unwrap();
    let kpm_punc = tau_punc_chg["score"].as_f64().unwrap();
    assert!(
        kpm_imp > kpm_punc * 1.15,
        "TauImpact death pull must cluster 5x5 Heavy Gunners into Gas/pierce for higher KPM: TauImpact={kpm_imp:.2} vs TauPuncture={kpm_punc:.2}"
    );

    // 2. Option B (`100%` weakpoint aim tracks the live displaced & CC-posed weakpoint):
    // Verify `Scene::with_offsets_and_poses` tracks a target displaced sideways by +4.0 m AND shifted into
    // Lifted (`pose = 1`) and KnockdownProne (`pose = 2`), landing weakpoint hits with a pinpoint ray.
    let mut single = request("vectis_prime", 1, false);
    single["enemy"] = json!("corrupted_heavy_gunner");
    single["scene_3d"] = json!({"preset": "source_standard"});
    single["weakpoint_aim_pct"] = json!(100);
    single["headshot_pct"] = json!(100);
    let p_single = params(&single);
    let base_scene = p_single.scene_3d.as_ref().expect("3d scene");
    let eligible = [true];

    for (offset_x, pose_code, label) in [
        (0.0, 0u8, "standing"),
        (4.0, 0u8, "displaced +4m"),
        (3.0, 1u8, "displaced +3m & Lifted"),
        (-2.5, 2u8, "displaced -2.5m & KnockdownProne"),
    ] {
        let moved = base_scene
            .with_offsets_and_poses(&[wfsim_engine::rules::geometry::Vec3([offset_x, 0.0, 0.0])], &[pose_code])
            .expect(label);
        let flight = moved.trace(true, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &eligible, None);
        assert!(
            !flight.impacts.is_empty(),
            "{label}: 100% weakpoint aim must track displaced/posed target instead of missing"
        );
        assert_eq!(flight.impacts[0].body, 0, "{label}");
        assert_eq!(flight.impacts[0].part, 1, "{label} must hit HEAD weakpoint under 100% weakpoint aim");
    }

    // 3. Melee Vortex in official 5x5 3D melee formation: killing Magnetic-afflicted enemies pulls outer 5x5 ranks into melee sweep reach.
    let mut mv_req = benchmarks::scenario_for(&ruler_scenario, "furax_wraith");
    mv_req["weapon"] = json!("furax_wraith");
    mv_req["mode"] = json!("slide");
    mv_req["mods"] = json!([
        "seismic_palm",
        "primed_pressure_point",
        "magnetic_rush",
        "voltaic_strike",
        "vicious_frost",
        "weeping_wounds",
        "primed_fury"
    ]);
    mv_req["arcane"] = json!(["melee_vortex"]);
    mv_req["enemy"] = json!("corrupted_heavy_gunner");
    mv_req["eximus"] = json!(false);
    if let Some(arr) = mv_req["formation"].as_array_mut() {
        for entry in arr {
            entry["eximus"] = json!(false);
        }
    }
    mv_req["level"] = json!(25);
    mv_req["steel_path"] = json!(false);
    mv_req["duration"] = json!(20.0);
    mv_req["runs"] = json!(8);
    mv_req["seed"] = json!(19);

    let mut none_req = mv_req.clone();
    none_req["arcane"] = json!(["none"]);
    let mv_out = crate::simulate::simulate_json(&mv_req);
    let none_out = crate::simulate::simulate_json(&none_req);
    assert_eq!(mv_out["ok"], true, "{mv_out}");
    assert_eq!(none_out["ok"], true, "{none_out}");
    let mv_kpm = mv_out["score"].as_f64().unwrap();
    let none_kpm = none_out["score"].as_f64().unwrap();
    assert!(
        mv_kpm > none_kpm * 3.0,
        "Melee Vortex must pull 5x5 enemies into 3D melee sweep reach: vortex={mv_kpm:.2} vs none={none_kpm:.2}"
    );
    assert!(!base_scene.resists_push_pull(0));
    let mut thrax_single = request("vectis_prime", 1, false);
    thrax_single["enemy"] = json!("thrax_centurion");
    thrax_single["scene_3d"] = json!({"preset": "source_standard"});
    assert!(params(&thrax_single).scene_3d.as_ref().unwrap().resists_push_pull(0));
}

#[test]
fn stagger_panic_poses_radial_blast_impulse_and_player_self_stagger() {
    // 1. 3D Stagger (`3`), BigStagger (`4`), and StunPanic (`5`) hitbox poses + raised-arm frontal occlusion:
    let mut single = request("vectis_prime", 1, false);
    single["enemy"] = json!("corrupted_heavy_gunner");
    single["scene_3d"] = json!({"preset": "source_standard"});
    single["weakpoint_aim_pct"] = json!(100);
    single["headshot_pct"] = json!(100);
    let p_single = params(&single);
    let base_scene = p_single.scene_3d.as_ref().expect("3d scene");
    let eligible = [true];
    let zero_off = [wfsim_engine::rules::geometry::Vec3([0.0, 0.0, 0.0])];

    let standing_flight = base_scene.trace(true, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &eligible, None);
    for (pose_code, label) in [(3u8, "Stagger"), (4u8, "BigStagger")] {
        let posed = base_scene.with_offsets_and_poses(&zero_off, &[pose_code]).expect(label);
        let flight = posed.trace(true, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &eligible, None);
        assert!(
            flight.head_anchor.minus(standing_flight.head_anchor).length() > 0.05,
            "{label} must physically shift the 3D head hitbox away from standing"
        );
        assert!(!flight.impacts.is_empty(), "{label} must be tracked by 100% weakpoint aim");
        assert_eq!(flight.impacts[0].part, 1, "{label} un-occluded head shot lands on HEAD");
    }

    // Pose 5 (`StunPanic`, Heat panic / Electricity convulsion): enemy hunches forward and raises forearm across lower-right face.
    // Under `100%` weakpoint aim, the reticle locks onto the exposed upper-left region of the HEAD capsule so pinpoint shots
    // still land 100% weakpoint headshots (`part == 1`), while high-spread shotgun cones naturally scatter some pellets onto the
    // raised forearm (`proxy == 3`)!
    let panic_scene = base_scene.with_offsets_and_poses(&zero_off, &[5]).expect("StunPanic");
    let panic_pinpoint = panic_scene.trace(true, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &eligible, None);
    assert!(
        panic_pinpoint.head_anchor.minus(standing_flight.head_anchor).length() > 0.05,
        "StunPanic hunches the head forward/down and selects exposed weakpoint anchor"
    );
    assert_eq!(panic_pinpoint.impacts.len(), 1, "frontal shot hits the enemy once");
    assert_eq!(
        panic_pinpoint.impacts[0].part, 1,
        "100% weakpoint aim finds exposed HEAD region around raised forearm on StunPanic"
    );

    // Crowd weakpoint priority: in a 5x5 crowd, when a neighbour is pulled directly in front of Body 0
    // eclipsing Body 0's head, `100%` weakpoint aim locks onto the frontmost blocker's exposed HEAD weakpoint (`part == 1`)
    // rather than shooting into the blocker's torso!
    let mut crowd_req = request("vectis_prime", 5, false);
    crowd_req["enemy"] = json!("corrupted_heavy_gunner");
    crowd_req["scene_3d"] = json!({"preset": "source_standard"});
    crowd_req["weakpoint_aim_pct"] = json!(100);
    crowd_req["headshot_pct"] = json!(100);
    let p_crowd = params(&crowd_req);
    let crowd_base = p_crowd.scene_3d.as_ref().expect("5x5 3d scene");
    let root0 = crowd_base.root(0);
    let root1 = crowd_base.root(1);
    let mut crowd_offsets = vec![wfsim_engine::rules::geometry::Vec3([0.0, 0.0, 0.0]); crowd_base.body_count()];
    // Place Body 1 directly 0.8 m in front of Body 0 along the camera-to-Body-0 line.
    crowd_offsets[1] = wfsim_engine::rules::geometry::Vec3([
        root0.0[0] - root1.0[0],
        root0.0[1] - root1.0[1],
        (root0.0[2] - 0.8) - root1.0[2],
    ]);
    let crowd_posed = crowd_base.with_offsets_and_poses(&crowd_offsets, &[]).expect("crowd posed");
    let crowd_elig = vec![true; crowd_base.body_count()];
    let crowd_flight = crowd_posed.trace(true, 0.0, 0.0, None, None, 0.0, false, false, 0.0, 100.0, &crowd_elig, None);
    assert!(!crowd_flight.impacts.is_empty(), "crowd shot must hit frontmost target");
    assert_eq!(
        crowd_flight.impacts[0].part, 1,
        "100% weakpoint aim re-aims onto frontmost pulled blocker's HEAD weakpoint instead of body-blocking on torso"
    );

    // 2. Client-parsed `radial_impulse` metadata on AoE launchers:
    let bramma_impulse = wfsim_engine::data::unified_3d::radial_impulse_spec("kuva_bramma").expect("kuva_bramma radial_impulse");
    assert_eq!(bramma_impulse.self_tiers.as_ref(), &[2, 3]);
    assert!(bramma_impulse.horiz_impulse >= 150.0);

    // 3. Player Radial Self-Stagger & Prototype `Primed Sure Footed` / Warframe Knockdown Resistance ecosystem:
    // Kuva Bramma + Primed Firestorm (blast radius ~11.95 m > 10 m) at 10 m detonates inside its own blast radius.
    // - Default Prototype Warframe (`wielder: None`) seats Primed Sure Footed (+100% knockdown resistance) -> 0 downtime.
    // - Bare Excalibur (`wielder: { frame: "excalibur" }`) has 0% resistance -> suffers real self-knockdown downtime.
    // - Excalibur + Primed Sure Footed, or grounded Atlas passive -> 0 downtime.
    // - Excalibur + Handspring, or weapon Cautious Shot -> mitigates self-stagger downtime.
    let mk_bramma = |wielder: Option<serde_json::Value>, weapon_mods: &[&str]| {
        let mut req = request("kuva_bramma", 1, false);
        req["mode"] = json!("charged");
        req["mods"] = json!(weapon_mods);
        req["enemy"] = json!("corrupted_heavy_gunner");
        req["level"] = json!(180);
        req["steel_path"] = json!(true);
        req["scene_3d"] = json!({"preset": "source_standard", "placement": {"kind": "center_distance", "distance": 5.0}});
        req["duration"] = json!(12.0);
        req["runs"] = json!(4);
        req["seed"] = json!(23);
        if let Some(w) = wielder {
            req["wielder"] = w;
        }
        let out = crate::simulate::simulate_json(&req);
        assert_eq!(out["ok"], true, "{out}");
        (
            out["downtime"].as_f64().unwrap(),
            out["shots"].as_f64().unwrap(),
        )
    };

    let (dt_proto, shots_proto) = mk_bramma(None, &["primed_firestorm"]);
    let (dt_bare_excal, shots_bare_excal) = mk_bramma(Some(json!({"frame": "excalibur"})), &["primed_firestorm"]);
    let (dt_psf_excal, shots_psf_excal) = mk_bramma(
        Some(json!({"frame": "excalibur", "exilus": {"id": "primed_sure_footed"}})),
        &["primed_firestorm"],
    );
    let (dt_atlas, shots_atlas) = mk_bramma(Some(json!({"frame": "atlas"})), &["primed_firestorm"]);
    let (dt_handspring, shots_handspring) = mk_bramma(
        Some(json!({"frame": "excalibur", "exilus": {"id": "handspring"}})),
        &["primed_firestorm"],
    );
    let (dt_cautious, shots_cautious) = mk_bramma(
        Some(json!({"frame": "excalibur"})),
        &["primed_firestorm", "cautious_shot"],
    );

    assert!(
        dt_bare_excal > dt_proto + 1.5 && shots_bare_excal < shots_proto * 0.65,
        "unmodded Excalibur inside 11.95 m blast must suffer self-stagger downtime: dt_bare={dt_bare_excal:.2} vs dt_proto={dt_proto:.2}, shots_bare={shots_bare_excal:.1} vs proto={shots_proto:.1}"
    );
    assert!((dt_psf_excal - dt_proto).abs() < 1e-6, "Excalibur + Primed Sure Footed matches Prototype (zero self-stagger)");
    assert!((dt_atlas - dt_proto).abs() < 1e-6, "grounded Atlas passive matches Prototype (zero self-stagger)");
    assert!((shots_psf_excal - shots_proto).abs() < 1e-6);
    assert!((shots_atlas - shots_proto).abs() < 1e-6);
    assert!(
        dt_handspring < dt_bare_excal && shots_handspring > shots_bare_excal,
        "Handspring (+160% recovery) shortens knockdown downtime: dt_hs={dt_handspring:.2}/shots={shots_handspring:.1} vs bare={dt_bare_excal:.2}/shots={shots_bare_excal:.1}"
    );
    assert!(
        shots_cautious > shots_bare_excal || dt_cautious < dt_bare_excal,
        "Cautious Shot steps down self-stagger severity: dt_cs={dt_cautious:.2}/shots={shots_cautious:.1} vs bare={dt_bare_excal:.2}/shots={shots_bare_excal:.1}"
    );
}

#[test]
fn irradiate_distinguishes_link_damage_from_status_propagation() {
    use wfsim_engine::record::Origin;
    let rad = json!({"statuses":{"radiation":{"stacks":10,"seconds":15.}}});
    for spatial in [false, true] {
        for primary in [false, true] {
            let mut v = request("tenet_cycron", 1, false);
            v["arcane"] = json!(["secondary_irradiate"]);
            v["headshot_pct"] = json!(0.);
            v["target_at"] = json!([0., 5.]);
            v["formation"] = json!([
                {"id":"left","at":[-3.,5.]},
                {"id":"branch","at":[6.,5.],"starting_conditions":rad},
                {"id":"outside","at":[9.,5.]}
            ]);
            if primary { v["starting_conditions"] = rad.clone(); }
            if spatial {
                v["scene_3d"] = json!({"preset":"source_default","placement":{"kind":"supplied"}});
            } else {
                v.as_object_mut().unwrap().remove("scene_3d");
            }
            let mut p = params(&v);
            p.spread = None;
            p.forced_procs = vec![wfsim_engine::rules::damage::DamageType::Heat];
            let log = record(&p);
            let damage = |b, origin| log.events().iter().filter_map(move |event| match &event.kind {
                Kind::Damage(hit) if event.subject == Some(b) && hit.origin == origin => Some(hit),
                _ => None,
            });
            assert!(damage(1, Origin::Chain).next().is_some());
            assert!(damage(2, Origin::Chain).next().is_some());
            assert!(damage(3, Origin::Chain).next().is_none());
            if primary {
                assert!(
                    damage(3, Origin::Echo).next().is_none(),
                    "primary at 10 Rad occupies the single conditional slot and suppresses branch echo"
                );
            } else {
                let far = damage(3, Origin::Echo).next().expect("branch reaches its outer neighbour when primary is unirradiated");
                assert!(!far.procs.is_empty(), "branch echo copies the triggering hit's procs");
            }
            assert_eq!(damage(1, Origin::Echo).next().is_some(), primary);
        }
    }
}

#[test]
fn standard_dummy_geometry_and_respawn_retarget_coverage() {
    // 1. Standard Scientific Dummy geometry can be attached to any enemy's stat block
    // via `scene_3d.enemy_model: "standard_dummy"`, with clean round coordinates.
    let mut thrax_on_dummy = json!({
        "weapon": "soma_prime",
        "mods": [],
        "enemy": "thrax_centurion",
        "level": 100,
        "steel_path": false,
        "duration": 5.0,
        "runs": 1,
        "seed": 42,
        "weakpoint_aim_pct": 0.0,
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "center_distance", "distance": 10.0 }
        }
    });
    let p_thrax = params(&thrax_on_dummy);
    let scene = p_thrax.scene_3d.as_ref().expect("standard_dummy scene_3d");
    let enemy = &scene.input().enemies[0];
    assert_eq!(enemy.controller.radius, 0.25);
    assert_eq!(enemy.controller.height, 1.3);
    assert_eq!(enemy.controller.scale, 1.0);
    assert!((enemy.steering_center.0[1] - 1.25).abs() < 1e-9);
    assert!((enemy.candidate_anchor.0[1] - 1.65).abs() < 1e-9);
    let res_thrax = crate::simulate::simulate_json(&thrax_on_dummy);
    assert_eq!(res_thrax["ok"], true, "{res_thrax}");

    // 2. 1-HP custom dummy with 5.0 s per-body respawn cooldown + 0.25 s retarget delay:
    // supports full 25x25 = 625-body formations and responds cleanly to coverage mods.
    let one_hp_dummy = json!({
        "id": "custom:standard_dummy_1hp",
        "name": "Standard Dummy (1 HP)",
        "synthetic": true,
        "faction": "unknown",
        "scaling_faction": "unaffiliated",
        "can_be_eximus": false,
        "status_immunities": [],
        "stats": { "base_level": 1, "health": 1, "shield": 0, "armor": 0, "overguard": 0, "affinity": 0 },
        "body_parts": [
            { "name": "body", "multiplier": 1.0, "is_head": false, "crit_bonus": false },
            { "name": "head", "multiplier": 3.0, "is_head": true, "crit_bonus": true }
        ]
    });
    let mut formation = Vec::with_capacity(624);
    for row in 0..25 {
        for col in -12i32..=12i32 {
            if row == 0 && col == 0 {
                continue;
            }
            formation.push(json!({ "at": [col as f64 * 3.0, 10.0 + row as f64 * 3.0] }));
        }
    }
    let make_cov = |weapon: &str, mods: Value| {
        json!({
            "weapon": weapon,
            "mods": mods,
            "arcane": "none",
            "enemy": "custom:standard_dummy_1hp",
            "custom_enemies": [one_hp_dummy.clone()],
            "level": 1,
            "steel_path": false,
            "duration": 30.0,
            "runs": 2,
            "seed": 12648430,
            "infinite_ammo": true,
            "aiming": true,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "miss_pct": 0.0,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": formation,
            "respawn_cooldown_seconds": 5.0,
            "retarget_delay_seconds": 0.25,
            "scene_3d": {
                "preset": "source_standard",
                "enemy_model": "standard_dummy",
                "placement": { "kind": "supplied" }
            }
        })
    };

    let soma_base = crate::simulate::simulate_json(&make_cov("soma_prime", json!([])));
    let soma_pt = crate::simulate::simulate_json(&make_cov("soma_prime", json!(["primed_shred"])));
    assert_eq!(soma_base["ok"], true, "{soma_base}");
    assert_eq!(soma_pt["ok"], true, "{soma_pt}");
    let kpm_soma_base = soma_base["score"].as_f64().unwrap();
    let kpm_soma_pt = soma_pt["score"].as_f64().unwrap();
    assert!(
        kpm_soma_base > 100.0 && kpm_soma_base <= 260.0,
        "single-target hitscan should be retarget-bounded, got {kpm_soma_base}"
    );
    assert!(
        kpm_soma_pt > kpm_soma_base * 1.2,
        "Primed Shred punch-through must raise coverage KPM: {kpm_soma_base} -> {kpm_soma_pt}"
    );

    let ocucor_short = crate::simulate::simulate_json(&make_cov("ocucor", json!(["sentient_surge"])));
    let ocucor_long = crate::simulate::simulate_json(&make_cov("ocucor", json!(["sentient_surge", "ruinous_extension"])));
    assert_eq!(ocucor_short["ok"], true, "{ocucor_short}");
    assert_eq!(ocucor_long["ok"], true, "{ocucor_long}");
    let kpm_short = ocucor_short["score"].as_f64().unwrap();
    let kpm_long = ocucor_long["score"].as_f64().unwrap();
    assert!(
        kpm_long > kpm_short * 1.25,
        "Ruinous Extension must raise Ocucor coverage KPM once inner ring respawns on 5s cooldown: {kpm_short} -> {kpm_long}"
    );

    // 3. Headshot aim on standard_dummy hits the y = 1.65 m head sphere cleanly.
    thrax_on_dummy["weakpoint_aim_pct"] = json!(100.0);
    thrax_on_dummy["headshot_pct"] = json!(100.0);
    let head_res = crate::simulate::simulate_json(&thrax_on_dummy);
    assert_eq!(head_res["ok"], true, "{head_res}");
    assert!(
        head_res["headshot_rate"].as_f64().unwrap() > 0.85,
        "100% weakpoint aim on standard_dummy must land headshots cleanly, got {}",
        head_res["headshot_rate"]
    );
}

#[test]
fn aimed_part_recoil_spring_responds_monotonically_and_covers_all_firearm_slots() {
    let one_hp_dummy = json!({
        "id": "custom:standard_dummy_1hp",
        "name": "Standard Dummy (1 HP)",
        "synthetic": true,
        "faction": "unknown",
        "scaling_faction": "unaffiliated",
        "can_be_eximus": false,
        "status_immunities": [],
        "stats": { "base_level": 1, "health": 1, "shield": 0, "armor": 0, "overguard": 0, "affinity": 0 },
        "body_parts": [
            { "name": "body", "multiplier": 1.0, "is_head": false, "crit_bonus": false },
            { "name": "head", "multiplier": 3.0, "is_head": true, "crit_bonus": true }
        ],
        "hit_proxies": [{ "weakness": 1.0, "damage_multiplier": 2.0 }, { "weakness": 0.05 }]
    });
    let mut formation = Vec::new();
    for row in 0..7 {
        for col in -3..=3 {
            if row == 0 && col == 0 {
                continue;
            }
            formation.push(json!({ "at": [col as f64 * 3.0, 10.0 + row as f64 * 3.0] }));
        }
    }
    let make_req = |weapon: &str, mods: Value, mode: &str| {
        json!({
            "weapon": weapon,
            "mods": mods,
            "arcane": ["none"],
            "enemy": "custom:standard_dummy_1hp",
            "custom_enemies": [one_hp_dummy.clone()],
            "level": 1,
            "steel_path": false,
            "duration": 45.0,
            "runs": 2,
            "seed": 12648430,
            "infinite_ammo": true,
            "aiming": true,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "miss_pct": 0.0,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": formation,
            "respawn_cooldown_seconds": 5.0,
            "retarget_delay_seconds": 0.25,
            "recoil_mode": mode,
            "scene_3d": {
                "preset": "source_standard",
                "enemy_model": "standard_dummy",
                "placement": { "kind": "supplied" }
            }
        })
    };

    // Kuva Hek responds strictly monotonically to -60% and -90% recoil mods under aimed_part.
    let hek_base = crate::simulate::simulate_json(&make_req(
        "kuva_hek",
        json!(["galvanized_hell", "shotgun_barrage", "scattered_justice"]),
        "aimed_part",
    ));
    let hek_cb = crate::simulate::simulate_json(&make_req(
        "kuva_hek",
        json!(["galvanized_hell", "shotgun_barrage", "scattered_justice", "counterbalance"]),
        "aimed_part",
    ));
    let hek_pcb = crate::simulate::simulate_json(&make_req(
        "kuva_hek",
        json!(["galvanized_hell", "shotgun_barrage", "scattered_justice", "primed_counterbalance"]),
        "aimed_part",
    ));
    let k0 = hek_base["score"].as_f64().unwrap();
    let k60 = hek_cb["score"].as_f64().unwrap();
    let k90 = hek_pcb["score"].as_f64().unwrap();
    assert!(
        k0 < k60 && k60 < k90,
        "Kuva Hek aimed_part KPM must rise monotonically with recoil reduction: {k0} < {k60} < {k90}"
    );

    // Magnus Prime at 0% weakpoint aim under aimed_part sharply suppresses recoil-induced
    // headshots compared to uncompensated fire.
    let magnus_aimed = crate::simulate::simulate_json(&make_req(
        "magnus_prime",
        json!(["galvanized_diffusion", "gunslinger"]),
        "aimed_part",
    ));
    let magnus_uncomp = crate::simulate::simulate_json(&make_req(
        "magnus_prime",
        json!(["galvanized_diffusion", "gunslinger"]),
        "uncompensated",
    ));
    assert_eq!(magnus_aimed["ok"], true, "{magnus_aimed}");
    assert_eq!(magnus_uncomp["ok"], true, "{magnus_uncomp}");
    let hs_aimed = magnus_aimed["headshot_rate"].as_f64().unwrap();
    let hs_uncomp = magnus_uncomp["headshot_rate"].as_f64().unwrap();
    assert!(
        hs_aimed < 0.05 && hs_aimed < hs_uncomp * 0.5,
        "aimed_part at 0% weakpoint aim must suppress recoil-induced headshots: aimed={hs_aimed} uncomp={hs_uncomp}"
    );

    // Every firearm slot (primary, secondary, archgun, exalted, kitgun, incarnon) carries native springs.
    for (weapon, mode) in [
        ("kuva_hek", None),
        ("rauta_prime", None),
        ("epitaph_prime", None),
        ("mausolon", None),
        ("dex_pixia", None),
        ("catchmoon_primary", None),
        ("boar_prime", Some("incarnon")),
    ] {
        let mut req = json!({
            "weapon": weapon,
            "mods": [],
            "arcane": ["none"],
            "enemy": "corrupted_heavy_gunner",
            "level": 100,
            "duration": 5.0,
            "runs": 1,
            "aiming": true,
        });
        if let Some(m) = mode {
            req["mode"] = json!(m);
        }
        let p = params(&req);
        assert!(
            p.recoil_runtime.and_then(|r| r.spring_for(true, 0.0)).is_some(),
            "{weapon} ({mode:?}) must expose a native RotationSpring"
        );
    }
}

#[test]
fn infinite_health_records_reload_drain_without_halting_coda_hema() {
    let base = |infinite_health: bool| {
        json!({
            "weapon": "coda_hema",
            "mods": ["necrophagic_vigor", "vile_acceleration"],
            "arcane": ["none"],
            "enemy": "corrupted_heavy_gunner",
            "level": 100,
            "wf_health": 300.0,
            "duration": 60.0,
            "runs": 1,
            "seed": 7,
            "infinite_ammo": true,
            "infinite_health": infinite_health,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "target_at": [0.0, 5.0],
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        })
    };
    let inf_r = fight::run_once(&params(&base(true)), &mut wfsim_engine::rules::rng::Rng::new(7));
    let fin_r = fight::run_once(&params(&base(false)), &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(
        inf_r.shots > fin_r.shots * 2,
        "infinite_health must keep firing instead of halting on empty HP: inf={} fin={}",
        inf_r.shots,
        fin_r.shots
    );
    assert!(
        inf_r.incoming.reload_health_paid > fin_r.incoming.reload_health_paid * 2.0,
        "infinite_health must record full health drain: inf={} fin={}",
        inf_r.incoming.reload_health_paid,
        fin_r.incoming.reload_health_paid
    );
}

#[test]
fn radial_headshot_multiplier_and_stagger_head_shake() {
    use wfsim_engine::record::{Kind, Origin};

    // 1. Laetum Incarnon + Caput Mortuum (+50%) + Secondary Deadhead (+30%):
    // On an unshielded neutral target (Crewman, 0 shields, 0 armor), a standing headshot pops:
    //   Direct: 100 * 3.0 (HEAD) * 1.8 (WEAPON_HEADSHOT_MULTIPLIER) = 540
    //   Radial: 300 * 1.0 (3x rolled back) * 1.8 (preserved from 0x15083c1) = 540
    // A standing bodyshot pops:
    //   Direct: 100 * 1.0 = 100
    //   Radial: 300 * 1.0 = 300
    let mk_laetum_single = |aim_head: bool| {
        let req = json!({
            "weapon": "laetum",
            "form": "incarnon",
            "evolutions": ["laetum_evo1_incarnon_form", "laetum_caput_mortuum"],
            "evolutions_as_given": true,
            "mods": [],
            "arcane": ["secondary_deadhead"],
            "enemy": "crewman",
            "level": 1,
            "duration": 1.0,
            "runs": 1,
            "seed": 11,
            "headshot_pct": if aim_head { 100.0 } else { 0.0 },
            "weakpoint_aim_pct": if aim_head { 100.0 } else { 0.0 },
            "recoil": "off",
            "scene_3d": { "preset": "source_standard" }
        });
        let mut p = params(&req);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.base_crit_chance = 0.0;
        p.unmodded_crit_chance = 0.0;
        p.critical_inputs = None;
        if let Some(rad) = p.radial.as_mut() {
            rad.crit_chance = 0.0;
            rad.base_crit_chance = 0.0;
            rad.critical_inputs = None;
            rad.status_chance = 0.0;
            rad.base_status_chance = 0.0;
        }
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        // Disable pre-combat Deadhead stacks so base damage stays 100 / 300 (testing only passive +30% HS).
        for b in &mut p.arcane.buffs {
            b.initial_stacks = 0;
        }
        p
    };

    let head_p = mk_laetum_single(true);
    let head_rec = fight::record(&head_p, 11, 0.0, 0.5, 200, 0);
    let first_pair = |rec: &wfsim_engine::record::Record| -> (f64, f64) {
        let mut direct = None;
        let mut radial = None;
        for e in rec.events() {
            if let Kind::Damage(d) = &e.kind {
                if d.origin != Origin::Own { continue; }
                if d.radial && radial.is_none() {
                    radial = Some(d.raw);
                } else if !d.radial && direct.is_none() {
                    direct = Some(d.raw);
                }
            }
        }
        (direct.expect("direct hit"), radial.expect("radial hit"))
    };
    let (h_dir, h_rad) = first_pair(&head_rec);
    assert!((h_dir - 540.0).abs() < 0.5, "Laetum Incarnon headshot direct must be 540, got {h_dir}");
    assert!((h_rad - 540.0).abs() < 0.5, "Laetum Incarnon headshot radial must be 540 (300 * 1.8), got {h_rad}");

    let body_p = mk_laetum_single(false);
    let body_rec = fight::record(&body_p, 11, 0.0, 0.5, 200, 0);
    let (b_dir, b_rad) = first_pair(&body_rec);
    assert!((b_dir - 100.0).abs() < 0.5, "Laetum Incarnon bodyshot direct must be 100, got {b_dir}");
    assert!((b_rad - 300.0).abs() < 0.5, "Laetum Incarnon bodyshot radial must be 300, got {b_rad}");

    // 1b. Universal radial rule: non-Laetum AoE weapon (Acceltra Prime + Primary Deadhead)
    // also retains WEAPON_HEADSHOT_MULTIPLIER (+30%) on HEAD-anchored radial blasts and 1.0x on TORSO.
    let mk_acceltra = |aim_head: bool| {
        let req = json!({
            "weapon": "acceltra_prime",
            "mods": [],
            "arcane": ["primary_deadhead"],
            "enemy": "crewman",
            "level": 1,
            "duration": 1.0,
            "runs": 1,
            "seed": 11,
            "headshot_pct": if aim_head { 100.0 } else { 0.0 },
            "weakpoint_aim_pct": if aim_head { 100.0 } else { 0.0 },
            "recoil": "off",
            "scene_3d": { "preset": "source_standard" }
        });
        let mut p = params(&req);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.base_crit_chance = 0.0;
        p.unmodded_crit_chance = 0.0;
        p.critical_inputs = None;
        if let Some(rad) = p.radial.as_mut() {
            rad.crit_chance = 0.0;
            rad.base_crit_chance = 0.0;
            rad.critical_inputs = None;
            rad.status_chance = 0.0;
            rad.base_status_chance = 0.0;
        }
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        for b in &mut p.arcane.buffs {
            b.initial_stacks = 0;
        }
        p
    };
    let (_, acc_h_rad) = first_pair(&fight::record(&mk_acceltra(true), 11, 0.0, 0.5, 200, 0));
    let (_, acc_b_rad) = first_pair(&fight::record(&mk_acceltra(false), 11, 0.0, 0.5, 200, 0));
    assert!(
        (acc_h_rad / acc_b_rad - 1.3).abs() < 0.02,
        "Acceltra Prime radial on HEAD must scale by Deadhead 1.3x: head={acc_h_rad}, body={acc_b_rad}"
    );

    // 1c. Radial Electricity proc anchored on HEAD inherits HEAD landing (1.8x) while radial kills
    // never stack Secondary Deadhead (`IgnoreHitTypes = { DHT_RADIAL }`).
    let mut elec_h = mk_laetum_single(true);
    if let Some(rad) = elec_h.radial.as_mut() {
        rad.forced_procs = wfsim_engine::rules::damage::ForcedProcs::from_names(["electricity"]);
    }
    let mut elec_b = mk_laetum_single(false);
    if let Some(rad) = elec_b.radial.as_mut() {
        rad.forced_procs = wfsim_engine::rules::damage::ForcedProcs::from_names(["electricity"]);
    }
    let first_elec_tick = |p: &wfsim_engine::fight::FightParams| -> f64 {
        let rec = fight::record(p, 11, 0.0, 0.5, 200, 0);
        rec.events()
            .iter()
            .find_map(|e| match &e.kind {
                Kind::Damage(d) if d.dtype == wfsim_engine::rules::damage::DamageType::Electricity => Some(d.raw),
                _ => None,
            })
            .expect("radial electricity tick")
    };
    let tick_h = first_elec_tick(&elec_h);
    let tick_b = first_elec_tick(&elec_b);
    // Native radial Electricity seed uses post-rollback DamageData+0x60 (300*1.8 = 540) plus the
    // 1.0f group-node initializer, then the HEAD-anchored tick applies WEAPON_HEADSHOT_MULTIPLIER
    // again: 0.5 * (1 + 540) * 1.8 = 486.9 vs 0.5 * (1 + 300) = 150.5 on body.
    assert!((tick_b - 150.5).abs() < 0.05, "radial body Electricity tick must be 150.5, got {tick_b}");
    assert!(
        (tick_h - 486.9).abs() < 0.05,
        "radial HEAD Electricity tick must be 486.9 (0.5 * (1 + 540) * 1.8), got {tick_h}"
    );

    let mut rad_kill_p = mk_laetum_single(true);
    // 550 HP: direct 540 leaves 10 HP, radial 540 scores the killing blow on HEAD.
    rad_kill_p.foe.base_health = 550.0;
    let rad_kill_rec = fight::record(&rad_kill_p, 11, 0.0, 0.5, 200, 0);
    let deadhead_stacked = rad_kill_rec.events().iter().any(|e| match &e.kind {
        Kind::Damage(d) if d.radial => d.buffs.iter().any(|&(stacks, _)| stacks > 0),
        _ => false,
    });
    assert!(!deadhead_stacked, "radial HEAD kill must not stack Secondary Deadhead");

    // 2. Verify full DE reaction pose catalog:
    //    - 8-phase Stagger / BigStagger / HeatPanic / ElecStun oscillation,
    //    - directional blast yaw (front pitches -Z, rear pitches +Z),
    //    - 3-phase Knockdown Fall (48..=55) -> Prone (2) -> GetUp (56..=63) smooth head descent/ascent,
    //    - LiftedBounce (64..=71) vertical spring envelope, RagdollAirborne (72..=79),
    //    - static Sleep (6) lowered head and Blind/Stunned (7).
    let base_scene = head_p.scene_3d.as_ref().expect("3d scene");
    let zero = [wfsim_engine::rules::geometry::Vec3([0.0, 0.0, 0.0])];
    let stand_head = base_scene.body_part_origin(0, 1);
    for (base_code, label) in [
        (16u8, "Stagger"),
        (24u8, "BigStagger"),
        (32u8, "HeatPanic"),
        (40u8, "ElecStun"),
    ] {
        let mut xs = Vec::new();
        for ph in 0..8u8 {
            let s = base_scene.with_offsets_and_poses(&zero, &[base_code + ph]).expect(label);
            let h = s.body_part_origin(0, 1);
            xs.push(h.0[0] - stand_head.0[0]);
        }
        let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            max_x - min_x > 0.08,
            "{label} must oscillate HEAD laterally across 8 phases: xs={xs:?}"
        );
    }

    // Directional BigStagger: frontal (26) vs rear (106) pitch head in opposite Z directions.
    let front_z = base_scene.with_offsets_and_poses(&zero, &[26]).unwrap().body_part_origin(0, 1).0[2] - stand_head.0[2];
    let rear_z = base_scene.with_offsets_and_poses(&zero, &[106]).unwrap().body_part_origin(0, 1).0[2] - stand_head.0[2];
    assert!(
        front_z * rear_z < -0.02,
        "frontal and rear BigStagger must pitch HEAD in opposite Z directions: front_z={front_z}, rear_z={rear_z}"
    );

    // 3-phase Knockdown Fall (48..=55) -> Prone (2) -> GetUp (56..=63): monotonic Y descent & ascent.
    let fall_start_y = base_scene.with_offsets_and_poses(&zero, &[48]).unwrap().body_part_origin(0, 1).0[1];
    let fall_mid_y = base_scene.with_offsets_and_poses(&zero, &[51]).unwrap().body_part_origin(0, 1).0[1];
    let prone_y = base_scene.with_offsets_and_poses(&zero, &[2]).unwrap().body_part_origin(0, 1).0[1];
    let getup_mid_y = base_scene.with_offsets_and_poses(&zero, &[59]).unwrap().body_part_origin(0, 1).0[1];
    let getup_end_y = base_scene.with_offsets_and_poses(&zero, &[63]).unwrap().body_part_origin(0, 1).0[1];
    assert!(
        fall_start_y > fall_mid_y && fall_mid_y > prone_y && prone_y < getup_mid_y && getup_mid_y < getup_end_y,
        "3-phase Knockdown must descend smoothly then ascend: {fall_start_y:.2} -> {fall_mid_y:.2} -> {prone_y:.2} -> {getup_mid_y:.2} -> {getup_end_y:.2}"
    );

    // LiftedBounce (64..=71) vertical spring envelope (`[-0.10, +0.60] m`), RagdollAirborne (72..=79), Sleep (6), Blind (7).
    let lift_ys: Vec<f64> = (64u8..=71)
        .map(|code| base_scene.with_offsets_and_poses(&zero, &[code]).unwrap().body_part_origin(0, 1).0[1])
        .collect();
    let lift_span = lift_ys.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - lift_ys.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(lift_span > 0.55, "LiftedBounce must oscillate vertically by >0.55 m, got {lift_span:.3}");
    assert!(base_scene.with_offsets_and_poses(&zero, &[74]).is_some(), "RagdollAirborne must produce valid rigid pose");
    let sleep_y = base_scene.with_offsets_and_poses(&zero, &[6]).unwrap().body_part_origin(0, 1).0[1];
    assert!(sleep_y < stand_head.0[1] - 0.25, "Sleep must lower HEAD: sleep_y={sleep_y:.2} vs stand={:.2}", stand_head.0[1]);
    assert!(base_scene.with_offsets_and_poses(&zero, &[7]).is_some(), "Blind/Stunned must produce valid rigid pose");

    // 2b. Cold 1..=9 animSpeed slow clock: verify 9 Cold stacks stretch reaction duration 10x
    // and slow phase progression, while Knockdown uses rig-exact Humanoid vs Tenno durations.
    let kd_hum = wfsim_engine::data::unified_3d::knockdown_phase_durations(Some(0));
    let kd_crew = wfsim_engine::data::unified_3d::knockdown_phase_durations(Some(2));
    let kd_tenno = wfsim_engine::data::unified_3d::knockdown_phase_durations(Some(3));
    assert!(
        (kd_hum.0 - 1.50).abs() < 1e-4
            && (kd_crew.0 - 1.50).abs() < 1e-4
            && (kd_tenno.0 - 1.333_333).abs() < 1e-3
            && (kd_tenno.2 - 1.166_667).abs() < 1e-3,
        "KnockdownHandlerEx durations must match Humanoid (1.50 s) vs Tenno (1.333 s / 1.167 s): hum={kd_hum:?} crew={kd_crew:?} tenno={kd_tenno:?}"
    );
    let cold_slow_check = |cold_stacks: u32| {
        let mut req = json!({
            "weapon": "laetum",
            "form": "incarnon",
            "evolutions": ["laetum_evo1_incarnon_form", "laetum_caput_mortuum", "laetum_devouring_attrition"],
            "mods": ["hornet_strike", "galvanized_diffusion", "lethal_torrent"],
            "arcane": ["secondary_deadhead"],
            "enemy": "crewman",
            "level": 180,
            "steel_path": true,
            "duration": 6.0,
            "runs": 1,
            "seed": 17,
            "headshot_pct": 100.0,
            "weakpoint_aim_pct": 100.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 15.0 } }
        });
        if cold_stacks > 0 {
            req["starting_conditions"] = json!({"statuses": {"cold": {"stacks": cold_stacks, "seconds": 6.0}}});
        }
        let mut p = params(&req);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        let rec = fight::record(&p, 17, 0.0, 6.0, 50_000, 0);
        let (mut dir_n, mut dir_hs, mut rad_n, mut rad_hs) = (0u32, 0u32, 0u32, 0u32);
        for e in rec.events() {
            if let Kind::Damage(d) = &e.kind {
                if d.origin != Origin::Own { continue; }
                if d.radial {
                    rad_n += 1;
                    if d.layers.iter().any(|l| {
                        matches!(
                            l,
                            wfsim_engine::record::Layer::Mul {
                                factor: wfsim_engine::record::Factor::BodyPart,
                                value,
                                ..
                            } if *value > 1.01
                        )
                    }) {
                        rad_hs += 1;
                    }
                } else {
                    dir_n += 1;
                    if d.head { dir_hs += 1; }
                }
            }
        }
        (dir_n, dir_hs, rad_n, rad_hs)
    };

    // 3. Pure objective 3D flight-time head-shake (no artificial aim-lag):
    // At 15 m (0.375 s flight time for Laetum 40 m/s projectile), BigStagger/HeatPanic moves Crewman's
    // HEAD during projectile flight, objectively dropping direct AND radial 1.8x headshot rates vs
    // Overguard — while 9 Cold stacks (`animSpeed = 0.10x`) slow head-shake 10x and stabilize headshots!
    let (s_dn, s_dh, s_rn, s_rh) = cold_slow_check(0);
    let (c_dn, c_dh, c_rn, c_rh) = cold_slow_check(9);
    let run_og = || {
        let req = json!({
            "weapon": "laetum",
            "form": "incarnon",
            "evolutions": ["laetum_evo1_incarnon_form", "laetum_caput_mortuum", "laetum_devouring_attrition"],
            "mods": ["hornet_strike", "galvanized_diffusion", "lethal_torrent"],
            "arcane": ["secondary_deadhead"],
            "enemy": "crewman",
            "eximus": true,
            "level": 180,
            "steel_path": true,
            "duration": 6.0,
            "runs": 1,
            "seed": 17,
            "headshot_pct": 100.0,
            "weakpoint_aim_pct": 100.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 15.0 } }
        });
        let mut p = params(&req);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.foe.base_overguard = 1e9;
        let rec = fight::record(&p, 17, 0.0, 6.0, 50_000, 0);
        let (mut dir_n, mut dir_hs, mut rad_n, mut rad_hs) = (0u32, 0u32, 0u32, 0u32);
        for e in rec.events() {
            if let Kind::Damage(d) = &e.kind {
                if d.origin != Origin::Own { continue; }
                if d.radial {
                    rad_n += 1;
                    if d.layers.iter().any(|l| {
                        matches!(
                            l,
                            wfsim_engine::record::Layer::Mul {
                                factor: wfsim_engine::record::Factor::BodyPart,
                                value,
                                ..
                            } if *value > 1.01
                        )
                    }) {
                        rad_hs += 1;
                    }
                } else {
                    dir_n += 1;
                    if d.head { dir_hs += 1; }
                }
            }
        }
        (dir_n, dir_hs, rad_n, rad_hs)
    };
    let (og_dn, og_dh, og_rn, og_rh) = run_og();
    let s_dr = f64::from(s_dh) / f64::from(s_dn.max(1));
    let c_dr = f64::from(c_dh) / f64::from(c_dn.max(1));
    let og_dr = f64::from(og_dh) / f64::from(og_dn.max(1));
    let s_rr = f64::from(s_rh) / f64::from(s_rn.max(1));
    let c_rr = f64::from(c_rh) / f64::from(c_rn.max(1));
    let og_rr = f64::from(og_rh) / f64::from(og_rn.max(1));
    assert!(s_dn >= 20, "staggered Laetum should land sustained shots over 6 s, got {s_dn}");
    assert!(
        s_dr < og_dr,
        "objective flight-time stagger head-shake must reduce direct headshot rate vs Overguard: staggered={s_dh}/{s_dn}, og={og_dh}/{og_dn}"
    );
    assert!(
        s_rr < og_rr,
        "objective flight-time stagger head-shake must reduce radial 1.8x rate vs Overguard: staggered={s_rh}/{s_rn}, og={og_rh}/{og_rn}"
    );
    assert!(
        c_dr > s_dr && c_rr >= s_rr,
        "9 Cold stacks (0.10x animSpeed) must stabilize head-shake vs unchilled: cold_dir={c_dh}/{c_dn} vs unstagger_cold={s_dh}/{s_dn}, cold_rad={c_rh}/{c_rn} vs {s_rh}/{s_rn}"
    );
}

#[test]
fn primary_acuity_radial_takes_weakpoint_crit_chance_without_weakpoint_damage() {
    use wfsim_engine::record::Origin;
    let run_braton = |mods: &[&str]| {
        let req = json!({
            "weapon": "braton_prime",
            "form": "incarnon",
            "mods": mods,
            "enemy": "corrupted_heavy_gunner",
            "eximus": true,
            "level": 180,
            "steel_path": true,
            "duration": 6.0,
            "runs": 1,
            "seed": 31,
            "headshot_pct": 100.0,
            "weakpoint_aim_pct": 100.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
        });
        let mut p = params(&req);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.foe.base_overguard = 1e9;
        let rec = fight::record(&p, 31, 0.0, 6.0, 50_000, 0);
        let (mut rad_n, mut rad_tiers, mut rad_bp_max) = (0u32, 0u32, 0.0f64);
        let (mut dir_n, mut dir_bp_min) = (0u32, f64::INFINITY);
        for e in rec.events() {
            if let Kind::Damage(d) = &e.kind {
                if d.origin != Origin::Own {
                    continue;
                }
                let bp = d
                    .layers
                    .iter()
                    .find_map(|l| match l {
                        wfsim_engine::record::Layer::Mul {
                            factor: wfsim_engine::record::Factor::BodyPart,
                            value,
                            ..
                        } => Some(*value),
                        _ => None,
                    })
                    .unwrap_or(1.0);
                if d.radial {
                    rad_n += 1;
                    rad_tiers += d.crit_tier;
                    rad_bp_max = rad_bp_max.max(bp);
                } else {
                    dir_n += 1;
                    dir_bp_min = dir_bp_min.min(bp);
                }
            }
        }
        (
            rad_n,
            f64::from(rad_tiers) / f64::from(rad_n.max(1)),
            rad_bp_max,
            dir_n,
            dir_bp_min,
        )
    };
    let (bare_rn, bare_tier, bare_bp, _, bare_dir_bp) = run_braton(&[]);
    let (ac_rn, ac_tier, ac_bp, ac_dn, ac_dir_bp) = run_braton(&["primary_acuity"]);
    assert!(bare_rn >= 15 && ac_rn >= 15 && ac_dn >= 15);
    assert!(
        (bare_bp - 1.0).abs() < 1e-6 && (ac_bp - 1.0).abs() < 1e-6,
        "Primary Acuity must NOT add +350% weakpoint damage to radial blasts: bare_bp={bare_bp}, ac_bp={ac_bp}"
    );
    assert!(
        ac_dir_bp > bare_dir_bp * 2.5,
        "Primary Acuity must apply weakpoint damage to direct headshots: ac_dir_bp={ac_dir_bp} vs bare={bare_dir_bp}"
    );
    assert!(
        ac_tier > bare_tier + 0.8,
        "Primary Acuity must grant +350% weakpoint crit chance to radial nearest-weakpoint blasts: ac_tier={ac_tier:.2} vs bare={bare_tier:.2}"
    );
}

#[test]
fn peer_review_p0_and_p1_regressions_hold() {
    use wfsim_engine::record::Origin;
    // 1. P0-1: Multi-target retargeting stays locked onto living body 1 even when body 2 has an active 3D pose.
    let mut retarget_req = json!({
        "weapon": "braton_prime",
        "mods": [],
        "enemy": "corrupted_heavy_gunner",
        "eximus": false,
        "level": 1,
        "steel_path": false,
        "duration": 2.0,
        "runs": 1,
        "seed": 11,
        "weakpoint_aim_pct": 0.0,
        "headshot_pct": 0.0,
        "respawn_cooldown_seconds": 5.0,
        "retarget_delay_seconds": 0.0,
        "target_at": [0.0, 10.0],
        "formation": [
            { "id": "target_b", "at": [4.0, 10.0], "eximus": false },
            { "id": "posed_c", "at": [-4.0, 10.0], "eximus": false, "starting_conditions": { "statuses": { "knockdown": { "stacks": 1, "seconds": 4.0 } } } }
        ],
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "supplied" }
        }
    });
    let mut p_ret = params(&retarget_req);
    p_ret.foe.base_health = 1.0;
    p_ret.foe.base_shield = 0.0;
    p_ret.foe.base_armor = 0.0;
    p_ret.others[0].params.base_health = 1e9;
    p_ret.others[0].params.base_shield = 0.0;
    p_ret.others[0].params.base_armor = 0.0;
    p_ret.others[1].params.base_health = 1e9;
    let rec_ret = fight::record(&p_ret, 11, 0.0, 2.0, 20_000, 0);
    let hits_on = |idx: u16| {
        rec_ret
            .events()
            .iter()
            .filter(|e| e.subject == Some(idx) && matches!(e.kind, Kind::Damage(ref d) if d.origin == Origin::Own))
            .count()
    };
    let (hits_on_b0, hits_on_b1, hits_on_b2) = (hits_on(0), hits_on(1), hits_on(2));
    assert!(
        hits_on_b1 >= 5,
        "active pose on body 2 must not wipe aimed body 1 back to dead body 0: b0={hits_on_b0}, b1={hits_on_b1}, b2={hits_on_b2}, kills={}",
        rec_ret.events().iter().filter(|e| matches!(e.kind, Kind::Damage(ref d) if d.killed)).count()
    );
    let _ = &mut retarget_req;

    // 2. P0-3: Additive GunCO must not dilute Eclipse or Longbow Sharpshot on non-CO radial stages.
    let bow_req = json!({
        "weapon": "kuva_bramma",
        "mode": "charged",
        "mods": ["galvanized_aptitude", "serration"],
        "arcane": ["longbow_sharpshot"],
        "abilities": [{ "id": "eclipse", "strength": 2.0 }],
        "assume_max": true,
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "duration": 3.0,
        "runs": 1,
        "seed": 7,
        "headshot_pct": 100.0,
        "weakpoint_aim_pct": 100.0,
        "starting_conditions": {
            "statuses": {
                "impact": { "stacks": 1, "seconds": 10.0 },
                "puncture": { "stacks": 1, "seconds": 10.0 },
                "slash": { "stacks": 1, "seconds": 10.0 },
                "viral": { "stacks": 1, "seconds": 10.0 },
                "heat": { "stacks": 1, "seconds": 10.0 }
            }
        },
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 12.0 } }
    });
    let mut p_bow = params(&bow_req);
    p_bow.foe.base_health = 1e9;
    p_bow.foe.base_overguard = 1e9;
    let rec_bow = fight::record(&p_bow, 7, 0.0, 3.0, 20_000, 0);
    let mut rad_eclipse_vals = Vec::new();
    let mut dir_eclipse_vals = Vec::new();
    for e in rec_bow.events() {
        if let Kind::Damage(d) = &e.kind {
            if d.origin != Origin::Own {
                continue;
            }
            if let Some(ec) = d.layers.iter().find_map(|l| match l {
                wfsim_engine::record::Layer::Mul {
                    factor: wfsim_engine::record::Factor::WarframeAbility,
                    value,
                    ..
                } => Some(*value),
                _ => None,
            }) {
                if d.radial {
                    rad_eclipse_vals.push(ec);
                } else {
                    dir_eclipse_vals.push(ec);
                }
            }
        }
    }
    assert!(
        !rad_eclipse_vals.is_empty() && !dir_eclipse_vals.is_empty(),
        "must observe both direct and radial Eclipse layers"
    );
    let rad_ec = rad_eclipse_vals[0];
    let dir_ec = dir_eclipse_vals[0];
    assert!(
        rad_ec > dir_ec + 0.5,
        "non-CO radial blast must receive full undiluted Eclipse vs additive-CO direct hit: rad_ec={rad_ec:.3}, dir_ec={dir_ec:.3}"
    );

    // 3. P1-1: standard_dummy (pose_idx = None) stays prone during Knockdown Prone Hold (pose 2) and elevated during Lifted (pose 1).
    let dummy_req = json!({
        "weapon": "soma_prime",
        "mods": [],
        "enemy": "thrax_centurion",
        "level": 100,
        "steel_path": false,
        "duration": 1.0,
        "runs": 1,
        "seed": 1,
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "center_distance", "distance": 10.0 }
        }
    });
    let p_dum = params(&dummy_req);
    let dum_scene = p_dum.scene_3d.as_ref().expect("standard_dummy scene");
    let zero = [wfsim_engine::rules::geometry::Vec3([0.0, 0.0, 0.0])];
    let stand_y = dum_scene.body_part_origin(0, 1).0[1];
    let prone_y = dum_scene
        .with_offsets_and_poses(&zero, &[2])
        .expect("standard_dummy prone pose 2")
        .body_part_origin(0, 1)
        .0[1];
    let lifted_y = dum_scene
        .with_offsets_and_poses(&zero, &[1])
        .expect("standard_dummy lifted pose 1")
        .body_part_origin(0, 1)
        .0[1];
    assert!(
        prone_y < 0.65 && stand_y > 1.5,
        "standard_dummy pose 2 must stay prone: stand_y={stand_y:.2}, prone_y={prone_y:.2}"
    );
    assert!(
        lifted_y > stand_y + 1.0,
        "standard_dummy pose 1 must stay lifted: stand_y={stand_y:.2}, lifted_y={lifted_y:.2}"
    );

    // 4. P1-4b: Hitscan BlastKind::Terminal (Burston Prime Incarnon) with punch-through detonates at the final pierced body.
    let term_req = json!({
        "weapon": "burston_prime",
        "form": "incarnon",
        "mods": ["primed_shred"],
        "aiming": true,
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "duration": 1.0,
        "runs": 1,
        "seed": 5,
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [{ "id": "back", "at": [0.0, 12.6] }],
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "supplied" }
        }
    });
    let mut p_term = params(&term_req);
    p_term.spread = None;
    assert!(p_term.radial.is_some(), "burston_prime form=incarnon must have radial");
    p_term.foe.base_health = 1e9;
    p_term.foe.base_overguard = 1e9;
    p_term.others[0].params.base_health = 1e9;
    p_term.others[0].params.base_overguard = 1e9;
    let rec_term = fight::record(&p_term, 5, 0.0, 1.0, 20_000, 0);
    let (mut b0_dir, mut b0_rad, mut b1_dir, mut b1_rad) = (0u32, 0u32, 0u32, 0u32);
    for e in rec_term.events() {
        if let Kind::Damage(d) = &e.kind {
            if !matches!(d.origin, Origin::Own | Origin::PunchThrough) {
                continue;
            }
            match (e.subject, d.radial) {
                (Some(0), false) => b0_dir += 1,
                (Some(0), true) => b0_rad += 1,
                (Some(1), false) => b1_dir += 1,
                (Some(1), true) => b1_rad += 1,
                _ => {}
            }
        }
    }
    assert!(
        b0_dir > 0 && b1_dir > 0 && b1_rad > 0 && b0_rad == 0,
        "Terminal punch-through blast must detonate at final pierced body 1 (2.6 m > 2 m from body 0): b0=({b0_dir}d,{b0_rad}r), b1=({b1_dir}d,{b1_rad}r)"
    );

    // 5. P0-2: Straight projectile re-intersection shifting from front body 0 to rear body 1
    // (outside body 0's 2 m blast radius) cancels stale punch-through (never double-hitting body 1)
    // and spawns the shifted radial blast on body 1.
    // At t = 0 launch, both body 0 and rear body 1 are lifted (+1.30 m), so the punch-through ray
    // schedules contact 0 on body 0 (+ radial on body 0 only) and contact 1 on body 1.
    // Body 0 drops back to standing at t = 0.30 s while shot 0 is mid-flight (arriving at t = 0.60 s),
    // shifting contact 0 cleanly onto lifted body 1.
    let shift_req = json!({
        "weapon": "laetum",
        "form": "incarnon",
        "evolutions": ["laetum_evo1_incarnon_form"],
        "aiming": true,
        "enemy": "corrupted_heavy_gunner",
        "eximus": false,
        "level": 180,
        "steel_path": true,
        "duration": 1.0,
        "runs": 1,
        "seed": 19,
        "headshot_pct": 100.0,
        "weakpoint_aim_pct": 100.0,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 30.0],
        "starting_conditions": { "statuses": { "lifted": { "stacks": 1, "seconds": 0.30 } } },
        "formation": [{
            "id": "rear",
            "at": [0.0, 32.5],
            "eximus": false,
            "starting_conditions": { "statuses": { "lifted": { "stacks": 1, "seconds": 5.0 } } }
        }],
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "supplied" }
        }
    });
    let mut p_shift = params(&shift_req);
    p_shift.spread = None;
    p_shift.projectile_width_m = 0.0;
    p_shift.projectile_speed_mps = Some(50.0);
    p_shift.punch_through_m = 2.5;
    p_shift.foe.base_health = 1e9;
    p_shift.foe.base_shield = 0.0;
    p_shift.foe.base_armor = 0.0;
    p_shift.others[0].params.base_health = 1e9;
    p_shift.others[0].params.base_shield = 0.0;
    p_shift.others[0].params.base_armor = 0.0;
    let rec_shift = fight::record(&p_shift, 19, 0.0, 1.0, 50_000, 0);
    let mut by_cause: std::collections::BTreeMap<u32, (u32, u32, u32, u32)> = Default::default();
    for e in rec_shift.events() {
        if let Kind::Damage(d) = &e.kind {
            if !matches!(d.origin, Origin::Own | Origin::PunchThrough | Origin::Multishot) {
                continue;
            }
            let Some(cause) = e.cause else { continue };
            let entry = by_cause.entry(cause).or_default();
            match (e.subject, d.radial) {
                (Some(0), false) => entry.0 += 1,
                (Some(0), true) => entry.1 += 1,
                (Some(1), false) => entry.2 += 1,
                (Some(1), true) => entry.3 += 1,
                _ => {}
            }
        }
    }
    let mut shifted_to_b1 = 0u32;
    for (cause, (b0d, _b0r, b1d, b1r)) in &by_cause {
        assert!(
            *b1d <= 1,
            "shot {cause} must never double-hit body 1 via stale punch-through: b0d={b0d}, b1d={b1d}, b1r={b1r}"
        );
        if *b0d == 0 && *b1d == 1 {
            shifted_to_b1 += 1;
            assert_eq!(
                *b1r, 1,
                "shot {cause} shifted past staggered body 0 onto body 1 must deliver radial blast to body 1"
            );
        }
    }
    assert!(
        shifted_to_b1 >= 1,
        "must observe at least one mid-flight re-intersection shifting from body 0 onto rear body 1: by_cause={by_cause:?}"
    );
}

#[test]
fn legacy_hardcoding_six_items_regressions_hold() {
    use wfsim_engine::record::Origin;
    use wfsim_engine::rules::rng::Rng;

    // 1. Multi-target fractional kill_progress sums every living body, stays invariant under
    //    body order swap, and never double-counts bodies in Phase::Respawning.
    let kp_req = |hp0: f64, hp1: f64, cooldown: f64| {
        let mut p = params(&json!({
            "weapon": "braton_prime",
            "mode": "base",
            "mods": ["primed_shred"],
            "enemy": "corrupted_heavy_gunner",
            "eximus": false,
            "level": 1,
            "steel_path": false,
            "respawn_cooldown_seconds": cooldown,
            "duration": 0.6,
            "runs": 1,
            "seed": 11,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": [{ "id": "rear", "at": [0.0, 11.0], "eximus": false }],
            "scene_3d": {
                "preset": "source_standard",
                "enemy_model": "standard_dummy",
                "placement": { "kind": "supplied" }
            }
        }));
        p.spread = None;
        p.critical_inputs.as_mut().unwrap().set_supplied_chance(0.0, 0.0);
        p.status_chance = 0.0;
        p.foe.base_health = hp0;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.others[0].params.base_health = hp1;
        p.others[0].params.base_shield = 0.0;
        p.others[0].params.base_armor = 0.0;
        fight::run_once(&p, &mut Rng::new(11))
    };
    let r_b1_damaged = kp_req(1e9, 1_000.0, 0.0);
    let r_b0_damaged = kp_req(1_000.0, 1e9, 0.0);
    assert_eq!(r_b1_damaged.kills, 0);
    assert!(
        r_b1_damaged.kill_progress > 0.05,
        "partial damage on body 1 must contribute to kill_progress: {}",
        r_b1_damaged.kill_progress
    );
    assert!(
        (r_b1_damaged.kill_progress - r_b0_damaged.kill_progress).abs() < 1e-6,
        "swapping body 0 and body 1 HP must yield identical fractional kill_progress: {} vs {}",
        r_b1_damaged.kill_progress,
        r_b0_damaged.kill_progress
    );
    let r_respawning = kp_req(1.0, 1e9, 10.0);
    assert_eq!(r_respawning.kills, 1);
    assert!(
        r_respawning.kill_progress < 1.01,
        "a body in Phase::Respawning must not double-count partial credit: {}",
        r_respawning.kill_progress
    );

    // 2. Target-state crit conditions (Puncture Weakened +25% flat CC) read each struck body
    //    at impact rather than bodies[0] at launch.
    let mut p_punc = params(&json!({
        "weapon": "braton_prime",
        "mode": "base",
        "mods": ["primed_shred"],
        "enemy": "corrupted_heavy_gunner",
        "eximus": false,
        "level": 100,
        "steel_path": false,
        "duration": 4.0,
        "runs": 1,
        "seed": 23,
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [{
            "id": "weakened_rear",
            "at": [0.0, 11.0],
            "eximus": false,
            "starting_conditions": {
                "statuses": { "puncture": { "stacks": 5, "seconds": 10.0 } }
            }
        }],
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "supplied" }
        }
    }));
    p_punc.spread = None;
    p_punc.critical_inputs.as_mut().unwrap().set_supplied_chance(0.0, 0.0);
    p_punc.status_chance = 0.0;
    p_punc.foe.base_health = 1e9;
    p_punc.foe.base_shield = 0.0;
    p_punc.foe.base_armor = 0.0;
    p_punc.others[0].params.base_health = 1e9;
    p_punc.others[0].params.base_shield = 0.0;
    p_punc.others[0].params.base_armor = 0.0;
    let rec_punc = fight::record(&p_punc, 23, 0.0, 4.0, 50_000, 0);
    let (mut b0_hits, mut b0_crits, mut b1_hits, mut b1_crits) = (0u32, 0u32, 0u32, 0u32);
    for e in rec_punc.events() {
        if let Kind::Damage(d) = &e.kind {
            if !matches!(d.origin, Origin::Own | Origin::PunchThrough | Origin::Multishot) {
                continue;
            }
            match e.subject {
                Some(0) => {
                    b0_hits += 1;
                    if d.crit_tier > 0 { b0_crits += 1; }
                }
                Some(1) => {
                    b1_hits += 1;
                    if d.crit_tier > 0 { b1_crits += 1; }
                }
                _ => {}
            }
        }
    }
    assert!(
        b0_hits >= 20 && b0_crits == 0,
        "unweakened body 0 at 0% base CC must never crit: hits={b0_hits}, crits={b0_crits}"
    );
    let b1_rate = f64::from(b1_crits) / f64::from(b1_hits.max(1));
    assert!(
        b1_hits >= 20 && (0.10..=0.45).contains(&b1_rate),
        "body 1 with 5 Puncture stacks must gain +25% flat CC independently of body 0: hits={b1_hits}, crits={b1_crits}, rate={b1_rate:.3}"
    );

    // 3. Galvanized Acceleration starts at +30% beam range (26 m on Boar Prime Incarnon) and
    //    unlocks +30% per kill stack (32 m at 1 stack, 38 m at 2 stacks) to reach a 30 m target.
    let ga_run = |b0_hp: f64, assume_max: bool| {
        let mut p = params(&json!({
            "weapon": "boar_prime",
            "form": "incarnon",
            "mods": ["galvanized_acceleration"],
            "assume_max": assume_max,
            "enemy": "corrupted_heavy_gunner",
            "eximus": false,
            "level": 1,
            "steel_path": false,
            "respawn_cooldown_seconds": 5.0,
            "duration": 2.0,
            "runs": 1,
            "seed": 31,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": [{ "id": "far", "at": [2.0, 30.0], "eximus": false }],
            "scene_3d": {
                "preset": "source_standard",
                "enemy_model": "standard_dummy",
                "placement": { "kind": "supplied" }
            }
        }));
        p.spread = None;
        p.foe.base_health = b0_hp;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.others[0].params.base_health = 1e9;
        p.others[0].params.base_shield = 0.0;
        p.others[0].params.base_armor = 0.0;
        let rec = fight::record(&p, 31, 0.0, 2.0, 50_000, 0);
        let mut hits = [0u32; 2];
        for e in rec.events() {
            if let Kind::Damage(d) = &e.kind {
                if matches!(d.origin, Origin::Own | Origin::Multishot | Origin::Chain) {
                    if let Some(bi @ 0..=1) = e.subject {
                        hits[bi as usize] += 1;
                    }
                }
            }
        }
        hits
    };
    let ga_no_kill = ga_run(1e9, false);
    assert!(
        ga_no_kill[0] > 0 && ga_no_kill[1] == 0,
        "at 0 kills Galvanized Acceleration gives 26 m beam reach and must not hit 30 m body 1: {ga_no_kill:?}"
    );
    let ga_one_kill = ga_run(1.0, false);
    assert!(
        ga_one_kill[1] >= 5,
        "after killing body 0 Galvanized Acceleration unlocks 32 m beam reach and must hit 30 m body 1: {ga_one_kill:?}"
    );
    let ga_peak = ga_run(1e9, true);
    assert!(
        ga_peak[1] >= 5,
        "assume_max folds Galvanized Acceleration to 38 m beam reach immediately: {ga_peak:?}"
    );

    // 4. Reaver's Rapture never stacks on Burston Prime Incarnon (Auto) or missed bursts, and
    //    stacks up to 5x on base 3-round bursts that land every round.
    let rr_max_stacks = |mut body: Value| -> u16 {
        body["evolutions"] = json!(["burston_prime_reavers_rapture"]);
        let mut p = params(&body);
        p.spread = None;
        let trace = fight::replay(&p, Rng::new(41).state(), 180);
        let idx = trace
            .buffs_of(0)
            .iter()
            .position(|b| b.id == "full_burst_damage")
            .expect("full_burst_damage must appear in buff roster");
        trace
            .frames
            .iter()
            .map(|f| f.stacks[0].get(idx).copied().unwrap_or(0))
            .max()
            .unwrap_or(0)
    };
    let rr_inc_stacks = rr_max_stacks(json!({
        "weapon": "burston_prime",
        "form": "incarnon",
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "duration": 3.0,
        "runs": 1,
        "seed": 41,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
    }));
    assert_eq!(
        rr_inc_stacks, 0,
        "Burston Prime Incarnon (Auto) must never stack Reaver's Rapture"
    );
    let rr_base_hit_stacks = rr_max_stacks(json!({
        "weapon": "burston_prime",
        "mode": "base",
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "miss_pct": 0.0,
        "duration": 3.0,
        "runs": 1,
        "seed": 41,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
    }));
    assert_eq!(
        rr_base_hit_stacks, 5,
        "base 3-round bursts that land must reach 5 stacks of Reaver's Rapture"
    );
    let rr_base_miss_stacks = rr_max_stacks(json!({
        "weapon": "burston_prime",
        "mode": "base",
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "miss_pct": 100.0,
        "duration": 3.0,
        "runs": 1,
        "seed": 41,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
    }));
    assert_eq!(
        rr_base_miss_stacks, 0,
        "missed bursts must never stack Reaver's Rapture"
    );

    // 5. Blast 10-stack detonation uses live 3D posed surface distance (prone body 0 + lifted
    //    body 1 increases 3D surface separation past the 5 m Blast radius).
    let blast_hits_b1 = |posed: bool| {
        let mut body = json!({
            "weapon": "braton_prime",
            "mode": "base",
            "enemy": "corrupted_heavy_gunner",
            "eximus": false,
            "level": 1,
            "steel_path": false,
            "duration": 1.0,
            "runs": 1,
            "seed": 51,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": [{ "id": "neighbor", "at": [5.08, 10.0], "eximus": false }],
            "scene_3d": {
                "preset": "source_standard",
                "enemy_model": "standard_dummy",
                "placement": { "kind": "supplied" }
            }
        });
        if posed {
            body["starting_conditions"] = json!({
                "statuses": { "knockdown": { "stacks": 1, "seconds": 5.0 } }
            });
            body["formation"][0]["starting_conditions"] = json!({
                "statuses": { "lifted": { "stacks": 1, "seconds": 5.0 } }
            });
        }
        let mut p = params(&body);
        p.spread = None;
        p.fire_rate = 25.0;
        p.status_chance = 1.0;
        p.critical_inputs.as_mut().unwrap().set_supplied_chance(0.0, 0.0);
        p.punch_through_m = 0.0;
        p.damage = wfsim_engine::rules::damage::DamageVector::new()
            .with(wfsim_engine::rules::damage::DamageType::Blast, 100.0);
        p.foe.base_health = 1e9;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.others[0].params.base_health = 1e9;
        p.others[0].params.base_shield = 0.0;
        p.others[0].params.base_armor = 0.0;
        let rec = fight::record(&p, 51, 0.0, 1.0, 50_000, 0);
        rec.events()
            .iter()
            .filter(|e| e.subject == Some(1) && matches!(&e.kind, Kind::Damage(d) if d.origin == Origin::Splash))
            .count()
    };
    let blast_stand = blast_hits_b1(false);
    let blast_posed = blast_hits_b1(true);
    assert!(
        blast_stand >= 1 && blast_posed == 0,
        "Blast 10-stack detonation must use live 3D posed surface distance: standing_hits={blast_stand}, posed_hits={blast_posed}"
    );

    // 6. Cedo Prime Alt-Fire 3D ricochets accumulate real per-hop flight time and fire an
    //    independent 6 m radial explosion at every seeking bounce.
    let mut p_cedo = params(&json!({
        "weapon": "cedo_prime",
        "form": "alt_fire",
        "enemy": "corrupted_heavy_gunner",
        "eximus": true,
        "level": 180,
        "steel_path": true,
        "duration": 2.0,
        "runs": 1,
        "seed": 61,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [
            { "id": "b1", "at": [4.0, 10.0] },
            { "id": "b2", "at": [8.0, 10.0] },
            { "id": "b3", "at": [12.0, 10.0] },
            { "id": "b4", "at": [16.0, 10.0] }
        ],
        "scene_3d": {
            "preset": "source_standard",
            "enemy_model": "standard_dummy",
            "placement": { "kind": "supplied" }
        }
    }));
    p_cedo.spread = None;
    p_cedo.fire_rate = 0.2;
    p_cedo.foe.base_health = 1e9;
    p_cedo.foe.base_overguard = 1e9;
    for other in &mut p_cedo.others {
        other.params.base_health = 1e9;
        other.params.base_overguard = 1e9;
    }
    let rec_cedo = fight::record(&p_cedo, 61, 0.0, 2.0, 50_000, 0);
    let mut ric_direct_t: Vec<f64> = Vec::new();
    let mut ric_radial_t: Vec<f64> = Vec::new();
    for e in rec_cedo.events() {
        if let Kind::Damage(d) = &e.kind {
            if d.origin == Origin::Ricochet {
                if d.radial {
                    ric_radial_t.push(e.t);
                } else {
                    ric_direct_t.push(e.t);
                }
            }
        }
    }
    assert!(
        ric_direct_t.len() >= 4,
        "Cedo Prime Alt-Fire must land multiple 3D ricochet direct hits: {ric_direct_t:?}"
    );
    assert!(
        ric_direct_t.windows(2).all(|w| w[1] - w[0] > 0.02),
        "Cedo Prime 3D ricochets must carry real per-hop flight time: {ric_direct_t:?}"
    );
    let mut distinct_rad_t: Vec<f64> = Vec::new();
    for &t in &ric_radial_t {
        if distinct_rad_t.last().is_none_or(|&prev| (t - prev).abs() > 1e-4) {
            distinct_rad_t.push(t);
        }
    }
    assert!(
        distinct_rad_t.len() >= 4,
        "Cedo Prime 3D ricochets must trigger independent per-bounce 6 m radial explosions: times={distinct_rad_t:?}"
    );
}

#[test]
fn client_hitreact_atlas_and_hp_bucket_stagger_and_dot_sleep_wakeup_hold() {
    use wfsim_engine::data::unified_3d;

    // 1. All 5 benchmark rigs in hitreact_3d_atlas.bin decode exact proxy counts and valid
    //    orthogonal rigid transforms, and CHG KnockdownProne drops head height below 0.15 m.
    let expected_rigs: &[(u8, usize, u8, f64)] = &[
        (0, 11, 0, 1.066_667), // corrupted_heavy_gunner front stagger
        (1, 13, 4, 2.633_333), // thrax_centurion front big stagger
        (2, 10, 8, 2.0),       // crewman heat panic
        (3, 10, 4, 0.798),     // acolyte_striker tenno big stagger
        (4, 24, 0, 0.566_667), // techrot_babau hit front
    ];
    for &(pose_idx, proxy_count, slot, expected_dur) in expected_rigs {
        let dur = unified_3d::hitreact_clip_duration(Some(pose_idx), slot)
            .expect("rig slot must exist in hitreact_3d_atlas.bin");
        assert!(
            (dur - expected_dur).abs() < 0.02,
            "rig {pose_idx} slot {slot}: expected dur ~{expected_dur}, got {dur}"
        );
        let proxies = unified_3d::hitreact_pose_proxies(pose_idx, slot, 2)
            .expect("rig slot frame must unpack");
        assert_eq!(proxies.len(), proxy_count, "rig {pose_idx} proxy count mismatch");
        for (pi, m) in proxies.iter().enumerate() {
            let det = m.0[0] * (m.0[5] * m.0[10] - m.0[6] * m.0[9])
                - m.0[1] * (m.0[4] * m.0[10] - m.0[6] * m.0[8])
                + m.0[2] * (m.0[4] * m.0[9] - m.0[5] * m.0[8]);
            assert!(
                (det - 1.0).abs() < 1e-3,
                "rig {pose_idx} proxy {pi} transform must be proper orthogonal: det={det}"
            );
        }
    }
    let chg_prone = unified_3d::hitreact_pose_proxies(0, 11, 0).unwrap();
    assert!(
        chg_prone[0].0[7] < 0.15,
        "CHG KnockDownBackPose unscaled head Y must be prone (<0.15 m), got {}",
        chg_prone[0].0[7]
    );
    let chg_stagger = unified_3d::hitreact_pose_proxies(0, 0, 2).unwrap();
    assert!(
        chg_stagger[0].0[7] > 1.3 && chg_stagger[0].0[7] < 1.9,
        "CHG front stagger unscaled head Y must remain upright torso height, got {}",
        chg_stagger[0].0[7]
    );

    // 2. Pillar 3: GrineerStaggerEvaluator 20% max-HP bucket gate staggers CHG at 0% Impact
    //    status when crossing a 20% HP bucket (producing non-standing pose), while Crewman
    //    does not stagger on the identical 0%-Impact 25% HP hit.
    let hp_bucket_scene = |enemy: &str, base_hp: f64| {
        let mut p = params(&json!({
            "weapon": "braton_prime",
            "mode": "base",
            "enemy": enemy,
            "eximus": false,
            "level": 1,
            "steel_path": false,
            "duration": 0.4,
            "runs": 1,
            "seed": 71,
            "headshot_pct": 100.0,
            "weakpoint_aim_pct": 100.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
        }));
        p.spread = None;
        p.status_chance = 0.0;
        p.critical_inputs.as_mut().unwrap().set_supplied_chance(0.0, 0.0);
        p.damage = wfsim_engine::rules::damage::DamageVector::new()
            .with(wfsim_engine::rules::damage::DamageType::Radiation, 250.0);
        p.foe.base_health = base_hp;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.scene_3d.as_ref().unwrap().hp_bucket_stagger(0)
    };
    assert!(hp_bucket_scene("corrupted_heavy_gunner", 1000.0));
    assert!(!hp_bucket_scene("crewman", 1000.0));

    // 3. Pillar 2: DoT damage (Bleed ticks) wakes a sleeping target once HP drops <= 50%.
    let mut p_sleep = params(&json!({
        "weapon": "braton_prime",
        "mode": "base",
        "enemy": "corrupted_heavy_gunner",
        "eximus": false,
        "level": 1,
        "steel_path": false,
        "duration": 4.0,
        "runs": 1,
        "seed": 73,
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "starting_conditions": { "statuses": { "sleep": { "stacks": 1, "seconds": 10.0 } } },
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "center_distance", "distance": 10.0 } }
    }));
    p_sleep.spread = None;
    p_sleep.fire_rate = 0.1; // single shot at t = 0 deals tiny direct hit + strong Bleed DoTs
    p_sleep.burst = None;
    p_sleep.status_chance = 1.0;
    p_sleep.critical_inputs.as_mut().unwrap().set_supplied_chance(0.0, 0.0);
    p_sleep.damage = wfsim_engine::rules::damage::DamageVector::new()
        .with(wfsim_engine::rules::damage::DamageType::Slash, 300.0);
    p_sleep.foe.base_health = 1000.0;
    p_sleep.foe.base_shield = 0.0;
    p_sleep.foe.base_armor = 0.0;
    let rec_sleep = fight::record(&p_sleep, 73, 0.0, 4.0, 20_000, 0);
    let bleed_ticks = rec_sleep
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if d.origin == wfsim_engine::record::Origin::Status))
        .count();
    assert!(bleed_ticks >= 2, "Bleed ticks must fire during sleep window: {bleed_ticks}");
}

#[test]
fn single_body_posed_queries_match_full_scene_rebuild() {
    use wfsim_engine::rules::geometry::Vec3;

    let p = params(&json!({
        "weapon": "cedo_prime",
        "form": "alt_fire",
        "enemy": "thrax_centurion",
        "eximus": false,
        "level": 200,
        "steel_path": true,
        "duration": 1.0,
        "runs": 1,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [
            { "id": "b1", "at": [3.0, 10.0], "eximus": false },
            { "id": "b2", "at": [-3.0, 12.0], "eximus": false }
        ],
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    let base = p.scene_3d.as_ref().unwrap();
    let probes = [
        Vec3([0.2, 2.5, 9.6]),
        Vec3([3.4, 0.4, 10.5]),
        Vec3([-2.7, 1.5, 11.4]),
        Vec3([0.0, 1.0, 10.0]),
    ];
    let offsets_all = [
        Vec3([0.0, 0.0, 0.0]),
        Vec3([0.35, 0.15, -0.40]),
        Vec3([-0.25, 0.0, 0.55]),
    ];
    for pose in [0u8, 1, 2, 6, 7, 18, 26, 35, 43, 52, 60, 67, 74, 90] {
        let poses = [pose, pose, 0];
        let full = base.with_offsets_and_poses(&offsets_all, &poses).unwrap();
        for bi in 0..3 {
            let off = offsets_all[bi];
            let pcode = poses[bi];
            let c_fast = base.body_aabb_center_posed(bi, off, pcode);
            let c_full = full.body_aabb_center(bi);
            for k in 0..3 {
                assert!(
                    (c_fast.0[k] - c_full.0[k]).abs() < 1e-6,
                    "pose={pcode} bi={bi} aabb center[{k}] mismatch: fast={} full={}",
                    c_fast.0[k],
                    c_full.0[k]
                );
            }
            for part in [0u8, 1, 6] {
                let o_fast = base.body_part_origin_posed(bi, part, off, pcode);
                let o_full = full.body_part_origin(bi, part);
                for k in 0..3 {
                    assert!(
                        (o_fast.0[k] - o_full.0[k]).abs() < 1e-6,
                        "pose={pcode} bi={bi} part={part} origin[{k}] mismatch"
                    );
                }
            }
            for &pt in &probes {
                let (d_fast, px_fast, pt_fast) =
                    base.distance_and_nearest_proxy_posed(pt, bi, off, pcode);
                let d_full = full.distance_to_body(pt, bi);
                let (px_full, pt_full) = full.nearest_proxy_to(pt, bi);
                assert!(
                    (d_fast - d_full).abs() < 1e-5,
                    "pose={pcode} bi={bi} dist mismatch: fast={d_fast} full={d_full}"
                );
                assert_eq!((px_fast, pt_fast), (px_full, pt_full), "pose={pcode} bi={bi} nearest proxy mismatch");
                let near_fast = base.distance_if_near_posed(pt, bi, off, pcode, 6.0);
                if d_full <= 6.0 {
                    assert!((near_fast - d_full).abs() < 1e-5, "pose={pcode} bi={bi} near dist mismatch");
                }
                assert_eq!(base.nearest_part_to_posed(pt, bi, off, pcode), pt_full);
            }
        }
    }
}

#[test]
fn aimed_part_recoil_and_with_aimed_body_crowd_regressions() {
    let make_req = |weapon: &str, mods: &[&str], rc: f64, recoil_mode: &str, duration: f64| {
        json!({
            "weapon": weapon,
            "form": "base",
            "mods": mods,
            "arcane": ["primary_merciless"],
            "enemy": "thrax_centurion",
            "level": 200,
            "steel_path": true,
            "spectral_form": false,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation_half_ring": { "count": 25, "spacing_m": 3.15, "clearance_m": 2.8 },
            "duration": duration,
            "runs": 1,
            "seed": 12648430,
            "infinite_ammo": true,
            "infinite_health": true,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "miss_pct": 0.0,
            "aiming": false,
            "recoil_mode": recoil_mode,
            "respawn_cooldown_seconds": rc,
            "retarget_delay_seconds": 0.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        })
    };

    // 1. Kuva Tonkor: with_aimed_body (rc=5) must not collapse vs rc=0 when shooting prone/staggered bodies.
    let tonkor_mods = &["galvanized_chamber", "primed_firestorm", "critical_delay", "vital_sense", "serration", "vile_acceleration", "primed_cryo_rounds", "malignant_force"];
    let p_rc0 = params(&make_req("kuva_tonkor", tonkor_mods, 0.0, "off", 20.0));
    let p_rc5 = params(&make_req("kuva_tonkor", tonkor_mods, 5.0, "off", 20.0));
    let r_rc0 = fight::run_once(&p_rc0, &mut wfsim_engine::rules::rng::Rng::new(12648430));
    let r_rc5 = fight::run_once(&p_rc5, &mut wfsim_engine::rules::rng::Rng::new(12648430));
    assert!(
        r_rc5.kill_progress > r_rc0.kill_progress * 0.45,
        "kuva_tonkor rc=5 ({:.2}) collapsed vs rc=0 ({:.2})",
        r_rc5.kill_progress,
        r_rc0.kill_progress
    );

    // 2. Cinta, Kuva Bramma, and Kuva Tonkor under aimed_part recoil must not deadlock for >2.5s.
    let cinta_mods = &["galvanized_chamber", "galvanized_aptitude", "critical_delay", "vital_sense", "vile_acceleration", "primed_cryo_rounds", "malignant_force", "hunter_munitions"];
    let bramma_mods = &["galvanized_chamber", "primed_firestorm", "critical_delay", "vital_sense", "hunter_munitions", "primed_cryo_rounds", "malignant_force", "vile_acceleration"];
    for (weapon, mods) in [
        ("cinta", cinta_mods.as_slice()),
        ("kuva_bramma", bramma_mods.as_slice()),
        ("kuva_tonkor", tonkor_mods.as_slice()),
    ] {
        let p = params(&make_req(weapon, mods, 5.0, "aimed_part", 18.0));
        let rec = record(&p);
        let mut shot_times: Vec<f64> = rec.spatial_flights().iter().map(|f| f.time).collect();
        shot_times.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert!(shot_times.len() >= 6, "{weapon} stalled: only {} shots in 18s", shot_times.len());
        let max_gap = shot_times
            .windows(2)
            .map(|w| w[1] - w[0])
            .fold(0.0_f64, f64::max);
        assert!(
            max_gap < 2.5,
            "{weapon} suffered aimed_part recoil deadlock: max inter-shot gap = {max_gap:.3}s (shots={shot_times:?})"
        );
    }
}

#[test]
fn simulor_3d_spontaneous_singularity_scales_linearly_without_double_radial() {
    let run_shot = |multishot: f64| {
        let mut p = params(&json!({
            "weapon": "synoid_simulor",
            "mode": "base",
            "mods": ["spontaneous_singularity"],
            "enemy": "corrupted_heavy_gunner",
            "level": 1,
            "duration": 0.25,
            "target_at": [0.0, 10.0],
            "formation": [{ "at": [2.0, 10.0], "enemy": "corrupted_heavy_gunner", "level": 1 }],
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        }));
        p.multishot = multishot;
        p.base_crit_chance = 0.0;
        p.critical_inputs = None;
        p.base_status_chance = 0.0;
        p.spread = None;
        p.fire_rate = 0.5;
        if let Some((_, vc)) = p.spontaneous_singularity.as_mut() {
            *vc = 0.0;
        }
        if let Some(sp) = p.simulor_parts.as_mut() {
            sp.spontaneous_impact.crit_chance = 0.0;
            sp.spontaneous_impact.base_crit_chance = 0.0;
            sp.spontaneous_impact.crit_damage = 1.0;
            sp.spontaneous_impact.base_crit_damage = 1.0;
            sp.spontaneous_impact.critical_inputs = None;
            sp.spontaneous_impact.status_chance = 0.0;
            sp.spontaneous_impact.base_status_chance = 0.0;
        }
        p.foe.eximus = false;
        p.foe.base_overguard = 0.0;
        p.foe.base_health = 100_000.0;
        p.foe.base_armor = 0.0;
        p.foe.base_shield = 0.0;
        p.foe.level = p.foe.base_level;
        for extra in &mut p.others {
            extra.params.eximus = false;
            extra.params.base_overguard = 0.0;
            extra.params.base_health = 100_000.0;
            extra.params.base_armor = 0.0;
            extra.params.base_shield = 0.0;
            extra.params.level = extra.params.base_level;
        }
        let rec = record(&p);
        let mut by_body = [0.0_f64; 2];
        for ev in rec.events() {
            if let (Kind::Damage(d), Some(body)) = (&ev.kind, ev.subject) {
                if (body as usize) < 2 {
                    by_body[body as usize] += d.effective;
                }
            }
        }
        by_body
    };

    let one = run_shot(1.0);
    let three = run_shot(3.0);
    // Synoid Simulor base 240 Magnetic * 1.9 (Spontaneous Singularity) = 456 per orb, zero duplicate generic radial.
    assert!(
        (one[0] - 456.0).abs() < 2.0,
        "1-orb Synoid Simulor direct target expected ~456, got {:.2}",
        one[0]
    );
    assert!(
        one[1] > 300.0 && one[1] <= 456.1,
        "1-orb Synoid Simulor 2m neighbor expected falloff-scaled <= 456, got {:.2}",
        one[1]
    );
    // 3 orbs must scale linearly (3x = 1368), never quadratically (N^2 + N).
    assert!(
        (three[0] - one[0] * 3.0).abs() < 6.0,
        "3-orb Synoid Simulor must scale linearly: 1-orb={:.2}, 3-orb={:.2}",
        one[0],
        three[0]
    );
    assert!(
        (three[1] - one[1] * 3.0).abs() < 6.0,
        "3-orb Synoid Simulor neighbor must scale linearly: 1-orb={:.2}, 3-orb={:.2}",
        one[1],
        three[1]
    );
}

#[test]
fn cedo_3d_returning_glaive_locks_cadence_and_picks_one_nonrepeating_proc_per_bounce() {
    use wfsim_engine::rules::damage::DamageType;
    let make_req = |mods: &[&str], duration: f64| {
        json!({
            "weapon": "cedo_prime",
            "mode": "alternate",
            "mods": mods,
            "enemy": "thrax_centurion",
            "level": 200,
            "steel_path": true,
            "spectral_form": false,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation_half_ring": { "count": 25, "spacing_m": 3.15, "clearance_m": 2.8 },
            "duration": duration,
            "runs": 1,
            "seed": 42,
            "infinite_ammo": true,
            "infinite_health": true,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "aiming": false,
            "recoil_mode": "off",
            "respawn_cooldown_seconds": 5.0,
            "retarget_delay_seconds": 0.0,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        })
    };

    // 1. Double fire-rate mods (theoretical 2.8/s = 56 throws in 20s) cannot bypass
    //    return-to-hand lock + post-catch WS_REFIRE_WAIT (0x13f0e30).
    let p_fast = params(&make_req(&["frail_momentum", "shotgun_barrage"], 20.0));
    let r_fast = fight::run_once(&p_fast, &mut wfsim_engine::rules::rng::Rng::new(42));
    assert!(
        r_fast.shots < 26,
        "Cedo Prime alt-fire bypassed return + post-catch refire lock: {} throws in 20s",
        r_fast.shots
    );

    // 2. Projectile speed (+40% Fatal Acceleration) shortens bounce+return time and increases throws.
    let p_proj = params(&make_req(
        &["frail_momentum", "shotgun_barrage", "fatal_acceleration"],
        20.0,
    ));
    let r_proj = fight::run_once(&p_proj, &mut wfsim_engine::rules::rng::Rng::new(42));
    assert!(
        r_proj.shots > r_fast.shots,
        "Fatal Acceleration must speed up Cedo glaive return cadence: {} vs {}",
        r_proj.shots,
        r_fast.shots
    );

    // 3. Single-glaive RandomProcGlaive: every victim in a bounce blast shares one primary element,
    //    and consecutive bounce explosions never repeat the previous element.
    let mut p_one = params(&make_req(&[], 0.95));
    p_one.multishot = 1.0;
    p_one.base_status_chance = 0.0;
    p_one.fire_rate = 0.2;
    p_one.spread = None;
    let rec = record(&p_one);
    let primaries = [
        DamageType::Heat,
        DamageType::Cold,
        DamageType::Electricity,
        DamageType::Toxin,
    ];
    let mut blasts: std::collections::BTreeMap<i64, Vec<DamageType>> = std::collections::BTreeMap::new();
    for ev in rec.events() {
        if let Kind::Damage(d) = &ev.kind {
            if d.radial {
                let bucket = (ev.t * 1_000_000.0).round() as i64;
                let primary: Vec<_> = d
                    .procs
                    .iter()
                    .copied()
                    .filter(|dt| primaries.contains(dt))
                    .collect();
                assert_eq!(
                    primary.len(),
                    1,
                    "expected exactly 1 forced primary element at t={:.6}, got {:?}",
                    ev.t,
                    d.procs
                );
                blasts.entry(bucket).or_default().push(primary[0]);
            }
        }
    }
    assert!(
        blasts.len() >= 5,
        "expected >= 5 glaive bounce explosions in 25-enemy half-ring, got {}",
        blasts.len()
    );
    let mut prev: Option<DamageType> = None;
    for (bucket, procs) in &blasts {
        let first = procs[0];
        assert!(
            procs.iter().all(|&p| p == first),
            "all victims in bounce blast at {bucket}us must share one primary proc, got {procs:?}"
        );
        if let Some(last) = prev {
            assert_ne!(
                first, last,
                "consecutive Cedo glaive bounces must not repeat {first:?}"
            );
        }
        prev = Some(first);
    }
}

#[test]
fn corinth_prime_3d_remote_airburst_duds_on_impact_and_shares_midair_detonation() {
    let make_req = |mods: &[&str], airborne_s: f64| {
        json!({
            "weapon": "corinth_prime",
            "mode": "alternate",
            "mods": mods,
            "enemy": "corrupted_heavy_gunner",
            "level": 200,
            "steel_path": true,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "formation": [{ "at": [2.5, 10.0], "enemy": "corrupted_heavy_gunner", "level": 200 }],
            "duration": 1.2,
            "runs": 1,
            "seed": 7,
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "aiming": false,
            "airborne_detonation_seconds": airborne_s,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        })
    };

    // 1. Late manual trigger (1.0 s > 0.2 s flight to 10 m target): direct contact is a dud (0 radial blasts).
    let mut p_dud = params(&make_req(&[], 1.0));
    p_dud.multishot = 1.0;
    p_dud.spread = None;
    let rec_dud = record(&p_dud);
    let dud_direct = rec_dud
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial && d.pellet.is_some()))
        .count();
    let dud_radial = rec_dud
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if d.radial))
        .count();
    assert!(dud_direct >= 1, "expected direct contact impact on dud");
    assert_eq!(
        dud_radial, 0,
        "Corinth Prime alt-fire must dud on direct impact before manual detonation, got {dud_radial} radial hits"
    );

    // 2. Default competent mid-air detonation with multishot=2: 0 direct contact duds, shared detonation time.
    let mut p_air = params(&make_req(&[], 0.0));
    p_air.multishot = 2.0;
    p_air.fire_rate = 0.2;
    p_air.spread = None;
    let rec_air = record(&p_air);
    let air_direct = rec_air
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if !d.radial && d.pellet.is_some()))
        .count();
    let air_radial_times: Vec<f64> = rec_air
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) if d.radial => Some(e.t),
            _ => None,
        })
        .collect();
    assert_eq!(air_direct, 0, "mid-air remote detonation must fire before enemy contact");
    assert!(
        air_radial_times.len() >= 4,
        "expected 2 grenades x 2 targets = 4 radial hits, got {}",
        air_radial_times.len()
    );
    let t0 = air_radial_times[0];
    let mine0_hits = air_radial_times.iter().filter(|&&t| (t - t0).abs() < 1e-6).count();
    let mine1_hits = air_radial_times.iter().filter(|&&t| (t - (t0 + 0.01)).abs() < 1e-6).count();
    assert_eq!(
        (mine0_hits, mine1_hits),
        (2, 2),
        "each multishot mine hits both targets simultaneously with 0.01 s DestroyDelay stagger: {air_radial_times:?}"
    );
}

#[test]
fn unseen_dread_3d_requires_three_hits_on_one_arrow_not_split_multishot() {
    // 1. Three enemies lined up in depth (10, 11.5, 13 m): a single arrow pierces all 3 -> triggers Unseen Dread invisibility.
    let mut p_line = params(&json!({
        "weapon": "dread",
        "mode": "base",
        "mods": ["unseen_dread", "spectral_serration", "shred"],
        "enemy": "corrupted_heavy_gunner",
        "level": 200,
        "steel_path": true,
        "duration": 3.0,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [
            { "at": [0.0, 11.5], "enemy": "corrupted_heavy_gunner", "level": 200 },
            { "at": [0.0, 13.0], "enemy": "corrupted_heavy_gunner", "level": 200 }
        ],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    p_line.multishot = 1.0;
    p_line.spread = None;
    let r_line = fight::run_once(&p_line, &mut wfsim_engine::rules::rng::Rng::new(7));

    // Compare against the exact same line setup without unseen_dread -> Spectral Serration must pay off on line!
    let mut p_line_no_ud = p_line.clone();
    if let Some(b) = p_line_no_ud.bespoke.as_mut() {
        b.conceal_seconds = 0.0;
    }
    let r_line_no_ud = fight::run_once(&p_line_no_ud, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(
        r_line.effective_damage() > r_line_no_ud.effective_damage() * 1.4,
        "single arrow piercing 3 enemies must trigger Unseen Dread + Spectral Serration: with={:.1}, without={:.1}",
        r_line.effective_damage(),
        r_line_no_ud.effective_damage()
    );

    // 2. Three enemies spread wide across X (-1.0, 0.0, 1.0 m at z=10 m) with split_flights multishot:
    //    no single arrow can pierce 3 enemies -> Unseen Dread must NOT trigger invisibility!
    let p_wide = params(&json!({
        "weapon": "dread",
        "mode": "base",
        "mods": ["unseen_dread", "spectral_serration", "split_flights"],
        "enemy": "corrupted_heavy_gunner",
        "level": 200,
        "steel_path": true,
        "duration": 4.0,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [
            { "at": [-1.2, 10.0], "enemy": "corrupted_heavy_gunner", "level": 200 },
            { "at": [1.2, 10.0], "enemy": "corrupted_heavy_gunner", "level": 200 }
        ],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    let mut p_wide_no_ud = p_wide.clone();
    if let Some(b) = p_wide_no_ud.bespoke.as_mut() {
        b.conceal_seconds = 0.0;
    }
    let r_wide = fight::run_once(&p_wide, &mut wfsim_engine::rules::rng::Rng::new(7));
    let r_wide_no_ud = fight::run_once(&p_wide_no_ud, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(
        (r_wide.effective_damage() - r_wide_no_ud.effective_damage()).abs() < 1.0,
        "separate multishot arrows hitting 1 enemy each must NOT trigger Unseen Dread: with={:.1}, without={:.1}",
        r_wide.effective_damage(),
        r_wide_no_ud.effective_damage()
    );
}

#[test]
fn kuva_ogris_3d_adhesive_blast_defers_nightwatch_napalm_until_detonation() {
    let make_req = |duration: f64| {
        json!({
            "weapon": "kuva_ogris",
            "mode": "base",
            "mods": ["adhesive_blast", "nightwatch_napalm"],
            "enemy": "corrupted_heavy_gunner",
            "level": 200,
            "steel_path": true,
            "duration": duration,
            "runs": 1,
            "seed": 7,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "headshot_pct": 0.0,
            "weakpoint_aim_pct": 0.0,
            "aiming": false,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        })
    };
    // Before the 4.0 s sticky fuse expires, Nightwatch Napalm must emit 0 field ticks.
    let mut p_early = params(&make_req(3.5));
    p_early.spread = None;
    let r_early = fight::run_once(&p_early, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(
        r_early.field_ticks, 0,
        "Nightwatch Napalm must not burn before Adhesive Blast 4.0s detonation, got {} ticks",
        r_early.field_ticks
    );

    // After the 4.0 s sticky fuse detonates, Nightwatch Napalm burns normally.
    let mut p_after = params(&make_req(6.5));
    p_after.spread = None;
    let r_after = fight::run_once(&p_after, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(
        r_after.field_ticks >= 2,
        "Nightwatch Napalm must burn after Adhesive Blast detonates, got {} ticks",
        r_after.field_ticks
    );
}

#[test]
fn tenet_ferrox_thrown_spends_single_round_mag_and_reloads() {
    let p = params(&json!({
        "weapon": "tenet_ferrox",
        "mode": "alternate",
        "mods": ["vile_acceleration"],
        "enemy": "corrupted_heavy_gunner",
        "level": 200,
        "steel_path": true,
        "duration": 10.0,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    let r = fight::run_once(&p, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert!(r.reloads >= 2, "Tenet Ferrox thrown spear must reload its 1-round mag, got {} reloads", r.reloads);
    assert!(
        r.downtime_seconds > 3.0,
        "Tenet Ferrox thrown spear must incur 2.0s reload downtime, got {:.2}s",
        r.downtime_seconds
    );
}

#[test]
fn alternox_prime_alt_cancels_stale_delayed_blasts_on_refire() {
    let mut p = params(&json!({
        "weapon": "alternox_prime",
        "mode": "alternate",
        "mods": [],
        "enemy": "corrupted_heavy_gunner",
        "level": 200,
        "steel_path": true,
        "duration": 15.0,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    p.multishot = 3.0;
    p.spread = None;
    let rec = record(&p);
    let radial_hits = rec
        .events()
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Damage(d) if d.radial))
        .count();
    // Firing repeatedly replaces the previous orb before its 10 s fuse completes,
    // so stale replaced orbs must never stack delayed terminal explosions.
    assert!(
        radial_hits <= 1,
        "replaced Alternox Prime alt-fire orbs must not stack stale 10s blasts, got {radial_hits}"
    );
}

#[test]
fn vondar_alt_returning_missiles_cap_three_hits_and_home_torso_in_3d() {
    // 1. Single target at 10 m with 100% weakpoint aim, one alt-fire volley (6 missiles):
    //    pass 1 lands at ~0.08 s on head (6 hits), passes 2 & 3 return after 0.6 s / 1.2 s onto torso (12 hits).
    let make_single = |duration: f64| {
        let mut p = params(&json!({
            "weapon": "vondar",
            "mode": "cycle",
            "mods": [],
            "enemy": "thrax_centurion",
            "level": 9999,
            "steel_path": true,
            "duration": duration,
            "runs": 1,
            "seed": 7,
            "player_at": [0.0, 0.0],
            "target_at": [0.0, 10.0],
            "headshot_pct": 100.0,
            "weakpoint_aim_pct": 100.0,
            "aiming": true,
            "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
        }));
        p.cycle = None;
        p.fire_rate = 0.01;
        p.duration_seconds = duration;
        p
    };
    let p_early = make_single(0.4);
    let r_early = fight::run_once(&p_early, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(r_early.shots, 1);
    assert_eq!(r_early.pellets, 6, "only pass 1 should have landed at t=0.4s");
    assert_eq!(r_early.weakpoint_hits, 6, "pass 1 should hit aimed head");

    let p_mid = make_single(1.0);
    let r_mid = fight::run_once(&p_mid, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(r_mid.pellets, 12, "passes 1 and 2 should have landed by t=1.0s");
    assert_eq!(r_mid.weakpoint_hits, 6, "pass 2 must home to TORSO");

    let p_full = make_single(2.0);
    let r_full = fight::run_once(&p_full, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(r_full.shots, 1);
    assert_eq!(r_full.pellets, 18, "all 6 missiles x 3 passes should land by t=2.0s");
    assert_eq!(
        r_full.weakpoint_hits, 6,
        "passes 2 and 3 must home to TORSO, keeping weakpoint_hits at 6"
    );

    // 2. Three lined-up enemies at 10 m, 13 m, 16 m: one volley must cap at 18 total contacts,
    //    never piercing all 3 enemies x 3 passes (= 54).
    let mut p_line = params(&json!({
        "weapon": "vondar",
        "mode": "cycle",
        "mods": [],
        "enemy": "thrax_centurion",
        "level": 9999,
        "steel_path": true,
        "duration": 2.0,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [{"at": [0.0, 13.0]}, {"at": [0.0, 16.0]}],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    p_line.cycle = None;
    p_line.fire_rate = 0.01;
    let r_line = fight::run_once(&p_line, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(
        r_line.pellets, 18,
        "lined-up targets must cap at 6 missiles x 3 hits = 18, got {}",
        r_line.pellets
    );

    // 3. When target 0 dies on pass 1 (with 5 s respawn cooldown), returning missiles re-seek
    //    the live neighbor at [3, 10] for remaining passes instead of wasting them.
    let mut p_reseek = params(&json!({
        "weapon": "vondar",
        "mode": "cycle",
        "mods": [],
        "enemy": "corrupted_heavy_gunner",
        "level": 1,
        "steel_path": false,
        "respawn_cooldown_seconds": 5.0,
        "duration": 2.5,
        "runs": 1,
        "seed": 7,
        "player_at": [0.0, 0.0],
        "target_at": [0.0, 10.0],
        "formation": [{"at": [3.0, 10.0]}],
        "headshot_pct": 0.0,
        "weakpoint_aim_pct": 0.0,
        "aiming": false,
        "scene_3d": { "preset": "source_standard", "placement": { "kind": "supplied" } }
    }));
    p_reseek.cycle = None;
    p_reseek.fire_rate = 0.01;
    p_reseek.foe.base_health = 10.0;
    p_reseek.foe.base_armor = 0.0;
    p_reseek.others[0].params.base_health = 1_000_000.0;
    p_reseek.others[0].params.base_armor = 0.0;
    let r_reseek = fight::run_once(&p_reseek, &mut wfsim_engine::rules::rng::Rng::new(7));
    assert_eq!(r_reseek.kills, 1, "target 0 should die on pass 1");
    assert_eq!(
        r_reseek.pellets, 18,
        "returning missiles must re-seek live neighbor after target 0 dies, got {}",
        r_reseek.pellets
    );
}

fn ballistic_case(id: &str, form: &str, z: f64) -> fight::FightParams {
    let mut p = params(&json!({
        "weapon":id, "form":form, "enemy":"corrupted_heavy_gunner","level":9999,
        "aiming":false,"headshot_pct":0,"target_at":[0.,z],"duration":6.,
        "formation":[{"at":[2.,z+2.]},{"at":[-3.,z+5.]}],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}
    }));
    p.spread = None;
    p.fire_rate = 0.05;
    p
}

#[test]
fn ballistic_seek_hits_a_second_live_body_with_flight_time() {
    for (id, form) in [
        ("angstrum", "incarnon"),
        ("prisma_angstrum", "incarnon"),
        ("cyanex", "base"),
    ] {
        let p = ballistic_case(id, form, 10.);
        let r = record(&p);
        let hits: Vec<_> = r
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Damage(d) if !d.radial && d.part.is_some() => Some((e.subject, e.t)),
                _ => None,
            })
            .collect();
        assert_eq!(hits.len(), 2, "{id} {hits:?}");
        assert_eq!(hits[0].0, Some(0));
        assert_ne!(hits[1].0, Some(0));
        assert!(hits[1].1 > hits[0].1);
        if id == "cyanex" {
            assert_eq!(r.spatial_flights()[0].flight.steering_target, Some(0));
            assert!(
                r.events()
                    .iter()
                    .filter(|e| matches!(&e.kind,Kind::Damage(d) if d.radial))
                    .count()
                    >= 2
            );
        }
    }
}

#[test]
fn ballistic_head_guidance_works_from_body_aim() {
    for id in ["kunai", "mk1_kunai"] {
        for z in [10., 20., 30.] {
            let p = ballistic_case(id, "incarnon", z);
            let r = record(&p);
            let path = &r.spatial_flights()[0].flight;
            assert_eq!(path.steering_target, Some(0), "{id} {z}");
            assert_eq!(path.impacts[0].part, 1, "{id} {z}");
            assert!(direct(&r).contains(&(0, true)));
        }
    }
}

#[test]
fn ballistic_cluster_flight_is_independent_of_the_parent() {
    for id in ["kulstar", "sporelacer_secondary"] {
        let p = ballistic_case(id, "base", 10.);
        let r = record(&p);
        let paths: Vec<_> = r
            .spatial_flights()
            .iter()
            .filter(|s| s.flight.entity == Some("cluster"))
            .collect();
        assert_eq!(paths.len(), 3, "{id}");
        for child in &paths {
            assert!(child.time > 0.);
            assert_eq!(child.flight.detonations.len(), 1);
            assert!(child.flight.detonations[0].seconds > 0.);
            assert!(child.flight.impacts.iter().all(|h| h.body != 0));
        }
        assert!(paths
            .windows(2)
            .all(|a| a[0].flight.detonations[0].point != a[1].flight.detonations[0].point));
    }
}

#[test]
fn ballistic_blob_children_have_separate_surface_and_expiry_clocks() {
    let p = ballistic_case("stug", "incarnon", 10.);
    let r = record(&p);
    let paths: Vec<_> = r
        .spatial_flights()
        .iter()
        .filter(|s| s.flight.entity == Some("blob_fragment"))
        .collect();
    assert_eq!(paths.len(), 2);
    for child in paths {
        let det = &child.flight.detonations;
        assert!(child.time > 1.5);
        assert!((1..=3).contains(&det.len()));
        assert!(det.windows(2).all(|t| t[0].seconds < t[1].seconds));
        assert!(det.iter().all(|h| h.body.is_none() && h.seconds <= 4.));
        assert!(det.len() == 3 || det.last().unwrap().expired);
    }
}

#[test]
fn ballistic_fan_gravity_and_fuse_use_their_own_paths() {
    let mut p = params(
        &json!({"weapon":"fusilai","form":"semi_auto","target_at":[0.,10.],
        "duration":0.5,"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    p.fire_rate = 0.05;
    let r = record(&p);
    let rays = r.spatial_flights();
    assert_eq!(rays.len(), 3);
    assert!((rays[0].flight.direction.0[0] - rays[2].flight.direction.0[0]).abs() > 0.08);
    for z in [10., 20., 30.] {
        let p = ballistic_case("epitaph", "base", z);
        let r = record(&p);
        let path = &r.spatial_flights()[0].flight;
        let point = path
            .impacts
            .first()
            .map(|h| h.point)
            .unwrap_or_else(|| path.detonations[0].point);
        let regime = p
            .scene_3d
            .as_ref()
            .unwrap()
            .active_aim_regime(Some(p.form.id()));
        let origin = if regime == 1 {
            path.basis_origin
        } else {
            path.muzzle
        };
        let straight = origin.along(path.direction, point.minus(origin).length());
        assert!(point.0[1] < straight.0[1], "{z} {point:?} {straight:?}");
        if z == 10. {
            assert_eq!(path.impacts[0].body, 0);
        }
    }
    // A short lob strikes terrain before the reticle. Its shell still opens
    // even if the parent blast has no recipients.
    let mut lob = ballistic_case("sporelacer_secondary", "base", 30.);
    lob.projectile_speed_mps = Some(12.);
    let r = record(&lob);
    let shell = r.spatial_flights().iter().find(|s| s.flight.entity.is_none()).unwrap();
    assert!(shell.flight.impacts.is_empty());
    let ground = &shell.flight.detonations[0];
    assert!(ground.body.is_none() && ground.travel < 15.);
    let children: Vec<_> = r.spatial_flights().iter()
        .filter(|s| s.flight.entity == Some("cluster")).collect();
    assert_eq!(children.len(), 3);
    assert!(children.iter().all(|s| s.flight.muzzle == ground.point));
    let p = ballistic_case("sonicor", "base", 17.);
    let r = record(&p);
    let path = &r.spatial_flights()[0].flight;
    assert!(path.impacts.is_empty());
    assert_eq!(path.detonations[0].travel, 15.);
    assert!((0.28..0.30).contains(&path.detonations[0].seconds));
    assert!(r
        .events()
        .iter()
        .any(|e| matches!(&e.kind, Kind::Damage(d) if d.radial)));
}

#[test]
fn ballistic_partial_volley_spends_only_remaining_rounds() {
    let mut p = params(
        &json!({"weapon":"angstrum","charge_release_pct":67.,"duration":9.,"level":9999,
        "target_at":[0.,10.],"scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}}),
    );
    if let Some(cycle) = p.cycle.take() {
        p = *cycle.base_form;
    }
    p.spread = None;
    p.infinite_reserve = true;
    let r = record(&p);
    let strikes: Vec<_> = r
        .events()
        .iter()
        .filter(|e| matches!(e.kind, Kind::Strike { .. }))
        .collect();
    assert!(strikes.len() >= 2);
    assert_eq!(
        (strikes[0].weapon.magazine, strikes[1].weapon.magazine),
        (1, 0)
    );
    let second = strikes[1].t;
    assert_eq!(
        r.spatial_flights()
            .iter()
            .filter(|f| f.time == second)
            .count(),
        1
    );
    let reload = r
        .events()
        .iter()
        .find(|e| matches!(e.kind, Kind::ReloadStart { .. }))
        .unwrap();
    // One remaining rocket draws for half a second and pays the 2 Hz trigger interval.
    assert!((reload.t - second - 1.).abs() < 1e-6);
}

#[test]
fn ballistic_live_seek_in_the_standard_half_ring() {
    for (weapon, form) in [("angstrum", "incarnon"), ("cyanex", "base")] {
        let mut p = params(&json!({
            "weapon":weapon, "form":form, "enemy":"thrax_centurion",
            "level":200,"steel_path":true,"target_at":[0.,10.],"duration":3.,
            "formation_half_ring":{"count":100,"spacing_m":3.15,"clearance_m":2.8},
            "aiming":false,"weakpoint_aim_pct":0.,"headshot_pct":0.,
            "respawn_cooldown_seconds":5.,
            "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}}
        }));
        p.spread = None;
        p.fire_rate = 0.05;
        let r = record(&p);
        let hits = direct(&r);
        assert_eq!(hits.len(), 2, "{weapon} {hits:?}");
        assert_ne!(hits[0].0, hits[1].0);
    }
}
