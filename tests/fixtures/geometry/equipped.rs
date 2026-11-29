// SPDX-License-Identifier: AGPL-3.0-or-later
//! Source-default weapon mounts on Excalibur hands for scene tests.
use serde_json::Value;

pub fn equip(scene: &mut Value, weapon: &str) {
    let source: Value = serde_json::from_str(include_str!(
        "../../../data/geometry/source-default.yaml"
    ))
    .unwrap();
    let fire = source["weapons"]
        .get(weapon)
        .unwrap_or_else(|| panic!("no weapon pose fixture for {weapon}"))
        .clone();
    scene["player"]["equipped_fire"] = fire;
}
