// SPDX-License-Identifier: AGPL-3.0-or-later
//! The leaderboard's doors: `/api/board/check`, `/api/build/keys` and
//! `/api/targets`.

use serde_json::{json, Value};
use wfsim_engine::target::TargetMode;
use crate::weapon_options::board_assembly_of;
use crate::tenno::wielder_build_of;
use crate::registry::enemies;
use crate::request::{err_json, get_str, get_u32};

/// The stat shape. Library intake pairs and sorts any submitted rolls with it.
pub(crate) fn riven_shape_from(v: &Value) -> Option<wfsim_engine::build::rivens::RivenShape> {
    let bonuses: Vec<String> = v
        .get("riven_pos")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default();
    if bonuses.is_empty() {
        return None;
    }
    let mut bonuses = bonuses;
    bonuses.sort();
    Some(wfsim_engine::build::rivens::RivenShape {
        bonuses,
        malus: Some(get_str(v, "riven_neg", "").to_string()).filter(|x| !x.is_empty()),
    })
}

/// THE BOARD'S ROW KEY FOR EACH OF A LIST OF BUILDS.
///
/// It answers **is what I am looking at already a row?** A pointer answer
/// (`officialBuildActive`) says only whether the ACTIVE PRESET is a builtin, so
/// a board build copied into a preset of your own, or reached by moving one mod
/// between two slots, is offered for upload as if it were new.
///
/// IT IS THE ENGINE'S ANSWER, and that is the whole point of the endpoint. The
/// normalisation behind it is not something a page can reproduce: a mod list is
/// canonicalised (`canonical_mods` sorts the non-elementals by drain and leaves
/// the elementals in the order that PAIRS them), evolutions are a set, a riven
/// is its shape. A JS copy of that is a second answer, and this repo has been
/// bitten three times by one axis spelled in two places.
///
/// A LIST rather than one build, because the caller's question is a MEMBERSHIP
/// one: it keys its own build and every row its weapon holds in the same call,
/// so the two sides cannot be keyed by two different builds of the engine.
/// A build that does not validate answers `null` rather than failing the batch
/// — a stored row this engine can no longer read is not an error in the build
/// on screen.
pub fn build_keys_json(v: &Value) -> Value {
    if get_str(v, "kind", "board") == "build" {
        let keys: Vec<Value> = v.get("builds").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
            .iter().map(|record| {
                crate::board_rows::library_build(record)
                    .map(|b| json!(wfsim_engine::board::builds::build_id(&b)))
                    .unwrap_or(Value::Null)
            }).collect();
        return json!({ "ok": true, "keys": keys });
    }
    let keys: Vec<Value> = v
        .get("builds")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|b| {
            let list = |k: &str| -> Vec<String> {
                b.get(k)
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
                    .unwrap_or_default()
            };
            match wfsim_engine::board::builds::validate_with(
                get_str(b, "weapon", ""),
                &list("mods"),
                &list("evolutions"),
                &list("arcanes"),
                get_str(b, "valence", ""),
                riven_shape_from(b).as_ref(),
                Some(get_str(b, "exilus", "")).filter(|x| !x.is_empty()),
                board_assembly_of(b).as_ref(),
            ) {
                Ok(vb) => json!(wfsim_engine::board::builds::board_key(&vb, get_str(b, "mode", ""))),
                Err(_) => Value::Null,
            }
        })
        .collect();
    json!({ "ok": true, "keys": keys })
}

/// WOULD THE BOARD TAKE THIS BUILD? The scorer's own door, asked before
/// knocking on it.
///
/// A submission is written to a store and validated an HOUR LATER by the
/// scoring job, which prints its reason to a workflow log — so a build the
/// board will never accept looks exactly like one it took, forever. Three Kuva
/// Nukor submissions sat in that state, refused on every run since they
/// arrived, while the page said "sent".
///
/// It is the SAME function the scorer calls rather than a copy of its rules:
/// the answer the player gets has to be the one the board will give. What the
/// app can check itself it still checks, because a reason on screen beats a
/// round trip; this is the backstop for the rest.
pub fn board_check_json(v: &Value) -> Value {
    if get_str(v,"scope","")=="library" {
        return match crate::board_rows::library_build(v) {
            Ok(b)=>json!({"ok":true,"accepted":true,"forma":b.forma,"drain":b.drain}),
            Err(reason)=>json!({"ok":true,"accepted":false,"reason":reason}),
        };
    }
    let bench = get_str(v, "benchmark", "");
    let weapon = get_str(v, "weapon", "");
    let list = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
            .unwrap_or_default()
    };
    let valence = get_str(v, "valence", "");
    match wfsim_engine::board::builds::validate_for_board_with(
        bench,
        weapon,
        &list("mods"),
        &list("evolutions"),
        &list("arcanes"),
        valence,
        riven_shape_from(v).as_ref(),
        // THE EXILUS SLOT'S MOD, empty on almost every submission. It is its own
        // field on the wire for the reason it is its own field in `ValidBuild`:
        // an exilus-eligible mod is legal in a MAIN slot, so a flat list cannot
        // say which entry came out of the exilus slot.
        Some(get_str(v, "exilus", "")).filter(|x| !x.is_empty()),
        // …AND THE PARTS, read exactly as the scorer reads them off the stored
        // record. The door and the scorer answer the same question or the door
        // is not one.
        board_assembly_of(v).as_ref(),
        // …AND THE WARFRAME, read off the same request the simulator answers.
        // The door drops it on every weapon a ruler can pin a frame for, so
        // sending one costs an ordinary submission nothing; an Exalted weapon
        // is refused without it, because its numbers are that frame's.
        wielder_build_of(v).as_ref(),
    ) {
        // A REFUSAL IS A RESULT, not a transport error: `ok` says the question
        // was answered, `accepted` says what the answer was.
        Ok(b) => json!({ "ok": true, "accepted": true, "forma": b.forma, "drain": b.drain }),
        Err(e) => json!({ "ok": true, "accepted": false, "reason": e }),
    }
}

/// EVERY TARGET'S POOLS AT THE FIGHT'S LEVEL — what the picker shows.
///
/// A unit's OWN base level (a Corrupted Heavy Gunner at 700 health, 500 armor)
/// is the number nobody fights: at level 9999 Steel Path the same unit is four
/// orders of magnitude bigger, so choosing between two units on their base
/// stats is choosing on the wrong axis.
///
/// It is an ENDPOINT and not a formula in the page, because the level curves
/// are the engine's and a second implementation in JavaScript is a second
/// answer waiting to drift. The same `target_params` the fight uses builds
/// these, so what the picker promises is what the sim delivers.
///
/// Takes the fight's `level`, `steel_path`, `empowered`, `squad_size`, the
/// `enemy` it aims at with that unit's `eximus` switch, and the
/// `custom_enemies` it carries — so a row reads as what picking that unit
/// would give, and a unit only the request knows gets a row at all.
pub fn targets_json(v: &Value) -> Value {
    let level = get_u32(v, "level", 9999).clamp(1, 9999);
    let squad_size = crate::fight::squad_size_from(v);
    let (steel_path, empowered) = match crate::fight::empowerment_from(v, squad_size) {
        Ok(e) => e,
        Err(e) => return e,
    };
    // …AND THE ONES THE REQUEST BROUGHT WITH IT. A custom target is the same
    // spec a published unit is, so its row is the same row — without this the
    // page has never heard of its pools and prints the base-level numbers under
    // a fight at 9999.
    let mut specs = enemies();
    match crate::fight::custom_enemies(v) {
        Ok(extra) => specs.extend(extra),
        Err(e) => return err_json(e),
    }
    // …AND THE AIMED UNIT'S OWN VARIANT ANSWER, because that is a property of
    // the FIGHT: unticking Eximus has to change the pools shown for the body
    // being shot, not just the label beside them.
    let aimed = v.get("enemy").and_then(Value::as_str).unwrap_or("");
    let aimed_eximus = v.get("eximus").and_then(Value::as_bool);
    let rows: Vec<Value> = specs
        .iter()
        .map(|e| {
            let eximus = if e.id == aimed {
                aimed_eximus.unwrap_or(e.can_be_eximus)
            } else {
                e.can_be_eximus
            };
            let squad_size = crate::fight::enemy_squad_size(v, e);
            let (level, steel_path, empowered) = match crate::fight::enemy_settings(e, squad_size, level, steel_path, empowered) {
                Ok(settings) => settings,
                Err(error) => return json!({ "id": e.id, "error": error }),
            };
            match e.target_params_in_squad(level, steel_path, eximus, TargetMode::InstantRespawn, squad_size) {
                Ok(mut t) => {
                    t.base_health *= e.squad_health_multiplier(squad_size);
                    t.empowered = empowered;
                    let armor = t.armor();
                    json!({
                        "id": e.id,
                        "eximus": eximus,
                        "health": t.max_health(),
                        "shield": t.max_shield(),
                        "armor": armor,
                        "overguard": t.overguard(),
                        // The armour figure alone says little at this level —
                        // what a build feels is the reduction it buys.
                        "armor_dr": wfsim_engine::rules::scaling::armor_damage_reduction(armor),
                    })
                }
                // Unreachable with the unit's own flag, and reported rather
                // than unwrapped: a panic here would take the picker down.
                Err(msg) => json!({ "id": e.id, "error": msg }),
            }
        })
        .collect();
    json!({ "level": level, "steel_path": steel_path, "targets": rows })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wfsim_engine::data::enemies::EnemySpec;

    /// A unit the roster gave an Eximus variant, so the override has something
    /// to move.
    fn eximus_unit() -> EnemySpec {
        crate::registry::enemies()
            .into_iter()
            .find(|e| e.can_be_eximus)
            .expect("the roster names at least one Eximus-capable unit")
    }

    /// A minimal player-made target: one body part, Grineer scaling, an Eximus
    /// variant allowed.
    fn custom_spec() -> Value {
        json!({
            "id": "custom:test",
            "name": "Test Target",
            "scaling_faction": "grineer",
            "can_be_eximus": true,
            "stats": { "base_level": 1, "health": 1000 },
            "body_parts": [{ "name": "body", "multiplier": 1 }],
        })
    }

    fn row_of<'a>(out: &'a Value, id: &str) -> &'a Value {
        out["targets"]
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["id"] == id))
            .unwrap_or_else(|| panic!("no row for {id}"))
    }

    fn health(row: &Value) -> f64 {
        row["health"].as_f64().expect("a pool number")
    }

    #[test]
    fn the_aimed_units_eximus_switch_moves_only_its_row() {
        let id = eximus_unit().id;
        let off = targets_json(&json!({ "level": 500, "enemy": id.clone(), "eximus": false }));
        let on = targets_json(&json!({ "level": 500, "enemy": id.clone(), "eximus": true }));
        assert_eq!(row_of(&off, &id)["eximus"], json!(false));
        assert_eq!(row_of(&on, &id)["eximus"], json!(true));
        assert!(health(row_of(&on, &id)) > health(row_of(&off, &id)));
        // …and a row the request did not aim at keeps the unit's own default.
        let other = off["targets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] != id.as_str() && r.get("error").is_none())
            .expect("more than one unit");
        let other_id = other["id"].as_str().unwrap();
        assert_eq!(row_of(&on, other_id)["eximus"], other["eximus"]);
        assert_eq!(health(row_of(&on, other_id)), health(other));
    }

    #[test]
    fn a_custom_target_travels_with_the_fight_and_answers_its_eximus_switch() {
        let body = |eximus: bool| {
            json!({
                "level": 500,
                "enemy": "custom:test",
                "eximus": eximus,
                "custom_enemies": [custom_spec()],
            })
        };
        let off = targets_json(&body(false));
        let on = targets_json(&body(true));
        assert_eq!(row_of(&off, "custom:test")["eximus"], json!(false));
        assert_eq!(row_of(&on, "custom:test")["eximus"], json!(true));
        assert!(health(row_of(&on, "custom:test")) > health(row_of(&off, "custom:test")));
    }
}

