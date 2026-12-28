// SPDX-License-Identifier: AGPL-3.0-or-later
//! `/api/i18n*`: localized display-name, UI, and card-text overlays.
//!
//! English is the fallback built into every entity's own `name` — it has no
//! overlay. Callers choose only the slice they need:
//! - `/api/i18n/<lang>` — one locale's core overlay (names, UI, phrases, riven words).
//! - `/api/i18n/<lang>/cards` — one locale's per-rank card descriptions (lazy loaded).
//! - `/api/i18n/names` — every locale's name and riven-word tables (cross-locale search and MCP).
//! - `/api/i18n` — every locale's combined overlay (kept for full-dump callers).

use std::collections::HashMap;
use serde_json::{json, Map, Value};
use wfsim_engine::data::i18n::LocaleSpec;

const SEARCH_UI_KEYS: &[&str] = &[
    "Primary",
    "Secondary",
    "Melee",
    "Arch-Gun",
    "Exalted Weapon",
    "Companion Weapon",
    "Warframe",
    "Companion",
];

fn names_map(l: &LocaleSpec) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("weapons".into(), json!(l.weapons));
    m.insert("enemies".into(), json!(l.enemies));
    m.insert("damage_types".into(), json!(l.damage_types));
    m.insert("mods".into(), json!(l.mods));
    m.insert("arcanes".into(), json!(l.arcanes));
    m.insert("abilities".into(), json!(l.abilities));
    // WHAT THE WARFRAME BRINGS. `shards` is keyed BOTH by a colour's id and by
    // `<shard>/<effect>`, which is why the page looks a socket up by the same
    // composite key it sends.
    m.insert("auras".into(), json!(l.auras));
    m.insert("shards".into(), json!(l.shards));
    m.insert("warframes".into(), json!(l.warframes));
    m.insert("warframe_mods".into(), json!(l.warframe_mods));
    m.insert("warframe_arcanes".into(), json!(l.warframe_arcanes));
    m.insert("warframe_abilities".into(), json!(l.warframe_abilities));
    m.insert("artifacts".into(), json!(l.artifacts));
    m.insert("artifact_mods".into(), json!(l.artifact_mods));
    m.insert("artifact_arcanes".into(), json!(l.artifact_arcanes));
    m.insert("focus_nodes".into(), json!(l.focus_nodes));
    m.insert("companion_mods".into(), json!(l.companion_mods));
    m.insert("companions".into(), json!(l.companions));
    m.insert("companion_parts".into(), json!(l.companion_parts));
    m.insert("effect_phrases".into(), json!(l.effect_phrases));
    m.insert("riven_words".into(), json!(l.riven_words));
    m.insert("riven_query_words".into(), json!(l.riven_query_words));
    let ui_subset: Map<String, Value> = SEARCH_UI_KEYS
        .iter()
        .filter_map(|k| l.ui.get(*k).map(|v| ((*k).to_string(), json!(v))))
        .collect();
    if !ui_subset.is_empty() {
        m.insert("ui".into(), Value::Object(ui_subset));
    }
    m
}

fn core_map(l: &LocaleSpec) -> Map<String, Value> {
    let mut m = names_map(l);
    m.insert("catalogue".into(), json!(l.catalogue));
    m.insert("evolutions".into(), json!(l.evolutions));
    m.insert("ui".into(), json!(l.ui));
    m
}

fn cards_map(l: &LocaleSpec) -> Map<String, Value> {
    let mut m = Map::new();
    // DE's OWN card text, per rank — what the UI shows instead of running the
    // phrase table over our English line. Loaded lazily when a build page opens.
    m.insert("mod_descriptions".into(), json!(l.mod_descriptions));
    m.insert("arcane_descriptions".into(), json!(l.arcane_descriptions));
    m.insert("evolution_descriptions".into(), json!(l.evolution_descriptions));
    m.insert("warframe_mod_descriptions".into(), json!(l.warframe_mod_descriptions));
    m.insert("warframe_arcane_descriptions".into(), json!(l.warframe_arcane_descriptions));
    m.insert("warframe_ability_descriptions".into(), json!(l.warframe_ability_descriptions));
    m.insert("warframe_passives".into(), json!(l.warframe_passives));
    m.insert("companion_mod_descriptions".into(), json!(l.companion_mod_descriptions));
    m.insert("catalogue_descriptions".into(), json!(l.catalogue_descriptions));
    m
}

fn find_locale(code: &str) -> Option<&'static LocaleSpec> {
    wfsim_engine::data::i18n::locales()
        .iter()
        .find(|(c, _)| c == code)
        .map(|(_, l)| l)
}

/// Every locale's complete overlay (core + card descriptions).
pub fn i18n_json() -> Value {
    let mut out = Map::new();
    for (code, l) in wfsim_engine::data::i18n::locales() {
        let mut combined = core_map(l);
        combined.extend(cards_map(l));
        out.insert(code.clone(), Value::Object(combined));
    }
    Value::Object(out)
}

/// Every locale's lightweight name and riven-word tables (no UI or card text).
/// Selectable weapons keep only names that differ from English (omitting attack
/// sub-forms and untranslated proper nouns), and child overlays (like `cn`
/// extending `zh`) omit entries identical to their parent because every caller
/// unions across locales with English as the base.
pub fn i18n_names_json() -> Value {
    let all = wfsim_engine::data::i18n::locales();
    let en_weapons: HashMap<&str, &str> = crate::registry::weapons()
        .iter()
        .map(|w| (w.id.as_str(), w.name.as_str()))
        .collect();
    let prune_weapons = |map: &mut Map<String, Value>| {
        if let Some(Value::Object(ws)) = map.get_mut("weapons") {
            ws.retain(|id, val| {
                en_weapons
                    .get(id.as_str())
                    .is_some_and(|en| val.as_str() != Some(*en))
            });
        }
    };
    let zh = all.iter().find(|(c, _)| c == "zh").map(|(_, l)| {
        let mut m = names_map(l);
        prune_weapons(&mut m);
        m
    });
    let mut out = Map::new();
    for (code, l) in all {
        let mut map = names_map(l);
        prune_weapons(&mut map);
        if code == "cn" {
            if let Some(base) = &zh {
                for (table, val) in map.iter_mut() {
                    if let Some(base_val) = base.get(table) {
                        match (val, base_val) {
                            (Value::Object(child_obj), Value::Object(base_obj)) => {
                                child_obj.retain(|k, v| base_obj.get(k) != Some(v));
                            }
                            (Value::Array(arr), Value::Array(base_arr)) if arr == base_arr => {
                                arr.clear();
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        map.retain(|_, v| match v {
            Value::Object(m) => !m.is_empty(),
            Value::Array(a) => !a.is_empty(),
            _ => true,
        });
        out.insert(code.clone(), Value::Object(map));
    }
    Value::Object(out)
}

/// One locale's core overlay (names, UI, effect phrases, riven words — no card text).
pub fn i18n_locale_core_json(code: &str) -> Option<Value> {
    find_locale(code).map(|l| Value::Object(core_map(l)))
}

/// One locale's lazy card-text tables (`*_descriptions` and `warframe_passives`).
pub fn i18n_locale_cards_json(code: &str) -> Option<Value> {
    find_locale(code).map(|l| Value::Object(cards_map(l)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_endpoints_reconstruct_full_locale_without_overlap() {
        let full = i18n_json();
        let full_zh = full.get("zh").and_then(Value::as_object).expect("zh full");
        let core = i18n_locale_core_json("zh").expect("zh core");
        let cards = i18n_locale_cards_json("zh").expect("zh cards");
        let core_obj = core.as_object().expect("core object");
        let cards_obj = cards.as_object().expect("cards object");
        assert!(core_obj.contains_key("warframes"));
        assert!(!cards_obj.contains_key("warframes"));
        assert!(!core_obj.contains_key("mod_descriptions"));
        assert!(cards_obj.contains_key("mod_descriptions"));
        assert!(cards_obj.contains_key("warframe_mod_descriptions"));
        for k in cards_obj.keys() {
            assert!(!core_obj.contains_key(k), "overlapping key {k}");
        }
        let mut merged = core_obj.clone();
        merged.extend(cards_obj.clone());
        assert_eq!(&merged, full_zh);
        assert!(i18n_locale_core_json("unknown_locale").is_none());
        assert!(i18n_locale_cards_json("unknown_locale").is_none());
    }

    #[test]
    fn names_endpoint_is_lean_and_omits_ui_and_cards() {
        let names = i18n_names_json();
        let zh = names.get("zh").and_then(Value::as_object).expect("zh names");
        assert!(zh.contains_key("weapons"));
        assert!(!zh.contains_key("warframes"), "empty tables are pruned from /api/i18n/names");
        assert!(zh.contains_key("mods"));
        assert!(zh.contains_key("riven_words"));
        assert!(zh.contains_key("effect_phrases"));
        let ui = zh.get("ui").and_then(Value::as_object).expect("slot qualifiers");
        assert!(ui.len() <= SEARCH_UI_KEYS.len());
        assert!(!zh.contains_key("mod_descriptions"));
        assert!(!zh.contains_key("warframe_mod_descriptions"));
        assert!(!zh.contains_key("catalogue"));
        let zh_weapons = zh.get("weapons").and_then(Value::as_object).expect("zh weapons");
        assert!(zh_weapons.len() <= crate::registry::weapons().len());
        let ja_weapons = names
            .get("ja")
            .and_then(|v| v.get("weapons"))
            .and_then(Value::as_object)
            .expect("ja weapons");
        assert!(ja_weapons.len() < 100, "ja should omit English-identical weapon names");
        for code in ["tc", "pt", "es", "ja", "ko", "ru"] {
            let loc = names.get(code).and_then(Value::as_object).expect(code);
            assert!(loc.contains_key("weapons"), "{code} weapons");
            assert!(loc.contains_key("riven_words"), "{code} riven_words");
        }
        let cn = names.get("cn").and_then(Value::as_object).expect("cn names");
        assert!(cn.contains_key("warframes"), "cn retains translated warframe names");
        let cn_weapons = cn.get("weapons").and_then(Value::as_object).map_or(0, Map::len);
        assert!(cn_weapons < zh_weapons.len(), "cn should omit zh-identical weapon names");
    }
}
