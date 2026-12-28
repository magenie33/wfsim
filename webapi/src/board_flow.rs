//! Capture one bounded build expansion without executing any fight.
use std::collections::{BTreeMap, BTreeSet};
use serde_json::{json, Map, Value};
use wfsim_engine::board::{benchmarks, builds, groups};
use wfsim_engine::build::rivens::standard_rolls;

fn decoded(value: Option<&Value>) -> Option<Value> {
    match value? {
        Value::String(text) => serde_json::from_str(text).ok(),
        value => Some(value.clone()),
    }.filter(|value| !value.is_null())
}
fn record(build: &builds::ValidBuild) -> Value {
    let record=crate::board_rows::canonical_record(build);
    if build.riven_rolls.is_empty() { record } else { crate::board_rows::with_rolls(record,&build.riven_rolls) }
}
fn intern(values: &mut Vec<Value>, value: Value) -> usize {
    if let Some(index)=values.iter().position(|v| v==&value) { return index; }
    let index=values.len();values.push(value);index
}
fn same_input(left: &Value, right: &Value) -> bool {
    match (left,right) {
        (Value::Number(a),Value::Number(b)) if a.is_f64() || b.is_f64()=>a.as_f64()==b.as_f64(),
        (Value::Array(a),Value::Array(b))=>a.len()==b.len() && a.iter().zip(b).all(|(a,b)|same_input(a,b)),
        (Value::Object(a),Value::Object(b))=>a.len()==b.len() && a.iter().all(|(k,v)|b.get(k).is_some_and(|other|same_input(v,other))),
        _=>left==right,
    }
}
#[derive(Default)]
struct Expansion {
    builds: Vec<Value>, nodes: Vec<Value>, templates: Vec<Value>, patches: Vec<Value>,
    bases: BTreeMap<(String,String),usize>,
    measured: BTreeSet<String>,
}
impl Expansion {
    fn into_plan(self, scope: Value) -> Value {
        json!({"schema":1,"scope":scope,"builds":self.builds,"nodes":self.nodes,
            "templates":self.templates,"patches":self.patches})
    }

    fn store(&mut self, build: &builds::ValidBuild) -> String {
        let identity=builds::build_id(build);
        if !self.builds.iter().any(|b| b["id"]==identity) {
            self.builds.push(json!({"id":identity,"record":record(build)}));
        }
        identity
    }

    fn add(&mut self, build: &builds::ValidBuild, scope: &Value, observed: Option<(&str, &str)>, all_corners: bool) -> String {
        let identity = self.store(build);
        let mut public_identity = identity.clone();
        if let Some(shape) = &build.riven {
            for (index, rolls) in standard_rolls(shape, &build.weapon).into_iter().enumerate() {
                let exact = rolls == build.riven_rolls;
                let candidate = build.clone().with_riven_rolls(rolls);
                if exact {
                    public_identity = identity.clone();
                } else if index == 0 {
                    public_identity = builds::build_id(&candidate);
                }
                if all_corners || index == 0 || exact {
                    self.measure(&candidate, scope, None);
                } else {
                    self.store(&candidate);
                }
            }
            // A correction verifies the input described by the observation.
            if observed.is_some() && !crate::board_rows::has_standard_riven(build) {
                self.measure(build, scope, observed);
            }
        } else {
            self.measure(build, scope, None);
        }
        public_identity
    }

    fn measure(&mut self, build: &builds::ValidBuild, scope: &Value, only: Option<(&str, &str)>) {
        let identity = self.store(build);
        if !self.measured.insert(identity.clone()) { return; }
        let record=record(build);
        let Some(boards)=scope["boards"].as_array() else { return };
        for board in boards {
            let Some(ruler)=board["id"].as_str() else { continue };
            if only.is_some_and(|(target, _)| target != ruler) { continue; }
            if benchmarks::all().iter().any(|b| b.id==ruler)
                && crate::board_rows::admitted(&record,ruler,build).is_err() { continue; }
            for (played, request) in crate::board_rows::row_requests(build,&board["scenario"]) {
                let mode=if played.id.is_empty() {"base"}else{played.id};
                if only.is_some_and(|(_, played)| played != mode) { continue; }
                if !scope["modes"][&build.weapon].as_array().is_some_and(|m| m.iter().any(|v| v==mode)) { continue; }
                let Ok((request,_))=crate::computation::normalize("simulation",&request) else { continue };
                let key=(identity.clone(),mode.to_owned());
                let template=if let Some(index)=self.bases.get(&key) { *index } else {
                    let index=self.templates.len();self.templates.push(request.clone());self.bases.insert(key,index);index
                };
                let base=self.templates[template].as_object().expect("fight object");
                let current=request.as_object().expect("fight object");
                let set: Map<String,Value>=current.iter().filter(|(k,v)| base.get(*k)!=Some(*v)).map(|(k,v)|(k.clone(),v.clone())).collect();
                let remove: Vec<_>=base.keys().filter(|k| !current.contains_key(*k)).collect();
                let patch=intern(&mut self.patches,json!({"set":set,"remove":remove}));
                self.nodes.push(json!({"kind":"measure","identity":identity,"ruler":ruler,"mode":mode,
                    "template":template,"patch":patch}));
            }
        }
    }
}

/// Scope is captured at acceptance; derived builds reuse their parent's scope.
pub fn plan(input: &Value, ruler: &str, mode: &str, family: bool, captured: Option<&Value>,
    observed: Option<(&str, &str)>) -> Value {
    plan_with_corners(input, ruler, mode, family, captured, observed, false)
}

/// Capture a build expansion, optionally scheduling every standard riven corner
/// on the root build (used by explicit board requests so ambiguous stats like
/// a Status Duration malus are measured across all defined corners).
pub fn plan_with_corners(input: &Value, ruler: &str, mode: &str, family: bool, captured: Option<&Value>,
    observed: Option<(&str, &str)>, all_corners: bool) -> Value {
    let Ok(build)=crate::board_rows::library_build(input) else { return Value::Null };
    let mut jobs=if family {crate::board_family::transfers(input,ruler,mode)} else {Vec::new()};
    jobs.sort_by(|a,b| a["weapon"].as_str().cmp(&b["weapon"].as_str()));
    let scope=decoded(captured).unwrap_or_else(|| {
        let mut modes=BTreeMap::new();
        for weapon in std::iter::once(build.weapon.as_str()).chain(jobs.iter().filter_map(|j| j["weapon"].as_str())) {
            modes.insert(weapon.to_owned(),groups::board_modes(weapon));
        }
        let mut boards: Vec<_> = benchmarks::all().iter().map(|b| {
            let scenario = serde_json::to_value(&b.scenario).expect("scenario");
            let mut selected = benchmarks::scenario_for(&scenario, &build.weapon);
            if modes.keys().any(|weapon| benchmarks::scenario_for(&scenario, weapon) != selected) {
                selected = scenario;
            }
            json!({"id": b.id, "scenario": selected})
        }).collect();
        boards.sort_by(|a,b| a["id"].as_str().cmp(&b["id"].as_str()));
        json!({"boards":boards,"modes":modes})
    });
    let mut root=Expansion::default();
    let public_identity=root.add(&build,&scope,observed,all_corners);
    let mut siblings=Expansion::default();
    for job in jobs {
        let mut copy=input.clone();copy["weapon"]=job["weapon"].clone();
        for axis in ["grip","loader","link"] {
            copy.as_object_mut().expect("record object").remove(axis);
            if let Some(value)=job["context"].get(axis) { copy[axis]=value.clone(); }
        }
        let valid=crate::board_rows::library_build(&copy).ok().filter(|target| {
            let mut source_mods=build.mods.clone();source_mods.sort();
            let mut target_mods=target.mods.clone();target_mods.sort();
            source_mods==target_mods && build.evolutions==target.evolutions
                && build.arcanes==target.arcanes && build.exilus==target.exilus
        });
        if let Some(target)=valid { siblings.add(&target,&scope,None,false); }
        else { siblings.nodes.push(json!({"kind":"optimize","request":job["request"],"context":job["context"],"weapon":job["weapon"]})); }
    }
    let family_plan=(!siblings.nodes.is_empty() || !siblings.builds.is_empty()).then(||siblings.into_plan(scope.clone()));
    let mut plan=root.into_plan(scope);
    plan["public_identity"]=json!(public_identity);
    if let Some(family_plan)=family_plan {
        plan["family"]=family_plan;
    }
    plan
}

/// A local observation must describe the exact official fight before correction.
pub fn observation(record: &Value, raw: Option<&Value>) -> Value {
    let Some(mut value)=decoded(raw) else { return Value::Null };
    value["valid"]=json!(false);
    let ruler=value["ruler"].as_str().unwrap_or("");
    let mode=value["mode"].as_str().unwrap_or("");
    let Some(bench)=benchmarks::all().iter().find(|b| b.id==ruler) else {return value};
    let Ok(build)=crate::board_rows::scored_build(record,ruler) else {return value};
    let physical=|request:&Value| {
        let mut request=request.clone();
        if let Some(object)=request.as_object_mut() {
            // Search controls and capacity layouts do not change the final fight.
            for field in ["replay","replay_follow","run_series","run","mod_slots","starts","limits","final",
                "strategy","search_strategy","candidate_runs","finalists","final_runs","max_evals","max_jobs",
                "build_min","build_size","every_rank","screen_ratio","keep_ratio","shard","shards","threads",
                "quick_fleet","arcanes","modes","valence","exilus","stance","assemblies"] {object.remove(field);}
            for field in ["custom_enemies","also_acting","incoming_hits","melee_holsters"] {
                if object.get(field).is_some_and(|v|v.as_array().is_some_and(Vec::is_empty)) {object.remove(field);}
            }
            for field in ["carried_melee", "carried_primary"] {
                if object.get(field).is_some_and(Value::is_null) {object.remove(field);}
            }
            for field in ["ground_finishers", "sprint_on_reload", "holster_to_refill"] {
                if object.get(field).and_then(Value::as_bool) == Some(false) { object.remove(field); }
            }
            if object.get("infinite_health").and_then(Value::as_bool) == Some(true) {
                object.remove("infinite_health");
            }
            if object.get("recoil_mode").and_then(Value::as_str) == Some("off") {
                object.remove("recoil_mode");
            }
            for (field, default) in [("overshield_points", 0.0), ("trigger_release_seconds", 0.0),
                ("airborne_detonation_seconds", 0.0), ("charge_release_pct", -1.0),
                ("respawn_cooldown_seconds", 0.0), ("retarget_delay_seconds", 0.0)] {
                if object.get(field).and_then(Value::as_f64) == Some(default) { object.remove(field); }
            }
        }
        let fight=crate::fight::parse_fight(&request)?;
        // Placement policies project to the same physical fight when their roots agree.
        if request["scene_3d"]["preset"] == "source_standard" && fight.arena.scene_3d.is_some() {
            request["player_at"] = json!([fight.arena.player_at.x, fight.arena.player_at.y]);
            request["target_at"] = json!([fight.arena.target_at.x, fight.arena.target_at.y]);
            if let Some(formation) = request.get_mut("formation").and_then(Value::as_array_mut) {
                for (entry, body) in formation.iter_mut().zip(&fight.arena.others) {
                    entry["at"] = json!([body.at.x, body.at.y]);
                }
            }
            request["scene_3d"]["placement"] = json!({"kind":"supplied"});
        }
        let ranks:Vec<_>=request["arcane"].as_array().into_iter().flatten().enumerate().map(|(i,id)| {
            request["arcane_rank"][i].as_u64().or_else(|| fight.info.arcane_pools.get(i)
                .and_then(|pool|wfsim_engine::data::arcanes::for_slot(pool,id.as_str().unwrap_or("")))
                .map(|card|u64::from(card.max_rank)))
        }).collect();
        request["arcane_rank"]=json!(ranks);
        // Scenarios retain every class and buff; this comparison covers only
        // the submitted build. Keep unknown fight terms conservative.
        let panel=crate::panel::panel_json(&request);
        if panel["ok"]!=true {return Err(panel);}
        if let Some(buffs)=request.get_mut("buffs").and_then(Value::as_object_mut) {
            buffs.retain(|id,setting| panel["buffs"].as_array().is_some_and(|cards| cards.iter().any(|card| {
                card["id"]==*id && !setting.as_object().is_some_and(|value| {
                    value.keys().all(|key| ["stacks","locked"].contains(&key.as_str()))
                        && setting["stacks"]==card["default_stacks"]
                        && setting["locked"].as_bool().unwrap_or(false)==card["default_locked"].as_bool().unwrap_or(false)
                })
            })));
        }
        if let Some(rules)=request.get_mut("class_rules").and_then(Value::as_object_mut) {
            let class=wfsim_engine::build::scenario::class_of(&fight.info.id);
            rules.retain(|key,_| class==Some(key.as_str())
                || !wfsim_engine::build::scenario::WEAPON_CLASSES.contains(&key.as_str()));
            if rules.is_empty() {request.as_object_mut().unwrap().remove("class_rules");}
        }
        crate::computation::normalize("simulation",&request)
    };
    let Ok((local,_))=physical(&value["request"]) else {return value};
    let scenario=serde_json::to_value(&bench.scenario).expect("scenario");
    let matched=crate::board_rows::row_requests(&build,&scenario).into_iter()
        .filter(|(p,_)| (if p.id.is_empty(){"base"}else{p.id})==mode)
        .any(|(_,request)| physical(&request).is_ok_and(|(official,_)| same_input(&official,&local)));
    value["valid"]=json!(matched);value
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value { json!({"weapon":"burston_prime","mods":["serration","split_chamber","point_strike","vital_sense","hellfire","infected_clip","stormbringer","gilded_truth"],"arcanes":["primary_merciless"]}) }
    #[test]
    fn a_ruler_selects_a_complete_scene_for_each_weapon() {
        let scenario = json!({
            "metric": "kpm", "enemy": "thrax_centurion",
            "scene_selection": {
                "classes": {"primary": "range", "secondary": "range", "melee": "contact"},
                "weapons": {"laetum": "range"}
            },
            "scenes": {
                "range": {"metric": "kpm", "enemy": "corrupted_heavy_gunner",
                    "duration": 20, "runs": 12, "headshot_pct": 100,
                    "formation": [{"id": "e2", "at": [1, 5]}],
                    "scene_3d": {"preset": "source_default",
                        "placement": {"kind": "center_distance", "distance": 5}}},
                "contact": {"metric": "kpm", "enemy": "corrupted_heavy_gunner",
                    "duration": 10, "runs": 6,
                    "scene_3d": {"preset": "source_default", "placement": {"kind": "contact"}}}
            }
        });
        for (weapon, expected, neighbors, runs) in [
            ("laetum", 5.0, 1, 12), ("braton", 5.0, 1, 12), ("magistar", 0.7825, 0, 6),
        ] {
            let build = crate::board_rows::library_build(&json!({"weapon": weapon, "mods": []})).unwrap();
            let request = crate::board_rows::row_requests(&build, &scenario).remove(0).1;
            assert_eq!(request["runs"], runs);
            assert!(request.get("scene_selection").is_none() && request.get("scenes").is_none());
            let arena = crate::fight::parse_fight(&request).unwrap().arena;
            assert!((arena.target_at.distance(arena.player_at) - expected).abs() < 1e-6);
            assert_eq!(arena.others.len(), neighbors);
        }
        let mut override_scene = scenario;
        override_scene["scene_selection"]["weapons"]["laetum"] = json!("contact");
        let selected = benchmarks::scenario_for(&override_scene, "laetum");
        assert_eq!(selected["duration"], 10);
        assert!(selected.get("formation").is_none());
        assert_eq!(benchmarks::scenario_for(&override_scene, "imperator")["enemy"], "thrax_centurion");
    }

    #[test]
    fn captures_measurements_and_one_incompatible_sibling_search() {
        let record=example();let p=plan(&record,"standard_single_target","cycle",true,None,None);
        assert_eq!(p["schema"],1);
        let nodes=p["nodes"].as_array().unwrap();
        assert_eq!(p["family"]["nodes"].as_array().unwrap().len(),1);
        assert_eq!(p["family"]["nodes"][0]["kind"],"optimize");
        assert!(!nodes.is_empty() && nodes.iter().all(|n| n["kind"]=="measure"));
        assert!(serde_json::to_vec(&p).unwrap().len()<1024*1024);
        for node in nodes.iter().filter(|n| n["kind"]=="measure") {
            let mut request=p["templates"][node["template"].as_u64().unwrap() as usize].clone();
            let patch=&p["patches"][node["patch"].as_u64().unwrap() as usize];
            request.as_object_mut().unwrap().extend(patch["set"].as_object().unwrap().clone());
            for key in patch["remove"].as_array().unwrap() {request.as_object_mut().unwrap().remove(key.as_str().unwrap());}
            assert!(crate::simulate::PreparedSimulation::new(&request).is_ok());
        }
    }
    #[test]
    fn a_legal_family_copy_captures_its_own_measurements() {
        let mut record=example();
        record["mods"][7]=json!("speed_trigger");
        let plan=plan(&record,"standard_single_target","base",true,None,None);
        let sibling=&plan["family"];
        assert_eq!(sibling["scope"],plan["scope"]);
        assert_eq!(sibling["builds"][0]["record"]["weapon"],"burston");
        let nodes=sibling["nodes"].as_array().unwrap();
        assert!(!nodes.is_empty());
        assert!(nodes.iter().all(|node| node["kind"]=="measure" && node["identity"]==sibling["builds"][0]["id"]));
    }
    #[test]
    fn actual_rank_and_riven_roll_pairing_survive_intake() {
        let mut a=example();a["mods"][0]=json!("riven");a["mods"][1]=json!("split_chamber@3");
        a["riven_pos"]=json!(["multishot","critical_damage"]);a["riven_rolls"]=json!([0.97,1.03]);
        let first=crate::board_rows::library_build(&a).unwrap();
        assert!(first.mods.contains(&"split_chamber@3".to_owned()));
        a["riven_pos"]=json!(["critical_damage","multishot"]);a["riven_rolls"]=json!([1.03,0.97]);
        let second=crate::board_rows::library_build(&a).unwrap();
        assert_eq!(builds::build_id(&first),builds::build_id(&second));
        assert_eq!(first.riven_rolls,vec![1.03,0.97]);
    }

    #[test]
    fn an_actual_roll_generates_a_separately_measured_standard_build() {
        let ruler = "standard_single_target";
        let bench = benchmarks::get(ruler).unwrap();
        let scope = json!({
            "boards": [{"id": ruler, "scenario": bench.scenario}],
            "modes": {"coda_catabolyst": ["base"]},
        });
        let record = json!({
            "weapon": "coda_catabolyst",
            "mods": ["frostbite", "riven", "galvanized_diffusion", "galvanized_shot",
                     "lethal_torrent", "pistol_elementalist", "pressurized_magazine", "critical_mutation"],
            "arcanes": ["secondary_enervate"],
            "exilus": "ruinous_extension",
            "valence": "heat",
            "riven_pos": ["critical_damage", "electricity", "viral"],
            "riven_neg": "zoom",
            "riven_rolls": [1.016296316622223, 0.9866666864000007, 1.0834568117925931, 1.0292689924735159],
        });
        let mut standard = record.clone();
        standard["riven_rolls"] = json!([1.1, 1.1, 1.1, 0.9]);
        let identify = |rec| builds::build_id(&crate::board_rows::library_build(rec).unwrap());
        let raw_id = identify(&record);
        let standard_id = identify(&standard);
        assert_ne!(raw_id, standard_id);
        let p = plan(&record, ruler, "base", false, Some(&scope), None);
        let stored = p["builds"].as_array().unwrap();
        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0]["id"], raw_id);
        assert_eq!(stored[0]["record"]["riven_rolls"], record["riven_rolls"]);
        assert_eq!(stored[1]["id"], standard_id);
        assert_eq!(stored[1]["record"]["riven_rolls"], standard["riven_rolls"]);
        let nodes = p["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0]["identity"], standard_id);
        let request = &p["templates"][nodes[0]["template"].as_u64().unwrap() as usize];
        let report = json!({"ruler": ruler, "mode": "base", "request": request});
        assert_eq!(observation(&standard, Some(&report))["valid"], true);
        assert_eq!(observation(&record, Some(&report))["valid"], false);

        let correction = plan(&record, ruler, "base", false, Some(&scope), Some((ruler, "base")));
        let nodes = correction["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0]["identity"], standard_id);
        assert_eq!(nodes[1]["identity"], raw_id);
        assert_eq!(nodes[1]["ruler"], ruler);
        assert_eq!(nodes[1]["mode"], "base");
    }

    #[test]
    fn generates_ambiguous_corners_without_measuring_them_all_on_intake() {
        let record = json!({
            "weapon": "braton_prime",
            "arcanes": ["primary_deadhead"],
            "evolutions": ["braton_prime_evo1_incarnon_form", "braton_prime_daring_reverie",
                            "braton_prime_voids_guidance", "braton_prime_critical_parallel"],
            "mods": ["primed_cryo_rounds", "malignant_force", "primary_acuity", "galvanized_aptitude",
                     "galvanized_scope", "vile_acceleration", "vital_sense", "riven"],
            "riven_pos": ["impact", "puncture", "slash"],
            "riven_neg": "status_duration",
            "riven_rolls": [1.03, 1.02, 1.01, 0.96],
        });
        let p = plan(&record, "standard_single_target", "cycle", true, None, None);
        let stored = p["builds"].as_array().unwrap();
        assert_eq!(stored.iter().filter(|b| b["record"]["weapon"] == "braton_prime").count(), 41);
        let default = stored.iter().find(|b| b["record"]["riven_rolls"] == json!([1.1, 1.1, 1.1, 0.9])).unwrap();
        let measured: Vec<_> = p["nodes"].as_array().unwrap().iter().filter(|n| n["kind"] == "measure").collect();
        assert!(!measured.is_empty());
        assert!(measured.iter().all(|n| n["identity"] == default["id"]));

        let mut submitted_standard = record.clone();
        submitted_standard["riven_rolls"] = json!([1.1, 1.1, 1.1, 0.95]);
        let p = plan(&submitted_standard, "standard_single_target", "cycle", false, None, None);
        let identity = &p["builds"][0]["id"];
        assert!(p["nodes"].as_array().unwrap().iter().any(|n| &n["identity"] == identity));
    }

    #[test]
    fn all_corners_measures_every_duration_roll_for_an_actual_riven() {
        let ruler = "standard_single_target";
        let bench = benchmarks::get(ruler).unwrap();
        let scope = json!({
            "boards": [{"id": ruler, "scenario": bench.scenario}],
            "modes": {"furis": ["cycle"]},
        });
        let record = json!({
            "weapon": "furis",
            "arcanes": ["secondary_deadhead"],
            "evolutions": ["furis_evo1_incarnon_form", "furis_stormburst",
                            "furis_practiced_grip", "furis_elemental_balance"],
            "exilus": "primed_steady_hands",
            "mods": ["crack_shot", "riven", "galvanized_crosshairs", "galvanized_diffusion",
                     "galvanized_shot", "lethal_torrent", "magnetic_might", "primed_target_cracker"],
            "riven_pos": ["fire_rate", "toxin", "weak_point_damage"],
            "riven_neg": "status_duration",
            "riven_rolls": [1.0995, 1.1, 1.09985, 1.0501],
        });
        let p = plan_with_corners(&record, ruler, "cycle", false, Some(&scope), None, true);
        let nodes = p["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 5);
        assert_eq!(nodes[0]["identity"], p["public_identity"]);
        let measured_rolls: Vec<Value> = nodes.iter().map(|n| {
            p["builds"].as_array().unwrap().iter()
                .find(|b| b["id"] == n["identity"]).unwrap()["record"]["riven_rolls"].clone()
        }).collect();
        assert_eq!(measured_rolls, vec![
            json!([1.1, 1.1, 1.1, 0.9]),
            json!([1.1, 1.1, 1.1, 0.95]),
            json!([1.1, 1.1, 1.1, 1.0]),
            json!([1.1, 1.1, 1.1, 1.05]),
            json!([1.1, 1.1, 1.1, 1.1]),
        ]);
    }
    #[test]
    fn correction_requires_the_exact_official_environment() {
        let record=example();let p=plan(&record,"standard_single_target","cycle",false,None,None);
        let node=p["nodes"].as_array().unwrap().iter().find(|n|n["ruler"]=="standard_single_target").unwrap();
        let mut request=p["templates"][node["template"].as_u64().unwrap() as usize].clone();
        let patch=&p["patches"][node["patch"].as_u64().unwrap() as usize];
        request.as_object_mut().unwrap().extend(patch["set"].as_object().unwrap().clone());
        for key in patch["remove"].as_array().unwrap() {request.as_object_mut().unwrap().remove(key.as_str().unwrap());}
        let raw=json!({"ruler":node["ruler"],"mode":node["mode"],"request":request});
        assert_eq!(observation(&record,Some(&raw))["valid"],true);
        let mut report=raw.clone();report["request"]["replay"]=json!(true);report["request"]["custom_enemies"]=json!([]);report["request"]["also_acting"]=json!([]);
        report["request"]["player_at"]=json!([0,0]);report["request"]["target_at"]=json!([0,10]);
        assert_eq!(observation(&record,Some(&report))["valid"],true);
        for (key, neutral, active) in [
            ("incoming_hits", json!([]), json!([{"at":0,"damage":10,"blocking":false}])),
            ("carried_melee", Value::Null, json!({"weapon":"furax","mods":["amalgam_furax_body_count"]})),
            ("carried_primary", Value::Null, json!({"weapon":"argonak","mods":[]})),
            ("sprint_on_reload", json!(false), json!(true)),
            ("holster_to_refill", json!(false), json!(true)),
            ("trigger_release_seconds", json!(0), json!(1)),
            ("charge_release_pct", json!(-1), json!(0)),
            ("airborne_detonation_seconds", json!(0), json!(0.5)),
            ("ground_finishers", json!(false), json!(true)),
            ("overshield_points", json!(0), json!(100)),
        ] {
            report["request"][key] = neutral;
            assert_eq!(observation(&record,Some(&report))["valid"],true,"neutral {key}");
            let mut changed = report.clone();
            changed["request"][key] = active;
            assert_eq!(observation(&record,Some(&changed))["valid"],false,"active {key}");
        }
        let mut editable = report.clone();
        editable["request"]["scene_3d"]["placement"] = json!({"kind":"supplied"});
        assert_eq!(observation(&record, Some(&editable))["valid"], true);
        editable["request"]["target_at"] = json!([0, 40]);
        assert_eq!(observation(&record, Some(&editable))["valid"], false);
        report["request"].as_object_mut().unwrap().remove("scene_3d");
        assert_eq!(observation(&record,Some(&report))["valid"],false);
        let mut finalist=raw.clone();
        finalist["request"]["strategy"]=json!("quick");
        finalist["request"]["starts"]=json!([]);
        finalist["request"]["candidate_runs"]=json!(10);
        finalist["request"]["finalists"]=json!(3);
        finalist["request"]["limits"]=json!({});
        finalist["request"]["mod_slots"]=json!([]);
        finalist["request"]["arcane_rank"]=json!([5]);
        assert_eq!(observation(&record,Some(&finalist))["valid"],true,"a final replay has the same official fight");
        let ordered=crate::board_rows::board_order_json(&json!({"record":record,"ruler":node["ruler"],
            "mode":node["mode"],"observation":finalist["request"]}));
        assert_eq!(ordered["matches_observation"],true);
        let mut unrelated=raw.clone();
        unrelated["request"]["class_rules"]=json!({"archgun":{"infinite_ammo":true}});
        unrelated["request"]["buffs"]=json!({"unrelated_weapon_buff":{"stacks":10,"locked":true}});
        assert_eq!(observation(&record,Some(&unrelated))["valid"],true);
        let panel=crate::panel::panel_json(&raw["request"]);
        let buff=&panel["buffs"][0];
        assert!(buff["id"].is_string());
        let mut changed=raw.clone();
        changed["request"]["buffs"]=json!({buff["id"].as_str().unwrap():{
            "stacks":if buff["default_stacks"]==0 {1}else{0},
            "locked":!buff["default_locked"].as_bool().unwrap()}});
        assert_eq!(observation(&record,Some(&changed))["valid"],false);
        for (field,value) in [("unknown_fight_term",json!(1)),
            ("class_rules",json!({"primary":{"headshot_pct":0}})),
            ("arcane_rank",json!([0])),("also_acting",json!([{"weapon":"furis"}]))] {
            let mut changed=raw.clone();changed["request"][field]=value;
            assert_eq!(observation(&record,Some(&changed))["valid"],false,"{field}");
        }
        for field in ["runs","seed","duration"] {
            let mut changed=raw.clone();changed["request"][field]=if field=="duration" {
                json!(changed["request"][field].as_f64().unwrap()+1.0)
            } else {json!(changed["request"][field].as_u64().unwrap()+1)};
            assert_eq!(observation(&record,Some(&changed))["valid"],false,"{field}");
        }
    }
    #[test]
    fn correction_rejects_a_consumed_class_override() {
        let record=json!({"weapon":"larkspur","mods":["rubedo_lined_barrel","dual_rounds","parallax_scope",
            "hollowed_bullets","combustion_rounds","electrified_barrel","venomous_clip","magma_chamber"],
            "arcanes":["primary_merciless","secondary_merciless"]});
        let p=plan(&record,"standard_single_target","base",false,None,None);
        let node=p["nodes"].as_array().unwrap().iter().find(|n|n["ruler"]=="standard_single_target").unwrap();
        let mut request=p["templates"][node["template"].as_u64().unwrap() as usize].clone();
        let patch=&p["patches"][node["patch"].as_u64().unwrap() as usize];
        request.as_object_mut().unwrap().extend(patch["set"].as_object().unwrap().clone());
        for key in patch["remove"].as_array().unwrap() {request.as_object_mut().unwrap().remove(key.as_str().unwrap());}
        let mut raw=json!({"ruler":node["ruler"],"mode":node["mode"],"request":request});
        assert_eq!(observation(&record,Some(&raw))["valid"],true);
        assert!(!crate::fight::parse_fight(&raw["request"]).unwrap().infinite_ammo);
        raw["request"]["class_rules"]=json!({"archgun":{"infinite_ammo":true}});
        assert!(crate::fight::parse_fight(&raw["request"]).unwrap().infinite_ammo);
        assert_eq!(observation(&record,Some(&raw))["valid"],false);
    }
    #[test]
    fn default_handling_fields_match_official_observation() {
        let record=example();
        let p=plan(&record,"standard_single_target","base",false,None,None);
        let node=p["nodes"].as_array().unwrap().iter().find(|n|n["ruler"]=="standard_single_target").unwrap();
        let mut request=p["templates"][node["template"].as_u64().unwrap() as usize].clone();
        let patch=&p["patches"][node["patch"].as_u64().unwrap() as usize];
        request.as_object_mut().unwrap().extend(patch["set"].as_object().unwrap().clone());
        for key in patch["remove"].as_array().unwrap() {request.as_object_mut().unwrap().remove(key.as_str().unwrap());}
        let mut with_defaults=request.clone();
        with_defaults["respawn_cooldown_seconds"]=json!(0.0);
        with_defaults["retarget_delay_seconds"]=json!(0.0);
        with_defaults["recoil_mode"]=json!("off");
        with_defaults["infinite_health"]=json!(true);
        assert_eq!(observation(&record,Some(&json!({"ruler":"standard_single_target","mode":"base","request":with_defaults})))["valid"],true);
        for (field,val) in [("respawn_cooldown_seconds",json!(5.0)),("retarget_delay_seconds",json!(0.2)),
            ("recoil_mode",json!("aimed_part")),("infinite_health",json!(false))] {
            let mut changed=with_defaults.clone();
            changed[field]=val;
            assert_eq!(observation(&record,Some(&json!({"ruler":"standard_single_target","mode":"base","request":changed})))["valid"],false,"{field}");
        }
    }
    #[test]
    fn storage_legality_does_not_require_a_visible_board_row() {
        let record=json!({"weapon":"braton","mods":["serration"],"scope":"library"});
        assert_eq!(crate::board_check_json(&record)["accepted"],true);
        let bad=json!({"weapon":"missing","mods":[],"scope":"library"});
        assert_eq!(crate::board_check_json(&bad)["accepted"],false);
    }
}
