// SPDX-License-Identifier: AGPL-3.0-or-later
//! Camera recoil profiles projected from client rotation-spring definitions.
use crate::model::{RecoilRuntime, RecoilShot};
use serde::{Deserialize, Deserializer, de::MapAccess, de::Visitor};
use std::{fmt, sync::OnceLock};

struct BorrowedAttacks<'a>(Vec<(&'a str, Attack)>);

impl<'de: 'a, 'a> Deserialize<'de> for BorrowedAttacks<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MapVis;
        impl<'de> Visitor<'de> for MapVis {
            type Value = Vec<(&'de str, Attack)>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("attack id to recoil profile map")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut out = Vec::with_capacity(map.size_hint().unwrap_or(500));
                while let Some((k, v)) = map.next_entry::<&'de str, Attack>()? {
                    out.push((k, v));
                }
                Ok(out)
            }
        }
        deserializer.deserialize_map(MapVis).map(BorrowedAttacks)
    }
}

#[derive(Deserialize)]
struct Source<'a> {
    profiles: Vec<RecoilShot>,
    #[serde(borrow)]
    attacks: BorrowedAttacks<'a>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Attack {
    aimed: usize,
    hip: usize,
    spin_scale: Option<[f64; 2]>,
}

struct Store {
    profiles: Box<[RecoilRuntime]>,
    attacks: Box<[(&'static str, u16)]>,
}

pub(super) fn profile(id: &str) -> Option<RecoilRuntime> {
    static STORE: OnceLock<Store> = OnceLock::new();
    let store = STORE.get_or_init(|| {
        let Some(text) = crate::data::file("geometry/recoil-runtime.yaml") else {
            return Store {
                profiles: Box::new([]),
                attacks: Box::new([]),
            };
        };
        let source: Source<'static> =
            serde_json::from_str(text).expect("geometry/recoil-runtime.yaml");
        let shots = source.profiles;
        let mut unique: Vec<RecoilRuntime> = Vec::new();
        let mut attacks: Vec<(&'static str, u16)> = Vec::with_capacity(source.attacks.0.len());
        for (id, attack) in source.attacks.0 {
            let candidate = RecoilRuntime {
                modes: [
                    shots.get(attack.aimed).copied().unwrap_or_default(),
                    shots.get(attack.hip).copied().unwrap_or_default(),
                ],
                spin_scale: attack.spin_scale,
            };
            let idx = if let Some(pos) = unique.iter().position(|p| *p == candidate) {
                pos as u16
            } else {
                let pos = unique.len() as u16;
                unique.push(candidate);
                pos
            };
            attacks.push((id, idx));
        }
        attacks.sort_unstable_by(|a, b| a.0.cmp(b.0));
        Store {
            profiles: unique.into_boxed_slice(),
            attacks: attacks.into_boxed_slice(),
        }
    });
    store
        .attacks
        .binary_search_by(|&(key, _)| key.cmp(id))
        .ok()
        .map(|i| store.profiles[store.attacks[i].1 as usize])
}
