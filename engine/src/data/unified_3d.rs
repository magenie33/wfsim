// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unified three-dimensional weapon aim, grip `Aim-IK`, thrown/ranged melee,
//! companion beast strike, and dynamic enemy reaction tables.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::rules::geometry::Affine;
pub use crate::rules::geometry::{BeastMelee3d, GlaiveProj3d, RangedMelee3d};

static ATLAS: &[u8] = include_bytes!("unified_3d_atlas.bin");

pub const GRIP_BONE_INDICES: [usize; 10] = [0, 1, 10, 17, 35, 39, 40, 41, 42, 48];

#[derive(Debug, Clone, Copy)]
pub struct AimIkSample {
    pub head_pos: [f64; 3],
    pub r_weapon_pos: [f64; 3],
    pub r_weapon_fwd: [f64; 3],
    pub l_weapon_pos: [f64; 3],
    pub l_weapon_fwd: [f64; 3],
}

#[derive(Debug, Clone, Copy)]
pub struct PetFrameSample {
    pub duration_seconds: f32,
    pub root: [f64; 3],
    pub r_hand: [f64; 3],
    pub l_hand: [f64; 3],
    pub jaw: [f64; 3],
}

#[derive(Debug, Clone)]
pub struct WeaponAim3d {
    pub grip: u8,
    pub hand_aim: u8,
    pub hand_offset: [f32; 3],
    pub regimes: Box<[(&'static str, u8)]>,
}

impl WeaponAim3d {
    pub fn regime_for(&self, form_id: &str) -> u8 {
        self.regimes
            .binary_search_by_key(&form_id, |&(k, _)| k)
            .ok()
            .map(|i| self.regimes[i].1)
            .or_else(|| {
                self.regimes
                    .binary_search_by_key(&"base", |&(k, _)| k)
                    .ok()
                    .map(|i| self.regimes[i].1)
            })
            .unwrap_or(1)
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct GlaiveEntry3d {
    #[serde(rename = "windup_s")]
    pub windup_seconds: f32,
    pub uncharged: Option<GlaiveProj3d>,
    pub charged: Option<GlaiveProj3d>,
    pub heavy_recall: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct EnemyDynamic3d {
    pub lift_og0: bool,
    pub kd_og0: bool,
    pub freeze_og0: bool,
    pub cold_cap_og0: u32,
    pub viral_cap_og0: u32,
    pub elem_cap_og0: u32,
    pub ips_cap_og0: u32,
    pub pose_idx: Option<u8>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Pickup3d {
    pub innate_m: f64,
    pub vacuum_r5_m: f64,
    pub fetch_r5_m: f64,
    pub hip_bone: usize,
}

impl Default for Pickup3d {
    fn default() -> Self {
        Self {
            innate_m: 3.0,
            vacuum_r5_m: 13.5,
            fetch_r5_m: 13.5,
            hip_bone: 1,
        }
    }
}

#[derive(Deserialize)]
struct RawWeaponAim<'a> {
    #[serde(rename = "g")]
    grip: u8,
    #[serde(rename = "h")]
    hand_aim: u8,
    #[serde(rename = "o")]
    hand_offset: [f32; 3],
    #[serde(rename = "r", default, borrow)]
    regimes: BTreeMap<&'a str, u8>,
}

#[derive(Deserialize)]
struct RawRangedMelee<'a> {
    #[serde(borrow)]
    #[allow(dead_code)]
    cat: &'a str,
    muzzle: [f32; 3],
    wave_r: f32,
    wave_w: f32,
    ignore_hs: bool,
}

#[derive(Deserialize)]
struct RawBeastMelee<'a> {
    #[serde(borrow)]
    kind: &'a str,
    fwd_m: f32,
    rad_m: f32,
    clips: Vec<u16>,
}

#[derive(Default, Deserialize)]
struct RawDoc<'a> {
    #[serde(default, borrow)]
    weapons: BTreeMap<&'a str, RawWeaponAim<'a>>,
    #[serde(default, borrow)]
    glaives: BTreeMap<&'a str, GlaiveEntry3d>,
    #[serde(default, borrow)]
    ranged_melee: BTreeMap<&'a str, RawRangedMelee<'a>>,
    #[serde(default, borrow)]
    wave_ignore_headshot: Vec<&'a str>,
    #[serde(default, borrow)]
    beast_melee: BTreeMap<&'a str, RawBeastMelee<'a>>,
    #[serde(default, borrow)]
    enemies: BTreeMap<&'a str, EnemyDynamic3d>,
    #[serde(default)]
    pickup: Pickup3d,
}

struct Store {
    weapons: Box<[(&'static str, WeaponAim3d)]>,
    glaives: Box<[(&'static str, GlaiveEntry3d)]>,
    ranged_melee: Box<[(&'static str, RangedMelee3d)]>,
    wave_ignore_headshot: Box<[&'static str]>,
    beast_melee: Box<[(&'static str, BeastMelee3d)]>,
    enemies: Box<[(&'static str, EnemyDynamic3d)]>,
    pickup: Pickup3d,
}

fn store() -> &'static Store {
    static STORE: OnceLock<Store> = OnceLock::new();
    STORE.get_or_init(|| {
        let raw: RawDoc<'static> = super::file("geometry/unified-3d-runtime.yaml")
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let weapons = raw
            .weapons
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    WeaponAim3d {
                        grip: v.grip,
                        hand_aim: v.hand_aim,
                        hand_offset: v.hand_offset,
                        regimes: v.regimes.into_iter().collect::<Vec<_>>().into_boxed_slice(),
                    },
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let glaives = raw.glaives.into_iter().collect::<Vec<_>>().into_boxed_slice();
        let ranged_melee = raw
            .ranged_melee
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    RangedMelee3d {
                        muzzle: v.muzzle,
                        wave_r: v.wave_r,
                        wave_w: v.wave_w,
                        ignore_hs: v.ignore_hs,
                    },
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let mut wave_hs = raw.wave_ignore_headshot;
        wave_hs.sort_unstable();
        wave_hs.dedup();
        let beast_melee = raw
            .beast_melee
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    BeastMelee3d {
                        is_kavat: v.kind == "kavat",
                        fwd_m: v.fwd_m,
                        rad_m: v.rad_m,
                        clips: v.clips.into_boxed_slice(),
                    },
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let enemies = raw.enemies.into_iter().collect::<Vec<_>>().into_boxed_slice();
        Store {
            weapons,
            glaives,
            ranged_melee,
            wave_ignore_headshot: wave_hs.into_boxed_slice(),
            beast_melee,
            enemies,
            pickup: raw.pickup,
        }
    })
}

#[inline]
fn read_u32(off: usize) -> u32 {
    u32::from_le_bytes([ATLAS[off], ATLAS[off + 1], ATLAS[off + 2], ATLAS[off + 3]])
}

#[inline]
fn read_u16(off: usize) -> u16 {
    u16::from_le_bytes([ATLAS[off], ATLAS[off + 1]])
}

#[inline]
fn read_f32(off: usize) -> f32 {
    f32::from_bits(read_u32(off))
}

struct AtlasOffsets {
    grip_count: usize,
    pet_clip_count: usize,
    #[allow(dead_code)]
    pet_frame_count: usize,
    pose_enemy_count: usize,
    grip_base: usize,
    pet_hdr_base: usize,
    pet_frame_base: usize,
    pose_hdr_base: usize,
    pose_mat_base: usize,
}

fn offsets() -> Option<AtlasOffsets> {
    if ATLAS.len() < 24 || &ATLAS[0..8] != b"WFU3D\x01\x00\x00" {
        return None;
    }
    let grip_count = read_u32(8) as usize;
    let pet_clip_count = read_u32(12) as usize;
    let pet_frame_count = read_u32(16) as usize;
    let pose_enemy_count = read_u32(20) as usize;
    let grip_base = 24;
    let pet_hdr_base = grip_base + grip_count * 624 * 4;
    let pet_frame_base = pet_hdr_base + pet_clip_count * 12;
    let pose_hdr_base = pet_frame_base + pet_frame_count * 13 * 4;
    let pose_mat_base = pose_hdr_base + pose_enemy_count * 8;
    (pose_mat_base <= ATLAS.len()).then_some(AtlasOffsets {
        grip_count,
        pet_clip_count,
        pet_frame_count,
        pose_enemy_count,
        grip_base,
        pet_hdr_base,
        pet_frame_base,
        pose_hdr_base,
        pose_mat_base,
    })
}

/// Upper-body grip pose matrices `(bone_index, Affine)` for `stance`
/// (`0 = standing_hip`, `1 = standing_ads`, `2 = crouched_hip`, `3 = crouched_ads`).
pub fn grip_pose_bones(grip_idx: u8, stance: u8) -> Option<[(usize, Affine); 10]> {
    let off = offsets()?;
    let g = (grip_idx as usize).min(off.grip_count.saturating_sub(1));
    let s = (stance as usize).min(3);
    let base = off.grip_base + (g * 624 + s * 120) * 4;
    Some(std::array::from_fn(|slot| {
        let m_off = base + slot * 48;
        let mat = Affine(std::array::from_fn(|k| f64::from(read_f32(m_off + k * 4))));
        (GRIP_BONE_INDICES[slot], mat)
    }))
}

/// Interpolate the 9-knot `AimPoses` pitch curve (`pitch_deg = -degrees(atan2(dy, dr))`).
pub fn aim_ik_pitch(grip_idx: u8, pitch_deg: f64) -> Option<AimIkSample> {
    let off = offsets()?;
    let g = (grip_idx as usize).min(off.grip_count.saturating_sub(1));
    let curve_base = off.grip_base + (g * 624 + 480) * 4;
    let knot = |idx: usize| -> [f64; 16] {
        let k_off = curve_base + idx * 64;
        std::array::from_fn(|j| f64::from(read_f32(k_off + j * 4)))
    };
    let k0 = knot(0);
    let k8 = knot(8);
    let p = pitch_deg.clamp(k0[0].min(k8[0]), k0[0].max(k8[0]));
    let mut lo = k0;
    let mut hi = k8;
    for i in 0..8 {
        let a = knot(i);
        let b = knot(i + 1);
        let min_p = a[0].min(b[0]);
        let max_p = a[0].max(b[0]);
        if p >= min_p && p <= max_p {
            lo = a;
            hi = b;
            break;
        }
    }
    let span = hi[0] - lo[0];
    let t = if span.abs() > 1e-6 { ((p - lo[0]) / span).clamp(0.0, 1.0) } else { 0.0 };
    let lerp3 = |start: usize| -> [f64; 3] {
        std::array::from_fn(|c| lo[start + c] + (hi[start + c] - lo[start + c]) * t)
    };
    Some(AimIkSample {
        head_pos: lerp3(1),
        r_weapon_pos: lerp3(4),
        r_weapon_fwd: lerp3(7),
        l_weapon_pos: lerp3(10),
        l_weapon_fwd: lerp3(13),
    })
}

pub fn weapon_aim(weapon_id: &str) -> Option<&'static WeaponAim3d> {
    let s = store();
    s.weapons
        .binary_search_by_key(&weapon_id, |&(k, _)| k)
        .ok()
        .map(|i| &s.weapons[i].1)
}

pub fn glaive_spec(weapon_id: &str, prefer_charged: bool) -> Option<(f32, bool, GlaiveProj3d)> {
    let s = store();
    let lookup = |key: &str| {
        s.glaives
            .binary_search_by_key(&key, |&(k, _)| k)
            .ok()
            .map(|i| &s.glaives[i].1)
    };
    if let Some(base) = weapon_id.strip_suffix("_charged_throw") {
        let e = lookup(base)?;
        return Some((e.windup_seconds, e.heavy_recall, e.charged.or(e.uncharged)?));
    }
    if let Some(base) = weapon_id.strip_suffix("_throw") {
        let e = lookup(base)?;
        let p = if prefer_charged { e.charged.or(e.uncharged)? } else { e.uncharged.or(e.charged)? };
        return Some((e.windup_seconds, e.heavy_recall, p));
    }
    let e = lookup(weapon_id)?;
    let p = if prefer_charged { e.charged.or(e.uncharged)? } else { e.uncharged.or(e.charged)? };
    Some((e.windup_seconds, e.heavy_recall, p))
}

pub fn ranged_melee_spec(weapon_id: &str) -> Option<RangedMelee3d> {
    let s = store();
    let lookup = |key: &str| {
        s.ranged_melee
            .binary_search_by_key(&key, |&(k, _)| k)
            .ok()
            .map(|i| s.ranged_melee[i].1)
    };
    if let Some(rm) = lookup(weapon_id) {
        return Some(rm);
    }
    for suffix in ["_heavy", "_shot", "_wave", "_slide", "_neutral", "_forward", "_block"] {
        if let Some(base) = weapon_id.strip_suffix(suffix) {
            if let Some(rm) = lookup(base) {
                return Some(rm);
            }
        }
    }
    None
}

pub fn wave_ignores_headshot(weapon_id: &str) -> bool {
    store()
        .wave_ignore_headshot
        .binary_search(&weapon_id)
        .is_ok()
}

pub fn beast_melee_spec(weapon_id: &str) -> Option<&'static BeastMelee3d> {
    let s = store();
    s.beast_melee
        .binary_search_by_key(&weapon_id, |&(k, _)| k)
        .ok()
        .map(|i| &s.beast_melee[i].1)
}

/// Decoded clip samples and their recorded times in seconds.
pub fn pet_clip_frames(clip_idx: u16) -> impl Iterator<Item = (f64, PetFrameSample)> {
    let off = offsets().filter(|o| usize::from(clip_idx) < o.pet_clip_count);
    let (start, count, duration, base) = off.map_or((0, 0, 0.0, 0), |o| {
        let header = o.pet_hdr_base + usize::from(clip_idx) * 12;
        (read_u32(header) as usize, usize::from(read_u16(header + 4)), read_f32(header + 8), o.pet_frame_base)
    });
    (0..count).map(move |frame| {
        let at = base + (start + frame) * 13 * 4;
        let vector = |slot: usize| std::array::from_fn(|i| f64::from(read_f32(at + (slot + i) * 4)));
        (f64::from(read_f32(at)), PetFrameSample {
            duration_seconds: duration, root: vector(1), r_hand: vector(4), l_hand: vector(7), jaw: vector(10),
        })
    })
}

pub fn sample_pet_clip(clip_idx: u16, norm_t: f32) -> Option<PetFrameSample> {
    let off = offsets()?;
    let idx = clip_idx as usize;
    if idx >= off.pet_clip_count {
        return None;
    }
    let h_off = off.pet_hdr_base + idx * 12;
    let start_frame = read_u32(h_off) as usize;
    let frame_count = read_u16(h_off + 4) as usize;
    let duration_seconds = read_f32(h_off + 8);
    if frame_count == 0 {
        return None;
    }
    let u = norm_t.clamp(0.0, 1.0) * (frame_count.saturating_sub(1) as f32);
    let i0 = (u as usize).min(frame_count - 1);
    let i1 = (i0 + 1).min(frame_count - 1);
    let frac = f64::from(u - i0 as f32);
    let f_at = |fi: usize, slot: usize| -> f64 {
        f64::from(read_f32(off.pet_frame_base + ((start_frame + fi) * 13 + slot) * 4))
    };
    let v3 = |base_slot: usize| -> [f64; 3] {
        std::array::from_fn(|c| {
            let a = f_at(i0, base_slot + c);
            let b = f_at(i1, base_slot + c);
            a + (b - a) * frac
        })
    };
    Some(PetFrameSample {
        duration_seconds,
        root: v3(1),
        r_hand: v3(4),
        l_hand: v3(7),
        jaw: v3(10),
    })
}

pub fn enemy_rules(enemy_id: &str) -> Option<&'static EnemyDynamic3d> {
    let s = store();
    s.enemies
        .binary_search_by_key(&enemy_id, |&(k, _)| k)
        .ok()
        .map(|i| &s.enemies[i].1)
}

/// Returns the `HitProxy` local matrices in either `Lifted` (`lifted == true`)
/// or `KnockdownProne` (`lifted == false`) pose for CC-eligible avatars.
pub fn enemy_pose_proxies(pose_idx: u8, lifted: bool) -> Option<Vec<Affine>> {
    let off = offsets()?;
    let idx = pose_idx as usize;
    if idx >= off.pose_enemy_count {
        return None;
    }
    let h_off = off.pose_hdr_base + idx * 8;
    let start_mat = read_u32(h_off) as usize;
    let proxy_count = read_u32(h_off + 4) as usize;
    let variant_offset = if lifted { 0 } else { proxy_count };
    let mut out = Vec::with_capacity(proxy_count);
    for p in 0..proxy_count {
        let m_off = off.pose_mat_base + (start_mat + variant_offset + p) * 48;
        if m_off + 48 > ATLAS.len() {
            return None;
        }
        out.push(Affine(std::array::from_fn(|k| f64::from(read_f32(m_off + k * 4)))));
    }
    Some(out)
}

pub fn pickup_rules() -> Pickup3d {
    store().pickup
}
