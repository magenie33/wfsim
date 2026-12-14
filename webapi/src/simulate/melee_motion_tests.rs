// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use wfsim_engine::rules::geometry::{advance_player_cct, Vec3};

fn heavy(seconds: u32) -> Value {
    json!({
        "weapon":"magistar","mode":"heavy","duration":seconds,"runs":1,
        "enemy":"angst","level":1000,"steel_path":true,"mods":["quickening"],
        "player_at":[0,0],"target_at":[20,0],
        "scene_3d":{"preset":"source_standard","placement":{"kind":"supplied"}},
        "replay":true
    })
}

#[test]
fn melee_motion_follows_misses_and_dates_the_first_primary_damage() {
    let mut request = heavy(10);
    let short = simulate_json(&request);
    let m = &short["replay"]["melee_motion"];
    assert_eq!(short["dps"], 0.0);
    assert!(m["first_hit_s"].is_null());
    assert!(m["displacement_m"].as_f64().unwrap() > 0.);
    assert!(
        m["final_distance_m"].as_f64().unwrap()
            > short["attack_range"]["melee_sweep_m"].as_f64().unwrap()
    );
    request["duration"] = json!(30);
    let result = simulate_json(&request);
    let replay = &result["replay"];
    let m = &replay["melee_motion"];
    assert_eq!(m["initial_distance_m"], 20.0);
    assert_eq!(result["attack_range"], short["attack_range"]);
    assert!(m["first_hit_s"].as_f64().unwrap() > 10.);
    assert!(m["final_distance_m"].as_f64().unwrap() < 1.);
    let poses = m["poses"].as_array().unwrap();
    assert_eq!(poses.len(), replay["t"].as_array().unwrap().len());
    assert!(poses
        .iter()
        .all(|p| p[0].as_f64().unwrap() < p[4].as_f64().unwrap()));
    request["run"] = replay["run"].clone();
    let record = crate::log::log_json(&request);
    let first = record["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "damage" && e["body"] == 0 && e["combatant"] == 0)
        .unwrap();
    assert_eq!(first["t"], m["first_hit_s"]);
    request.as_object_mut().unwrap().remove("scene_3d");
    let planar = simulate_json(&request);
    assert!(planar["replay"]["melee_motion"].is_null());
    assert_eq!(planar["dps"], 0.0);
}

#[test]
fn melee_motion_reorients_after_passing_and_respects_primary_priority() {
    let mut request = heavy(10);
    request["formation"] = json!([{"at":[24,0]}]);
    let sim = PreparedSimulation::new(&request).unwrap();
    let scene = sim.params.scene_3d.as_ref().unwrap();
    let profile = sim.params.melee_sweep.unwrap();
    let mut loc = scene.init_melee_locomotion();
    // An action keeps its heading across windows, even after crossing the target.
    let clip = wfsim_engine::rules::geometry::MeleeClipBinding {
        clip_id: 0,
        weapon_clip_id: None,
        window_ordinal: u16::MAX,
        ends_action: false,
    };
    let window = |loc: &mut wfsim_engine::scene::Melee3dLocomotion, ends_action| {
        scene.sweep_melee_event(
            profile,
            Some(wfsim_engine::rules::geometry::MeleeClipBinding {
                ends_action,
                ..clip
            }),
            false,
            2.5,
            false,
            &[true, true],
            true,
            loc,
        );
    };
    window(&mut loc, false);
    loc.pos.0[0] = 23.;
    window(&mut loc, true);
    assert!(loc.heading_xz.0 > 0.99);
    window(&mut loc, true);
    assert!(loc.heading_xz.0 < -0.99);
    loc.heading_xz = (1., 0.);
    scene.sweep_melee_event(
        profile,
        None,
        false,
        2.5,
        false,
        &[true, true],
        false,
        &mut loc,
    );
    assert!(loc.heading_xz.0 < -0.99);
    scene.sweep_melee_event(
        profile,
        None,
        false,
        2.5,
        false,
        &[false, true],
        false,
        &mut loc,
    );
    assert!(loc.heading_xz.0 > 0.99);
}

#[test]
fn melee_motion_stops_at_a_front_obstacle_and_can_slide_past_the_side() {
    let origin = Vec3([0., 0., 0.]);
    let front = (Vec3([0., 0., 3.]), 0.75);
    let next = (Vec3([0., 0., 6.]), 0.75);
    let stopped = advance_player_cct(origin, (0., 1.), 1., 0., 10., &[front, next]);
    assert!((stopped.0[2] - 2.25).abs() < 1e-6);
    let passed = advance_player_cct(
        origin,
        (0., 1.),
        1.,
        0.,
        10.,
        &[(Vec3([0.4, 0., 3.]), 0.75)],
    );
    assert!(passed.0[2] > 3. && passed.0[0] < 0.);
}
