// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared melee actions, referenced by stance and weapon input contexts.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use crate::model::{ComboHit, MeleeAction, MeleeCombo, MeleeInput, MeleeTimeline};
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
struct RawCatalog<'a> {
    #[serde(borrow)]
    actions: BTreeMap<&'a str, MeleeAction>,
    #[serde(borrow)]
    trees: BTreeMap<&'a str, BTreeMap<&'a str, Vec<&'a str>>>,
    #[serde(default, borrow)]
    geometry: BTreeMap<&'a str, Vec<bool>>,
    #[serde(default, borrow)]
    repeat_from_input: BTreeMap<&'a str, BTreeMap<&'a str, usize>>,
}

type ActionSeq = Box<[&'static str]>;
type TreeContexts = Box<[(&'static str, ActionSeq)]>;
type GeometryMasks = Box<[(&'static str, Box<[bool]>)]>;
type RepeatContexts = Box<[(&'static str, usize)]>;

struct Catalog {
    actions: Box<[(&'static str, MeleeAction)]>,
    trees: Box<[(&'static str, TreeContexts)]>,
    geometry: GeometryMasks,
    repeat_from_input: Box<[(&'static str, RepeatContexts)]>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        // Generated JSON-compatible YAML avoids retaining a full YAML parse
        // document while the weapon catalog is loading (docs/WASM.md).
        let mut source = super::file("melee/actions.yaml").expect("melee action data installed");
        while source.trim_start().starts_with('#') {
            source = source.split_once('\n').map_or("", |(_, rest)| rest);
        }
        let raw: RawCatalog<'static> = serde_json::from_str(source).expect("melee action catalog");
        Catalog {
            actions: raw.actions.into_iter().collect::<Vec<_>>().into_boxed_slice(),
            trees: raw
                .trees
                .into_iter()
                .map(|(t, ctxs)| {
                    let inner: TreeContexts = ctxs
                        .into_iter()
                        .map(|(c, seq)| (c, seq.into_boxed_slice()))
                        .collect::<Vec<_>>()
                        .into_boxed_slice();
                    (t, inner)
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            geometry: raw
                .geometry
                .into_iter()
                .map(|(k, v)| (k, v.into_boxed_slice()))
                .collect::<Vec<_>>()
                .into_boxed_slice(),
            repeat_from_input: raw
                .repeat_from_input
                .into_iter()
                .map(|(t, ctxs)| (t, ctxs.into_iter().collect::<Vec<_>>().into_boxed_slice()))
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        }
    })
}

pub fn compile(combo: &MeleeCombo) -> Vec<ComboHit> {
    match combo {
        MeleeCombo::Package { tree, context } => {
            let c = catalog();
            let sequence = c
                .trees
                .binary_search_by_key(&tree.as_str(), |&(k, _)| k)
                .ok()
                .and_then(|ti| {
                    let ctxs = &c.trees[ti].1;
                    ctxs.binary_search_by_key(&context.as_str(), |&(k, _)| k)
                        .ok()
                        .map(|ci| &ctxs[ci].1)
                })
                .unwrap_or_else(|| panic!("missing melee action context {tree}/{context}"));
            let inputs = sequence.iter().map(|&id| {
                let ai = c
                    .actions
                    .binary_search_by_key(&id, |&(k, _)| k)
                    .unwrap_or_else(|_| panic!("missing melee action {id}"));
                let mut a = c.actions[ai].1.clone();
                if let Ok(gi) = c.geometry.binary_search_by_key(&id, |&(k, _)| k) {
                    let mask = &c.geometry[gi].1;
                    assert_eq!(mask.len(), a.events.len(), "melee geometry mask must match {id}");
                    for (event, spin) in a.events.iter_mut().zip(mask.iter()) { event.all_around = *spin; }
                }
                MeleeInput { actions: vec![a] }
            }).collect();
            let repeat_from_input = c
                .repeat_from_input
                .binary_search_by_key(&tree.as_str(), |&(k, _)| k)
                .ok()
                .and_then(|ti| {
                    let ctxs = &c.repeat_from_input[ti].1;
                    ctxs.binary_search_by_key(&context.as_str(), |&(k, _)| k)
                        .ok()
                        .map(|ci| ctxs[ci].1)
                })
                .unwrap_or(0);
            let timeline = MeleeTimeline { inputs, repeat_from_input };
            let mut hits = timeline.compile();
            super::melee_3d::bind_timeline(&timeline, &mut hits);
            if context == "CC_DOWNED_ENEMY" {
                for h in &mut hits { h.event_timing.as_mut().unwrap().ground_finisher = true; }
            }
            hits
        }
        MeleeCombo::Timeline(timeline) => {
            let mut hits = timeline.compile();
            super::melee_3d::bind_timeline(timeline, &mut hits);
            hits
        }
        _ => combo.compile(),
    }
}

pub fn resolve(combos: &BTreeMap<String, MeleeCombo>, form: &str) -> Vec<ComboHit> {
    let mut seen = Vec::new();
    let mut key = form;
    loop {
        assert!(!seen.contains(&key), "cyclic melee combo alias: {seen:?}");
        seen.push(key);
        match combos.get(key).unwrap_or_else(|| panic!("unknown melee combo alias: {key}")) {
            MeleeCombo::Alias { reuse } => key = reuse,
            combo => return compile(combo),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Script {
    rows: Arc<[ComboHit]>,
    pub downed: Arc<[ComboHit]>,
    pub aerial: Arc<[ComboHit]>,
}

impl std::ops::Deref for Script {
    type Target = Arc<[ComboHit]>;
    fn deref(&self) -> &Self::Target { &self.rows }
}

type SharedScripts = BTreeMap<(String, String), Script>;

pub fn deserialize_script<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Script, D::Error> {
    let combo = MeleeCombo::deserialize(deserializer)?;
    let MeleeCombo::Package { tree, context } = &combo else { return Ok(Script { rows: compile(&combo).into(), ..Default::default() }); };
    // A package input is immutable; its weapon-specific charge is resolved
    // only when constructing a build, so the catalog can share its rows.
    static SCRIPTS: OnceLock<Mutex<SharedScripts>> = OnceLock::new();
    let mut scripts = SCRIPTS.get_or_init(Default::default).lock().expect("melee scripts cache");
    let key = (tree.clone(), context.clone());
    Ok(scripts.entry(key).or_insert_with(|| {
        let c = catalog();
        let context_rows = |name: &str| {
            c.trees.binary_search_by_key(&tree.as_str(), |&(k, _)| k).ok()
                .filter(|&i| c.trees[i].1.iter().any(|&(context, _)| context == name))
                .map(|_| compile(&MeleeCombo::Package {tree: tree.clone(), context: name.into()}))
                .unwrap_or_default().into()
        };
        Script {rows: compile(&combo).into(), downed: context_rows("CC_DOWNED_ENEMY"), aerial: context_rows("CC_AIR")}
    }).clone())
}

#[cfg(test)]
mod tests {
    #[test]
    fn native_inputs_share_rows_but_builds_resolve_their_own_copy() {
        let a = crate::data::weapons::spec("magistar").unwrap();
        let b = crate::data::weapons::spec("sancti_magistar").unwrap();
        assert!(std::sync::Arc::ptr_eq(&a.attack.combo_script, &b.attack.combo_script));
        let expected = b.attack.combo_script[0].multiplier;
        let mut build = crate::model::WeaponBase::from_data("magistar", true, &[]);
        build.combo_script[0].multiplier += 100.0;
        assert_eq!(b.attack.combo_script[0].multiplier, expected);
        assert_eq!(crate::model::WeaponBase::from_data("magistar", true, &[]).combo_script[0].multiplier, expected);
    }

    #[test]
    fn machete_heavy_uses_the_three_live_sweep_overrides_and_nominal_rate() {
        let c = super::catalog();
        let id = "/Lotus/Weapons/Tenno/Melee/Attacks/MacheteMelee30ChargeB";
        let i = c.actions.binary_search_by_key(&id, |&(key, _)| key).unwrap();
        let action = &c.actions[i].1;
        assert!((action.duration_seconds - 0.9333333).abs() < 1e-6);
        assert_eq!(action.events.len(), 3);
        for (event, at) in action.events.iter().zip([0.2691453, 0.4760093, 0.7062281]) {
            assert!((event.at_seconds - at).abs() < 1e-6);
            assert_eq!((event.multiplier, event.co_multiplier), (1.25, Some(1.5)));
        }
    }
}
