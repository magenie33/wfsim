// SPDX-License-Identifier: AGPL-3.0-or-later
//! Three-dimensional melee weapon sweep geometry and lossless `f32` animation atlas.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::model::{ComboHit, MeleeEventKind, MeleeTimeline};
use crate::rules::geometry::{
    AtlasView, MeleeChannelProxy, MeleeClipBinding, MeleeSweepProfile, UNBOUND_BONE,
};

static ATLAS_BYTES: &[u8] = include_bytes!("melee_3d_atlas.bin");

#[derive(Deserialize)]
struct RawClipMeta {
    id: u16,
    #[serde(default)]
    weapon_clip: Option<u16>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawChannel {
    bone: u16,
    weapon_bone: Option<u16>,
    local_pos: [f32; 3],
    mount_pos: Option<[f32; 3]>,
    mount_rot: Option<[f32; 4]>,
    rest_wb_pos: Option<[f32; 3]>,
    extra_sweep_m: f32,
    radius_override: f32,
    fallback_clip: Option<u16>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawProfile {
    radius_only: bool,
    base_range_m: f32,
    sweep_radius_m: f32,
    half_height_m: f32,
    use_hand_history: bool,
    direct_contact: bool,
    ignore_headshot_bonus: bool,
    channels: Vec<RawChannel>,
}

#[derive(Deserialize)]
struct RawRuntime<'a> {
    #[serde(borrow)]
    #[allow(dead_code)]
    bones: Vec<&'a str>,
    #[serde(borrow)]
    clips: BTreeMap<&'a str, RawClipMeta>,
    profiles: Vec<RawProfile>,
    #[serde(borrow)]
    weapons: BTreeMap<&'a str, u16>,
    #[serde(default, borrow)]
    benchmark_paths: BTreeMap<&'a str, u16>,
}

struct Store {
    profiles: Box<[MeleeSweepProfile]>,
    weapons: Box<[(&'static str, u16)]>,
    benchmark_paths: Box<[(&'static str, u16)]>,
    clips: Box<[(&'static str, RawClipMeta)]>,
    dual_sword_clip_ids: Box<[u16]>,
}

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| {
        let Some(text) = super::file("geometry/melee-3d-runtime.yaml") else {
            return Store {
                profiles: Box::new([]),
                weapons: Box::new([]),
                benchmark_paths: Box::new([]),
                clips: Box::new([]),
                dual_sword_clip_ids: Box::new([]),
            };
        };
        let raw: RawRuntime<'static> =
            serde_json::from_str(text).expect("geometry/melee-3d-runtime.yaml");
        let profiles: Vec<MeleeSweepProfile> = raw
            .profiles
            .into_iter()
            .map(|p| {
                let mut channels = [MeleeChannelProxy::default(); 5];
                for (slot, src) in channels.iter_mut().zip(p.channels) {
                    *slot = MeleeChannelProxy {
                        bone: src.bone,
                        weapon_bone: src.weapon_bone.unwrap_or(UNBOUND_BONE),
                        local_pos: src.local_pos,
                        mount_pos: src.mount_pos.unwrap_or([0.0; 3]),
                        mount_rot: src.mount_rot.unwrap_or([0.0, 0.0, 0.0, 1.0]),
                        rest_wb_pos: src.rest_wb_pos.unwrap_or([0.0; 3]),
                        extra_sweep_m: src.extra_sweep_m,
                        radius_override: src.radius_override,
                        fallback_clip: src.fallback_clip,
                    };
                }
                MeleeSweepProfile {
                    radius_only: p.radius_only,
                    base_range_m: p.base_range_m,
                    sweep_radius_m: p.sweep_radius_m,
                    half_height_m: p.half_height_m,
                    use_hand_history: p.use_hand_history,
                    direct_contact: p.direct_contact,
                    ignore_headshot_bonus: p.ignore_headshot_bonus,
                    channels,
                }
            })
            .collect();

        let mut dual_clips: Vec<u16> = raw
            .clips
            .iter()
            .filter(|(path, _)| path.contains("/DualSword/") || path.contains("DualSword"))
            .map(|(_, meta)| meta.id)
            .collect();
        dual_clips.sort_unstable();
        dual_clips.dedup();

        let weapons: Vec<(&'static str, u16)> = raw.weapons.into_iter().collect();
        let benchmark_paths: Vec<(&'static str, u16)> = raw.benchmark_paths.into_iter().collect();
        let clips: Vec<(&'static str, RawClipMeta)> = raw.clips.into_iter().collect();

        Store {
            profiles: profiles.into_boxed_slice(),
            weapons: weapons.into_boxed_slice(),
            benchmark_paths: benchmark_paths.into_boxed_slice(),
            clips: clips.into_boxed_slice(),
            dual_sword_clip_ids: dual_clips.into_boxed_slice(),
        }
    })
}

pub fn atlas() -> AtlasView<'static> {
    AtlasView::new(ATLAS_BYTES).expect("valid melee_3d_atlas.bin")
}

pub fn profile(weapon_id: &str, dual_stance: bool) -> Option<&'static MeleeSweepProfile> {
    let s = store();
    if dual_stance && weapon_id.starts_with("dark_split_sword") {
        if let Ok(idx) = s.weapons.binary_search_by_key(&"dark_split_sword__dual", |&(k, _)| k) {
            return s.profiles.get(s.weapons[idx].1 as usize);
        }
    }
    if let Ok(idx) = s.weapons.binary_search_by_key(&weapon_id, |&(k, _)| k) {
        return s.profiles.get(s.weapons[idx].1 as usize);
    }
    None
}

pub fn benchmark_profile(internal_path: &str) -> Option<&'static MeleeSweepProfile> {
    let s = store();
    let idx = s
        .benchmark_paths
        .binary_search_by_key(&internal_path, |&(k, _)| k)
        .ok()?;
    s.profiles.get(s.benchmark_paths[idx].1 as usize)
}

pub fn is_dual_sword_script(script: &[ComboHit]) -> bool {
    let s = store();
    script.iter().any(|h| {
        h.event_timing
            .and_then(|t| t.sweep_3d)
            .is_some_and(|b| s.dual_sword_clip_ids.binary_search(&b.clip_id).is_ok())
    })
}

pub fn clip_meta(animation: &str) -> Option<(u16, Option<u16>)> {
    let s = store();
    let idx = s
        .clips
        .binary_search_by_key(&animation, |&(k, _)| k)
        .ok()?;
    let m = &s.clips[idx].1;
    Some((m.id, m.weapon_clip))
}

pub fn bind_timeline(timeline: &MeleeTimeline, hits: &mut [ComboHit]) {
    for hit in hits {
        let Some(mut timing) = hit.event_timing else {
            continue;
        };
        let Some(action) = timeline
            .inputs
            .get(timing.input)
            .and_then(|inp| inp.actions.get(timing.action))
        else {
            continue;
        };
        if let Some((clip_id, weapon_clip_id)) = clip_meta(&action.animation) {
            if matches!(timing.kind, MeleeEventKind::Sweep | MeleeEventKind::Idle | MeleeEventKind::Slam) {
                timing.sweep_3d = Some(MeleeClipBinding {
                    clip_id,
                    weapon_clip_id,
                    window_ordinal: if matches!(timing.kind, MeleeEventKind::Sweep) {
                        timing.sweep_ordinal
                    } else {
                        u16::MAX
                    },
                    ends_action: timing.ends_action,
                });
                hit.event_timing = Some(timing);
            }
        }
    }
}
