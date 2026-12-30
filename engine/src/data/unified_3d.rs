// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unified three-dimensional weapon aim, grip `Aim-IK`, thrown/ranged melee,
//! companion beast strike, and dynamic enemy reaction tables.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::rules::geometry::Affine;
pub use crate::rules::geometry::{BeastMelee3d, GlaiveProj3d, RangedMelee3d};

static ATLAS: &[u8] = include_bytes!("unified_3d_atlas.bin");
static HITREACT_ATLAS: &[u8] = include_bytes!("hitreact_3d_atlas.bin");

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

fn default_cold_slow_base() -> f32 {
    0.50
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
    /// `InjuryHandlerEx::TimeBetweenInjuries` uniform wall-clock lockout `[min_s, max_s]`.
    #[serde(default)]
    pub stagger_cd_s: [f32; 2],
    /// `GrineerStaggerEvaluator` 20% max-HP bucket boundary stagger gate.
    #[serde(default)]
    pub hp_bucket_stagger: bool,
    /// `VipImpactDamageProc` alternating `{Stagger, BigStagger, Stagger, BigStagger}` escalation.
    #[serde(default)]
    pub impact_vip_escalation: bool,
    /// Cold stack-1 animation slow fraction (`0.50` normal/Acolyte, `0.20` Legacyte).
    #[serde(default = "default_cold_slow_base")]
    pub cold_slow_base: f32,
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
/// - `1 = Lifted`, `2 = KnockdownProne`, `3..=5 = static Stagger/BigStagger/StunPanic`,
/// - `6 = Sleep` (static kneeling/slumped), `7 = Blind/Stunned` (static shielding eyes),
/// - `16..=31` = frontal 8-phase `Stagger` (`16..=23`) / `BigStagger` (`24..=31`),
/// - `32..=39` = 8-phase `HeatPanic`, `40..=47` = 8-phase `ElecStun`,
/// - `48..=55` = 8-phase `KnockdownFall`, `56..=63` = 8-phase `KnockdownGetUp`,
/// - `64..=71` = 8-phase `LiftedBounce`, `72..=79` = 8-phase `RagdollAirborne`,
/// - `80..=127` = directional 8-phase `Stagger`/`BigStagger` (right `80..=95`, rear `96..=111`, left `112..=127`).
#[inline]
pub const fn is_reaction_pose(pose_code: u8) -> bool {
    matches!(pose_code, 1..=7 | 16..=127)
}

#[inline]
fn hr_u16(off: usize) -> u16 {
    u16::from_le_bytes([HITREACT_ATLAS[off], HITREACT_ATLAS[off + 1]])
}

#[inline]
fn hr_u32(off: usize) -> u32 {
    u32::from_le_bytes([
        HITREACT_ATLAS[off],
        HITREACT_ATLAS[off + 1],
        HITREACT_ATLAS[off + 2],
        HITREACT_ATLAS[off + 3],
    ])
}

#[inline]
fn hr_f32(off: usize) -> f32 {
    f32::from_bits(hr_u32(off))
}

#[wfsim_gas_macro::metered]
fn hitreact_slot_entry(pose_idx: u8, slot: u8) -> Option<(usize, usize, f64, usize)> {
    if HITREACT_ATLAS.len() < 16 || &HITREACT_ATLAS[0..8] != b"WFHR3D\x01\x00" {
        return None;
    }
    let rig_count = hr_u16(8) as usize;
    let slot_count = hr_u16(10) as usize;
    let frames_per_clip = hr_u16(12) as usize;
    let r = pose_idx as usize;
    let s = slot as usize;
    if r >= rig_count || s >= slot_count || frames_per_clip == 0 {
        return None;
    }
    let rh = 16 + r * 8;
    if rh + 8 > HITREACT_ATLAS.len() {
        return None;
    }
    let proxy_count = hr_u16(rh) as usize;
    let clip_tbl_off = hr_u32(rh + 4) as usize;
    let se = clip_tbl_off + s * 8;
    if se + 8 > HITREACT_ATLAS.len() {
        return None;
    }
    let dur = f64::from(hr_f32(se));
    let data_off = hr_u32(se + 4) as usize;
    if data_off == 0 || proxy_count == 0 {
        return None;
    }
    Some((proxy_count, frames_per_clip, dur, data_off))
}

/// Client `format132` HitReact clip effective duration in seconds for `(pose_idx, slot)`.
#[inline]
pub fn hitreact_clip_duration(pose_idx: Option<u8>, slot: u8) -> Option<f64> {
    let (_, _, dur, _) = hitreact_slot_entry(pose_idx?, slot)?;
    (dur > 0.0).then_some(dur)
}

/// Client `format132` unscaled per-bone `HitProxy` transforms for `(pose_idx, slot, frame_idx)`.
#[wfsim_gas_macro::metered]
pub fn hitreact_pose_proxies(pose_idx: u8, slot: u8, frame_idx: u8) -> Option<Vec<Affine>> {
    let (proxy_count, frames_per_clip, _, data_off) = hitreact_slot_entry(pose_idx, slot)?;
    let fi = (frame_idx as usize).min(frames_per_clip - 1);
    let frame_bytes = proxy_count * 28;
    let base = data_off + fi * frame_bytes;
    if base + frame_bytes > HITREACT_ATLAS.len() {
        return None;
    }
    let mut out = Vec::with_capacity(proxy_count);
    for p in 0..proxy_count {
        let o = base + p * 28;
        let qx = f64::from(hr_f32(o));
        let qy = f64::from(hr_f32(o + 4));
        let qz = f64::from(hr_f32(o + 8));
        let qw = f64::from(hr_f32(o + 12));
        let tx = f64::from(hr_f32(o + 16));
        let ty = f64::from(hr_f32(o + 20));
        let tz = f64::from(hr_f32(o + 24));
        let (xx, yy, zz) = (qx * qx, qy * qy, qz * qz);
        let (xy, xz, yz) = (qx * qy, qx * qz, qy * qz);
        let (wx, wy, wz) = (qw * qx, qw * qy, qw * qz);
        out.push(Affine([
            1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy), tx,
            2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx), ty,
            2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy), tz,
        ]));
    }
    Some(out)
}

/// Maps `pose_code` to `(hitreact_slot, frame_idx)` in `hitreact_3d_atlas.bin`.
#[inline]
const fn pose_code_to_hitreact_slot(pose_code: u8) -> Option<(u8, u8)> {
    match pose_code {
        1 => Some((13, 0)),
        2 => Some((11, 0)),
        3 => Some((0, 2)),
        4 => Some((4, 2)),
        5 => Some((8, 2)),
        6 => Some((14, 4)),
        7 => Some((15, 3)),
        16..=23 => Some((0, pose_code - 16)),
        80..=87 => Some((1, pose_code - 80)),
        96..=103 => Some((2, pose_code - 96)),
        112..=119 => Some((3, pose_code - 112)),
        24..=31 => Some((4, pose_code - 24)),
        88..=95 => Some((5, pose_code - 88)),
        104..=111 => Some((6, pose_code - 104)),
        120..=127 => Some((7, pose_code - 120)),
        32..=39 => Some((8, pose_code - 32)),
        40..=47 => Some((9, pose_code - 40)),
        48..=55 => Some((10, pose_code - 48)),
        56..=63 => Some((12, pose_code - 56)),
        64..=71 => Some((13, pose_code - 64)),
        _ => None,
    }
}

/// Knockdown phase durations `(fall_s, prone_hold_s, stand_up_s)` from client `KnockdownHandlerEx`.
#[inline]
pub fn knockdown_phase_durations(pose_idx: Option<u8>) -> (f64, f64, f64) {
    let fall = hitreact_clip_duration(pose_idx, 10).unwrap_or(match pose_idx {
        Some(0 | 1) => 1.50,
        Some(2) => 1.066_667,
        _ => 1.25,
    });
    let getup = hitreact_clip_duration(pose_idx, 12).unwrap_or(match pose_idx {
        Some(0 | 1) => 2.666_667,
        Some(2) => 2.466_667,
        _ => 2.50,
    });
    (fall, 2.00, getup)
}

/// Client effective clip duration in seconds for a reaction family (`3 = Stagger`,
/// `4 = BigStagger`, `5 = HeatPanic`, `8 = ElecStun`, `1 = Lifted`, `6 = Sleep`, `7 = Blind`).
#[inline]
pub fn reaction_clip_duration(pose_idx: Option<u8>, base_pose: u8, dir_quadrant: u8) -> f64 {
    let q = dir_quadrant & 3;
    let (slot, fallback) = match base_pose {
        3 => (q, 1.066_667),
        4 => (4 + q, 2.633_333),
        5 => (8, 2.0),
        8 => (9, 2.5),
        1 => (13, 4.0),
        6 => (14, 2.0),
        7 => (15, 3.3),
        _ => return 1.0,
    };
    hitreact_clip_duration(pose_idx, slot).unwrap_or(fallback)
}

/// Encodes a live stagger/panic reaction pose with its quantized animation phase
/// using the rig's client `format132` clip duration.
#[inline]
pub fn reaction_phase_code_for(
    pose_idx: Option<u8>,
    base_pose: u8,
    elapsed_seconds: f64,
    dir_quadrant: u8,
) -> u8 {
    let dt = elapsed_seconds.max(0.0);
    let q = dir_quadrant & 3;
    let dur = reaction_clip_duration(pose_idx, base_pose, q).max(1e-6);
    match base_pose {
        3 => {
            let phase = ((dt / dur) * 8.0).floor().clamp(0.0, 7.0) as u8;
            match q {
                0 => 16 + phase,
                1 => 80 + phase,
                2 => 96 + phase,
                _ => 112 + phase,
            }
        }
        4 => {
            let phase = ((dt / dur) * 8.0).floor().clamp(0.0, 7.0) as u8;
            match q {
                0 => 24 + phase,
                1 => 88 + phase,
                2 => 104 + phase,
                _ => 120 + phase,
            }
        }
        5 => {
            let phase = (((dt / dur) * 8.0).floor() as usize % 8) as u8;
            32 + phase
        }
        8 => {
            let phase = (((dt / dur) * 8.0).floor() as usize % 8) as u8;
            40 + phase
        }
        other => other,
    }
}

/// Encodes a live stagger/panic reaction pose with default humanoid clip durations.
#[inline]
pub fn reaction_phase_code_dir(base_pose: u8, elapsed_seconds: f64, dir_quadrant: u8) -> u8 {
    reaction_phase_code_for(None, base_pose, elapsed_seconds, dir_quadrant)
}

/// Frontal shortcut for [`reaction_phase_code_dir`].
#[inline]
pub fn reaction_phase_code(base_pose: u8, elapsed_seconds: f64) -> u8 {
    reaction_phase_code_dir(base_pose, elapsed_seconds, 0)
}

/// Encodes the 3-phase `KnockdownHandlerEx` animation (`Fall -> Prone -> GetUp`)
/// given elapsed animation-clock seconds and `(fall_s, prone_s, getup_s)`.
#[inline]
pub fn knockdown_phase_code(elapsed_anim: f64, phases: (f64, f64, f64)) -> u8 {
    let (fall, prone, getup) = phases;
    let dt = elapsed_anim.max(0.0);
    if dt < fall {
        let p = ((dt / fall.max(1e-6)) * 8.0).floor().clamp(0.0, 7.0) as u8;
        48 + p
    } else if dt < fall + prone {
        2
    } else {
        let g = dt - (fall + prone);
        let p = ((g / getup.max(1e-6)) * 8.0).floor().clamp(0.0, 7.0) as u8;
        56 + p
    }
}

/// Encodes the 8-phase `LotusLiftHitProc` damped vertical bounce (`64..=71`, 1.20 s cycle).
#[inline]
pub fn lifted_bounce_phase_code(elapsed_anim: f64) -> u8 {
    let p = (((elapsed_anim.max(0.0) / 0.15).floor() as usize) % 8) as u8;
    64 + p
}

/// Encodes the 8-phase airborne ragdoll tumble (`72..=79`, 0.08 s/phase).
#[inline]
pub fn ragdoll_phase_code(elapsed_anim: f64) -> u8 {
    let p = (((elapsed_anim.max(0.0) / 0.08).floor() as usize) % 8) as u8;
    72 + p
}

#[wfsim_gas_macro::metered]
fn mat3_to_quat(r: [f64; 9]) -> [f64; 4] {
    let tr = r[0] + r[4] + r[8];
    let (w, x, y, z) = if tr > 0.0 {
        let s = libm::sqrt((tr + 1.0).max(1e-18)) * 2.0;
        (0.25 * s, (r[7] - r[5]) / s, (r[2] - r[6]) / s, (r[3] - r[1]) / s)
    } else if r[0] > r[4] && r[0] > r[8] {
        let s = libm::sqrt((1.0 + r[0] - r[4] - r[8]).max(1e-18)) * 2.0;
        ((r[7] - r[5]) / s, 0.25 * s, (r[1] + r[3]) / s, (r[2] + r[6]) / s)
    } else if r[4] > r[8] {
        let s = libm::sqrt((1.0 + r[4] - r[0] - r[8]).max(1e-18)) * 2.0;
        ((r[2] - r[6]) / s, (r[1] + r[3]) / s, 0.25 * s, (r[5] + r[7]) / s)
    } else {
        let s = libm::sqrt((1.0 + r[8] - r[0] - r[4]).max(1e-18)) * 2.0;
        ((r[3] - r[1]) / s, (r[2] + r[6]) / s, (r[5] + r[7]) / s, 0.25 * s)
    };
    let inv = 1.0 / libm::sqrt((w * w + x * x + y * y + z * z).max(1e-18));
    [w * inv, x * inv, y * inv, z * inv]
}

#[wfsim_gas_macro::metered]
fn lerp_rigid_affine(a: Affine, b: Affine, alpha: f64) -> Affine {
    let t = alpha.clamp(0.0, 1.0);
    let decompose = |m: Affine| -> (f64, bool, [f64; 4], [f64; 3]) {
        let c0 = [m.0[0], m.0[4], m.0[8]];
        let c1 = [m.0[1], m.0[5], m.0[9]];
        let c2 = [m.0[2], m.0[6], m.0[10]];
        let scale = libm::sqrt((c0[0] * c0[0] + c0[1] * c0[1] + c0[2] * c0[2]).max(1e-18));
        let inv = 1.0 / scale;
        let det = (c0[0] * (c1[1] * c2[2] - c1[2] * c2[1])
            - c0[1] * (c1[0] * c2[2] - c1[2] * c2[0])
            + c0[2] * (c1[0] * c2[1] - c1[1] * c2[0]))
            * inv
            * inv
            * inv;
        let mirrored = det < 0.0;
        let s0 = if mirrored { -inv } else { inv };
        let r = [
            c0[0] * s0, c1[0] * inv, c2[0] * inv,
            c0[1] * s0, c1[1] * inv, c2[1] * inv,
            c0[2] * s0, c1[2] * inv, c2[2] * inv,
        ];
        (scale, mirrored, mat3_to_quat(r), [m.0[3], m.0[7], m.0[11]])
    };
    let (sa, ma, qa, ta) = decompose(a);
    let (sb, _mb, mut qb, tb) = decompose(b);
    let dot = qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3];
    if dot < 0.0 {
        for v in &mut qb {
            *v = -*v;
        }
    }
    let mut q = [
        qa[0] + (qb[0] - qa[0]) * t,
        qa[1] + (qb[1] - qa[1]) * t,
        qa[2] + (qb[2] - qa[2]) * t,
        qa[3] + (qb[3] - qa[3]) * t,
    ];
    let inv_q = 1.0 / libm::sqrt((q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).max(1e-18));
    for v in &mut q {
        *v *= inv_q;
    }
    let [w, x, y, z] = q;
    let s = sa + (sb - sa) * t;
    let s0 = if ma { -s } else { s };
    let r00 = 1.0 - 2.0 * (y * y + z * z);
    let r01 = 2.0 * (x * y - z * w);
    let r02 = 2.0 * (x * z + y * w);
    let r10 = 2.0 * (x * y + z * w);
    let r11 = 1.0 - 2.0 * (x * x + z * z);
    let r12 = 2.0 * (y * z - x * w);
    let r20 = 2.0 * (x * z - y * w);
    let r21 = 2.0 * (y * z + x * w);
    let r22 = 1.0 - 2.0 * (x * x + y * y);
    Affine([
        r00 * s0, r01 * s, r02 * s, ta[0] + (tb[0] - ta[0]) * t,
        r10 * s0, r11 * s, r12 * s, ta[1] + (tb[1] - ta[1]) * t,
        r20 * s0, r21 * s, r22 * s, ta[2] + (tb[2] - ta[2]) * t,
    ])
}

/// Returns `(spine, r_arm, l_arm)` upper-body rotations for reaction pose `pose_code`
/// pivoted around `(0, py, -0.015)` (spine) and `(±0.22, py + 0.50, -0.06)` (shoulders).
#[wfsim_gas_macro::metered]
fn reaction_pose_frames(pose_code: u8, spine_y: f64) -> Option<(Affine, Affine, Affine)> {
    let sh_y = spine_y + 0.50;
    let rotate_dir = |rx: f64, ry: f64, rz: f64, quadrant: u8| -> (f64, f64, f64) {
        match quadrant & 3 {
            0 => (rx, ry, rz),
            1 => (rz, ry, -rx),
            2 => (-rx, -ry, -rz),
            _ => (-rz, ry, rx),
        }
    };
    let (sp_angles, ra_angles, la_angles, spine_drop_y) = match pose_code {
        // Static base keyframes (preserved verbatim for direct snapshot queries):
        3 => ((-16.0, 9.0, 0.0), (26.0, -18.0, -12.0), (14.0, 10.0, 8.0), 0.0),
        4 => ((-32.0, -14.0, 5.0), (42.0, -12.0, -18.0), (38.0, 15.0, 18.0), 0.0),
        5 => ((18.0, 6.0, 0.0), (38.0, -52.0, 128.0), (34.0, 22.0, -96.0), 0.0),
        // Static Sleep (`SleepIdle01`): slumped kneeling head-down, completely still.
        6 => ((32.0, 0.0, 0.0), (18.0, -6.0, -8.0), (18.0, 6.0, 8.0), -0.34),
        // Static Blind / Stunned: upright with raised forearms shielding eyes.
        7 => ((8.0, -4.0, 2.0), (44.0, -48.0, 118.0), (42.0, 44.0, -112.0), 0.0),
        // Phase-quantized Stagger (0.8 s, 8 x 0.10 s) across 4 impact directions.
        16..=23 | 80..=87 | 96..=103 | 112..=119 => {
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
            let (q, p) = match pose_code {
                16..=23 => (0, (pose_code - 16) as usize),
                80..=87 => (1, (pose_code - 80) as usize),
                96..=103 => (2, (pose_code - 96) as usize),
                _ => (3, (pose_code - 112) as usize),
            };
            let s = rotate_dir(SP[p].0, SP[p].1, SP[p].2, q);
            let scale = (1.0 - p as f64 / 8.0).max(0.15);
            (
                s,
                (26.0 * scale, -18.0 * scale, -12.0 * scale),
                (14.0 * scale, 10.0 * scale, 8.0 * scale),
                0.0,
            )
        }
        // Phase-quantized BigStagger (1.2 s, 8 x 0.15 s) across 4 impact directions.
        24..=31 | 88..=95 | 104..=111 | 120..=127 => {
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
            let (q, p) = match pose_code {
                24..=31 => (0, (pose_code - 24) as usize),
                88..=95 => (1, (pose_code - 88) as usize),
                104..=111 => (2, (pose_code - 104) as usize),
                _ => (3, (pose_code - 120) as usize),
            };
            let s = rotate_dir(SP[p].0, SP[p].1, SP[p].2, q);
            let scale = (1.0 - p as f64 / 8.0).max(0.15);
            (
                s,
                (42.0 * scale, -12.0 * scale, -18.0 * scale),
                (38.0 * scale, 15.0 * scale, 18.0 * scale),
                0.0,
            )
        }
        // Phase-quantized HeatPanic (1.6 s sinusoidal sway): hunched torso + wide flailing arms.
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
                0.0,
            )
        }
        // Phase-quantized Electricity Stun (0.8 s rapid convulsion): upright tight twitch + clutched arms.
        40..=47 => {
            const SP: [(f64, f64, f64); 8] = [
                (-4.0, 6.0, 5.5),
                (5.0, -7.0, -6.5),
                (-6.0, 8.0, 7.0),
                (6.0, -6.0, -5.5),
                (-5.0, -7.0, 6.0),
                (5.0, 7.5, -6.5),
                (-4.0, -6.0, 5.0),
                (4.0, 5.0, -4.5),
            ];
            let p = (pose_code - 40) as usize;
            let s = SP[p];
            let jitter = if p.is_multiple_of(2) { 1.0 } else { -1.0 };
            (
                s,
                (28.0 + 6.0 * jitter, -36.0, 62.0 + 8.0 * jitter),
                (28.0 - 6.0 * jitter, 36.0, -62.0 - 8.0 * jitter),
                0.0,
            )
        }
        _ => return None,
    };
    let drop = Affine([1., 0., 0., 0., 0., 1., 0., spine_drop_y, 0., 0., 1., 0.]);
    let s = drop.compose(pivot_rotation(0.0, spine_y, -0.015, sp_angles.0, sp_angles.1, sp_angles.2));
    let ra = s.compose(pivot_rotation(0.22, sh_y, -0.06, ra_angles.0, ra_angles.1, ra_angles.2));
    let la = s.compose(pivot_rotation(-0.22, sh_y, -0.06, la_angles.0, la_angles.1, la_angles.2));
    Some((s, ra, la))
}

/// Visits each local `HitProxy` transform `(slot, Affine)` for active reaction pose `pose_code`
/// without heap allocation. Returns `true` when `pose_code` resolved to a valid pose.
#[wfsim_gas_macro::metered]
pub fn for_each_reaction_pose_proxy<F: FnMut(usize, Affine)>(
    pose_idx: Option<u8>,
    pose_code: u8,
    standing: &[crate::rules::geometry::Proxy],
    mut f: F,
) -> bool {
    if let (Some(idx), Some((slot, frame_idx))) = (pose_idx, pose_code_to_hitreact_slot(pose_code)) {
        if let Some((proxy_count, frames_per_clip, _, data_off)) = hitreact_slot_entry(idx, slot) {
            if proxy_count == standing.len() {
                let fi = (frame_idx as usize).min(frames_per_clip - 1);
                let frame_bytes = proxy_count * 28;
                let base = data_off + fi * frame_bytes;
                if base + frame_bytes <= HITREACT_ATLAS.len() {
                    let dy = if (64..=71).contains(&pose_code) {
                        const DY: [f64; 8] = [-0.08, 0.42, 0.58, 0.30, -0.10, 0.16, 0.06, -0.02];
                        DY[(pose_code - 64) as usize]
                    } else {
                        0.0
                    };
                    for p in 0..proxy_count {
                        let o = base + p * 28;
                        let qx = f64::from(hr_f32(o));
                        let qy = f64::from(hr_f32(o + 4));
                        let qz = f64::from(hr_f32(o + 8));
                        let qw = f64::from(hr_f32(o + 12));
                        let tx = f64::from(hr_f32(o + 16));
                        let ty = f64::from(hr_f32(o + 20)) + dy;
                        let tz = f64::from(hr_f32(o + 24));
                        let (xx, yy, zz) = (qx * qx, qy * qy, qz * qz);
                        let (xy, xz, yz) = (qx * qy, qx * qz, qy * qz);
                        let (wx, wy, wz) = (qw * qx, qw * qy, qw * qz);
                        f(
                            p,
                            Affine([
                                1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy), tx,
                                2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx), ty,
                                2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy), tz,
                            ]),
                        );
                    }
                    return true;
                }
            }
        }
    }
    match pose_code {
        1 => {
            if let Some(base) = pose_idx.and_then(|idx| enemy_pose_proxies(idx, true)) {
                if base.len() == standing.len() {
                    for (i, m) in base.into_iter().enumerate() {
                        f(i, m);
                    }
                    return true;
                }
            }
            let fallback = Affine([1., 0., 0., 0., 0., 1., 0., 1.30, 0., 0., 1., 0.])
                .compose(pivot_rotation(0.0, 1.0, 0.0, -18.0, 0.0, 0.0));
            for (i, pr) in standing.iter().enumerate() {
                f(i, fallback.compose(pr.world));
            }
            true
        }
        2 => {
            if let Some(prone) = pose_idx.and_then(|idx| enemy_pose_proxies(idx, false)) {
                if prone.len() == standing.len() {
                    for (i, m) in prone.into_iter().enumerate() {
                        f(i, m);
                    }
                    return true;
                }
            }
            let rot = pivot_rotation(0.0, 0.15, 0.0, -82.0, 0.0, 0.0);
            for (i, pr) in standing.iter().enumerate() {
                f(i, rot.compose(pr.world));
            }
            true
        }
        48..=63 => {
            let alpha = if pose_code <= 55 {
                (f64::from(pose_code - 48) + 0.5) / 8.0
            } else {
                1.0 - (f64::from(pose_code - 56) + 0.5) / 8.0
            };
            if let Some(prone) = pose_idx.and_then(|idx| enemy_pose_proxies(idx, false)) {
                if prone.len() == standing.len() {
                    for (i, (st, pr)) in standing.iter().zip(prone).enumerate() {
                        f(i, lerp_rigid_affine(st.world, pr, alpha));
                    }
                    return true;
                }
            }
            let pitch = -82.0 * alpha;
            let rot = pivot_rotation(0.0, 0.15, 0.0, pitch, 0.0, 0.0);
            for (i, pr) in standing.iter().enumerate() {
                f(i, rot.compose(pr.world));
            }
            true
        }
        64..=71 => {
            const DY: [f64; 8] = [-0.08, 0.42, 0.58, 0.30, -0.10, 0.16, 0.06, -0.02];
            const RX: [f64; 8] = [-6.0, 8.0, 12.0, 4.0, -8.0, -4.0, 3.0, 0.0];
            const RZ: [f64; 8] = [0.0, 7.0, 10.0, 5.0, -6.0, -8.0, -4.0, 0.0];
            let p = (pose_code - 64) as usize;
            let lift = Affine([1., 0., 0., 0., 0., 1., 0., DY[p], 0., 0., 1., 0.]);
            let rock = lift.compose(pivot_rotation(0.0, 1.30, 0.0, RX[p], 0.0, RZ[p]));
            if let Some(base) = pose_idx.and_then(|idx| enemy_pose_proxies(idx, true)) {
                if base.len() == standing.len() {
                    for (i, m) in base.into_iter().enumerate() {
                        f(i, rock.compose(m));
                    }
                    return true;
                }
            }
            let fallback = Affine([1., 0., 0., 0., 0., 1., 0., 1.30 + DY[p], 0., 0., 1., 0.])
                .compose(pivot_rotation(0.0, 1.0, 0.0, -18.0 + RX[p], 0.0, RZ[p]));
            for (i, pr) in standing.iter().enumerate() {
                f(i, fallback.compose(pr.world));
            }
            true
        }
        72..=79 => {
            const RX: [f64; 8] = [-36.0, -58.0, -76.0, -68.0, -52.0, -64.0, -78.0, -84.0];
            const RZ: [f64; 8] = [14.0, 22.0, 12.0, -10.0, -20.0, -12.0, 8.0, 4.0];
            let p = (pose_code - 72) as usize;
            let tumble = pivot_rotation(0.0, 1.0, 0.0, RX[p], 0.0, RZ[p]);
            for (i, pr) in standing.iter().enumerate() {
                f(i, tumble.compose(pr.world));
            }
            true
        }
        3..=7 | 16..=47 | 80..=127 => {
            let atlas_rig = pose_idx
                .is_some_and(|pidx| offsets().is_some_and(|o| (pidx as usize) < o.pose_enemy_count))
                && standing.len() >= 10;
            let spine_y = if atlas_rig {
                1.02
            } else {
                let Some(head_y) = standing.iter().find(|p| p.part == 1).map(|p| p.world.0[7]) else {
                    return false;
                };
                (head_y * 0.62).clamp(0.4, 2.0)
            };
            let Some((spine, r_arm, l_arm)) = reaction_pose_frames(pose_code, spine_y) else {
                return false;
            };
            let n = standing.len();
            for (idx, pr) in standing.iter().enumerate() {
                let m = pr.world;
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
                    match pr.part {
                        1 => spine.compose(m),
                        2 => l_arm.compose(m),
                        3 => r_arm.compose(m),
                        0 if m.0[7] >= spine_y * 0.75 => spine.compose(m),
                        _ => m,
                    }
                };
                f(idx, posed);
            }
            true
        }
        _ => false,
    }
}

/// Returns the local `HitProxy` matrices for any active reaction pose (`1..=7`, `16..=127`).
#[wfsim_gas_macro::metered]
pub fn enemy_reaction_pose_proxies(
    pose_idx: Option<u8>,
    pose_code: u8,
    standing: &[crate::rules::geometry::Proxy],
) -> Option<Vec<Affine>> {
    let mut out = Vec::with_capacity(standing.len());
    for_each_reaction_pose_proxy(pose_idx, pose_code, standing, |_, m| out.push(m))
        .then_some(out)
}

pub fn pickup_rules() -> Pickup3d {
    store().pickup
}
