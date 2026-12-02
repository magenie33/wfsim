// SPDX-License-Identifier: AGPL-3.0-or-later
//! Effects the production loaders cannot dispatch, including named YAML kinds.
use serde::Serialize;
use wfsim_engine::data::{arcanes, evolutions, files_under, mods, warframes};

#[derive(Serialize)]
struct Gap<'a> {
    area: &'static str,
    id: &'a str,
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<&'static str>,
}

fn main() {
    let arcanes = arcanes::load_pool("arcanes/");
    let mut rows = Vec::new();
    for (path, _) in files_under("mods/") {
        let id = path.rsplit('/').next().unwrap().trim_end_matches(".yaml");
        for reason in mods::unmodeled_effects(id) {
            rows.push(Gap { area: "mods", id, kind: None, reason: reason.clone() });
        }
    }
    for evo in evolutions::pool() {
        for reason in evo.unmodeled_effects() {
            rows.push(Gap { area: "evolutions", id: &evo.id, kind: None, reason: reason.to_owned() });
        }
    }
    for arcane in &arcanes {
        for reason in arcane.unmodeled_effects() {
            rows.push(Gap { area: "arcanes", id: &arcane.id, kind: None, reason });
        }
    }
    for ability in warframes::abilities() {
        if let Some((kind, reason)) = ability.stat_gap() {
            rows.push(Gap { area: "warframe_abilities", id: &ability.id, kind: Some(kind), reason: reason.into() });
        }
    }
    println!("{}", serde_json::to_string(&rows).unwrap());
}
