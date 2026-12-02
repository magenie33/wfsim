use super::*;
use crate::board_rows::{board_fold_json, board_runs_json, board_score_json, fold_runs, measured};
use wfsim_engine::fight::Shard;

#[test]
fn shotgun_riven_below_minus_one_hundred_percent_fire_rate_finishes() {
    let request = json!({"weapon":"strun", "duration":8, "runs":2, "seed":7,
        "distance":0, "headshot_pct":0,
        "mods":["critical_deceleration", "tainted_shell", "riven:slow"],
        "rivens":[{"id":"slow", "spec":{"bonuses":[
            {"id":"damage", "roll":1.0}, {"id":"critical_chance", "roll":1.0}],
            "malus":{"id":"fire_rate", "roll":1.1}}}]});
    let prepared = PreparedSimulation::new(&request).unwrap();
    assert!(prepared.params.fire_rate < 0.0, "the reported negative bucket is represented");
    let result = simulate_json(&request);
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["shots"], json!(1.0));
    assert!(result["dps"].as_f64().unwrap().is_finite());
    let mut longer = request.clone();
    longer["duration"] = json!(45);
    let result = simulate_json(&longer);
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["shots"], json!(1.0), "an unmapped refire profile retains its numerical guard");
    longer["weapon"] = json!("hek");
    let native = PreparedSimulation::new(&longer).unwrap();
    assert!(native.params.fire_rate < 0.0);
    assert!(matches!(native.params.refire, wfsim_engine::model::RefireRule::SemiAutomatic { .. }));
    let result = simulate_json(&longer);
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["shots"], json!(3.0), "the audited default inner floor is 3 RPM");
}

#[test]
fn claws_use_family_intervals_and_ignore_legacy_overrides() {
    let mut request = json!({"weapon":"adarza_claws", "duration":1.01,
        "runs":1, "distance":0, "headshot_pct":0, "mods":["maul", "bite"]});
    let assumed = PreparedSimulation::new(&request).unwrap();
    assert_eq!(assumed.params.refire.assumed_interval(), Some(1.1333334));
    assert_eq!(simulate_json(&request)["shots"], json!(1.0));
    let mut dog = request.clone();
    dog["weapon"] = json!("chesa_claws");
    assert_eq!(PreparedSimulation::new(&dog).unwrap().params.refire.assumed_interval(), Some(1.0));
    assert_eq!(simulate_json(&dog)["shots"], json!(2.0));
    assert!(crate::parse_optimize(&json!({"weapon":"adarza_claws", "mods":{"maul":"search"},
        "build_min":1, "build_size":1, "duration":1.01, "runs":1})).is_ok());
    for value in [json!(0), json!(-1), json!("0.2"), json!(3601), json!(0.2)] {
        request["attack_interval_seconds"] = value;
        assert_eq!(simulate_json(&request)["shots"], json!(1.0));
    }
    request["attack_interval_seconds"] = json!(0.2);
    let prepared = PreparedSimulation::new(&request).unwrap();
    assert_eq!(prepared.params.refire.assumed_interval(), Some(1.1333334));
    assert!(prepared.params.no_magazine);
    assert_eq!(simulate_json(&request)["shots"], json!(1.0));
    assert_eq!(crate::riven_json(&json!({"weapon":"adarza_claws"}))["ok"], json!(false));
    let before = crate::tenno::wielder_from(&request, crate::registry::weapon_of(&request).unwrap());
    request["wielder"] = json!({"companion":"sentinel", "mods":[{"id":"fired_up","rank":5}]});
    let after = crate::tenno::wielder_from(&request, crate::registry::weapon_of(&request).unwrap());
    assert!(before.element_per_hit.is_none() && after.element_per_hit.is_none());
}

fn requests() -> Vec<Value> {
    let calls: Vec<Value> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"), "/../tests/fixtures/simulation-cost.json"
    ))).unwrap();
    calls.into_iter().filter(|c| c["path"] == "/api/board/fold").map(|c| {
        let mut request = c["body"]["request"].clone();
        request["duration"] = json!(8);
        request
    }).collect()
}

#[test]
fn board_preparation_cache_distinguishes_rolls_and_reuses_across_threads() {
    let cache = PreparedCache::new();
    let mut rows = requests().into_iter().filter(|req| req["rivens"].is_array());
    let a = rows.next().expect("low roll fixture");
    let b = rows.next().expect("high roll fixture");
    assert_eq!(a["mods"], b["mods"]);
    assert_ne!(a["rivens"], b["rivens"]);

    let cross_thread = |req: &Value| {
        std::thread::scope(|scope| scope.spawn(|| cache.get(req).unwrap()).join().unwrap())
    };
    let first = cross_thread(&a);
    let second = cross_thread(&b);
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(Arc::ptr_eq(&second, &cross_thread(&b)));
    if PREPARED_CACHE_SLOTS > 1 {
        assert!(Arc::ptr_eq(&first, &cross_thread(&a)));
    }
    for (req, held, from) in [(&b, &second, 7), (&a, &first, 0), (&a, &first, 2)] {
        assert_eq!(
            held.shard_json(from, 1).to_string(),
            PreparedSimulation::new(req).unwrap().shard_json(from, 1).to_string(),
        );
    }

    let mut big = b.clone();
    big["ignored"] = json!("x".repeat(MAX_CACHED_KEY_WEIGHT));
    assert!(!Arc::ptr_eq(&cross_thread(&big), &cross_thread(&big)));
    assert!(cache.get(&json!({"weapon":"not_a_weapon"})).is_err());
    assert!(Arc::ptr_eq(&second, &cross_thread(&b)));

    for i in 0..PREPARED_CACHE_SLOTS {
        let mut next = a.clone();
        next["seed"] = json!(12345 + i);
        let _ = cross_thread(&next);
    }
    assert!(!Arc::ptr_eq(&first, &cross_thread(&a)));
    assert_eq!(first.shard_json(0, 1).to_string(), cross_thread(&a).shard_json(0, 1).to_string());
}

#[test]
fn board_preparation_cache_key_preserves_signed_zero_and_number_kinds() {
    let cache = PreparedCache::new();
    let request = |n: Value| json!({"weapon":"strun", "extra":{"a":[n]}});
    let plus = request(json!(0.0));
    let minus = request(json!(-0.0));
    let integer = request(json!(0));
    let held = cache.get(&plus).unwrap();
    assert!(Arc::ptr_eq(&held, &cache.get(&plus).unwrap()));
    assert!(!Arc::ptr_eq(&held, &cache.get(&minus).unwrap()));
    assert!(!Arc::ptr_eq(&held, &cache.get(&integer).unwrap()));
}

#[test]
fn board_score_matches_legacy_after_interleaved_single_and_crowd_runs() {
    let fixtures = requests();
    let single = fixtures.iter().find(|req| req["weapon"] == "torid" && req["formation"].is_null()).unwrap();
    let crowd = fixtures.iter().find(|req| req["formation"].is_array()).unwrap();
    let rows = [(single, "dps"), (crowd, "kpm")].map(|(req, metric)| {
        let mut req = req.clone();
        req["metric"] = json!(metric);
        req["run_series"] = json!(true);
        req
    });
    let runs = |request: &Value, from| {
        let body = json!({"request":request, "from":from, "count":2});
        let answer: Value = serde_json::from_str(&crate::route_text("/api/board/runs", &body.to_string())).unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        answer["shards"].clone()
    };
    let later = [runs(&rows[0], 2), runs(&rows[1], 2)];
    let earlier = [runs(&rows[1], 0), runs(&rows[0], 0)];
    for ((request, later), earlier) in rows.iter().zip(later).zip(earlier.into_iter().rev()) {
        let first = board_fold_json(&json!({"request":request, "pieces":earlier}));
        assert_eq!(first["ok"], true, "{first}");
        let second = json!({"request":request, "acc":first["acc"], "pieces":later});
        let folded: Value = serde_json::from_str(&crate::route_text("/api/board/fold", &second.to_string())).unwrap();
        let whole = board_fold_json(&json!({"request":request, "from":0, "count":4}));
        assert_eq!(folded.to_string(), whole.to_string());

        let metric = wfsim_engine::rules::metrics::get(request["metric"].as_str().unwrap()).unwrap();
        let acc: Shard = serde_json::from_value(folded["acc"].clone()).unwrap();
        let report = measured(request, &acc);
        assert_eq!(report["ok"], true, "{report}");
        let raw = report[metric.field].as_f64().unwrap();
        let counts: serde_json::Map<String, Value> = wfsim_engine::fight::WORK_COUNTERS.iter()
            .copied().zip(acc.work_counts()).map(|(key, value)| (key.to_string(), json!(value)))
            .chain(std::iter::once(("gas".to_string(), json!(acc.gas)))).collect();
        let expected = json!({"ok":true, "score":metric.of(raw, request["duration"].as_f64().unwrap()),
            "metric":metric.id, "work":acc.work(), "counts":counts});
        assert_eq!(board_score_json(&json!({"request":request, "acc":folded["acc"]})).to_string(),
            expected.to_string());
    }
}

#[test]
fn prepared_ranges_match_the_simulator_including_rng_series_and_gas() {
    for mut request in requests() {
        for series in [false, true] {
            request["run_series"] = json!(series);
            let prepared = PreparedSimulation::new(&request).unwrap();
            for (from, count) in [(7, 3), (0, 2), (7, 3), (u32::MAX - 1, 1), (0, 0)] {
                let mut progress = Vec::new();
                let actual = prepared.shard(from, count, &mut |done, total| progress.push((done, total))).unwrap();
                let expected = simulate_shard_json(&request, from, count, &mut |_, _| {});
                assert_eq!(serde_json::to_value(actual).unwrap(), expected, "{request}: {from}+{count}");
                assert_eq!(progress, (1..=count).map(|done| (done, count)).collect::<Vec<_>>());
            }
            assert!(prepared.shard(u32::MAX, 1, &mut |_, _| {}).is_err());
        }
    }
}

#[test]
fn prepared_board_batches_keep_one_shard_per_run_and_the_json_boundary() {
    for request in requests() {
        for (from, count) in [(5, 4), (u32::MAX - 1, u32::MAX)] {
            let expected: Vec<Value> = (from..from.saturating_add(count))
                .map(|index| simulate_shard_json(&request, index, 1, &mut |_, _| {})).collect();
            let actual = board_runs_json(&json!({"request": request, "from": from, "count": count}));
            assert_eq!(actual, json!({"ok": true, "shards": expected}));
            let mut acc = Shard::default();
            for shard in &expected {
                acc.merge(&serde_json::from_value(shard.clone()).unwrap());
            }
            let folded = board_fold_json(&json!({"request": request, "from": from, "count": count}));
            assert_eq!(folded, json!({"ok": true, "acc": acc}));
        }
        let first = board_fold_json(&json!({"request": request, "from": 0, "count": 2}));
        let continued = board_fold_json(&json!({"request": request, "from": 2, "count": 3, "acc": first["acc"]}));
        let whole = board_fold_json(&json!({"request": request, "from": 0, "count": 5}));
        assert_eq!(continued, whole);
    }
}

#[test]
fn empty_board_ranges_leave_an_invalid_request_unread() {
    let request = json!({"weapon": "not_a_weapon"});
    for (from, count) in [(0, 0), (u32::MAX, 3)] {
        assert_eq!(board_runs_json(&json!({"request": request, "from": from, "count": count})),
            json!({"ok": true, "shards": []}));
        let mut acc = Shard::default();
        fold_runs(&request, &mut acc, from, count).unwrap();
        assert_eq!(serde_json::to_value(acc).unwrap(), serde_json::to_value(Shard::default()).unwrap());
    }
}

#[test]
fn prepared_refusals_are_the_simulators_refusals() {
    for request in [
        json!({"weapon": "not_a_weapon"}),
        json!({"weapon": "braton", "mods": ["not_a_mod"]}),
        json!({"weapon": "braton", "arcane": ["not_an_arcane"]}),
    ] {
        let expected = simulate_shard_json(&request, 0, 1, &mut |_, _| {});
        assert_eq!(expected["ok"], false);
        let actual = match PreparedSimulation::new(&request) {
            Err(error) => error,
            Ok(_) => panic!("invalid request accepted: {request}"),
        };
        assert_eq!(actual, expected);
        assert_eq!(board_runs_json(&json!({"request": request, "from": 0, "count": 2})), expected);
        let mut acc = Shard::default();
        assert_eq!(fold_runs(&request, &mut acc, 0, 2).unwrap_err(), expected);
    }
}

#[test]
fn a_prepared_request_is_owned_and_runs_share_no_live_state() {
    for mut request in requests() {
        let original = request.clone();
        let prepared = PreparedSimulation::new(&request).unwrap();
        request["seed"] = json!(98317);
        request["mods"] = json!([]);
        let actual = std::thread::scope(|scope| {
            let first = scope.spawn(|| prepared.shard_json(7, 2));
            let second = scope.spawn(|| prepared.shard_json(0, 3));
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert_eq!(actual[0], simulate_shard_json(&original, 7, 2, &mut |_, _| {}));
        assert_eq!(actual[1], simulate_shard_json(&original, 0, 3, &mut |_, _| {}));
    }
}

#[test]
fn gladiator_wielder_and_weapon_members_share_the_combo_bonus() {
    let mut request = json!({"weapon":"magistar", "duration":1, "runs":1,
        "mods":["gladiator_might","gladiator_rush","gladiator_vice"]});
    let check = |v: &Value, expected: f64| {
        let prepared = PreparedSimulation::new(v).unwrap();
        assert!((prepared.params.crit_chance_per_combo - expected).abs() < 1e-9,
            "{} instead of {expected}", prepared.params.crit_chance_per_combo);
    };
    check(&request, 0.3);
    let armed = PreparedSimulation::new(&request).unwrap().params;
    let mut empty = request.clone();
    empty["mods"] = json!([]);
    let bare = PreparedSimulation::new(&empty).unwrap().params;
    assert!((armed.crit_multiplier / bare.crit_multiplier - 1.6).abs() < 1e-5);
    assert!((armed.fire_rate / bare.fire_rate - 1.3).abs() < 1e-5);
    assert!((armed.combo_duration_seconds - bare.combo_duration_seconds - 6.0).abs() < 1e-5);
    request["wielder"] = json!({"frame":"valkyr", "mods":[{"id":"gladiator_aegis"},
        {"id":"gladiator_resolve"},{"id":"gladiator_finesse"}]});
    check(&request, 0.6);
    let panel = crate::panel::panel_json(&request);
    assert!(panel["conditionals"].as_array().unwrap().iter().any(|c|
        c["mod"] == "Gladiator" && c["why"].as_str().is_some_and(|s| s.contains("6 of 6"))), "{panel}");
    request["mods"] = json!([]);
    check(&request, 0.3);
    request["wielder"]["mods"] = json!([{"id":"gladiator_aegis"},{"id":"gladiator_aegis"}]);
    check(&request, 0.1);
    request["weapon"] = json!("braton");
    check(&request, 0.0);
}

#[test]
fn gun_arcane_combo_duration_is_scoped_to_the_wielders_melee_clock() {
    let params = |v: Value| PreparedSimulation::new(&v).unwrap().params;
    let mut v = json!({"weapon":"magistar","mods":[]});
    let bare = params(v.clone()).combo_duration_seconds;
    for (primary, secondary, extra) in [
        ("primary_dexterity@4", "", 0.0),
        ("primary_dexterity", "", 7.5),
        ("", "secondary_dexterity", 7.5),
        ("primary_dexterity", "secondary_dexterity", 15.0),
        ("secondary_dexterity", "primary_dexterity", 0.0),
    ] {
        v["primary_support_arcane"] = json!(primary);
        v["secondary_support_arcane"] = json!(secondary);
        let built = params(v.clone());
        assert_eq!(built.combo_duration_seconds, bare + extra);
        assert!(built.arcane.buffs.is_empty());
    }
    v["primary_support_arcane"] = json!("primary_dexterity");
    v["solo_weapon"] = json!(true);
    assert_eq!(params(v.clone()).combo_duration_seconds, bare);
    v["solo_weapon"] = json!(false);
    v["weapon"] = json!("braton");
    let gun = params(v.clone());
    v["primary_support_arcane"] = Value::Null;
    assert_eq!(params(v).combo_duration_seconds, gun.combo_duration_seconds);
}

#[test]
fn heavy_attack_efficiency_reads_the_subupgrade_condition() {
    for weapon in ["skana", "skana_prime", "prisma_skana", "anku", "ack_and_brunt"] {
        let armor = weapon == "ack_and_brunt";
        let suffix = if armor { "templars_wrath" } else { "guardians_promise" };
        let mut v = json!({"weapon":weapon, "mods":[], "mode":"heavy",
            "evolutions":[format!("{weapon}_{suffix}")],"wf_armor":450,"overshields":false});
        let efficiency = |v:&Value| PreparedSimulation::new(v).unwrap().params.heavy_attack_efficiency;
        assert_eq!(efficiency(&v),0.0,"{weapon}");
        if armor { v["wf_armor"] = json!(451); } else { v["overshields"] = json!(true); }
        assert!((efficiency(&v) - if armor {0.7} else {0.8}).abs() < 1e-6,"{weapon}");
    }
}

#[test]
fn lone_blade_reads_the_drawn_melee_and_caps_the_damage_on_later_targets() {
    let mut v = json!({"weapon":"nami_solo","mods":[],"mode":"base","evolutions":["nami_solo_lone_blade"],"melee_equipped":false});
    let ft = |v:&Value| PreparedSimulation::new(v).unwrap().params.follow_through.unwrap();
    assert!((ft(&v) - 0.7).abs() < 1e-6);
    v["melee_equipped"] = json!(true);
    assert_eq!(ft(&v),1.0);
}

#[test]
fn hound_weapons_run_their_estimated_cycle_on_the_hound_seat() {
    for weapon in ["akaten", "batoten", "lacerten"] {
        let v = json!({"weapon":weapon,"mods":["pressure_point"],"duration":1.01,"runs":1,"distance":0,"headshot_pct":0});
        let p = PreparedSimulation::new(&v).unwrap();
        assert_eq!(p.params.refire.assumed_interval(), Some(1.0));
        assert_eq!(p.params.tenno.id,"prototype_hound");
        assert_eq!(simulate_json(&v)["shots"],2.0);
        assert!(crate::parse_optimize(&json!({"weapon":weapon,"mods":{"pressure_point":"search"},
            "build_min":1,"build_size":1})).is_ok());
    }
}

#[test]
fn frame_arcane_grants_use_the_recipient_and_rank_of_the_equipped_card() {
    let effect = |weapon: &str, card: &str, rank: u32| {
        let frame = if weapon == "peacemaker" { "mesa" } else { "ash" };
        let v = json!({"weapon":weapon,"mods":[],"wielder":{"frame":frame,"arcanes":[{"id":card,"rank":rank}]}});
        let built=PreparedSimulation::new(&v).unwrap();
        built.params.stacking_buffs.into_iter().find(|b| b.id == card)
    };
    for (card, yes, no) in [
        ("arcane_acceleration","braton","hek"), ("arcane_tempo","hek","braton"),
        ("arcane_momentum","vectis","braton"), ("arcane_velocity","lato","braton"),
        ("arcane_rage","hek","lato"), ("arcane_awakening","lato","hek"), ("arcane_precision","lato","braton"),
    ] {
        let first = effect(yes,card,0).unwrap_or_else(|| panic!("missing rank 0 {card} on {yes}"));
        let last = effect(yes,card,5).unwrap();
        assert!(last.per_stack > first.per_stack && last.chance == first.chance);
        assert_eq!(last.duration,first.duration);
        assert!(effect(no,card,5).is_none(),"{card} on {no}");
    }
    assert_eq!(effect("lato","arcane_precision",5).unwrap().per_stack,3.0);
    assert!((effect("peacemaker","arcane_precision",5).unwrap().per_stack-1.8).abs()<1e-6);
}

#[test]
fn syndicate_augment_rank_changes_weapon_affinity_required_but_not_the_radial() {
    for (rank, fill) in [(0,4000.0),(1,2000.0),(2,1000.0/0.75),(3,1000.0)] {
        let id = if rank==3 { "blade_of_truth".into() } else {format!("blade_of_truth@{rank}")};
        let v=json!({"weapon":"jaw_sword","mods":[id]});
        let effect=PreparedSimulation::new(&v).unwrap().params.syndicate_radial.unwrap();
        assert_eq!(effect.affinity_to_fill,fill);
        assert_eq!((effect.damage,effect.radius_m,effect.cooldown_seconds),(1000.0,25.0,30.0));
    }
}

#[test]
fn nira_slam_counts_both_frame_slots_and_the_whip_card() {
    for (piece, extra) in [("",0.0),("niras_contempt",1.5)] {
        let mods = if piece.is_empty() { vec![] } else { vec![piece] };
        let mut v=json!({"weapon":"atterax","mode":"heavy_slam","mods":mods,
            "wielder":{"frame":"valkyr","mods":[{"id":"niras_hatred","rank":0}],"exilus":{"id":"niras_anguish"}}});
        assert_eq!(PreparedSimulation::new(&v).unwrap().params.slam_damage,3.0+extra);
        v["wielder"]["exilus"]=Value::Null;
        assert_eq!(PreparedSimulation::new(&v).unwrap().params.slam_damage,1.5+extra);
    }
}

#[test]
fn battery_reads_armor_after_mods_at_each_arcane_rank() {
    let energy=|mods: Vec<Value>,arcanes:Vec<Value>| {
        let v=json!({"weapon":"braton","mods":[],"wielder":{"frame":"valkyr","mods":mods,"arcanes":arcanes}});
        let t=PreparedSimulation::new(&v).unwrap().params.tenno;
        (t.energy,t.armor)
    };
    let mods=vec![json!({"id":"steel_fiber"})];
    let (base, armor)=energy(mods.clone(),vec![]);
    for rank in 0..=5 {
        let (actual,_)=energy(mods.clone(),vec![json!({"id":"arcane_battery","rank":rank})]);
        assert!((actual-base-(armor*0.05*f64::from(rank+1)).min(1000.0)).abs()<1e-5);
    }
}

#[test]
fn selected_melee_frame_passives_follow_the_weapon_class_and_heavy_input() {
    let p=|w:&str, frame:&str| PreparedSimulation::new(&json!({"weapon":w,"mode":"heavy","mods":[],"wielder":{"frame":frame}})).unwrap().params;
    let base=p("skana","ash");
    let k=p("skana","kullervo");
    assert!((k.heavy_attack_efficiency - base.heavy_attack_efficiency - 0.75).abs()<1e-7);
    for frame in ["excalibur","excalibur_prime","excalibur_umbra"] {
        assert!((p("skana",frame).fire_rate / base.fire_rate - 1.1).abs()<1e-6);
        assert_eq!(p("magistar",frame).fire_rate,p("magistar","ash").fire_rate);
    }
}
