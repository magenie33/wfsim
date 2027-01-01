// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

fn request() -> Value {
    json!({"weapon": "braton_prime", "enemy": "thrax_centurion", "level": 100,
        "duration": 0.5, "runs": 2, "candidate_runs": 1, "finalists": 2, "strategy": "quick",
        "mods": {"serration": "search", "hellfire": "search", "cryo_rounds": "search"},
        "build_size": 2, "starts": [{"slots": ["hellfire", "cryo_rounds"]}, {"slots": []}],
        "limits": {"require": {"mods": ["serration"]}}})
}

fn run(v: &Value) -> Value {
    run_optimize(parse_optimize(v).unwrap(), &FunnelState::default(), |_, _| {}, None)
}

fn fleet(v: &Value) -> Value {
    let with = |fleet: Value| { let mut v=v.clone(); v["quick_fleet"]=fleet; run(&v) };
    let mut scores=Vec::<Value>::new();
    for step in 0..100 {
        let out=with(json!({"lead":true,"fresh":step == 0,"scores":scores}));
        let Some(pending)=out.get("pending") else { return out };
        scores=with(json!({"score":pending}))["scores"].as_array().unwrap().clone();
    }
    panic!("the fleet did not settle");
}

#[test]
fn final_requirements_replace_unfixed_cards_in_every_start_and_replay() {
    let out = run(&request());
    let rows = out["results"].as_array().unwrap();
    assert!(!rows.is_empty(), "{out}");
    assert!(out["failed_starts"].as_array().unwrap().is_empty(), "{out}");
    for row in rows {
        assert!(row["mods"].as_array().unwrap().contains(&json!("serration")), "{row}");
        let sim = crate::simulate::simulate_json(&row["replay"]);
        assert_eq!(sim["score"], row["kill_progress"], "{row}");
    }
    assert_eq!(fleet(&request())["results"], out["results"]);
}

#[test]
fn four_element_branches_replay_identically_through_the_fleet_and_shards() {
    let mut v = request();
    v["search_strategy"] = json!("four_elements");
    v["mods"] = json!({"serration": "search", "thermite_rounds": "search",
        "rime_rounds": "search", "high_voltage": "search", "malignant_force": "search"});
    v["starts"] = json!([{"slots": []}, {"slots": ["serration"]}]);
    v["finalists"] = json!(10);
    let alone = run(&v);
    let led = fleet(&v);
    assert_eq!(led["results"], alone["results"]);
    assert_eq!(led["start_results"], alone["start_results"]);
    assert_eq!(alone["starts"], 2);
    assert_eq!(alone["branches"], 10);
    for row in alone["results"].as_array().unwrap() {
        assert_eq!(crate::simulate::simulate_json(&row["replay"])["score"], row["kill_progress"]);
    }
    for shard in 0..3 {
        v["shard"] = json!(shard);
        v["shards"] = json!(3);
        v["quick_fleet"] = json!({"lead": true, "fresh": true, "scores": []});
        let out = run(&v);
        let progress = out["progress"].as_array().unwrap();
        assert_eq!(progress.len() as u64, (12 - shard) / 3, "{out}");
        for row in progress {
            let branch = row["branch_index"].as_u64().unwrap();
            assert_eq!(branch % 3, shard);
            assert_eq!(row["start"].as_u64().unwrap(), branch / 5);
        }
    }
}

#[test]
fn final_requirement_can_live_in_a_pinned_exilus_with_no_main_slots() {
    let mut v = request();
    v["mods"] = json!({});
    v["exilus"] = json!({"vigilante_supplies": "search"});
    v["build_size"] = json!(0);
    v["limits"]["require"]["mods"] = json!(["vigilante_supplies"]);
    v["starts"] = json!([{"slots": [null,null,null,null,null,null,null,null,"vigilante_supplies"],
        "fixed": [{"kind": "mods", "idx": 8}]}]);
    let out = run(&v);
    assert_eq!(out["results"][0]["exilus"], json!("vigilante_supplies"), "{out}");
}

#[test]
fn a_pinned_empty_seat_stays_empty_in_the_whole_scope() {
    let v = json!({"weapon":"braton", "strategy":"quick", "duration":0.5,"runs":2,"candidate_runs":1,"finalists":1,
        "limits":{"mods":0},"starts":[{"slots":[],"arcane":[],"fixed":[{"kind":"mods","idx":8},{"kind":"arcane","idx":0}]}]});
    let out = run(&v);
    assert_eq!(out["results"][0]["exilus"], "none", "{out}");
    assert_eq!(out["results"][0]["arcane"], json!(["none"]), "{out}");
}

#[test]
fn contradictions_fail_before_search() {
    let mut cases = Vec::new();
    let mut v = request();
    v["limits"]["exclude"]["mods"] = json!(["serration"]);
    cases.push((v, "both required and excluded"));
    let mut v = request();
    v["build_size"] = json!(0);
    cases.push((v, "main slots"));
    let mut v = request();
    v["limits"]["exclude"]["modes"] = json!(wfsim_engine::data::weapons::play_modes("braton_prime").iter().map(|m| m.id).collect::<Vec<_>>());
    cases.push((v, "every playable"));
    let mut v = request();
    v["weapon"] = json!("kuva_bramma");
    v["limits"]["exclude"]["valence"] = json!(wfsim_engine::data::weapons::valence_of("kuva_bramma").unwrap().elements);
    cases.push((v, "every progenitor"));
    let mut v = request();
    v["starts"] = json!([{"slots": ["hellfire", "cryo_rounds"], "fixed": [{"kind":"mods","idx":0},{"kind":"mods","idx":1}]}]);
    cases.push((v, "start 1"));
    let mut v = request();
    v["limits"]["require"]["mods"] = json!(["point_blank"]);
    cases.push((v, "unavailable"));
    let mut v = request();
    v["mods"]["serration@0"] = json!("search");
    v["limits"]["require"]["mods"] = json!(["serration", "serration@0"]);
    cases.push((v, "mutually exclusive"));
    let mut v = request();
    v["mods"]["serration@0"] = json!("search");
    v["starts"] = json!([{"slots":["serration@0"],"fixed":[{"kind":"mods","idx":0}]}]);
    cases.push((v, "mutually exclusive"));
    let mut v = request();
    v["build_size"] = json!(1);
    v["starts"] = json!([{"slots":[],"fixed":(0..8).map(|idx| json!({"kind":"mods","idx":idx})).collect::<Vec<_>>()}]);
    cases.push((v, "main slots"));
    for (v, expected) in cases {
        let e = match parse_optimize(&v) { Err(e) => e, Ok(_) => panic!("accepted contradiction: {v}") };
        assert!(e["error"].as_str().unwrap().contains(expected), "{expected}: {e}");
    }
}

#[test]
fn a_required_exact_rank_survives_a_full_start() {
    let mut v = request();
    v["mods"]["serration@0"] = json!("search");
    v["limits"]["require"]["mods"] = json!(["serration@0"]);
    let out = run(&v);
    assert!(out["failed_starts"].as_array().unwrap().is_empty(), "{out}");
    for row in out["results"].as_array().unwrap() {
        assert!(row["mods"].as_array().unwrap().contains(&json!("serration@0")), "{row}");
    }
}

#[test]
fn legacy_and_missing_rolls_use_the_weapon_default() {
    for (input, expected) in [(None, 0.6), (Some(0.0), 0.6), (Some(0.25), 0.25)] {
        let mut v = json!({"weapon": "coda_hema"});
        if let Some(bonus) = input {
            v["valence_bonus"] = json!(bonus);
        }
        assert_eq!(crate::weapon_options::valence_bonus_of(&v, "coda_hema"), expected);
        assert_eq!(crate::weapon_options::valence_bonus_of(&v, "braton"), 0.0);
    }
}

#[test]
fn adversary_weapon_elements_keep_their_start_pin() {
    for weapon in ["kuva_bramma", "tenet_glaxion", "coda_motovore"] {
        let mut v = request();
        v["weapon"] = json!(weapon);
        v["mods"] = json!({});
        v["build_size"] = json!(0);
        v["limits"] = json!({});
        v["valence"] = json!({"heat":"search","cold":"search"});
        v["valence_element"] = json!("cold");
        v["valence_bonus"] = json!(0.575);
        v["metric"] = json!("dps");
        v["starts"] = json!([{"slots":[],"valence_element":"heat","fixed":[{"kind":"valence","idx":0}]}]);
        let out=run(&v);
        assert!(!out["results"].as_array().unwrap().is_empty(), "{out}");
        for row in out["results"].as_array().unwrap() {
            assert_eq!(row["valence"], "heat", "{weapon}: {row}");
            assert_eq!(row["replay"]["valence_bonus"], 0.575);
            let sim = crate::simulate_json(&row["replay"]);
            assert_eq!(row["rank_pair"][0], sim["dps"]);
            assert_eq!(row["dps_se"], sim["dps_se"]);
        }
    }
}

#[test]
fn whole_scope_includes_exact_required_rank_and_all_modular_parts() {
    let mut v = json!({"weapon": "braton_prime", "strategy": "quick", "every_rank": {"mods": []},
        "limits": {"require": {"mods": ["serration@0"]}}});
    assert!(parse_optimize(&v).unwrap().pool.iter().any(|m| m.id == "serration@0"));
    for weapon in ["catchmoon_primary", "plague_kripath_two_handed"] {
        v["weapon"] = json!(weapon);
        v["limits"] = json!({});
        let plan = parse_optimize(&v).unwrap();
        assert!(plan.assemblies.len() >= 80, "{weapon}: {}", plan.assemblies.len());
        assert!(plan.replay.variants.iter().any(|x| x.3 != plan.replay.variants[0].3));
    }
}

#[test]
fn modular_parts_search_respects_individual_pins_and_fleet_replay() {
    for weapon in ["catchmoon_primary", "plague_kripath_two_handed"] {
        let meta = crate::meta::assembly_meta(weapon);
        let component = meta["component"].as_str().unwrap();
        let pair = |g: usize, c: usize| json!({"grip": meta["grips"][g]["id"], component: meta[format!("{component}s")][c]["id"]});
        let mut v = request();
        v["weapon"] = json!(weapon);
        v["mods"] = json!({});
        v["build_size"] = json!(0);
        v["limits"] = json!({});
        v["assemblies"] = json!([pair(0,0),pair(0,1),pair(1,0),pair(1,1)]);
        v["assembly"] = pair(1,1);
        v["starts"] = json!([{"slots":[], "assembly":pair(0,0), "fixed":[{"kind":"assembly","idx":0}]}]);
        let alone = run(&v);
        let rows = alone["results"].as_array().unwrap();
        assert!(!rows.is_empty(), "{alone}");
        for row in rows {
            assert_eq!(row["replay"]["assembly"]["grip"], pair(0,0)["grip"], "{row}");
            let sim = crate::simulate::simulate_json(&row["replay"]);
            assert_eq!(sim["score"], row["kill_progress"], "{row}");
        }
        let led = fleet(&v);
        assert_eq!(led["results"], alone["results"], "{weapon}");
        v["starts"][0]["fixed"] = json!([{"kind":"assembly","idx":1}]);
        let out=run(&v);
        for row in out["results"].as_array().unwrap() { assert_eq!(row["assembly"][component], pair(0,0)[component]); }
    }
}

#[test]
fn a_modular_quick_start_keeps_the_stance_out_of_its_eight_main_slots() {
    let mods = ["pressure_point", "true_steel", "organ_shatter", "reach", "fury", "fever_strike", "north_wind", "shocking_touch"];
    let v = json!({"weapon":"plague_kripath_two_handed", "stance":"shimmering_blight",
        "mods": mods.iter().map(|id| (id.to_string(), json!("fixed"))).collect::<serde_json::Map<_,_>>(),
        "strategy":"quick", "duration":0.5, "runs":2, "candidate_runs":1, "finalists":1,
        "starts":[{"slots":mods,"fixed":(0..8).map(|idx| json!({"kind":"mods","idx":idx})).collect::<Vec<_>>()}]});
    let out = run(&v);
    let row = &out["results"][0];
    assert_eq!(row["mods"].as_array().map(Vec::len), Some(9), "{out}");
    assert!(out["failed_starts"].as_array().unwrap().is_empty(), "{out}");
    let sim = crate::simulate::simulate_json(&row["replay"]);
    assert_eq!(sim["score"], row["kill_progress"]);
}

#[test]
fn a_pinned_zaw_build_survives_final_simulation_and_fleet() {
    let cards = ["pressure_point", "true_steel", "organ_shatter", "reach", "fury",
        "fever_strike", "north_wind", "shocking_touch"];
    let parts = json!({"grip":"jayap", "link":"jai"});
    let mut fixed: Vec<Value> = (0..8).map(|idx| json!({"kind":"mods", "idx":idx})).collect();
    fixed.extend([json!({"kind":"mode", "idx":0}),
        json!({"kind":"arcane", "idx":0}), json!({"kind":"arcane", "idx":1}),
        json!({"kind":"assembly", "idx":0}), json!({"kind":"assembly", "idx":1})]);
    let v = json!({"weapon":"plague_kripath_two_handed", "stance":"shimmering_blight",
        "strategy":"quick", "duration":1, "runs":2, "candidate_runs":1, "finalists":5,
        "mods":cards.iter().map(|id| (id.to_string(),json!("search"))).collect::<serde_json::Map<_,_>>(),
        "build_size":8, "modes":{"base":"search", "heavy":"search"},
        "arcanes":{"exodia_triumph":"search", "exodia_valor":"search", "melee_doughty":"search", "melee_influence":"search"},
        "assemblies":[parts, {"grip":"seekalla", "link":"jai"}, {"grip":"jayap", "link":"vargeet_ii_jai"}],
        "starts":[{"slots":cards, "assembly":parts, "mode":"base",
            "arcane":["exodia_triumph", "melee_doughty"], "fixed":fixed}]});
    let alone = run(&v);
    let rows = alone["results"].as_array().unwrap();
    assert!(!rows.is_empty(), "{alone}");
    for row in rows {
        let chosen = row["mods"].as_array().unwrap();
        assert!(cards.iter().all(|id| chosen.contains(&json!(id))), "{row}");
        assert_eq!(row["assembly"], parts, "{row}");
        assert_eq!(row["mode"], "base", "{row}");
        assert_eq!(row["arcane"], json!(["exodia_triumph", "melee_doughty"]), "{row}");
        let sim = crate::simulate::simulate_json(&row["replay"]);
        assert_eq!(sim["score"], row["kill_progress"], "{row}");
    }
    assert_eq!(fleet(&v)["results"], alone["results"]);
}

#[test]
fn a_pinned_start_answer_survives_outside_the_overall_top_one() {
    let mut v = request();
    v["limits"] = json!({});
    v["finalists"] = json!(1);
    v["starts"] = json!([
        {"slots":["hellfire","cryo_rounds"],"fixed":[{"kind":"mods","idx":0},{"kind":"mods","idx":1}]},
        {"slots":[]}
    ]);
    let out = run(&v);
    assert_eq!(out["results"].as_array().unwrap().len(), 1);
    let answers = out["start_results"].as_array().unwrap();
    let pinned = &answers.iter().find(|r| r["start"] == 0).unwrap()["result"];
    assert!(pinned["mods"].as_array().unwrap().contains(&json!("hellfire")), "{out}");
    assert!(pinned["mods"].as_array().unwrap().contains(&json!("cryo_rounds")), "{out}");
    assert_eq!(fleet(&v)["start_results"], out["start_results"]);
}

#[test]
fn slot_pins_keep_sparse_positions_through_final_replay_and_fleet() {
    let mut v = request();
    v["limits"] = json!({});
    v["starts"] = json!([{"slots":[null,null,null,null,null,null,null,"hellfire"],
        "fixed":[{"kind":"mods","idx":7,"placement":"slot"}]}]);
    let out = run(&v);
    let rows = out["results"].as_array().unwrap();
    assert!(!rows.is_empty(), "{out}");
    for row in rows {
        assert_eq!(row["replay"]["mod_slots"][7], "hellfire", "{row}");
        assert_eq!(crate::simulate::simulate_json(&row["replay"])["score"], row["kill_progress"]);
    }
    assert_eq!(fleet(&v)["results"], out["results"]);
}

#[test]
fn final_constraints_adapt_free_starts_and_refuse_incompatible_pins() {
    let mut v = request();
    v["limits"] = json!({});
    v["final"] = json!({"slots":["serration"],"fixed":[{"kind":"mods","idx":0,"placement":"slot"}]});
    v["starts"] = json!([{"slots":["hellfire"],"fixed":[{"kind":"mods","idx":0}]},{"slots":[]}]);
    let out = run(&v);
    for row in out["results"].as_array().unwrap() { assert_eq!(row["replay"]["mod_slots"][0], "serration", "{out}"); }
    assert_eq!(optimize_check_json(&v)["compatible"], true);
    v["starts"][0]["fixed"][0]["placement"] = json!("slot");
    let err = parse_optimize(&v).err().expect("different slot pins must block the entire search");
    assert!(err["error"].as_str().unwrap().contains("start 1"), "{err}");
    let checked = optimize_check_json(&v);
    assert_eq!(checked["compatible"], false);
    assert_eq!(checked["starts"][0]["compatible"], false);
    assert_eq!(checked["starts"][1]["compatible"], true);
}

#[test]
fn identical_card_sets_keep_each_starts_distinct_slot_constraint() {
    let mut v = request();
    v["limits"] = json!({});
    v["starts"] = json!([
        {"slots":["hellfire","cryo_rounds"],"fixed":[{"kind":"mods","idx":0,"placement":"slot"},{"kind":"mods","idx":1,"placement":"slot"}]},
        {"slots":["cryo_rounds","hellfire"],"fixed":[{"kind":"mods","idx":0,"placement":"slot"},{"kind":"mods","idx":1,"placement":"slot"}]}
    ]);
    let out = run(&v);
    for answer in out["start_results"].as_array().unwrap() {
        let i = answer["start"].as_u64().unwrap() as usize;
        assert_eq!(answer["result"]["replay"]["mod_slots"][0], v["starts"][i]["slots"][0]);
        assert_eq!(answer["result"]["replay"]["mod_slots"][1], v["starts"][i]["slots"][1]);
    }
    assert_eq!(out["start_results"].as_array().unwrap().len(), 2, "{out}");
    assert_eq!(fleet(&v)["start_results"], out["start_results"]);
}

#[test]
fn final_zaw_parts_conflict_only_with_pinned_parts() {
    let mut v = json!({"weapon":"plague_kripath_two_handed", "strategy":"quick", "duration":1,"runs":2,"candidate_runs":1,
        "mods":{}, "build_size":0, "assemblies":[{"grip":"jayap","link":"jai"},{"grip":"seekalla","link":"jai"}],
        "starts":[{"slots":[],"assembly":{"grip":"jayap","link":"jai"},"fixed":[{"kind":"assembly","idx":0}]},{"slots":[]}],
        "final":{"assembly":{"grip":"seekalla","link":"jai"},"fixed":[{"kind":"assembly","idx":0}]}});
    assert!(parse_optimize(&v).is_err());
    let checked = optimize_check_json(&v);
    assert_eq!(checked["starts"][0]["compatible"], false);
    assert_eq!(checked["starts"][1]["compatible"], true);
    v["starts"][0]["fixed"] = json!([]);
    let out = run(&v);
    for row in out["results"].as_array().unwrap() { assert_eq!(row["assembly"]["grip"], "seekalla"); }
}

#[test]
fn pinned_high_drain_umbra_build_fits_through_optimizer_and_simulator() {
    let cards = [
        "kinbound_gunslinger",
        "kinbound_hornet_strike",
        "primed_target_cracker",
        "primed_pistol_gambit",
        "primed_heated_charge",
        "galvanized_diffusion",
        "galvanized_shot",
        "lethal_torrent",
    ];
    let v = json!({
        "weapon": "dual_toxocyst",
        "enemy": "thrax_centurion",
        "level": 100,
        "duration": 0.5,
        "runs": 2,
        "candidate_runs": 1,
        "finalists": 1,
        "strategy": "quick",
        "mods": cards.iter().map(|id| (id.to_string(), json!("fixed"))).collect::<serde_json::Map<_, _>>(),
        "build_size": 8,
        "starts": [{
            "slots": cards,
            "fixed": (0..8).map(|idx| json!({"kind": "mods", "idx": idx})).collect::<Vec<_>>(),
        }],
    });
    let out = run(&v);
    assert!(out["failed_starts"].as_array().unwrap().is_empty(), "{out}");
    let row = &out["results"][0];
    assert_eq!(row["mods"].as_array().map(Vec::len), Some(8), "{row}");
    let sim = crate::simulate::simulate_json(&row["replay"]);
    assert_eq!(sim["score"], row["kill_progress"], "{row}");
    assert_eq!(sim["forma"]["legal"], true, "{sim}");
    assert!(sim["forma"]["umbra"].as_u64().unwrap() >= 1, "{sim}");
}

#[test]
fn chromatic_blade_emissive_element_searches_pins_replays_and_gates_on_augment() {
    let wielder_plain = json!({"frame": "excalibur_umbra", "mods": []});
    let wielder_chroma = json!({
        "frame": "excalibur_umbra",
        "mods": [{"id": "chromatic_blade"}],
        "options": {"emissive_element": "heat"},
    });

    let no_cand = crate::candidates::candidates_json(&json!({
        "weapon": "exalted_blade",
        "wielder": wielder_plain,
        "axis": {"kind": "emissive_element", "idx": 0},
    }));
    assert_eq!(no_cand["candidates"].as_array().unwrap().len(), 0);

    let cands = crate::candidates::candidates_json(&json!({
        "weapon": "exalted_blade",
        "wielder": wielder_chroma,
        "axis": {"kind": "emissive_element", "idx": 0},
    }));
    let ids: Vec<&str> = cands["candidates"].as_array().unwrap().iter().filter_map(|c| c["id"].as_str()).collect();
    assert_eq!(ids, vec!["cold", "electricity", "toxin"]);
    assert_eq!(cands["candidates"][1]["payload"]["wielder"]["options"]["emissive_element"], "electricity");

    let mut bad = json!({
        "weapon": "exalted_blade",
        "wielder": wielder_chroma,
        "strategy": "quick",
        "duration": 1, "runs": 2, "candidate_runs": 1,
        "limits": {"exclude": {"emissive_element": ["heat", "cold", "electricity", "toxin"]}},
    });
    assert!(parse_optimize(&bad).is_err());

    bad["limits"] = json!({"mods": 0, "exilus": false, "arcane_seats": [false]});
    bad["starts"] = json!([{
        "slots": [],
        "emissive_element": "electricity",
        "fixed": [{"kind": "emissive_element", "idx": 0}],
    }]);
    let out = run(&bad);
    let row = &out["results"][0];
    assert_eq!(row["emissive_element"], "electricity", "{row}");
    assert_eq!(row["replay"]["wielder"]["options"]["emissive_element"], "electricity", "{row}");
    let sim = crate::simulate::simulate_json(&row["replay"]);
    assert_eq!(sim["score"], row["kill_progress"], "{row}");

    let free = json!({
        "weapon": "exalted_blade",
        "wielder": wielder_chroma,
        "strategy": "quick",
        "duration": 1, "runs": 2, "candidate_runs": 1, "finalists": 4,
        "limits": {"mods": 0, "exilus": false, "arcane_seats": [false]},
        "starts": [{"slots": []}],
    });
    let plan = parse_optimize(&free).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(plan.emissive_elements, vec!["heat", "cold", "electricity", "toxin"]);
    let free_out = run(&free);
    assert_eq!(free_out["ok"], true, "{free_out}");
    assert!(free_out["results"][0]["replay"]["wielder"]["options"]["emissive_element"].is_string());

    assert_eq!(fleet(&bad)["start_results"], out["start_results"]);
}

#[test]
fn every_objective_survives_quick_fleet_and_final_replay() {
    for metric in wfsim_engine::rules::metrics::ALL {
        let mut v = request();
        v["metric"] = json!(metric.id);
        let out = fleet(&v);
        assert_eq!(out["metric"], metric.id);
        let rows = out["results"].as_array().unwrap();
        assert_eq!(out["best"], rows[0][metric.field]);
        for row in rows {
            let sim = crate::simulate_json(&row["replay"]);
            assert_eq!(row[metric.field], sim[metric.field]);
            let se = format!("{}_se", metric.field);
            assert_eq!(row[&se], sim[&se]);
            assert!(row["rank_pair"][0].as_f64().unwrap().is_finite());
        }
    }
}
