// SPDX-License-Identifier: AGPL-3.0-or-later
//! i18n overlays: `data/i18n/<locale>/*.yaml` → one [`LocaleSpec`] per locale.
//!
//! English is not a locale here — it is the source of truth on each entity's
//! `name` field. Overlay files exist only for other languages, may be
//! arbitrarily incomplete (missing entries fall back through parents to English), and never
//! touch ids; every key must be a real id.
//!
//! **A locale is a DIRECTORY, and its files are merged** — because the content
//! in it has different AUTHORS, and they have different lifecycles:
//!
//! | file | author | lifecycle |
//! |---|---|---|
//! | `names.yaml`, `ui.yaml` | a translator | edited by hand |
//! | `descriptions.yaml` | DE, via their export | rewritten wholesale by `scripts/de_i18n.py descriptions` |
//! | `evolutions.yaml` | DE, via a wiki transcription | edited by hand — there is no export to regenerate it from |
//!
//! Sharing one file would bury the hand-written parts under a thousand
//! generated lines and make regeneration a merge problem. Which sections come
//! from where is not enforced — a locale's tables are the union of its files,
//! and a duplicate key is a hard error rather than last-one-wins.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, serde::Serialize)]
pub struct LocaleSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(default)]
    pub weapons: BTreeMap<String, String>,
    #[serde(default)]
    pub enemies: BTreeMap<String, String>,
    #[serde(default)]
    pub damage_types: BTreeMap<String, String>,
    #[serde(default)]
    pub mods: BTreeMap<String, String>,
    #[serde(default)]
    pub arcanes: BTreeMap<String, String>,
    #[serde(default)]
    pub evolutions: BTreeMap<String, String>,
    /// WARFRAME ABILITY BUFFS (`data/abilities/`), keyed by id.
    ///
    /// TRANSCRIBED FROM DE, never translated — the house rule, and this family
    /// is where it bites hardest: Roar is 战吼 and Eclipse is 黯然失色, neither
    /// of which anyone derives from the English. They come from the export's
    /// own `i18n.json`, off the frame's ability list and the augment mods'
    /// cards.
    #[serde(default)]
    pub abilities: BTreeMap<String, String>,
    /// AURAS (`data/auras/`), keyed by id — DE's OWN client strings, joined on
    /// the aura's `internal_name`. An aura IS a mod in the export, so seven of
    /// the eight came straight out of `i18n.json`; EMP Aura is not in it and is
    /// deliberately absent rather than derived (data/i18n/zh/names.yaml says
    /// so).
    #[serde(default)]
    pub auras: BTreeMap<String, String>,
    /// ARCHON SHARDS, keyed by `<shard_id>` for the colour's own name and by
    /// `<shard_id>/<effect_id>` for one socket's card line. Two key shapes in
    /// one map because they are one family and the effect has no id of its own
    /// outside its colour.
    ///
    /// Hand-written: a colour's name is DE's resource name; a socket's line has
    /// no DE source and is ours, in DE's stat words (`data/i18n/zh/names.yaml`).
    #[serde(default)]
    pub shards: BTreeMap<String, String>,
    /// Display names keyed by frame id. The zh client uses English names.
    #[serde(default)]
    pub warframes: BTreeMap<String, String>,
    /// THE WARFRAME BUILDER'S cards — `data/warframe_mods/`,
    /// `data/warframe_arcanes/` and `data/warframe_abilities/` — joined on
    /// `internal_name` like every other DE string.
    #[serde(default)]
    pub warframe_mods: BTreeMap<String, String>,
    #[serde(default)]
    pub warframe_arcanes: BTreeMap<String, String>,
    #[serde(default)]
    pub warframe_abilities: BTreeMap<String, String>,
    /// Tektolyst Artifacts, their Antique mods, their Antique arcanes, and
    /// Operator Focus nodes (including Waybounds), keyed by entity id.
    #[serde(default)]
    pub artifacts: BTreeMap<String, String>,
    #[serde(default)]
    pub artifact_mods: BTreeMap<String, String>,
    #[serde(default)]
    pub artifact_arcanes: BTreeMap<String, String>,
    #[serde(default)]
    pub focus_nodes: BTreeMap<String, String>,
    /// DE's card text for the same three, generated like `mod_descriptions`:
    /// one entry per rank for a card, one string for an ability.
    #[serde(default)]
    pub warframe_mod_descriptions: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub warframe_arcane_descriptions: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub warframe_ability_descriptions: BTreeMap<String, String>,
    /// A frame's passive, keyed by frame id: DE's template with its slots
    /// filled from our English (`scripts/de_i18n.py frame_passives`).
    #[serde(default)]
    pub warframe_passives: BTreeMap<String, String>,
    /// Companion card names and per-rank text, joined by internal path.
    #[serde(default)]
    pub companion_mods: BTreeMap<String, String>,
    #[serde(default)]
    pub companions: BTreeMap<String, String>,
    #[serde(default)]
    pub companion_parts: BTreeMap<String, String>,
    #[serde(default)]
    pub companion_mod_descriptions: BTreeMap<String, Vec<String>>,
    /// THE ROUGH CATALOGUE (`data/catalogue/`), keyed `<slot>/<id>`: a card's
    /// name, and its top-rank card text as one string. Generated with it.
    #[serde(default)]
    pub catalogue: BTreeMap<String, String>,
    #[serde(default)]
    pub catalogue_descriptions: BTreeMap<String, String>,
    /// UI strings keyed by the English source string.
    #[serde(default)]
    pub ui: BTreeMap<String, String>,
    /// ORDERED effect-line substitutions: [regex, replacement] or
    /// [regex, replacement, flags]. The FALLBACK path — see
    /// [`LocaleSpec::mod_descriptions`] for what supersedes it.
    #[serde(default)]
    pub effect_phrases: Vec<Vec<String>>,
    /// A mod's card text in DE's OWN words, one entry per rank (rank 0 first),
    /// keyed by mod id.
    ///
    /// This is the whole sentence, already localized and already carrying that
    /// rank's numbers — not a template. It exists because a card is not a bag
    /// of terms: "+30% Fire Rate (x2 for Bows)" is "+30% 射速（弓类武器效果加
    /// 倍）" in DE's client, and no substitution table gets from "(x2 for
    /// Bows)" to "（弓类武器效果加倍）" — `effect_phrases` translated the terms
    /// and left the idiom in English, which is what shipped.
    ///
    /// Term-level substitution still runs for what DE never wrote: our own
    /// engine-generated effect lines, panel labels, and the entities DE's
    /// export cannot be joined to (Incarnon evolutions).
    #[serde(default)]
    pub mod_descriptions: BTreeMap<String, Vec<String>>,
    /// The same, for arcanes (`arcanes/*/*.yaml` ids).
    #[serde(default)]
    pub arcane_descriptions: BTreeMap<String, Vec<String>>,
    /// An Incarnon evolution's card text — ONE string (they have no ranks),
    /// `\n` between lines like the English `description` it mirrors.
    ///
    /// Hand-transcribed rather than generated: evolutions are not items, so
    /// they are not in DE's Public Export (see
    /// `data/i18n/zh/evolutions.yaml` for what was checked). That makes them
    /// the one card a phrase table mangles — "Increase Base Damage by +60."
    /// comes out as "Increase Base 伤害 by +60." — and the reason the UI shows
    /// a whole sentence or clean English, never a half-swapped one.
    #[serde(default)]
    pub evolution_descriptions: BTreeMap<String, String>,
    /// WORDS A READER TYPES for riven stats, never shown: a word → the stat ids
    /// it means, those in the weapon's pool taken ("双暴" is both crit stats).
    /// A stat's own card name needs no entry; read by a riven query.
    #[serde(default)]
    pub riven_words: BTreeMap<String, Vec<String>>,
    /// A riven query's grammar, keyed `malus` (the next stat is the malus),
    /// `any_malus` and `no_malus` (a card with some malus / none), and
    /// `with_riven` (a build query asking for builds that carry one).
    #[serde(default)]
    pub riven_query_words: BTreeMap<String, Vec<String>>,
}

impl LocaleSpec {
    /// Fold another file of the same locale in. Each table may be filled by
    /// only ONE file: two files claiming the same key is a data error (which
    /// half wins would depend on filename order), so it fails the build.
    fn merge(&mut self, other: LocaleSpec, path: &str) {
        fn maps(
            into: &mut BTreeMap<String, String>,
            from: BTreeMap<String, String>,
            path: &str,
            table: &str,
        ) {
            for (k, v) in from {
                assert!(into.insert(k.clone(), v).is_none(), "{path}: duplicate {table} key '{k}'");
            }
        }
        fn lists(
            into: &mut BTreeMap<String, Vec<String>>,
            from: BTreeMap<String, Vec<String>>,
            path: &str,
            table: &str,
        ) {
            for (k, v) in from {
                assert!(into.insert(k.clone(), v).is_none(), "{path}: duplicate {table} key '{k}'");
            }
        }
        if other.extends.is_some() {
            assert!(
                self.extends.is_none() || self.extends == other.extends,
                "{path}: conflicting locale parents {:?} and {:?}", self.extends, other.extends
            );
            self.extends = other.extends;
        }
        maps(&mut self.weapons, other.weapons, path, "weapons");
        maps(&mut self.enemies, other.enemies, path, "enemies");
        maps(&mut self.damage_types, other.damage_types, path, "damage_types");
        maps(&mut self.mods, other.mods, path, "mods");
        maps(&mut self.arcanes, other.arcanes, path, "arcanes");
        maps(&mut self.evolutions, other.evolutions, path, "evolutions");
        maps(&mut self.abilities, other.abilities, path, "abilities");
        maps(&mut self.auras, other.auras, path, "auras");
        maps(&mut self.shards, other.shards, path, "shards");
        maps(&mut self.warframes, other.warframes, path, "warframes");
        maps(&mut self.warframe_mods, other.warframe_mods, path, "warframe_mods");
        maps(&mut self.warframe_arcanes, other.warframe_arcanes, path, "warframe_arcanes");
        maps(&mut self.warframe_abilities, other.warframe_abilities, path, "warframe_abilities");
        maps(&mut self.artifacts, other.artifacts, path, "artifacts");
        maps(&mut self.artifact_mods, other.artifact_mods, path, "artifact_mods");
        maps(&mut self.artifact_arcanes, other.artifact_arcanes, path, "artifact_arcanes");
        maps(&mut self.focus_nodes, other.focus_nodes, path, "focus_nodes");
        lists(&mut self.warframe_mod_descriptions, other.warframe_mod_descriptions, path, "warframe_mod_descriptions");
        lists(&mut self.warframe_arcane_descriptions, other.warframe_arcane_descriptions, path, "warframe_arcane_descriptions");
        maps(&mut self.warframe_ability_descriptions, other.warframe_ability_descriptions, path, "warframe_ability_descriptions");
        maps(&mut self.warframe_passives, other.warframe_passives, path, "warframe_passives");
        maps(&mut self.companion_mods, other.companion_mods, path, "companion_mods");
        maps(&mut self.companions, other.companions, path, "companions");
        maps(&mut self.companion_parts, other.companion_parts, path, "companion_parts");
        lists(&mut self.companion_mod_descriptions, other.companion_mod_descriptions, path, "companion_mod_descriptions");
        maps(&mut self.catalogue, other.catalogue, path, "catalogue");
        maps(&mut self.catalogue_descriptions, other.catalogue_descriptions, path, "catalogue_descriptions");

        maps(&mut self.ui, other.ui, path, "ui");
        maps(&mut self.evolution_descriptions, other.evolution_descriptions, path, "evolution_descriptions");
        lists(&mut self.mod_descriptions, other.mod_descriptions, path, "mod_descriptions");
        lists(&mut self.arcane_descriptions, other.arcane_descriptions, path, "arcane_descriptions");
        lists(&mut self.riven_words, other.riven_words, path, "riven_words");
        lists(&mut self.riven_query_words, other.riven_query_words, path, "riven_query_words");
        // ORDERED and therefore appended, not merged by key. Files are
        // embedded in path order (engine/build.rs sorts), so the result is
        // deterministic — but a locale that splits its phrase table across
        // files is asking for an order it cannot see, so: don't.
        self.effect_phrases.extend(other.effect_phrases);
    }

    fn overlay_on(&self, base: &LocaleSpec) -> LocaleSpec {
        let mut out = base.clone();
        out.extends = None;
        out.weapons.extend(self.weapons.clone());
        out.enemies.extend(self.enemies.clone());
        out.damage_types.extend(self.damage_types.clone());
        out.mods.extend(self.mods.clone());
        out.arcanes.extend(self.arcanes.clone());
        out.evolutions.extend(self.evolutions.clone());
        out.abilities.extend(self.abilities.clone());
        out.auras.extend(self.auras.clone());
        out.shards.extend(self.shards.clone());
        out.warframes.extend(self.warframes.clone());
        out.warframe_mods.extend(self.warframe_mods.clone());
        out.warframe_arcanes.extend(self.warframe_arcanes.clone());
        out.warframe_abilities.extend(self.warframe_abilities.clone());
        out.artifacts.extend(self.artifacts.clone());
        out.artifact_mods.extend(self.artifact_mods.clone());
        out.artifact_arcanes.extend(self.artifact_arcanes.clone());
        out.focus_nodes.extend(self.focus_nodes.clone());
        out.warframe_mod_descriptions.extend(self.warframe_mod_descriptions.clone());
        out.warframe_arcane_descriptions.extend(self.warframe_arcane_descriptions.clone());
        out.warframe_ability_descriptions.extend(self.warframe_ability_descriptions.clone());
        out.warframe_passives.extend(self.warframe_passives.clone());
        out.companion_mods.extend(self.companion_mods.clone());
        out.companions.extend(self.companions.clone());
        out.companion_parts.extend(self.companion_parts.clone());
        out.companion_mod_descriptions.extend(self.companion_mod_descriptions.clone());
        out.catalogue.extend(self.catalogue.clone());
        out.catalogue_descriptions.extend(self.catalogue_descriptions.clone());
        out.ui.extend(self.ui.clone());
        out.mod_descriptions.extend(self.mod_descriptions.clone());
        out.arcane_descriptions.extend(self.arcane_descriptions.clone());
        out.evolution_descriptions.extend(self.evolution_descriptions.clone());
        out.riven_words.extend(self.riven_words.clone());

        for (key, words) in &self.riven_query_words {
            let merged = out.riven_query_words.entry(key.clone()).or_default();
            for word in words {
                if !merged.contains(word) {
                    merged.push(word.clone());
                }
            }
        }
        out.effect_phrases.splice(..0, self.effect_phrases.iter().cloned());
        out
    }
}

fn resolve_inheritance(raw: &mut [(String, LocaleSpec)]) {
    // Each pass resolves children whose parents are complete, preserving directory order.
    loop {
        let mut progress = false;
        for i in 0..raw.len() {
            let (code, child) = &raw[i];
            let Some(parent) = &child.extends else { continue };
            let (_, base) = raw.iter().find(|(c, _)| c == parent)
                .unwrap_or_else(|| panic!("i18n/{code}: unknown parent locale '{parent}'"));
            if base.extends.is_none() {
                raw[i].1 = child.overlay_on(base);
                progress = true;
            }
        }
        let Some((code, _)) = raw.iter().find(|(_, spec)| spec.extends.is_some()) else { break };
        assert!(progress, "i18n/{code}: cycle in locale inheritance");
    }
}

/// Every overlay locale, `(code, spec)` — the code is the DIRECTORY name
/// (`i18n/zh/ui.yaml` → `"zh"`), and a locale's files are merged into one
/// spec. A stray `i18n/*.yaml` at the top level belongs to no locale and is
/// rejected rather than silently ignored.
pub fn locales() -> &'static [(String, LocaleSpec)] {
    static L: OnceLock<Vec<(String, LocaleSpec)>> = OnceLock::new();
    L.get_or_init(|| {
        let mut raw: Vec<(String, LocaleSpec)> = Vec::new();
        for (p, text) in crate::data::files_under("i18n/").filter(|(p, _)| p.ends_with(".yaml")) {
            let rest = p.strip_prefix("i18n/").unwrap_or(p);
            let code = rest
                .split_once('/')
                .unwrap_or_else(|| panic!("{p}: a locale is a DIRECTORY — move it to i18n/<code>/"))
                .0;
            let spec = serde_norway::from_str::<LocaleSpec>(text)
                .unwrap_or_else(|e| panic!("parse {p}: {e}"));
            match raw.iter_mut().find(|(c, _)| c == code) {
                Some((_, acc)) => acc.merge(spec, p),
                None => raw.push((code.to_string(), spec)),
            }
        }
        // A child's claw translations take precedence over inherited weapon mod cards.
        for (_, spec) in &mut raw {
            for m in crate::data::mods::class_pool("beast_claws") {
                if let Some(name) = spec.companion_mods.get(m.id) {
                    spec.mods.entry(m.id.to_string()).or_insert_with(|| name.clone());
                }
                if let Some(ranks) = spec.companion_mod_descriptions.get(m.id) {
                    spec.mod_descriptions.entry(m.id.to_string()).or_insert_with(|| ranks.clone());
                }
            }
        }
        resolve_inheritance(&mut raw);
        raw
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(yaml: &str) -> LocaleSpec {
        serde_norway::from_str(yaml).unwrap()
    }

    #[test]
    fn overlay_inheritance_merges_base_and_overrides_child() {
        let base = spec("
            weapons: {a: first, b: second}
            ui: {Save: save, Load: load}
            effect_phrases: [[pattern, fallback]]
            riven_query_words: {malus: [one, two]}
            mod_descriptions: {a: [zero, one]}
        ");
        let mut child = spec("extends: base");
        child.merge(spec("
            extends: base
            warframes: {excalibur: sword}
            weapons: {a: custom}
            ui: {Save: store}
            effect_phrases: [[pattern, preferred]]
            riven_query_words: {malus: [two, three, three], no_malus: [none]}
            mod_descriptions: {a: [replacement]}
        "), "child/names.yaml");
        let merged = child.overlay_on(&base);
        assert!(merged.extends.is_none());
        assert_eq!(merged.warframes["excalibur"], "sword");
        assert_eq!(merged.weapons["a"], "custom");
        assert_eq!(merged.weapons["b"], "second");
        assert_eq!(merged.ui["Save"], "store");
        assert_eq!(merged.ui["Load"], "load");
        assert_eq!(merged.effect_phrases, [["pattern", "preferred"], ["pattern", "fallback"]]);
        assert_eq!(merged.riven_query_words["malus"], ["one", "two", "three"]);
        assert_eq!(merged.riven_query_words["no_malus"], ["none"]);
        assert_eq!(merged.mod_descriptions["a"], ["replacement"]);

        let mut raw = [
            ("leaf".into(), spec("extends: child")),
            ("child".into(), child),
            ("base".into(), base),
        ];
        resolve_inheritance(&mut raw);
        assert!(raw.iter().all(|(_, locale)| locale.extends.is_none()));
        assert_eq!(raw[0].1.weapons, merged.weapons);
        assert_eq!(raw[0].1.warframes, merged.warframes);
    }

    #[test]
    #[should_panic(expected = "cycle in locale inheritance")]
    fn rejects_inheritance_cycle() {
        resolve_inheritance(&mut [
            ("a".into(), spec("extends: b")),
            ("b".into(), spec("extends: a")),
        ]);
    }

    #[test]
    #[should_panic(expected = "unknown parent locale 'missing'")]
    fn rejects_unknown_parent() {
        resolve_inheritance(&mut [("a".into(), spec("extends: missing"))]);
    }

    #[test]
    #[should_panic(expected = "conflicting locale parents")]
    fn rejects_conflicting_parents() {
        spec("extends: a").merge(spec("extends: b"), "child/names.yaml");
    }

    /// A RIVEN WORD NAMES REAL STATS: an id no pool holds would make a query
    /// silently match nothing, and a grammar key the query does not read is a
    /// word that does nothing.
    #[test]
    fn riven_words_name_stats_a_pool_holds() {
        let ids: std::collections::BTreeSet<String> = crate::data::mods::classes()
            .into_iter()
            .flat_map(|c| crate::build::rivens::pool(c).iter().map(|s| s.id.clone()))
            .collect();
        for (code, spec) in locales() {
            for (word, want) in &spec.riven_words {
                assert!(!want.is_empty(), "{code}: riven word '{word}' names no stat");
                for id in want {
                    assert!(ids.contains(id), "{code}: riven word '{word}' names '{id}', which no riven pool holds");
                }
            }
            for key in spec.riven_query_words.keys() {
                assert!(
                    ["malus", "any_malus", "no_malus", "with_riven"].contains(&key.as_str()),
                    "{code}: riven_query_words has '{key}'; the queries read malus, any_malus, no_malus and with_riven"
                );
            }
        }
    }

    /// THE CARD'S WORDING IS ONE STAT. DE's zh card prints a damage type's bonus
    /// as `<name>伤害` (`+240% 病毒伤害`); a query reads longest word first, so
    /// without that word it reads the name AND 伤害, Damage, as two bonuses.
    #[test]
    fn a_damage_stat_as_the_card_words_it_is_one_stat() {
        let zh = &locales().iter().find(|(c, _)| c == "zh").expect("a zh locale").1;
        let stats: std::collections::BTreeSet<String> = crate::data::mods::classes()
            .into_iter()
            .flat_map(|c| crate::build::rivens::pool(c).iter().map(|s| s.id.clone()))
            .collect();
        for (id, name) in &zh.damage_types {
            if !stats.contains(id) {
                continue;
            }
            let word = format!("{name}伤害");
            assert_eq!(zh.riven_words.get(&word), Some(&vec![id.clone()]), "zh: riven word '{word}' must name {id} alone");
        }
    }

    /// 异常 IS STATUS DAMAGE, 触发 STATUS CHANCE AND 触时 ITS DURATION, as players
    /// say them; a `<word>伤害` spelling is one stat, not the word AND Damage.
    #[test]
    fn status_words_name_damage_chance_and_duration_apart() {
        let zh = &locales().iter().find(|(c, _)| c == "zh").expect("a zh locale").1;
        for word in ["异常", "异常伤害", "异常状态伤害", "触发伤害"] {
            assert_eq!(zh.riven_words.get(word), Some(&vec!["status_damage".to_string()]), "zh: '{word}'");
        }
        for word in ["触发", "触发率", "触率"] {
            assert_eq!(zh.riven_words.get(word), Some(&vec!["status_chance".to_string()]), "zh: '{word}'");
        }
        for word in ["触发时间", "触时"] {
            assert_eq!(zh.riven_words.get(word), Some(&vec!["status_duration".to_string()]), "zh: '{word}'");
        }
    }

    /// 赋能 IS ARCANE AND 灵化 IS INCARNON — two of DE's own terms that collide
    /// in one compound, and the collision has shipped once.
    ///
    /// "赋能形态" reads as "Arcane form" and means nothing; the Incarnon form is
    /// 灵化形态, which is what all 75 evolution names and every other line in
    /// the overlay already say. One line said otherwise for a day
    /// — written by translating the English rather than
    /// reaching for the term already in the file, which is the exact failure
    /// the transcribe-never-translate rule exists to stop.
    ///
    /// The assertion is deliberately on the COMPOUND, not on 赋能: the bare
    /// word is correct everywhere it appears, fifteen times, for Arcane.
    #[test]
    fn incarnon_is_never_translated_as_if_it_were_arcane() {
        for (path, text) in crate::data::files_under("i18n/zh/") {
            assert!(
                !text.contains("赋能形态"),
                "{path}: 赋能 is Arcane; the Incarnon form is 灵化形态"
            );
        }
        // …and the right term is in fact there, so this cannot pass by the
        // overlay being empty.
        let zh: String = crate::data::files_under("i18n/zh/")
            .map(|(_, text)| text.to_string())
            .collect();
        assert!(zh.contains("灵化形态"), "the zh overlay lost 灵化形态 entirely");
    }

    /// ONE WORD FOR ONE THING in our own Chinese (`ui.yaml`; DE's card text is
    /// theirs and is not checked). Each pair is the word to drop and the one
    /// the page uses: a setup is 场景 and a run is 战斗, and the game terms are
    /// DE's own.
    #[test]
    fn our_chinese_uses_one_word_for_each_thing() {
        const DROP: &[(&str, &str)] = &[
            ("紫卡", "裂罅"),
            ("异况超载", "异况超量"),
            ("异常状态过载", "异况超量"),
            ("超卫", "超宏防护"),
            ("战场", "战斗"),
            ("交战", "战斗"),
            ("竞技场", "战斗"),
            ("这场仗", "这场战斗"),
        ];
        let mut found: Vec<String> = Vec::new();
        for (path, text) in crate::data::files_under("i18n/zh/") {
            if !path.ends_with("ui.yaml") {
                continue;
            }
            for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
                for (bad, good) in DROP {
                    if line.contains(bad) {
                        found.push(format!("{path}: {bad} -> {good}: {}", line.trim()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// A mod by id across EVERY class pool (a weapon's pool is a union, and
    /// so is the set of mods an overlay may name).
    fn known_mod(id: &str) -> Option<crate::model::ModDef> {
        crate::data::mods::classes()
            .into_iter()
            .find_map(|c| crate::data::mods::class_pool(c).into_iter().find(|m| m.id == id))
    }

    fn known_arcane(id: &str) -> Option<&'static crate::data::arcanes::ArcaneDef> {
        crate::data::arcanes::slots()
            .into_iter()
            .find_map(|s| crate::data::arcanes::for_slot(s, id))
    }

    #[test]
    fn zh_overlay_loads() {
        let (_, zh) = locales().iter().find(|(c, _)| c == "zh").expect("zh overlay");
        assert_eq!(zh.weapons.get("dual_toxocyst").map(String::as_str), Some("毒囊双枪"));
        assert!(!zh.damage_types.is_empty());
        assert!(!zh.ui.is_empty());
        assert!(zh.effect_phrases.iter().all(|p| p.len() == 2 || p.len() == 3),
            "effect_phrases entries must be [regex, replacement(, flags)]");
    }

    /// A UI STRING IS NEVER EMPTY, in any locale.
    ///
    /// `ui:` is hand-written prose, so an entry with no value is a key nobody
    /// translated — the page silently falls back to English and nothing says
    /// so. `names.yaml` is deliberately exempt: an empty NAME there means "DE's
    /// own string could not be reached", which is the documented way to say it
    /// (AGENTS: leave it empty and say so).
    ///
    /// The failure it was written for is structural: a LINE-WISE re-sort of
    /// `data/i18n/zh/ui.yaml` splits every two-line entry, leaving the key
    /// where it sorts and sending its indented value line off as if it were a
    /// record of its own. Twenty-nine translations came out empty and the
    /// orphaned value lines folded into whichever key sorted before them — the
    /// share panel's second button was 1,746 characters long.
    ///
    /// EMPTY IS THE COMPLETE TELL: however the orphan lands, the key it left
    /// behind has nothing, so this catches the sort at its source without a
    /// length threshold somebody would have to pick.
    #[test]
    fn no_ui_string_is_empty() {
        for (code, spec) in locales() {
            let blank: Vec<&str> = spec
                .ui
                .iter()
                .filter(|(_, v)| v.trim().is_empty())
                .map(|(k, _)| k.as_str())
                .collect();
            assert!(
                blank.is_empty(),
                "{code}: {} ui strings have no translation and fall back to English silently: {:?}",
                blank.len(),
                &blank[..blank.len().min(8)]
            );
        }
    }

    /// Overlay keys must reference REAL ids — a translator's typo fails the
    /// build instead of silently showing English forever.
    #[test]
    fn overlay_keys_reference_real_ids() {
        // Derived, not re-typed: `DamageType::name()` is the one spelling of
        // a damage type, the same token the data files and the api use. A
        // hand-kept copy here rejected `void` as a typo the moment the enemy
        // card started printing the faction column.
        let damage_types: Vec<&str> = crate::rules::damage::DamageType::ALL
            .iter()
            .map(|t| t.name())
            .collect();
        for (code, spec) in locales() {
            for id in spec.weapons.keys() {
                assert!(
                    crate::data::weapons::spec(id.as_str()).is_some(),
                    "i18n/{code}: unknown weapon id '{id}'"
                );
            }
            for id in spec.enemies.keys() {
                assert!(
                    crate::data::enemies::all().iter().any(|e| &e.id == id),
                    "i18n/{code}: unknown enemy id '{id}'"
                );
            }
            for id in spec.damage_types.keys() {
                assert!(
                    damage_types.contains(&id.as_str()),
                    "i18n/{code}: unknown damage type '{id}'"
                );
            }
            // EVERY pool, not just the pistol one: an overlay names mods of
            // whatever class, and checking one pool would reject a rifle
            // mod's translation as a typo.
            for id in spec.mods.keys().chain(spec.mod_descriptions.keys()) {
                assert!(known_mod(id).is_some(), "i18n/{code}: unknown mod id '{id}'");
            }
            for id in spec.arcanes.keys().chain(spec.arcane_descriptions.keys()) {
                assert!(known_arcane(id).is_some(), "i18n/{code}: unknown arcane id '{id}'");
            }
            for id in spec.auras.keys() {
                assert!(
                    crate::data::auras::by_id(id.as_str()).is_some(),
                    "i18n/{code}: unknown aura id '{id}'"
                );
            }
            // TWO KEY SHAPES, and both are checked: a colour's own name, and
            // `<shard>/<effect>` for one socket's line. A typo on either half
            // of the second is the one an English fallback hides forever.
            for id in spec.shards.keys() {
                let (shard, effect) = match id.split_once('/') {
                    Some((a, b)) => (a, Some(b)),
                    None => (id.as_str(), None),
                };
                let d = crate::data::shards::all().iter().find(|x| x.id == shard);
                assert!(d.is_some(), "i18n/{code}: unknown shard id '{shard}'");
                if let Some(e) = effect {
                    assert!(
                        d.unwrap().options.iter().any(|o| o.id == e),
                        "i18n/{code}: unknown shard effect '{id}'"
                    );
                }
            }
            for id in spec.warframe_mods.keys() {
                assert!(
                    crate::data::warframes::mod_by_id(id).is_some(),
                    "i18n/{code}: unknown Warframe mod id '{id}'"
                );
            }
            // ONE ENTRY PER RANK, or the card shows another rank's numbers.
            for (id, ranks) in &spec.warframe_mod_descriptions {
                let m = crate::data::warframes::mod_by_id(id)
                    .unwrap_or_else(|| panic!("i18n/{code}: unknown Warframe mod id '{id}'"));
                assert_eq!(ranks.len() as u32, m.max_rank + 1, "i18n/{code}: {id} ranks");
            }
            for (id, ranks) in &spec.warframe_arcane_descriptions {
                let a = crate::data::warframes::arcane_by_id(id)
                    .unwrap_or_else(|| panic!("i18n/{code}: unknown Warframe arcane id '{id}'"));
                assert_eq!(ranks.len() as u32, a.max_rank + 1, "i18n/{code}: {id} ranks");
            }
            for id in spec.warframe_ability_descriptions.keys() {
                assert!(
                    crate::data::warframes::ability(id).is_some(),
                    "i18n/{code}: unknown Warframe ability id '{id}'"
                );
            }
            for id in spec.warframes.keys().chain(spec.warframe_passives.keys()) {
                assert!(
                    crate::data::warframes::warframe(id).is_some(),
                    "i18n/{code}: unknown Warframe id '{id}'"
                );
            }
            for id in spec.companion_mods.keys() {
                assert!(
                    crate::data::companions::companion_mod(id).is_some(),
                    "i18n/{code}: unknown companion mod id '{id}'"
                );
            }
            for (id, ranks) in &spec.companion_mod_descriptions {
                let m = crate::data::companions::companion_mod(id)
                    .unwrap_or_else(|| panic!("i18n/{code}: unknown companion mod id '{id}'"));
                assert_eq!(ranks.len() as u32, m.max_rank + 1, "i18n/{code}: {id} ranks");
            }
            for key in spec.catalogue.keys().chain(spec.catalogue_descriptions.keys()) {
                assert!(
                    crate::data::catalogue::by_key(key).is_some(),
                    "i18n/{code}: unknown catalogue card '{key}'"
                );
            }
            for id in spec.artifacts.keys() {
                assert!(
                    crate::data::warframes::focus_schools()
                        .iter()
                        .any(|s| s.artifact.as_ref().is_some_and(|a| &a.id == id)),
                    "i18n/{code}: unknown artifact id '{id}'"
                );
            }
            for id in spec.artifact_mods.keys() {
                assert!(
                    crate::data::warframes::artifact_mod_by_id(id).is_some(),
                    "i18n/{code}: unknown artifact mod id '{id}'"
                );
            }
            for id in spec.artifact_arcanes.keys() {
                assert!(
                    crate::data::warframes::artifact_arcane_by_id(id).is_some(),
                    "i18n/{code}: unknown artifact arcane id '{id}'"
                );
            }
            for id in spec.focus_nodes.keys() {
                assert!(
                    crate::data::warframes::focus_schools().iter().any(|s| {
                        s.nodes.iter().any(|n| &n.id == id) || s.waybound.iter().any(|w| &w.id == id)
                    }),
                    "i18n/{code}: unknown focus node id '{id}'"
                );
            }
            for id in spec.warframe_arcanes.keys() {
                assert!(
                    crate::data::warframes::arcane_by_id(id).is_some(),
                    "i18n/{code}: unknown Warframe arcane id '{id}'"
                );
            }
            for id in spec.warframe_abilities.keys() {
                assert!(
                    crate::data::warframes::ability(id).is_some(),
                    "i18n/{code}: unknown Warframe ability id '{id}'"
                );
            }
            for id in spec.evolutions.keys().chain(spec.evolution_descriptions.keys()) {
                assert!(
                    crate::data::evolutions::get(id.as_str()).is_some(),
                    "i18n/{code}: unknown evolution id '{id}'"
                );
            }
        }
    }

    /// DE's card text is per RANK, and it has to line up with the rank the
    /// card is showing: entry `r` is what rank `r` reads. A mod whose list is
    /// the wrong length means our `max_rank` and DE's disagree — which is a
    /// data finding about the mod, not a translation problem, and it would
    /// otherwise surface as a card showing the wrong rank's numbers.
    #[test]
    fn official_card_text_has_one_entry_per_rank() {
        for (code, spec) in locales() {
            for (id, ranks) in &spec.mod_descriptions {
                let m = known_mod(id).expect("checked above");
                assert_eq!(
                    ranks.len() as u32,
                    m.max_rank + 1,
                    "i18n/{code}: mod '{id}' has {} localized ranks, max_rank is {}",
                    ranks.len(),
                    m.max_rank
                );
            }
            for (id, ranks) in &spec.arcane_descriptions {
                let a = known_arcane(id).expect("checked above");
                assert_eq!(
                    ranks.len() as u32,
                    a.max_rank + 1,
                    "i18n/{code}: arcane '{id}' has {} localized ranks, max_rank is {}",
                    ranks.len(),
                    a.max_rank
                );
            }
        }
    }

    /// EVERY AURA READS DE'S CARD on a zh page: DE's export has every one, so
    /// a missing entry is a generator that stopped reading `data/auras/`, and
    /// the card falls back to English run through the phrase table.
    #[test]
    fn every_aura_has_its_localized_card() {
        let (_, zh) = locales().iter().find(|(c, _)| c == "zh").expect("zh locale");
        let missing: Vec<&str> = crate::data::auras::all()
            .iter()
            .map(|a| a.id.as_str())
            .filter(|id| !zh.warframe_mod_descriptions.contains_key(*id))
            .collect();
        assert!(missing.is_empty(), "auras with no zh card text: {missing:?}");
    }

    /// EVERY COMPANION CARD READS DE'S NAME AND CARD on a zh page: DE's export
    /// joins every one by `internal_name`, so a missing entry is a generator
    /// that stopped reading `data/companion_mods/`.
    #[test]
    fn every_companion_card_has_its_localized_card() {
        let (_, zh) = locales().iter().find(|(c, _)| c == "zh").expect("zh locale");
        let missing: Vec<String> = crate::data::companions::companion_mods()
            .iter()
            .flat_map(|m| {
                let name = (!zh.companion_mods.contains_key(&m.id)).then(|| format!("{} name", m.id));
                let text = (!zh.companion_mod_descriptions.contains_key(&m.id)).then(|| format!("{} text", m.id));
                name.into_iter().chain(text)
            })
            .collect();
        assert_eq!(missing, ["scan_aquatic_lifeforms name", "scan_aquatic_lifeforms text"],
            "companion cards with no DE zh source: {missing:?}");
    }

    /// Every INDIRECT stat label is translated.
    ///
    /// The panel renders these rows through `tr(label)`, an EXACT-match
    /// lookup, so a label with no entry silently prints in English on a
    /// Chinese page. All ten of the original ones did exactly that until
    /// 2026-08-01 — nothing was watching, because the miss is invisible from
    /// the English side. Ten more landed that day, which is what made it worth
    /// a guard rather than another sweep.
    ///
    /// Listed explicitly because `IndirectStat` has no `ALL`: a new variant
    /// fails here until it is added to both, which is the point.
    #[test]
    fn every_indirect_stat_label_is_translated() {
        use crate::model::IndirectStat as I;
        const ALL: [I; 20] = [
            I::Recoil, I::Noise, I::AmmoMax, I::ProjectileSpeed, I::HolsteredReload,
            I::DodgeSpeed, I::AcrobaticSpeed, I::Accuracy, I::PunchThrough, I::Zoom,
            I::Range, I::BeamRange, I::MovementSpeed, I::SprintSpeed, I::AmmoConversion,
            I::StaggerResist, I::SelfStagger, I::DoubleJump, I::KillExplosion,
            I::StatusSpread,
        ];
        let mut missing: Vec<String> = Vec::new();
        for (code, spec) in locales() {
            for s in ALL {
                if !spec.ui.contains_key(s.label()) {
                    missing.push(format!("i18n/{code}: \"{}\"", s.label()));
                }
            }
        }
        assert!(missing.is_empty(), "untranslated stat labels:\n{}", missing.join("\n"));
    }

    /// A card never states the same line twice.
    ///
    /// DE's `levelStats` is not one line per entry: on a rank that UNLOCKS
    /// extra bonuses, the first entry is the whole card — unlock lines
    /// included — and the remaining entries repeat those same lines on their
    /// own. Joining them verbatim printed them twice, which is what the top
    /// rank of Primary Deadhead read in the UI ("+30% 爆头倍率" twice).
    /// `scripts/de_i18n.py card_text` drops the repeats; this is the guard
    /// that a regeneration cannot bring them back.
    #[test]
    fn no_localized_card_repeats_a_line() {
        let mut bad: Vec<String> = Vec::new();
        for (code, spec) in locales() {
            let cards = spec.mod_descriptions.iter().chain(&spec.arcane_descriptions);
            for (id, ranks) in cards {
                for (rank, text) in ranks.iter().enumerate() {
                    let lines: Vec<&str> =
                        text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                    let mut seen: std::collections::BTreeSet<&str> = Default::default();
                    // A TRIGGER HEADER may repeat — Galvanized Scope's own card
                    // opens both halves with "命中弱点时：". A stat line may not.
                    for line in &lines {
                        if !line.ends_with(['：', ':']) && !seen.insert(line) {
                            bad.push(format!("i18n/{code} {id} rank {rank}: '{line}' twice"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "repeated card lines:\n{}", bad.join("\n"));
    }

    /// The localized card and OUR card must state the same numbers.
    ///
    /// The two sides are independent — our English text is the wiki module's
    /// wording with our own values, the localized text DE's rendered string —
    /// which is what catches a rebalance landing in the vendored export first.
    /// Three tolerances, each earned by reading the failures:
    ///
    /// 1. **The ENDPOINTS only.** Our data stores `rank0` and `rankMax` and
    ///    INTERPOLATES between them, while DE ships its own intermediate
    ///    values: Amalgam Serration reads 70.45 at rank 4 where DE prints 71,
    ///    and `metal_auger`'s ramp is non-linear outright. The middle is our
    ///    interpolation showing, not a disagreement about the mod.
    /// 2. **DE's client rounds AND truncates for display** — "+18% 多重射击"
    ///    for 18.25, "254%" for 254.6, "16.6%" for 16.67. A localized number
    ///    matches if it is ours rounded *or* truncated at its own precision.
    /// 3. **SUBSET, not equality** — a translation may drop a literal:
    ///    "(x2 for Bows)" is "（弓类武器效果加倍）". The direction that matters
    ///    is a number DE prints that we cannot produce.
    #[test]
    fn localized_card_numbers_are_numbers_we_also_state() {
        /// Every number in a rendered card, with the DECIMALS it was written
        /// to — the precision is what decides how close a match must be.
        fn nums(s: &str) -> Vec<(f64, u32)> {
            let mut out = Vec::new();
            let mut cur = String::new();
            let mut flush = |cur: &mut String| {
                let t = cur.trim_end_matches('.');
                if !t.is_empty() {
                    if let Ok(v) = t.parse::<f64>() {
                        let dec = t.split_once('.').map_or(0, |(_, d)| d.len() as u32);
                        out.push((v, dec));
                    }
                }
                cur.clear();
            };
            let chars: Vec<char> = s.chars().collect();
            for (i, &ch) in chars.iter().enumerate() {
                if ch == ',' && !cur.is_empty() && !cur.contains('.')
                    && chars.get(i + 1..i + 4).is_some_and(|group| group.iter().all(char::is_ascii_digit))
                    && chars.get(i + 4).is_none_or(|next| !next.is_ascii_digit()) {
                    continue;
                }
                if ch.is_ascii_digit() || (ch == '.' && !cur.is_empty()) {
                    cur.push(ch);
                } else {
                    flush(&mut cur);
                }
            }
            flush(&mut cur);
            out
        }
        assert_eq!(nums("+1,000 damage"), vec![(1000.0, 0)]);
        assert_eq!(nums("1,234,567.5"), vec![(1234567.5, 1)]);
        assert_eq!(nums("1, 2, 3"), vec![(1.0, 0), (2.0, 0), (3.0, 0)]);
        /// Cards where OUR English text deliberately omits a clause DE's card
        /// carries, so its numbers are absent rather than wrong.
        ///
        /// A NARROW list, keyed by id: a number we state must be a number DE
        /// states, so "absent" is the only tolerated difference and has to be a
        /// decision someone wrote down.
        ///
        /// `guided_ordnance`: "On Hit: +30% Accuracy when Aiming for 9s".
        /// Accuracy is an indirect stat with no uptime, so `fill_x` has nothing
        /// to put there and hardcoding "9s" would be wrong at every rank below
        /// max (it ramps 2 → 9). The clause is off our card.
        ///
        const OMITS_A_CLAUSE: [&str; 1] = ["guided_ordnance"];
        /// Cards whose ENGLISH text is a literal max-rank string ("+30% Attack
        /// Speed", no `X`), so our rank-0 card prints the max. DE's rank-0 card
        /// is right and ours is the gap; only the rank-0 comparison is waived.
        /// SHRINK-ONLY: an entry whose card now ranks fails below.
        const ENGLISH_CARD_DOES_NOT_RANK: &[&str] = &[
            "combo_fury", "dispatch_overdrive", "energy_channel", "finishing_touch", "focused_defense", "guardian_derision",
            "healing_return", "life_strike", "mark_of_the_beast", "motus_impact", "parry", "proton_snap",
        ];

        let mut bad: Vec<String> = Vec::new();
        for (code, spec) in locales() {
            for (id, ranks) in &spec.mod_descriptions {
                if OMITS_A_CLAUSE.contains(&id.as_str()) {
                    continue;
                }
                let Some(info) = crate::data::mods::desc_info(id) else { continue };
                let literal = ENGLISH_CARD_DOES_NOT_RANK.contains(&id.as_str());
                let lower_ranks_unmodelled =
                    crate::data::mods::lower_ranks_unmodelled(id);
                if literal && info.at(0) != info.at(info.max_rank) {
                    bad.push(format!("{id}: its English card ranks now — drop it from ENGLISH_CARD_DOES_NOT_RANK"));
                }
                for (rank, text) in ranks.iter().enumerate() {
                    let rank = rank as u32;
                    if rank != 0 && rank != info.max_rank {
                        continue; // interpolated — see (1) above
                    }
                    if (literal || lower_ranks_unmodelled) && rank == 0 {
                        continue;
                    }
                    let ours = info.at(rank);
                    let mut mine = nums(&ours);
                    if ours
                        .split(|c: char| !c.is_ascii_alphabetic())
                        .any(|w| {
                            w.eq_ignore_ascii_case("one")
                                || w.eq_ignore_ascii_case("each")
                                || w.eq_ignore_ascii_case("single")
                                || w.eq_ignore_ascii_case("per")
                        })
                    {
                        mine.push((1.0, 0));
                    }
                    for (z, dec) in nums(text) {
                        let step = 10f64.powi(-(dec as i32));
                        let shown = |o: f64| {
                            // NUDGE BEFORE ROUNDING. `0.35 / 0.1` is
                            // 3.4999999999999996 in binary floating point, so
                            // `round()` gives 3 and a card DE prints as "0.4"
                            // stops matching a value we hold as 0.35 — which
                            // is exactly what this reported, against data that
                            // was right (Seeking Force). The whole
                            // job here is to decide what a number LOOKS like
                            // at a given precision, so the comparison has to
                            // be done at that precision too.
                            let scaled = o.abs() / step;
                            let eps = 1e-9;
                            // rounded, or truncated — DE's client does both.
                            ((scaled + eps).round() * step - z.abs()).abs() <= 1e-6
                                || ((scaled + eps).floor() * step - z.abs()).abs() <= 1e-6
                        };
                        if !mine.iter().any(|(o, _)| shown(*o)) {
                            bad.push(format!(
                                "i18n/{code} {id} rank {rank}: localized states {z}, ours reads '{}'",
                                ours.replace('\n', " / ")
                            ));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} disagreements:\n{}", bad.len(), bad.join("\n"));
    }

    /// An evolution's NAME and its card text are transcribed together from
    /// the same wiki page, so one without the other is a half-finished entry
    /// — a card headed 灵化形态 whose body is still English, or the reverse.
    /// Partial translation stays legal, but only per ENTITY.
    #[test]
    fn a_transcribed_evolution_has_both_a_name_and_its_text() {
        for (code, spec) in locales() {
            for id in spec.evolutions.keys() {
                assert!(
                    spec.evolution_descriptions.contains_key(id),
                    "i18n/{code}: evolution '{id}' is named but its card text is not"
                );
            }
            for id in spec.evolution_descriptions.keys() {
                assert!(
                    spec.evolutions.contains_key(id),
                    "i18n/{code}: evolution '{id}' has card text but no name"
                );
            }
        }
    }
}

    /// The zh client supplies every keyed table except frame names.
    #[test]
    fn a_declared_table_is_actually_folded_in() {
        let zh = locales()
            .iter()
            .find(|(c, _)| c == "zh")
            .map(|(_, s)| s)
            .expect("zh locale");
        let v = serde_norway::to_value(zh).expect("the locale serializes");
        let serde_norway::Value::Mapping(m) = v else { panic!("a locale is a mapping") };
        let mut checked = 0;
        for (k, val) in &m {
            let name = k.as_str().unwrap_or("?");
            if name == "warframes" {
                assert!(zh.warframes.is_empty());
                continue;
            }
            let n = match val {
                serde_norway::Value::Mapping(x) => x.len(),
                _ => continue,
            };
            checked += 1;
            assert!(n > 0, "the zh locale's `{name}` table came out empty");
        }
        assert!(checked >= 10, "every table was asked about: {checked}");
    }
