// SPDX-License-Identifier: AGPL-3.0-or-later
//! Three-dimensional melee swept-capsule geometry, two-segment range scaling,
//! root-motion controller clamping, and 11-ray proxy refinement.

use super::{Affine, Shape, Vec3};
use crate::rules::math::Portable;

pub const UNBOUND_BONE: u16 = u16::MAX;

#[derive(Debug, Clone, Copy)]
pub struct MeleeChannelProxy {
    pub bone: u16,
    pub weapon_bone: u16,
    pub local_pos: [f32; 3],
    pub mount_pos: [f32; 3],
    pub mount_rot: [f32; 4],
    pub rest_wb_pos: [f32; 3],
    pub extra_sweep_m: f32,
    pub radius_override: f32,
    pub fallback_clip: Option<u16>,
}

#[wfsim_gas_macro::metered]
impl Default for MeleeChannelProxy {
    fn default() -> Self {
        Self {
            bone: UNBOUND_BONE,
            weapon_bone: UNBOUND_BONE,
            local_pos: [0.0; 3],
            mount_pos: [0.0; 3],
            mount_rot: [0.0, 0.0, 0.0, 1.0],
            rest_wb_pos: [0.0; 3],
            extra_sweep_m: 0.0,
            radius_override: 0.0,
            fallback_clip: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MeleeSweepProfile {
    pub radius_only: bool,
    pub base_range_m: f32,
    pub sweep_radius_m: f32,
    pub half_height_m: f32,
    pub use_hand_history: bool,
    pub direct_contact: bool,
    pub ignore_headshot_bonus: bool,
    pub channels: [MeleeChannelProxy; 5],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeleeClipBinding {
    pub clip_id: u16,
    pub weapon_clip_id: Option<u16>,
    pub window_ordinal: u16,
    pub ends_action: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SweepQuery {
    pub time: f32,
    pub channel: u8,
    pub window_id: u16,
    pub shape_kind: u8,
    pub radius: f64,
    pub start: Vec3,
    pub end: Vec3,
    pub translation: Vec3,
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyProxyShape {
    pub cache_index: usize,
    pub part: u8,
    pub shape: Shape,
    pub inv_world: Affine,
    pub seg_a: Vec3,
    pub seg_b: Vec3,
    pub world_radius: f64,
    pub ray_enabled: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct MeleeSweepHit {
    pub body: usize,
    pub proxy: usize,
    pub part: u8,
    pub point: Vec3,
    pub distance: f64,
    pub time_norm: f32,
    pub step_order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct GlaiveProj3d {
    pub blade_r: f32,
    pub sweep_r: f32,
    pub speed: f32,
    pub max_speed: f32,
    pub return_accel: f32,
    #[serde(rename = "recall_s")]
    pub recall_seconds: f32,
    pub min_dist: f32,
    pub bounces: u32,
    pub bounce_cone: f32,
    pub seek_cone: f32,
    pub seek_dist: f32,
    pub turn_speed: f32,
    #[serde(rename = "avatar_pt")]
    pub avatar_punch_through: bool,
    pub catch_r: f32,
    pub orvius: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangedMelee3d {
    pub muzzle: [f32; 3],
    pub wave_r: f32,
    pub wave_w: f32,
    pub ignore_hs: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeastMelee3d {
    pub is_kavat: bool,
    pub fwd_m: f32,
    pub rad_m: f32,
    pub clips: Box<[u16]>,
}

#[derive(Clone, Copy)]
pub struct AtlasView<'a> {
    bytes: &'a [u8],
    clip_count: usize,
}

#[wfsim_gas_macro::metered]
impl<'a> AtlasView<'a> {
    pub fn new(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() < 16 || &bytes[0..8] != b"WFM3D\x01\x00\x00" {
            return None;
        }
        let clip_count = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        if bytes.len() < 16 + clip_count * 24 {
            return None;
        }
        Some(Self { bytes, clip_count })
    }

    pub fn clip_count(&self) -> usize {
        self.clip_count
    }

    #[inline]
    fn u16_at(&self, off: usize) -> u16 {
        u16::from_le_bytes([self.bytes[off], self.bytes[off + 1]])
    }

    #[inline]
    fn u32_at(&self, off: usize) -> u32 {
        u32::from_le_bytes([
            self.bytes[off],
            self.bytes[off + 1],
            self.bytes[off + 2],
            self.bytes[off + 3],
        ])
    }

    #[inline]
    fn f32_at(&self, off: usize) -> f32 {
        f32::from_le_bytes([
            self.bytes[off],
            self.bytes[off + 1],
            self.bytes[off + 2],
            self.bytes[off + 3],
        ])
    }

    fn dir_offset(&self, clip_id: u16) -> Option<usize> {
        let idx = clip_id as usize;
        (idx < self.clip_count).then_some(16 + idx * 24)
    }

    pub fn window_count(&self, clip_id: u16) -> usize {
        self.dir_offset(clip_id)
            .map_or(0, |d| self.u16_at(d + 18) as usize)
    }

    pub fn window(&self, clip_id: u16, win_ordinal: usize) -> Option<(f32, f32, u8, u8, u16)> {
        let d = self.dir_offset(clip_id)?;
        let count = self.u16_at(d + 18) as usize;
        if win_ordinal >= count {
            return None;
        }
        let woff = self.u32_at(d + 20) as usize + win_ordinal * 12;
        Some((
            self.f32_at(woff),
            self.f32_at(woff + 4),
            self.bytes[woff + 8],
            self.bytes[woff + 9],
            self.u16_at(woff + 10),
        ))
    }

    pub fn window_sample_times(&self, clip_id: u16, t0: f32, t1: f32, out: &mut Vec<f32>) {
        out.clear();
        out.push(t0);
        let Some(d) = self.dir_offset(clip_id) else {
            if (t1 - t0).abs() > 1e-7 {
                out.push(t1);
            }
            return;
        };
        let t_count = self.u16_at(d + 4) as usize;
        let t_off = self.u32_at(d) as usize;
        for i in 0..t_count {
            let tm = self.f32_at(t_off + i * 4);
            if tm > t0 + 1e-6 && tm < t1 - 1e-6 {
                out.push(tm);
            }
        }
        if (t1 - t0).abs() > 1e-7 {
            out.push(t1);
        }
    }

    pub fn interp_root_xz(&self, clip_id: u16, t: f32) -> (f32, f32) {
        let Some(d) = self.dir_offset(clip_id) else {
            return (0.0, 0.0);
        };
        let r_count = self.u16_at(d + 16) as usize;
        if r_count == 0 {
            return (0.0, 0.0);
        }
        let r_off = self.u32_at(d + 12) as usize;
        let first_t = self.f32_at(r_off);
        if t <= first_t || r_count == 1 {
            return (self.f32_at(r_off + 4), self.f32_at(r_off + 8));
        }
        let last_base = r_off + (r_count - 1) * 12;
        let last_t = self.f32_at(last_base);
        if t >= last_t {
            return (self.f32_at(last_base + 4), self.f32_at(last_base + 8));
        }
        let (mut lo, mut hi) = (0usize, r_count - 1);
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.f32_at(r_off + mid * 12) <= t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let b_lo = r_off + lo * 12;
        let b_hi = r_off + hi * 12;
        let t_lo = self.f32_at(b_lo);
        let dt = self.f32_at(b_hi) - t_lo;
        let alpha = if dt > 1e-9 { (t - t_lo) / dt } else { 0.0 };
        let rx = self.f32_at(b_lo + 4) + alpha * (self.f32_at(b_hi + 4) - self.f32_at(b_lo + 4));
        let rz = self.f32_at(b_lo + 8) + alpha * (self.f32_at(b_hi + 8) - self.f32_at(b_lo + 8));
        (rx, rz)
    }

    pub fn interp_bone_pose(&self, clip_id: u16, bone_id: u16, t: f32) -> Option<([f32; 3], [f32; 4])> {
        if bone_id == UNBOUND_BONE {
            return None;
        }
        let d = self.dir_offset(clip_id)?;
        let t_count = self.u16_at(d + 4) as usize;
        let tr_count = self.u16_at(d + 6) as usize;
        if t_count == 0 || tr_count == 0 {
            return None;
        }
        let tr_off = self.u32_at(d + 8) as usize;
        // Tracks are sorted by bone_id
        let (mut lo, mut hi) = (0usize, tr_count);
        let mut poses_off = None;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let bid = self.u16_at(tr_off + mid * 8);
            if bid == bone_id {
                poses_off = Some(self.u32_at(tr_off + mid * 8 + 4) as usize);
                break;
            } else if bid < bone_id {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let p_off = poses_off?;
        let times_off = self.u32_at(d) as usize;
        let read_pose = |idx: usize| -> ([f32; 3], [f32; 4]) {
            let b = p_off + idx * 28;
            (
                [self.f32_at(b), self.f32_at(b + 4), self.f32_at(b + 8)],
                [
                    self.f32_at(b + 12),
                    self.f32_at(b + 16),
                    self.f32_at(b + 20),
                    self.f32_at(b + 24),
                ],
            )
        };
        if t <= self.f32_at(times_off) || t_count == 1 {
            return Some(read_pose(0));
        }
        if t >= self.f32_at(times_off + (t_count - 1) * 4) {
            return Some(read_pose(t_count - 1));
        }
        let (mut ilo, mut ihi) = (0usize, t_count - 1);
        while ilo + 1 < ihi {
            let mid = (ilo + ihi) / 2;
            if self.f32_at(times_off + mid * 4) <= t {
                ilo = mid;
            } else {
                ihi = mid;
            }
        }
        let t_lo = self.f32_at(times_off + ilo * 4);
        let dt = self.f32_at(times_off + ihi * 4) - t_lo;
        let alpha = if dt > 1e-9 { f64::from((t - t_lo) / dt) } else { 0.0 };
        let (pa, qa) = read_pose(ilo);
        let (pb, qb) = read_pose(ihi);
        let pos = [
            (f64::from(pa[0]) + alpha * f64::from(pb[0] - pa[0])) as f32,
            (f64::from(pa[1]) + alpha * f64::from(pb[1] - pa[1])) as f32,
            (f64::from(pa[2]) + alpha * f64::from(pb[2] - pa[2])) as f32,
        ];
        let qa64 = qa.map(f64::from);
        let qb64 = qb.map(f64::from);
        let q = quat_slerp(qa64, qb64, alpha).map(|v| v as f32);
        Some((pos, q))
    }
}

#[wfsim_gas_macro::metered]
fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

#[wfsim_gas_macro::metered]
fn quat_rot(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [qx, qy, qz, qw] = q;
    let [vx, vy, vz] = v;
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    [
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    ]
}

#[wfsim_gas_macro::metered]
fn quat_slerp(q0: [f64; 4], mut q1: [f64; 4], t: f64) -> [f64; 4] {
    let mut dot = q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3];
    if dot < 0.0 {
        dot = -dot;
        q1 = q1.map(|x| -x);
    }
    if dot > 0.9995 {
        let raw = [
            q0[0] + t * (q1[0] - q0[0]),
            q0[1] + t * (q1[1] - q0[1]),
            q0[2] + t * (q1[2] - q0[2]),
            q0[3] + t * (q1[3] - q0[3]),
        ];
        let n = libm::sqrt(raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2] + raw[3] * raw[3]);
        return if n > 1e-12 { raw.map(|x| x / n) } else { [0.0, 0.0, 0.0, 1.0] };
    }
    let theta = dot.clamp(-1.0, 1.0).acos_portable();
    let (st, _) = theta.sin_cos_portable();
    if st.abs() <= 1e-12 {
        return q0;
    }
    let (s0, _) = ((1.0 - t) * theta).sin_cos_portable();
    let (s1, _) = (t * theta).sin_cos_portable();
    let (w0, w1) = (s0 / st, s1 / st);
    [
        q0[0] * w0 + q1[0] * w1,
        q0[1] * w0 + q1[1] * w1,
        q0[2] * w0 + q1[2] * w1,
        q0[3] * w0 + q1[3] * w1,
    ]
}

#[wfsim_gas_macro::metered]
fn look_at_quat(origin: Vec3, target: Vec3) -> [f64; 4] {
    let d = target.minus(origin);
    let fl = d.length();
    if fl <= 1e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let [fx, fy, fz] = [d.0[0] / fl, d.0[1] / fl, d.0[2] / fl];
    let rl = fz.hypot_portable(fx);
    let (rx, ry, rz) = if rl <= 1e-6 {
        (1.0, 0.0, 0.0)
    } else {
        (fz / rl, 0.0, -fx / rl)
    };
    let (ux, uy, uz) = (fy * rz - fz * ry, fz * rx - fx * rz, fx * ry - fy * rx);
    let (m00, m01, m02) = (rx, ux, fx);
    let (m10, m11, m12) = (ry, uy, fy);
    let (m20, m21, m22) = (rz, uz, fz);
    let tr = m00 + m11 + m22;
    let (qx, qy, qz, qw) = if tr > 0.0 {
        let s = libm::sqrt(tr + 1.0) * 2.0;
        ((m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s)
    } else if m00 > m11 && m00 > m22 {
        let s = libm::sqrt((1.0 + m00 - m11 - m22).max(0.0)) * 2.0;
        (0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s)
    } else if m11 > m22 {
        let s = libm::sqrt((1.0 + m11 - m00 - m22).max(0.0)) * 2.0;
        ((m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s)
    } else {
        let s = libm::sqrt((1.0 + m22 - m00 - m11).max(0.0)) * 2.0;
        ((m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s)
    };
    let n = libm::sqrt(qx * qx + qy * qy + qz * qz + qw * qw);
    if n > 1e-12 {
        [qx / n, qy / n, qz / n, qw / n]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

#[wfsim_gas_macro::metered]
fn vec_cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3([
        a.0[1] * b.0[2] - a.0[2] * b.0[1],
        a.0[2] * b.0[0] - a.0[0] * b.0[2],
        a.0[0] * b.0[1] - a.0[1] * b.0[0],
    ])
}

#[wfsim_gas_macro::metered]
fn yaw_quat_from_heading(fx: f64, fz: f64) -> [f64; 4] {
    // Heading (fx, 0, fz) rotates +Z (0, 0, 1) to (fx, 0, fz) around +Y
    // R_y(theta): sin(theta) = fx, cos(theta) = fz
    let c_half_sq = (0.5 * (1.0 + fz.clamp(-1.0, 1.0))).max(0.0);
    let qw = libm::sqrt(c_half_sq);
    if qw > 1e-6 {
        let qy = 0.5 * fx / qw;
        let n = qw.hypot_portable(qy);
        [0.0, qy / n, 0.0, qw / n]
    } else {
        // 180 deg around +Y
        [0.0, 1.0, 0.0, 0.0]
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub fn sample_channel_endpoints(
    atlas: &AtlasView<'_>,
    profile: &MeleeSweepProfile,
    clip_id: u16,
    weapon_clip_id: Option<u16>,
    channel: usize,
    t: f32,
    player_pos: Vec3,
    heading_xz: (f64, f64),
    player_scale: f64,
    range_ratio: f32,
) -> Option<(Vec3, Vec3)> {
    let ch = profile.channels.get(channel)?;
    let (bp, bq) = atlas.interp_bone_pose(clip_id, ch.bone, t)?;
    let (fx, fz) = heading_xz;
    let bx_w = (f64::from(bp[0]) * fz + f64::from(bp[2]) * fx) * player_scale;
    let by_w = f64::from(bp[1]) * player_scale;
    let bz_w = (-f64::from(bp[0]) * fx + f64::from(bp[2]) * fz) * player_scale;
    let b_world = Vec3([
        player_pos.0[0] + bx_w,
        player_pos.0[1] + by_w,
        player_pos.0[2] + bz_w,
    ]);
    let q_yaw = yaw_quat_from_heading(fx, fz);
    let bq_world = quat_mul(q_yaw, bq.map(f64::from));
    let rr = f64::from(range_ratio);

    if ch.weapon_bone == UNBOUND_BONE {
        let slp = [
            f64::from(ch.local_pos[0]) * rr * player_scale,
            f64::from(ch.local_pos[1]) * rr * player_scale,
            f64::from(ch.local_pos[2]) * rr * player_scale,
        ];
        let off = quat_rot(bq_world, slp);
        let e_world = Vec3([
            b_world.0[0] + off[0],
            b_world.0[1] + off[1],
            b_world.0[2] + off[2],
        ]);
        return Some((b_world, e_world));
    }

    let mp = ch.mount_pos.map(|v| f64::from(v) * player_scale);
    let m_off = quat_rot(bq_world, mp);
    let att_pos = Vec3([
        b_world.0[0] + m_off[0],
        b_world.0[1] + m_off[1],
        b_world.0[2] + m_off[2],
    ]);
    let att_q = quat_mul(bq_world, ch.mount_rot.map(f64::from));

    let wclip = weapon_clip_id.or(ch.fallback_clip);
    let wp = wclip
        .and_then(|wc| atlas.interp_bone_pose(wc, ch.weapon_bone, t))
        .map(|(p, _)| p.map(f64::from))
        .unwrap_or_else(|| ch.rest_wb_pos.map(f64::from));
    let wlen = libm::sqrt(wp[0] * wp[0] + wp[1] * wp[1] + wp[2] * wp[2]);
    let extra = f64::from(ch.extra_sweep_m) * rr;
    let tip_local = if wlen > 1e-4 {
        let sf = (rr + extra / wlen) * player_scale;
        [wp[0] * sf, wp[1] * sf, wp[2] * sf]
    } else {
        [
            f64::from(ch.local_pos[0]) * rr * player_scale,
            f64::from(ch.local_pos[1]) * rr * player_scale,
            f64::from(ch.local_pos[2]) * rr * player_scale,
        ]
    };
    let tip_off = quat_rot(att_q, tip_local);
    let e_world = Vec3([
        att_pos.0[0] + tip_off[0],
        att_pos.0[1] + tip_off[1],
        att_pos.0[2] + tip_off[2],
    ]);
    Some((b_world, e_world))
}

#[wfsim_gas_macro::metered]
fn subdivide_count(origin: Vec3, e_prev: Vec3, e_curr: Vec3, seg2_r: f64) -> usize {
    let delta = e_curr.minus(e_prev);
    let two_r = 2.0 * seg2_r;
    if two_r <= 1e-6 || delta.dot(delta) < two_r * two_r {
        return 1;
    }
    let v0 = e_prev.minus(origin);
    let v1 = e_curr.minus(origin);
    let (r0, r1) = (v0.length(), v1.length());
    if r0 <= 1e-6 || r1 <= 1e-6 {
        return 1;
    }
    let dot = (v0.dot(v1) / (r0 * r1)).clamp(-1.0, 1.0);
    let ang = dot.acos_portable();
    let arc = r0.max(r1) * ang;
    ((arc / two_r) as usize + 1).clamp(1, 32)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub fn append_step_queries(
    origin: Vec3,
    b_prev: Vec3,
    e_prev: Vec3,
    b_curr: Vec3,
    e_curr: Vec3,
    raw_r: f64,
    raw_hh: f64,
    range_ratio: f32,
    channel: u8,
    window_id: u16,
    time: f32,
    out: &mut Vec<SweepQuery>,
) {
    let rr = f64::from(range_ratio);
    let seg2_r = rr.max(1.0) * raw_r;
    let seg2_hh = rr * raw_hh;
    let n = subdivide_count(origin, e_prev, e_curr, seg2_r);
    let q1_0 = look_at_quat(origin, b_prev);
    let q1_1 = look_at_quat(origin, b_curr);
    let q2_0 = look_at_quat(b_prev, e_prev);
    let q2_1 = look_at_quat(b_curr, e_curr);
    let l1_0 = b_prev.minus(origin).length();
    let l1_1 = b_curr.minus(origin).length();
    let l2_0 = e_prev.minus(b_prev).length();
    let l2_1 = e_curr.minus(b_curr).length();

    let mut tip_delta = e_curr.minus(e_prev);
    if tip_delta.0.iter().all(|v| v.abs() <= 1e-5) {
        tip_delta = b_curr.minus(b_prev);
    }

    for s in 0..n {
        let f = (s + 1) as f64 / n as f64;
        let u1 = Vec3(quat_rot(quat_slerp(q1_0, q1_1, f), [0.0, 0.0, 1.0]));
        let u2 = Vec3(quat_rot(quat_slerp(q2_0, q2_1, f), [0.0, 0.0, 1.0]));
        let l1 = l1_0 + f * (l1_1 - l1_0);
        let l2 = l2_0 + f * (l2_1 - l2_0);
        let bs = origin.along(u1, l1);
        let es = bs.along(u2, l2);
        let blade_vec = es.minus(bs);
        let axis = vec_cross(tip_delta, blade_vec)
            .normalized()
            .unwrap_or(Vec3([0.0; 3]));

        out.push(SweepQuery {
            time,
            channel,
            window_id,
            shape_kind: if raw_hh > 1e-6 { 3 } else { 2 },
            radius: raw_r,
            start: origin.along(axis, raw_hh),
            end: origin.along(axis, -raw_hh),
            translation: bs.minus(origin),
        });

        let axis_scaled = axis.0.map(|v| (v * seg2_hh).abs());
        if axis_scaled.iter().any(|&v| v > 1e-6) || seg2_hh <= 1e-6 {
            out.push(SweepQuery {
                time,
                channel,
                window_id,
                shape_kind: if seg2_hh > 1e-6 { 3 } else { 2 },
                radius: seg2_r,
                start: bs.along(axis, seg2_hh),
                end: bs.along(axis, -seg2_hh),
                translation: blade_vec,
            });
        }
    }
}

#[wfsim_gas_macro::metered]
pub fn advance_player_cct(
    player_pos: Vec3,
    heading_xz: (f64, f64),
    player_scale: f64,
    local_dx: f32,
    local_dz: f32,
    obstacles: &[(Vec3, f64)],
) -> Vec3 {
    let (fx, fz) = heading_xz;
    let wx = (f64::from(local_dx) * fz + f64::from(local_dz) * fx) * player_scale;
    let wz = (-f64::from(local_dx) * fx + f64::from(local_dz) * fz) * player_scale;
    let w_len = wx.hypot_portable(wz);
    let sub = if obstacles.is_empty() || w_len <= 0.2 {
        1usize
    } else {
        ((w_len / 0.2).ceil() as usize).clamp(1, 128)
    };
    let step_x = wx / sub as f64;
    let step_z = wz / sub as f64;
    let mut cx = player_pos.0[0];
    let mut cz = player_pos.0[2];
    for _ in 0..sub {
        cx += step_x;
        cz += step_z;
        for &(obs, contact_r) in obstacles {
            if contact_r <= 0.0 {
                continue;
            }
            let vx = cx - obs.0[0];
            let vz = cz - obs.0[2];
            let dist = vx.hypot_portable(vz);
            if dist < contact_r {
                if dist > 1e-6 {
                    let scale = contact_r / dist;
                    cx = obs.0[0] + vx * scale;
                    cz = obs.0[2] + vz * scale;
                } else {
                    cx = obs.0[0] - fx * contact_r;
                    cz = obs.0[2] - fz * contact_r;
                }
            }
        }
    }
    Vec3([cx, player_pos.0[1], cz])
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub fn advance_root_interval(
    atlas: &AtlasView<'_>,
    clip_id: u16,
    t_from: f32,
    t_to: f32,
    mut player_pos: Vec3,
    heading_xz: (f64, f64),
    player_scale: f64,
    obstacles: &[(Vec3, f64)],
) -> Vec3 {
    if t_to <= t_from {
        return player_pos;
    }
    let steps = (((t_to - t_from) * 64.0).ceil() as usize).clamp(1, 64);
    let (mut prx, mut prz) = atlas.interp_root_xz(clip_id, t_from);
    for k in 1..=steps {
        let tau = if k == steps {
            t_to
        } else {
            t_from + (t_to - t_from) * (k as f32 / steps as f32)
        };
        let (rx, rz) = atlas.interp_root_xz(clip_id, tau);
        player_pos = advance_player_cct(
            player_pos,
            heading_xz,
            player_scale,
            rx - prx,
            rz - prz,
            obstacles,
        );
        prx = rx;
        prz = rz;
    }
    player_pos
}

#[wfsim_gas_macro::metered]
pub fn seg_seg_dist_sq(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f64 {
    let d1 = q1.minus(p1);
    let d2 = q2.minus(p2);
    let r = p1.minus(p2);
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    let (s, t) = if a <= 1e-12 && e <= 1e-12 {
        return r.dot(r);
    } else if a <= 1e-12 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= 1e-12 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom > 1e-14 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    let diff = Vec3([
        r.0[0] + d1.0[0] * s - d2.0[0] * t,
        r.0[1] + d1.0[1] * s - d2.0[1] * t,
        r.0[2] + d1.0[2] * s - d2.0[2] * t,
    ]);
    diff.dot(diff)
}

/// Squared distance between a linearly swept segment and a target segment.
/// The swept centreline fills a parallelogram including its four edges.
fn swept_segment_distance_sq(a: Vec3, b: Vec3, translation: Vec3, p: Vec3, q: Vec3) -> f64 {
    let end_a = a.along(translation, 1.0);
    let end_b = b.along(translation, 1.0);
    let mut distance = seg_seg_dist_sq(a, b, p, q);
    if translation.dot(translation) == 0.0 {
        return distance;
    }
    for (from, to) in [(end_a, end_b), (a, end_a), (b, end_b)] {
        distance = distance.min(seg_seg_dist_sq(from, to, p, q));
    }
    let ab = b.minus(a);
    let uu = ab.dot(ab);
    let vv = translation.dot(translation);
    let uv = ab.dot(translation);
    let det = uu * vv - uv * uv;
    if det <= f64::EPSILON * uu * vv {
        return distance;
    }
    let normal = Vec3([
        ab.0[1] * translation.0[2] - ab.0[2] * translation.0[1],
        ab.0[2] * translation.0[0] - ab.0[0] * translation.0[2],
        ab.0[0] * translation.0[1] - ab.0[1] * translation.0[0],
    ]);
    let start = p.minus(a);
    let end = q.minus(a);
    let h0 = start.dot(normal);
    let h1 = end.dot(normal);
    let t = if h0 == h1 { 0.0 } else { (h0 / (h0 - h1)).clamp(0.0, 1.0) };
    for point in [start, end, start.along(q.minus(p), t)] {
        let x = point.dot(ab);
        let y = point.dot(translation);
        let u = x * vv - y * uv;
        let v = y * uu - x * uv;
        if (0.0..=det).contains(&u) && (0.0..=det).contains(&v) {
            let height = point.dot(normal);
            distance = distance.min(height * height / normal.dot(normal));
        }
    }
    distance
}

#[wfsim_gas_macro::metered]
pub fn query_aabb(q: &SweepQuery) -> (Vec3, Vec3) {
    let b = if q.shape_kind == 2 { q.start } else { q.end };
    let pts = [
        q.start,
        b,
        q.start.along(q.translation, 1.0),
        b.along(q.translation, 1.0),
    ];
    let (mut lo, mut hi) = (Vec3([f64::INFINITY; 3]), Vec3([f64::NEG_INFINITY; 3]));
    for p in pts {
        for i in 0..3 {
            lo.0[i] = lo.0[i].min(p.0[i] - q.radius);
            hi.0[i] = hi.0[i].max(p.0[i] + q.radius);
        }
    }
    (lo, hi)
}

#[wfsim_gas_macro::metered]
pub fn evaluate_query_against_proxies(
    q: &SweepQuery,
    proxies: &[EnemyProxyShape],
    direct_contact: bool,
) -> Option<(usize, u8, Vec3, f64)> {
    let b_seg = if q.shape_kind == 2 { q.start } else { q.end };
    let d_len = q.translation.length();
    let mut best_direct: Option<(f64, usize, u8, Vec3)> = None;
    let mut any_overlap = false;

    for sh in proxies {
        let threshold = q.radius + sh.world_radius;
        let distance_sq = swept_segment_distance_sq(q.start, b_seg, q.translation, sh.seg_a, sh.seg_b);
        if distance_sq > threshold * threshold { continue; }
        any_overlap = true;
        if !direct_contact { break; }
        let gap = libm::sqrt(distance_sq) - sh.world_radius;
        if best_direct.is_none_or(|b| gap < b.0) {
            let point = sh.seg_a.along(sh.seg_b.minus(sh.seg_a), 0.5);
            best_direct = Some((gap, sh.cache_index, sh.part, point));
        }
    }
    if !any_overlap {
        return None;
    }
    if direct_contact {
        let (_, idx, part, pt) = best_direct?;
        return Some((idx, part, pt, 0.0));
    }
    if d_len <= 1e-6 {
        return None;
    }

    let ray_dir = Vec3(q.translation.0.map(|v| v / d_len));
    let mid = Vec3([
        0.5 * (q.start.0[0] + q.end.0[0]),
        0.5 * (q.start.0[1] + q.end.0[1]),
        0.5 * (q.start.0[2] + q.end.0[2]),
    ]);
    let u_ab = q.start.minus(q.end).normalized().unwrap_or(Vec3([0.0; 3]));
    let p0 = q.start.along(u_ab, q.radius);
    let p10 = q.end.along(u_ab, -q.radius);
    let span = p10.minus(p0);

    let mut best_mid = f64::INFINITY;
    let mut winner = None;

    for ri in 0..11u32 {
        let frac = f64::from(ri as f32 * 0.1_f32);
        let orig = p0.along(span, frac);
        let mut best_ray: Option<(f64, &EnemyProxyShape)> = None;
        for sh in proxies {
            if !sh.ray_enabled {
                continue;
            }
            let lo = sh.inv_world.point(orig);
            let ld = sh.inv_world.direction(ray_dir);
            if let Some(t_hit) = sh.shape.intersect(lo, ld) {
                if (0.0..d_len).contains(&t_hit) && best_ray.is_none_or(|b| t_hit < b.0) {
                    best_ray = Some((t_hit, sh));
                }
            }
        }
        if let Some((t_hit, sh)) = best_ray {
            let hp = orig.along(ray_dir, t_hit);
            let md = mid.minus(hp).length();
            if md < best_mid {
                best_mid = md;
                winner = Some((sh.cache_index, sh.part, hp, t_hit));
            }
        }
    }
    winner
}

#[cfg(test)]
mod sweep_distance_tests {
    use super::*;

    #[test]
    fn a_fast_sweep_covers_the_space_between_its_endpoints() {
        let a = Vec3([0.0, -1.0, 0.0]);
        let b = Vec3([0.0, 1.0, 0.0]);
        let travel = Vec3([0.0, 0.0, 30.0]);
        let point = Vec3([0.25, 0.0, 25.0]);
        assert_eq!(swept_segment_distance_sq(a, b, travel, point, point), 0.0625);
        assert_eq!(swept_segment_distance_sq(a, b, travel, point, Vec3([-0.25, 0.0, 25.0])), 0.0);
        let beyond = Vec3([0.0, 0.0, 32.0]);
        assert_eq!(swept_segment_distance_sq(a, b, travel, beyond, beyond), 4.0);
    }
}
