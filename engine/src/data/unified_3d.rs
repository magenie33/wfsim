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
    #[serde(default)]
    pub resist_push_pull: bool,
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

#[derive(Debug, Clone)]
pub struct RadialImpulse3d {
    /// Player radial self-stagger tiers ordered from outer radius edge to inner epicenter
    /// (`1 = Stagger`, `2 = BigStagger`, `3 = Knockdown`).
    pub self_tiers: Box<[u8]>,
    /// Enemy forced radial reaction (`0 = none`, `1 = Stagger`, `2 = BigStagger`, `3 = Knockdown`, `4 = Ragdoll`).
    pub enemy_reaction: u8,
    pub horiz_impulse: f32,
    pub vert_impulse: f32,
}

#[derive(Deserialize)]
struct RawRadialImpulse {
    #[serde(rename = "s", default)]
    self_tiers: Vec<u8>,
    #[serde(rename = "c", default)]
    enemy_reaction: u8,
    #[serde(rename = "h", default)]
    horiz_impulse: f32,
    #[serde(rename = "v", default)]
    vert_impulse: f32,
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
    #[serde(default, borrow, rename = "radial_cc")]
    radial_impulse: BTreeMap<&'a str, RawRadialImpulse>,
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
    radial_impulse: Box<[(&'static str, RadialImpulse3d)]>,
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
        let radial_impulse = raw
            .radial_impulse
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    RadialImpulse3d {
                        self_tiers: v.self_tiers.into_boxed_slice(),
                        enemy_reaction: v.enemy_reaction,
                        horiz_impulse: v.horiz_impulse,
                        vert_impulse: v.vert_impulse,
                    },
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Store {
            weapons,
            glaives,
            ranged_melee,
            wave_ignore_headshot: wave_hs.into_boxed_slice(),
            beast_melee,
            enemies,
            radial_impulse,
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

pub fn radial_impulse_spec(weapon_id: &str) -> Option<&'static RadialImpulse3d> {
    let s = store();
    s.radial_impulse
        .binary_search_by_key(&weapon_id, |&(k, _)| k)
        .ok()
        .map(|i| &s.radial_impulse[i].1)
}

#[wfsim_gas_macro::metered]
fn pivot_rotation(px: f64, py: f64, pz: f64, rx_deg: f64, ry_deg: f64, rz_deg: f64) -> Affine {
    use crate::rules::math::Portable;
    let d2r = core::f64::consts::PI / 180.0;
    let (sx, cx) = (rx_deg * d2r).sin_cos_portable();
    let (sy, cy) = (ry_deg * d2r).sin_cos_portable();
    let (sz, cz) = (rz_deg * d2r).sin_cos_portable();
    let rx = Affine([1., 0., 0., 0., 0., cx, -sx, 0., 0., sx, cx, 0.]);
    let ry = Affine([cy, 0., sy, 0., 0., 1., 0., 0., -sy, 0., cy, 0.]);
    let rz = Affine([cz, -sz, 0., 0., sz, cz, 0., 0., 0., 0., 1., 0.]);
    let rot = ry.compose(rx.compose(rz));
    let t_pos = Affine([1., 0., 0., px, 0., 1., 0., py, 0., 0., 1., pz]);
    let t_neg = Affine([1., 0., 0., -px, 0., 1., 0., -py, 0., 0., 1., -pz]);
    t_pos.compose(rot.compose(t_neg))
}

/// Returns the local `HitProxy` matrices in `Lifted` (`lifted == true`)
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

/// True when `pose_code` selects an active CC reaction pose:
/// `1 = Lifted`, `2 = KnockdownProne`, `3..=5 = static Stagger/BigStagger/StunPanic`,
/// `16..=39 = phase-quantized Stagger (16..=23), BigStagger (24..=31), StunPanic (32..=39)`.
#[inline]
pub const fn is_reaction_pose(pose_code: u8) -> bool {
    matches!(pose_code, 1..=5 | 16..=39)
}

/// Encodes a live stagger/panic reaction pose with its quantized animation phase
/// so 3D head-shake ("head whip / sway / panic thrash") evolves over time while
/// keeping scene-pose cache keys compact (8 discrete phases per cycle).
#[inline]
pub fn reaction_phase_code(base_pose: u8, elapsed_seconds: f64) -> u8 {
    let dt = elapsed_seconds.max(0.0);
    match base_pose {
        3 => {
            let phase = (((dt / 0.10).floor() as usize) % 8) as u8;
            16 + phase
        }
        4 => {
            let phase = (((dt / 0.15).floor() as usize) % 8) as u8;
            24 + phase
        }
        5 => {
            let phase = (((dt / 0.20).floor() as usize) % 8) as u8;
            32 + phase
        }
        other => other,
    }
}

/// Returns `(spine, r_arm, l_arm)` upper-body rotations for reaction pose `pose_code`
/// pivoted around `(0, py, -0.015)` (spine) and `(±0.22, py + 0.50, -0.06)` (shoulders).
#[wfsim_gas_macro::metered]
fn reaction_pose_frames(pose_code: u8, spine_y: f64) -> Option<(Affine, Affine, Affine)> {
    let sh_y = spine_y + 0.50;
    let (sp_angles, ra_angles, la_angles) = match pose_code {
        // Static base keyframes (preserved verbatim for direct snapshot queries):
        3 => ((-16.0, 9.0, 0.0), (26.0, -18.0, -12.0), (14.0, 10.0, 8.0)),
        4 => ((-32.0, -14.0, 5.0), (42.0, -12.0, -18.0), (38.0, 15.0, 18.0)),
        5 => ((18.0, 6.0, 0.0), (38.0, -52.0, 128.0), (34.0, 22.0, -96.0)),
        // Phase-quantized Stagger (0.8 s, 8 x 0.10 s): recoil back/sideways, counter-sway, recover.
        16..=23 => {
            const SP: [(f64, f64, f64); 8] = [
                (-10.0, 5.0, 6.0),
                (-17.0, 9.0, 10.5),
                (-20.0, 10.0, 12.0),
                (-16.0, 5.0, 6.0),
                (-10.0, -4.0, -5.0),
                (-6.0, -6.5, -7.5),
                (-3.0, -3.0, -3.0),
                (-0.5, 0.0, 0.0),
            ];
            let p = (pose_code - 16) as usize;
            let s = SP[p];
            let scale = (1.0 - p as f64 / 8.0).max(0.15);
            (
                s,
                (26.0 * scale, -18.0 * scale, -12.0 * scale),
                (14.0 * scale, 10.0 * scale, 8.0 * scale),
            )
        }
        // Phase-quantized BigStagger (1.2 s, 8 x 0.15 s): deep recoil back -> head whip -> counter-sway -> recover.
        24..=31 => {
            const SP: [(f64, f64, f64); 8] = [
                (-16.0, -6.0, 7.0),
                (-26.0, -11.0, 13.0),
                (-31.0, -14.0, 16.0),
                (-25.0, -7.0, 8.0),
                (-16.0, 5.0, -6.0),
                (-10.0, 9.0, -11.0),
                (-5.0, 4.0, -4.5),
                (-1.0, 0.0, 0.0),
            ];
            let p = (pose_code - 24) as usize;
            let s = SP[p];
            let scale = (1.0 - p as f64 / 8.0).max(0.15);
            (
                s,
                (42.0 * scale, -12.0 * scale, -18.0 * scale),
                (38.0 * scale, 15.0 * scale, 18.0 * scale),
            )
        }
        // Phase-quantized StunPanic (Heat panic / Electricity convulsion, 1.6 s sinusoidal sway):
        // hunched torso + continuous left-right head thrash + raised flailing forearms.
        32..=39 => {
            const SP: [(f64, f64, f64); 8] = [
                (18.0, 0.0, 0.0),
                (21.0, 9.0, 9.5),
                (24.0, 13.5, 14.5),
                (21.0, 9.0, 9.5),
                (18.0, 0.0, 0.0),
                (21.0, -9.0, -9.5),
                (24.0, -13.5, -14.5),
                (21.0, -9.0, -9.5),
            ];
            let p = (pose_code - 32) as usize;
            let s = SP[p];
            let flail = [0.0, 0.7, 1.0, 0.7, 0.0, -0.7, -1.0, -0.7][p];
            (
                s,
                (38.0 + 7.0 * flail, -52.0 + 10.0 * flail, 128.0 - 12.0 * flail),
                (34.0 - 7.0 * flail, 22.0 - 10.0 * flail, -96.0 + 12.0 * flail),
            )
        }
        _ => return None,
    };
    let s = pivot_rotation(0.0, spine_y, -0.015, sp_angles.0, sp_angles.1, sp_angles.2);
    let ra = s.compose(pivot_rotation(0.22, sh_y, -0.06, ra_angles.0, ra_angles.1, ra_angles.2));
    let la = s.compose(pivot_rotation(-0.22, sh_y, -0.06, la_angles.0, la_angles.1, la_angles.2));
    Some((s, ra, la))
}

/// Returns the local `HitProxy` matrices for any active reaction pose:
/// `1 = Lifted`, `2 = KnockdownProne`, `3 = Stagger`, `4 = BigStagger`,
/// `5 = StunPanic`, and `16..=39 = phase-quantized Stagger/BigStagger/StunPanic`.
#[wfsim_gas_macro::metered]
pub fn enemy_reaction_pose_proxies(
    pose_idx: Option<u8>,
    pose_code: u8,
    standing: &[crate::rules::geometry::Proxy],
) -> Option<Vec<Affine>> {
    match pose_code {
        1 => enemy_pose_proxies(pose_idx?, true),
        2 => enemy_pose_proxies(pose_idx?, false),
        3..=5 | 16..=39 => {
            let atlas_rig = pose_idx
                .is_some_and(|pidx| offsets().is_some_and(|o| (pidx as usize) < o.pose_enemy_count))
                && standing.len() >= 10;
            let spine_y = if atlas_rig {
                1.02
            } else {
                let head_y = standing
                    .iter()
                    .find(|p| p.part == 1)
                    .map(|p| p.world.0[7])?;
                (head_y * 0.62).clamp(0.4, 2.0)
            };
            let (spine, r_arm, l_arm) = reaction_pose_frames(pose_code, spine_y)?;
            let n = standing.len();
            let mut out = Vec::with_capacity(n);
            for (idx, p) in standing.iter().enumerate() {
                let m = p.world;
                let posed = if atlas_rig {
                    if idx == 0 || idx == 1 || (n == 11 && idx == 10) || (n == 13 && idx == 12) {
                        spine.compose(m)
                    } else if idx == 2 || idx == 3 || (n == 13 && idx == 10) {
                        r_arm.compose(m)
                    } else if idx == 4 || idx == 5 || (n == 13 && idx == 11) {
                        l_arm.compose(m)
                    } else {
                        m
                    }
                } else {
                    match p.part {
                        1 => spine.compose(m),
                        2 => l_arm.compose(m),
                        3 => r_arm.compose(m),
                        0 if m.0[7] >= spine_y * 0.75 => spine.compose(m),
                        _ => m,
                    }
                };
                out.push(posed);
            }
            Some(out)
        }
        _ => None,
    }
}

pub fn pickup_rules() -> Pickup3d {
    store().pickup
}
