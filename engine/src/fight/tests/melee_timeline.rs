//! The Gemini Cross timeline and melee combo event playback.
use super::*;

fn fixture(form: &str, extra: &[&str]) -> FightParams {
    let weapon = if form == "neutral" { "praedos".to_string() } else { format!("praedos_{form}") };
    let mut base = crate::model::WeaponBase::from_data(&weapon, true, &[]);
    base.base_fire_rate = 1.0;
    base.base_crit_chance = 0.0;
    base.base_status_chance = 0.0;
    let pool = crate::data::mods::pool_for_weapon(&weapon);
    let ids = std::iter::once("gemini_cross").chain(extra.iter().copied());
    let mods = ids.map(|id| pool.iter().find(|m| m.id == id).unwrap()).collect::<Vec<_>>();
    let panel = crate::build::loadout::resolve(&base, &mods, crate::model::StackPolicy::Emergent);
    let arena = crate::arena::Arena::training(12.0);
    FightParams::for_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none(), || panel.clone())
}

fn sweep_times(p: &FightParams) -> Vec<f64> {
    sweeps_in(&posed::fixture(p))
}

fn sweeps_in(p: &FightParams) -> Vec<f64> {
    let rec = record(p, 7, 0.0, f64::INFINITY, 30_000, 0);
    rec.spatial_flights().iter()
        .filter(|trace| trace.flight.entity == Some("melee_sweep_3d"))
        .map(|trace| trace.time)
        .collect()
}

fn near(got: &[f64], want: &[f64]) {
    assert!(got.len() >= want.len(), "contacts {got:?}; expected {want:?}");
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() < 1e-8, "contacts {got:?}; expected {want:?}");
    }
}

fn script_cycle(p: &FightParams) -> (Vec<f64>, f64) {
    let mut expected = Vec::new();
    let mut elapsed = 0.0;
    for h in &p.combo_script {
        elapsed += h.windup_seconds;
        expected.push(elapsed + h.hit_delay_seconds.unwrap());
        elapsed += h.delay_seconds;
    }
    (expected, elapsed)
}

#[test]
fn all_six_gemini_cross_modes_follow_their_events_and_attack_speed() {
    for (form, inputs, events) in [
        ("neutral", 5, 18), ("forward", 3, 3), ("block", 2, 11),
        ("block_forward", 4, 7), ("heavy", 2, 4), ("slide", 1, 2),
    ] {
        let p = fixture(form, &[]);
        assert_eq!(p.combo_script.len(), events, "{form}");
        assert_eq!(p.combo_script.iter().filter(|h| h.ends_input()).count(), inputs, "{form}");
        let (expected, cycle) = script_cycle(&p);
        let mut repeated = expected.clone();
        repeated.extend(expected.iter().map(|t| t + cycle));
        near(&sweep_times(&p), &repeated);
        let faster = fixture(form, &["fury"]);
        if form != "heavy" {
            near(&sweep_times(&faster), &repeated.iter().map(|t| t / f64::from(1.3_f32)).collect::<Vec<_>>());
        }
    }
}

#[test]
fn bare_ground_inputs_play_their_default_combos_without_errors() {
    for weapon in ["praedos", "magistar"] {
        for form in ["neutral", "forward", "block", "block_forward"] {
            let id = if form == "neutral" { weapon.to_string() } else { format!("{weapon}_{form}") };
            let mut base = crate::model::WeaponBase::from_data(&id, true, &[]);
            base.base_fire_rate = 1.0;
            base.base_crit_chance = 0.0;
            base.base_status_chance = 0.0;
            let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
            let arena = crate::arena::Arena::training(12.0);
            let p = FightParams::for_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none(), || panel.clone());
            let (expected, cycle) = script_cycle(&p);
            assert!(!expected.is_empty(), "{id}");
            let mut repeated = expected.clone();
            repeated.extend(expected.iter().map(|t| t + cycle));
            near(&sweep_times(&p), &repeated);
            assert!(crate::data::weapons::combo_error(&id, panel.form, None).is_none());
        }
    }
}

#[test]
fn source_index_overrides_stay_with_their_hand_when_events_are_sorted() {
    let p = fixture("neutral", &[]);
    let events = p.combo_script.iter().filter(|h| h.event_timing.unwrap().input == 1).collect::<Vec<_>>();
    assert_eq!(events.iter().map(|h| h.multiplier).collect::<Vec<_>>(), [1.0, 0.5, 1.0, 1.0, 0.5]);
    assert_eq!(events[2].forced_procs, ["slash"]);
    assert!(events[4].forced_procs.is_empty());
    let p = fixture("block_forward", &[]);
    assert_eq!(p.combo_script.iter().find(|h| h.event_timing.unwrap().input == 2).unwrap().slash_multiplier, 1.25);
}

#[test]
fn tennokai_counts_whole_inputs_and_plays_each_heavy_event() {
    let all_inputs_land = |p: &FightParams| {
        let mut p = posed::fixture(p);
        let mut scene = p.scene_3d.input().clone();
        // Enclose the clip path so every input earns its contact before the
        // fourth input converts. Controller size and movement stay independent.
        scene.enemies[0].proxies[0].shape = crate::rules::geometry::Shape::Box { half_extents: [8.0; 3] };
        p.scene_3d = std::sync::Arc::new(crate::scene::Scene::new(scene, 1).unwrap());
        sweeps_in(&p)
    };
    for (form, before, four_inputs, first_light, first_hits) in [
        ("neutral", 16, 0.933333 + 0.833333 + 0.733333 + 0.566667, 0.933333 * 0.574597, 2),
        ("block_forward", 7, 2.2, 1.166667 * 0.483794, 1),
    ] {
        let p = fixture(form, &["disciplines_merit"]);
        let heavy = four_inputs + 0.666667 * 0.191532;
        let next_light = four_inputs + 0.666667 + first_light;
        let mut want = vec![heavy, heavy];
        want.extend(std::iter::repeat_n(next_light, first_hits));
        near(&all_inputs_land(&p)[before..], &want);
        assert_eq!(p.tennokai.windup_seconds, 0.0);
        let faster_charge = fixture(form, &["disciplines_merit", "killing_blow"]);
        near(&all_inputs_land(&faster_charge)[before..], &want);
    }
}

#[test]
fn one_input_can_contain_two_actions_with_independent_charge_and_motion() {
    let source = "inputs:\n  - actions:\n      - source: /first\n        animation: /first_anim\n        duration_seconds: 1.0\n        charge: {animation: /charge, duration_seconds: 0.2}\n        events: [{at_seconds: 0.4, kind: sweep, multiplier: 1, combo_points: 1}]\n      - source: /second\n        animation: /second_anim\n        duration_seconds: 2.0\n        charge: {animation: /charge, duration_seconds: 0.5}\n        events: [{at_seconds: 0.6, kind: sweep, multiplier: 1, combo_points: 1}]\n";
    let timeline: crate::model::MeleeTimeline = serde_norway::from_str(source).unwrap();
    let mut p = fixture("neutral", &[]);
    p.combo_script = timeline.compile();
    near(&sweep_times(&p), &[0.6, 2.3, 4.3, 6.0]);
    assert_eq!(p.combo_script.iter().filter(|h| h.ends_input()).count(), 1);
    let mut invalid: crate::model::MeleeTimeline = serde_norway::from_str(source).unwrap();
    invalid.inputs[0].actions[0].events[0].at_seconds = 1.1;
    assert!(std::panic::catch_unwind(|| invalid.compile()).is_err(), "an event outside its animation must fail");
    let mut idle: crate::model::MeleeTimeline = serde_norway::from_str(source).unwrap();
    idle.inputs[0].actions[1].events.clear();
    p.combo_script = idle.compile();
    near(&sweep_times(&p), &[0.6, 4.3, 8.0]);
}

#[test]
fn ordinary_heavy_charge_and_motion_take_separate_speed_buckets() {
    let charge = 0.69999999;
    let strike = 0.666667 * 0.191532;
    near(&sweep_times(&fixture("heavy", &[])), &[charge + strike, charge + strike]);
    near(&sweep_times(&fixture("heavy", &["fury"])), &[charge + strike / 1.3, charge + strike / 1.3]);
    near(&sweep_times(&fixture("heavy", &["killing_blow"])), &[charge / 1.6 + strike, charge / 1.6 + strike]);
}

#[test]
fn a_timed_heavy_waits_for_the_combo_rung_between_actual_strikes() {
    let mut p = fixture("heavy", &["corrupt_charge"]);
    p.fire_rate = 2.0;
    for h in &mut p.combo_script { h.windup_seconds = 0.0; }
    let first = 0.666667 * 0.191532 / 2.0;
    near(&sweep_times(&p), &[first, first, first + 0.5, first + 0.5, first + 1.0, first + 1.0]);
}
