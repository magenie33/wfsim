// SPDX-License-Identifier: AGPL-3.0-or-later
//! Posed player/weapon/enemy geometry consumed by the shared fight.
use crate::model::{GuidedUpdate, Homing, Placement, Scene3d};
use crate::rules::geometry::{eye::{EyeAim, eye_aim}, glaive, guided::Guided, rotation, Affine, Proxy, Shape, Vec3};

mod attachment;
mod attractor;
pub use attractor::{ActiveAttractor, AttractorPart};
mod beam_direct;
pub(crate) use beam_direct::{DirectBeam, DirectContact};
mod ray_screen;
pub(crate) use ray_screen::RayScreen;
mod beam_radius;
mod projectiles;
mod radial_bounds;
pub(crate) use attachment::FireState;
pub use attachment::FireOrigin;

#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq))]
struct SceneSoA {
    scene_low: [f32; 3],
    scene_high: [f32; 3],
    actor_min_x: Box<[f32]>,
    actor_min_y: Box<[f32]>,
    actor_min_z: Box<[f32]>,
    actor_max_x: Box<[f32]>,
    actor_max_y: Box<[f32]>,
    actor_max_z: Box<[f32]>,
    proxy_min_x: Box<[f32]>,
    proxy_min_y: Box<[f32]>,
    proxy_min_z: Box<[f32]>,
    proxy_max_x: Box<[f32]>,
    proxy_max_y: Box<[f32]>,
    proxy_max_z: Box<[f32]>,
    body_proxy_base: Box<[u32]>,
}

#[wfsim_gas_macro::metered]
fn pad_down_4ulp(v: f64) -> f32 {
    let x = v as f32;
    if !x.is_finite() {
        return x;
    }
    if x == 0.0 {
        return f32::from_bits(0x8000_0004);
    }
    let b = x.to_bits();
    if (b & 0x8000_0000) == 0 {
        f32::from_bits(b.saturating_sub(4))
    } else {
        f32::from_bits(b.saturating_add(4))
    }
}

#[wfsim_gas_macro::metered]
fn pad_up_4ulp(v: f64) -> f32 {
    let x = v as f32;
    if !x.is_finite() {
        return x;
    }
    if x == 0.0 {
        return f32::from_bits(0x0000_0004);
    }
    let b = x.to_bits();
    if (b & 0x8000_0000) == 0 {
        f32::from_bits(b.saturating_add(4))
    } else {
        f32::from_bits(b.saturating_sub(4))
    }
}

#[wfsim_gas_macro::metered]
impl SceneSoA {
    fn build(bodies: &[Body], reuse: Option<&[PoseSource<'_>]>) -> Self {
        let n = bodies.len();
        let padded = (n + 7) & !7;
        let mut actor_min_x = vec![f32::INFINITY; padded];
        let mut actor_min_y = vec![f32::INFINITY; padded];
        let mut actor_min_z = vec![f32::INFINITY; padded];
        let mut actor_max_x = vec![f32::NEG_INFINITY; padded];
        let mut actor_max_y = vec![f32::NEG_INFINITY; padded];
        let mut actor_max_z = vec![f32::NEG_INFINITY; padded];

        let total_proxies: usize = bodies.iter().map(|b| b.proxies.len()).sum();
        let mut proxy_min_x = Vec::with_capacity(total_proxies);
        let mut proxy_min_y = Vec::with_capacity(total_proxies);
        let mut proxy_min_z = Vec::with_capacity(total_proxies);
        let mut proxy_max_x = Vec::with_capacity(total_proxies);
        let mut proxy_max_y = Vec::with_capacity(total_proxies);
        let mut proxy_max_z = Vec::with_capacity(total_proxies);
        let mut body_proxy_base = Vec::with_capacity(n);

        let mut s_lo = [f32::INFINITY; 3];
        let mut s_hi = [f32::NEG_INFINITY; 3];

        for (i, b) in bodies.iter().enumerate() {
            body_proxy_base.push(proxy_min_x.len() as u32);
            if let Some(PoseSource::Exact(source)) = reuse.map(|rows| rows[i]) {
                // A retained body keeps the same proxy slots and padded bounds.
                let s = &source.soa;
                actor_min_x[i] = s.actor_min_x[i];
                actor_min_y[i] = s.actor_min_y[i];
                actor_min_z[i] = s.actor_min_z[i];
                actor_max_x[i] = s.actor_max_x[i];
                actor_max_y[i] = s.actor_max_y[i];
                actor_max_z[i] = s.actor_max_z[i];
                let start = s.body_proxy_base[i] as usize;
                let end = start + b.proxies.len();
                proxy_min_x.extend_from_slice(&s.proxy_min_x[start..end]);
                proxy_min_y.extend_from_slice(&s.proxy_min_y[start..end]);
                proxy_min_z.extend_from_slice(&s.proxy_min_z[start..end]);
                proxy_max_x.extend_from_slice(&s.proxy_max_x[start..end]);
                proxy_max_y.extend_from_slice(&s.proxy_max_y[start..end]);
                proxy_max_z.extend_from_slice(&s.proxy_max_z[start..end]);
                continue;
            }
            let (mut blo, mut bhi) = (b.low, b.high);
            if let Some(rp) = &b.radial_proxy {
                for ax in 0..3 {
                    blo.0[ax] = blo.0[ax].min(rp.low.0[ax]);
                    bhi.0[ax] = bhi.0[ax].max(rp.high.0[ax]);
                }
            }
            let lx = pad_down_4ulp(blo.0[0]);
            let ly = pad_down_4ulp(blo.0[1]);
            let lz = pad_down_4ulp(blo.0[2]);
            let hx = pad_up_4ulp(bhi.0[0]);
            let hy = pad_up_4ulp(bhi.0[1]);
            let hz = pad_up_4ulp(bhi.0[2]);
            actor_min_x[i] = lx;
            actor_min_y[i] = ly;
            actor_min_z[i] = lz;
            actor_max_x[i] = hx;
            actor_max_y[i] = hy;
            actor_max_z[i] = hz;
            for p in b.proxies.iter() {
                proxy_min_x.push(pad_down_4ulp(p.collider.low.0[0]));
                proxy_min_y.push(pad_down_4ulp(p.collider.low.0[1]));
                proxy_min_z.push(pad_down_4ulp(p.collider.low.0[2]));
                proxy_max_x.push(pad_up_4ulp(p.collider.high.0[0]));
                proxy_max_y.push(pad_up_4ulp(p.collider.high.0[1]));
                proxy_max_z.push(pad_up_4ulp(p.collider.high.0[2]));
            }
        }

        for i in 0..n {
            s_lo[0] = s_lo[0].min(actor_min_x[i]);
            s_lo[1] = s_lo[1].min(actor_min_y[i]);
            s_lo[2] = s_lo[2].min(actor_min_z[i]);
            s_hi[0] = s_hi[0].max(actor_max_x[i]);
            s_hi[1] = s_hi[1].max(actor_max_y[i]);
            s_hi[2] = s_hi[2].max(actor_max_z[i]);
        }
        Self {
            scene_low: s_lo,
            scene_high: s_hi,
            actor_min_x: actor_min_x.into_boxed_slice(),
            actor_min_y: actor_min_y.into_boxed_slice(),
            actor_min_z: actor_min_z.into_boxed_slice(),
            actor_max_x: actor_max_x.into_boxed_slice(),
            actor_max_y: actor_max_y.into_boxed_slice(),
            actor_max_z: actor_max_z.into_boxed_slice(),
            proxy_min_x: proxy_min_x.into_boxed_slice(),
            proxy_min_y: proxy_min_y.into_boxed_slice(),
            proxy_min_z: proxy_min_z.into_boxed_slice(),
            proxy_max_x: proxy_max_x.into_boxed_slice(),
            proxy_max_y: proxy_max_y.into_boxed_slice(),
            proxy_max_z: proxy_max_z.into_boxed_slice(),
            body_proxy_base: body_proxy_base.into_boxed_slice(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Scene {
    transient_pose: bool,
    input: std::sync::Arc<Scene3d>,
    reference_fallback: bool,
    head_center: bool,
    floor_aim: Option<FloorAim>,
    pub(crate) weakpoint_aim: Option<f64>,
    pub(crate) miss_chance: f64,
    muzzle: Vec3,
    camera: Vec3,
    avatar_up: [f32; 4],
    reticles: [Reticle; 2],
    bodies: std::sync::Arc<Vec<Body>>,
    bounds: std::sync::Arc<Vec<BoundsNode>>,
    soa: std::sync::Arc<SceneSoA>,
    radial_neighbours: Option<crate::rules::space::Neighbours>,
    melee_gap: std::sync::Arc<Vec<(usize, f64, bool)>>,
    slam_distance: std::sync::Arc<Vec<f64>>,
    equipped_fire: Option<attachment::PreparedFire>,
    player_origin: Vec3,
    room_origin: Vec3,
    pub(crate) recoil_pitch_deg: f64,
    pub(crate) recoil_yaw_deg: f64,
    player_heading_xz: (f64, f64),
    player_scale: f64,
    aim_regime_default: u8,
    aim_regime_by_form: std::collections::BTreeMap<String, u8>,
}

#[derive(Debug, Clone)]
pub struct Melee3dLocomotion {
    pub pos: Vec3,
    pub action_origin: Vec3,
    pub heading_xz: (f64, f64),
    pub clip_cursor: Option<(u16, f32)>,
    pub shared_clip_hits: Vec<bool>,
    pub pet_clip_cursor: u32,
}

#[derive(Debug, Clone)]
pub struct Melee3dOutcome {
    pub hits: Vec<crate::rules::geometry::MeleeSweepHit>,
    pub player_pos: Vec3,
    pub flight: Flight,
}

/// Resolve named colliders before falling back to the head or torso slot.
#[wfsim_gas_macro::metered]
pub(crate) fn sweep_part<'a>(foe: &crate::target::Foe, parts: &'a [crate::target::BodyPart],
    hit: &crate::rules::geometry::MeleeSweepHit, ignore_head: bool) -> &'a crate::target::BodyPart {
    foe.body_part_for_proxy(hit.proxy, parts)
        .filter(|_| !ignore_head)
        .or_else(|| parts.iter().find(|p| p.is_head == (hit.part == 1 && !ignore_head)))
        .unwrap_or(&parts[0])
}

/// A floor-map aim selects an actor and may supply a point beside that actor.
#[derive(Debug, Clone, Copy)]
pub struct FloorAim {
    pub actor: usize,
    pub head_proxy: usize,
    pub body_proxy: usize,
    pub at: Option<crate::rules::space::Vec2>,
}

#[derive(Debug, Clone)]
struct Reticle {
    anchor: Vec3,
    direction: Vec3,
    hits: Vec<(usize, EyeAim)>,
    fallback: EyeAim,
}

#[derive(Debug, Clone)]
struct CcPoseGeometry {
    melee_proxies: Box<[crate::rules::geometry::EnemyProxyShape]>,
    min_32: [f32; 3],
    max_32: [f32; 3],
}

#[derive(Clone, Copy)]
enum PoseSource<'a> {
    Exact(&'a Scene),
    Translated(&'a Body),
    Fresh,
}

#[derive(Debug, Clone)]
struct Body {
    world: Affine,
    proxies: std::sync::Arc<[Prepared]>,
    radial_bounds: Option<radial_bounds::RadialBounds>,
    melee_proxies: std::sync::OnceLock<std::sync::Arc<[crate::rules::geometry::EnemyProxyShape]>>,
    melee_contact_r: f64,
    radial_proxy: Option<Collider>,
    can_lift_og0: bool,
    can_kd_og0: bool,
    resist_push_pull: bool,
    pose_idx: Option<u8>,
    stagger_cd_s: [f32; 2],
    hp_bucket_stagger: bool,
    impact_vip_escalation: bool,
    cold_slow_base: f32,
    low: Vec3,
    high: Vec3,
    root: Vec3,
    anchor: Vec3,
    center: [f32; 3],
    beam_attachment: (usize, Vec3),
}

#[wfsim_gas_macro::metered]
impl Prepared {
    fn sweep_shape(&self) -> crate::rules::geometry::EnemyProxyShape {
        let Self { proxy, collider, .. } = self;
        let (seg_a, seg_b, world_radius) = match proxy.shape {
            Shape::Box { half_extents: [hx, hy, hz] } => (
                proxy.world.point(Vec3([0., -hy, 0.])),
                proxy.world.point(Vec3([0., hy, 0.])),
                crate::rules::math::Portable::hypot_portable(hx, hz) * collider.scale,
            ),
            _ => {
                let (r, half) = proxy.shape.radius_and_half_height();
                (
                    proxy.world.point(Vec3([0., -half, 0.])),
                    proxy.world.point(Vec3([0., half, 0.])),
                    r * collider.scale,
                )
            }
        };
        crate::rules::geometry::EnemyProxyShape {
            cache_index: proxy.cache_index,
            part: proxy.part,
            shape: proxy.shape,
            inv_world: collider.inverse,
            seg_a,
            seg_b,
            world_radius,
            ray_enabled: proxy.ray_enabled,
        }
    }
}

#[wfsim_gas_macro::metered]
impl Body {
    fn sweep_shapes(&self) -> &[crate::rules::geometry::EnemyProxyShape] {
        self.melee_proxies.get_or_init(|| {
            self.proxies.iter().map(Prepared::sweep_shape).collect::<Vec<_>>().into()
        })
    }

    fn distance(&self, point: Vec3) -> f64 {
        let mut best = f64::INFINITY;
        for p in self.proxies.iter() {
            if p.proxy.ray_enabled {
                best = best.min(p.collider.distance(point));
                if best == 0.0 { break; }
            }
        }
        best
    }

    fn radial_distance(&self, point: Vec3) -> f64 {
        self.radial_proxy.as_ref().map_or_else(|| self.distance(point), |proxy| proxy.distance(point))
    }
}

#[derive(Debug, Clone)]
struct Prepared {
    proxy: Proxy,
    collider: Collider,
    center: Vec3,
}

#[derive(Debug, Clone, Copy)]
struct WaveSweep {
    resize: crate::model::WaveResize,
    inv_speed: f64,
    right: Vec3,
    up: Vec3,
}

#[derive(Debug, Clone, Copy)]
struct Ray {
    origin: Vec3,
    direction: Vec3,
    maximum: f64,
    width: f64,
    base_width: f64,
    wave: Option<WaveSweep>,
}

#[derive(Debug, Clone)]
struct BoundsNode {
    low: Vec3,
    high: Vec3,
    body: Option<usize>,
    escape: usize,
}

#[wfsim_gas_macro::metered]
impl BoundsNode {
    fn build(bodies: &[Body]) -> Vec<Self> {
        // Keep the direct scan for scenes too small to amortize the tree.
        if bodies.len() < 8 || bodies.iter().any(|body| {
            !(0..3).all(|i| body.low.0[i].is_finite() && body.high.0[i].is_finite()
                && body.low.0[i] <= body.high.0[i])
        }) {
            return Vec::new();
        }
        let mut indices = (0..bodies.len()).collect::<Vec<_>>();
        let mut nodes = Vec::with_capacity(bodies.len() * 2 - 1);
        Self::append(&mut nodes, &mut indices, bodies);
        nodes
    }

    // Depth-first layout skips a rejected subtree with a single index.
    fn append(nodes: &mut Vec<Self>, indices: &mut [usize], bodies: &[Body]) {
        let (mut low, mut high) = (bodies[indices[0]].low, bodies[indices[0]].high);
        for &index in &indices[1..] {
            for axis in 0..3 {
                low.0[axis] = low.0[axis].min(bodies[index].low.0[axis]);
                high.0[axis] = high.0[axis].max(bodies[index].high.0[axis]);
            }
        }
        let node = nodes.len();
        let body = (indices.len() == 1).then_some(indices[0]);
        nodes.push(Self { low, high, body, escape: node + 1 });
        if body.is_none() {
            let span = high.minus(low);
            let axis = (0..3).max_by(|&a, &b| span.0[a].total_cmp(&span.0[b])).unwrap();
            // Meter one key per body. The standard sort's comparison count varies by target.
            indices.sort_by_cached_key(|&i| {
                let center = bodies[i].low.0[axis] * 0.5 + bodies[i].high.0[axis] * 0.5;
                // Signed key with the same ordering as f64::total_cmp.
                let bits = center.to_bits() as i64;
                (bits ^ (((bits >> 63) as u64 >> 1) as i64), i)
            });
            let (left, right) = indices.split_at_mut(indices.len() / 2);
            Self::append(nodes, left, bodies);
            Self::append(nodes, right, bodies);
            nodes[node].escape = nodes.len();
        }
    }
}

#[wfsim_gas_macro::metered]
impl Ray {
    fn plain(origin: Vec3, direction: Vec3, maximum: f64, width: f64) -> Self {
        Self { origin, direction, maximum, width, base_width: width, wave: None }
    }

    fn with_wave(
        origin: Vec3,
        direction: Vec3,
        maximum: f64,
        base_width: f64,
        wave: Option<(crate::model::WaveResize, f64)>,
    ) -> Self {
        let Some((resize, speed)) = wave.filter(|&(_, v)| v.is_finite() && v > 0.) else {
            return Self::plain(origin, direction, maximum, base_width);
        };
        let box_diag = resize.box_half_extents_m.map_or(0., |[hx, hy, _]| {
            let (x, y) = (f64::from(hx), f64::from(hy));
            libm::sqrt(x * x + y * y)
        });
        let max_wave = f64::from(
            resize.initial_radius_m.max(resize.final_radius_m)
                + 0.5 * resize.initial_height_m.max(resize.final_height_m),
        )
        .max(box_diag);
        let right = Vec3([-direction.0[2], 0., direction.0[0]])
            .normalized()
            .unwrap_or(Vec3([1., 0., 0.]));
        let up = Vec3([
            right.0[1] * direction.0[2] - right.0[2] * direction.0[1],
            right.0[2] * direction.0[0] - right.0[0] * direction.0[2],
            right.0[0] * direction.0[1] - right.0[1] * direction.0[0],
        ])
        .normalized()
        .unwrap_or(Vec3([0., 1., 0.]));
        Self {
            origin,
            direction,
            maximum,
            width: base_width.max(max_wave),
            base_width,
            wave: Some(WaveSweep { resize, inv_speed: 1. / speed, right, up }),
        }
    }
}
#[derive(Debug, Clone)]
struct Collider {
    shape: Shape,
    inverse: Affine,
    scale: f64,
    low: Vec3,
    high: Vec3,
}

#[derive(Debug, Clone, Copy)]
struct BodyHit {
    body: usize,
    proxy: usize,
    part: u8,
    enter: f64,
    exit: f64,
}

#[wfsim_gas_macro::metered]
impl BodyHit {
    fn cmp_entry(&self, other: &Self) -> std::cmp::Ordering {
        self.enter.total_cmp(&other.enter).then(self.body.cmp(&other.body))
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Impact {
    pub body: usize,
    pub proxy: usize,
    pub part: u8,
    pub point: Vec3,
    pub exit: Vec3,
    pub seconds: f64,
    pub travel: f64,
    pub material: f64,
    pub remaining: f32,
    pub radial: bool,
    pub radial_distance: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Flight {
    pub muzzle: Vec3,
    pub camera: Vec3,
    pub basis_origin: Vec3,
    pub head_anchor: Vec3,
    pub aim_target: Vec3,
    pub direction: Vec3,
    pub steering_target: Option<usize>,
    pub impacts: Vec<Impact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blast_center: Option<Vec3>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub radial_impacts: Vec<Impact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beam_endpoint: Option<Vec3>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub beam_contacts: Vec<BeamContact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub redirects: Vec<Impact>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bends: Vec<SurfaceBend>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub detonations: Vec<DetonationTrace>,
    #[serde(skip)]
    pub(crate) stopped_at: Option<Vec3>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fire_origin: Option<FireOrigin>,
}

#[wfsim_gas_macro::metered]
impl Flight {
    /// Eye-based collision starts at the reticle basis; the attachment supplies the visual muzzle.
    pub(crate) fn physical_origin(&self, regime: u8) -> Vec3 {
        if regime == 1 { self.basis_origin } else { self.muzzle }
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct SurfaceBend {
    pub point: Vec3,
    pub normal: Vec3,
    pub direction: Vec3,
    pub travel: f64,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct DetonationTrace {
    pub point: Vec3,
    pub seconds: f64,
    pub travel: f64,
    pub body: Option<usize>,
    pub expired: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BeamContactKind {
    Radius,
    Acquired,
    Chain,
    Tendril,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct BeamContact {
    pub kind: BeamContactKind,
    pub from: Vec3,
    pub impact: Impact,
    pub share: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FlightTrace {
    pub time: f64,
    pub shot: Option<u32>,
    pub round: u32,
    pub flight: Flight,
}

#[wfsim_gas_macro::metered]
fn controller_radius(c: crate::model::Controller) -> f32 {
    c.radius.max(0.0025) * c.scale
}

#[wfsim_gas_macro::metered]
fn uniform_scale(m: Affine) -> Result<f64, String> {
    if !m.0.iter().all(|v| v.is_finite()) {
        return Err("nonfinite scene transform".into());
    }
    let axes = [Vec3([1., 0., 0.]), Vec3([0., 1., 0.]), Vec3([0., 0., 1.])].map(|v| m.direction(v));
    let scale = axes[0].length();
    if scale <= 0.
        || axes
            .iter()
            .any(|v| (v.length() / scale - 1.).abs() > 0.0001)
        || [(0, 1), (0, 2), (1, 2)]
            .iter()
            .any(|&(a, b)| axes[a].dot(axes[b]).abs() > scale * scale * 0.0001)
    {
        return Err("scene_3d requires rigid transforms with uniform positive scale".into());
    }
    Ok(scale)
}

#[wfsim_gas_macro::metered]
fn controller_segment(root: Vec3, c: crate::model::Controller) -> (f64, f64) {
    let radius = controller_radius(c);
    let inner = (c.height - 2. * c.radius.max(0.0025)).max(0.01) * c.scale;
    let low = root.0[1] + f64::from(radius + c.skin);
    (low, low + f64::from(inner))
}

#[wfsim_gas_macro::metered]
impl Collider {
    fn new(shape: Shape, world: Affine) -> Result<Self, String> {
        let scale = uniform_scale(world)?;
        let inverse = world.inverse().ok_or("singular model transform")?;
        Self::from_frame(shape, world, scale, inverse)
    }

    fn translated(base: &Prepared, parent: Affine, local: Affine) -> Result<(Affine, Self), String> {
        // Translation leaves the linear blocks of the composed frame and its inverse intact.
        // Recompute both origins in compose/inverse order to avoid accumulating roundoff.
        let translation = parent.point(Vec3([local.0[3], local.0[7], local.0[11]]));
        if !translation.0.iter().all(|v| v.is_finite()) {
            return Err("nonfinite scene transform".into());
        }
        let mut world = base.proxy.world;
        let mut inverse = base.collider.inverse;
        let back = inverse.direction(translation);
        for k in 0..3 {
            world.0[k * 4 + 3] = translation.0[k];
            inverse.0[k * 4 + 3] = -back.0[k];
        }
        Ok((world, Self::from_frame(base.proxy.shape, world, base.collider.scale, inverse)?))
    }

    fn from_frame(shape: Shape, world: Affine, scale: f64, inverse: Affine) -> Result<Self, String> {
        let (low, high) = match shape {
            Shape::Box { half_extents } => {
                if !half_extents.iter().all(|&h| h.is_finite() && h > 0.) {
                    return Err("invalid proxy dimensions".into());
                }
                let (mut low, mut high) = (Vec3([f64::INFINITY; 3]), Vec3([f64::NEG_INFINITY; 3]));
                for sx in [-1., 1.] {
                    for sy in [-1., 1.] {
                        for sz in [-1., 1.] {
                            let corner = world.point(Vec3([
                                sx * half_extents[0],
                                sy * half_extents[1],
                                sz * half_extents[2],
                            ]));
                            for i in 0..3 {
                                low.0[i] = low.0[i].min(corner.0[i]);
                                high.0[i] = high.0[i].max(corner.0[i]);
                            }
                        }
                    }
                }
                (low, high)
            }
            _ => {
                let (radius, half) = shape.radius_and_half_height();
                if !radius.is_finite() || !half.is_finite() || radius <= 0. || half < 0. {
                    return Err("invalid proxy dimensions".into());
                }
                let [a, b] = [-half, half].map(|y| world.point(Vec3([0., y, 0.])));
                let low = Vec3(std::array::from_fn(|i| a.0[i].min(b.0[i]) - radius * scale));
                let high = Vec3(std::array::from_fn(|i| a.0[i].max(b.0[i]) + radius * scale));
                (low, high)
            }
        };
        Ok(Self { shape, inverse, scale, low, high })
    }

    fn distance(&self, point: Vec3) -> f64 {
        let Vec3([x, y, z]) = self.inverse.point(point);
        match self.shape {
            Shape::Box { half_extents: [hx, hy, hz] } => {
                let offset = Vec3([x - x.clamp(-hx, hx), y - y.clamp(-hy, hy), z - z.clamp(-hz, hz)]);
                offset.length() * self.scale
            }
            _ => {
                let (radius, half) = self.shape.radius_and_half_height();
                let offset = Vec3([x, y - y.clamp(-half, half), z]);
                (offset.length() - radius).max(0.) * self.scale
            }
        }
    }

    fn contains_inset(&self, point: Vec3, inset_world: f64) -> bool {
        let Vec3([x, y, z]) = self.inverse.point(point);
        let inset = if self.scale > 1e-9 { inset_world / self.scale } else { 0.0 };
        match self.shape {
            Shape::Box { half_extents: [hx, hy, hz] } => {
                x.abs() <= (hx - inset).max(hx * 0.5)
                    && y.abs() <= (hy - inset).max(hy * 0.5)
                    && z.abs() <= (hz - inset).max(hz * 0.5)
            }
            _ => {
                let (radius, half) = self.shape.radius_and_half_height();
                let eff_r = (radius - inset).max(radius * 0.5);
                let offset = Vec3([x, y - y.clamp(-half, half), z]);
                offset.dot(offset) <= eff_r * eff_r
            }
        }
    }
}

#[wfsim_gas_macro::metered]
impl Scene {
    fn melee_reach(input: &Scene3d, root: Vec3, bodies: &[Body], aim: Option<FloorAim>) -> Vec<(usize, f64, bool)> {
        let (bottom, top) = controller_segment(root, input.player.controller);
        let player_radius = f64::from(controller_radius(input.player.controller));
        let aim_point = aim.map_or(bodies[0].root, |aim| {
            aim.at.map_or(bodies[aim.actor].root, |at| Vec3([at.x, root.0[1], at.y]))
        });
        let aim = aim_point.minus(root);
        let forward = Vec3([aim.0[0], 0., aim.0[2]]).normalized();
        let cone = libm::cos((crate::rules::space::MELEE_ARC_DEG * 0.5).to_radians());
        let mut reach: Vec<_> = bodies.iter().zip(&input.enemies).enumerate().map(|(index, (body, model))| {
            let delta = body.root.minus(root);
            let horizontal = Vec3([delta.0[0], 0., delta.0[2]]);
            let (other_bottom, other_top) = controller_segment(body.root, model.controller);
            let dy = (bottom - other_top).max(other_bottom - top).max(0.);
            let gap = (libm::sqrt(horizontal.dot(horizontal) + dy * dy)
                - player_radius - f64::from(controller_radius(model.controller))).max(0.);
            let in_arc = forward.is_none_or(|f| {
                crate::rules::space::within(horizontal.length() * cone, horizontal.dot(f))
            });
            (index, gap, in_arc)
        }).collect();
        reach[1..].sort_by_cached_key(|&(i, gap, _)| (gap.to_bits(), i));
        reach
    }

    pub(crate) fn aimed_melee_gap(&self) -> f64 {
        self.melee_gap[0].1
    }

    pub(crate) fn melee_contacts(&self, reach: f64, all_around: bool) -> Vec<usize> {
        std::iter::once(0)
            .chain(self.melee_gap[1..].iter().take_while(|(_, gap, _)| crate::rules::space::within(*gap, reach))
                .filter(|(_, _, in_arc)| all_around || *in_arc)
                .map(|(index, _, _)| *index))
            .collect()
    }

    pub(crate) fn melee_gap_entries(&self) -> &[(usize, f64, bool)] {
        &self.melee_gap
    }

    pub(crate) fn player_forward_xz(&self) -> (f64, f64) {
        self.player_heading_xz
    }

    pub(crate) fn melee_blast_distance(&self, at: crate::rules::space::Detonation, body: usize) -> f64 {
        let world = self.input.player.world.0;
        if at.height_m == 0. && at.at.x == world[3] && at.at.y == world[11] {
            return self.slam_distance[body];
        }
        let origin = Vec3([at.at.x, world[7] + at.height_m, at.at.y]);
        self.distance_to_radial_body(origin, body)
    }

    pub fn input(&self) -> &Scene3d {
        &self.input
    }
    /// The explicit unoccupied point chosen on the arena floor.
    pub(crate) fn aimed_ground_point(&self) -> Option<Vec3> {
        let at = self.floor_aim?.at?;
        Some(Vec3([at.x, self.room_origin.0[1], at.y]))
    }

    pub fn muzzle(&self) -> Vec3 {
        self.muzzle
    }
    pub fn camera(&self) -> Vec3 {
        self.camera
    }
    pub fn new(input: Scene3d, count: usize) -> Result<Self, String> {
        Self::prepare(input, count, false, None)
    }

    /// Standing target drills hold the unobstructed head proxy center.
    pub fn new_standing(input: Scene3d, count: usize) -> Result<Self, String> {
        Self::prepare(input, count, true, None)
    }

    pub fn new_standing_aimed(input: Scene3d, count: usize, aim: Option<FloorAim>) -> Result<Self, String> {
        Self::prepare(input, count, true, aim)
    }

    fn prepare(input: Scene3d, count: usize, head_center: bool, aim: Option<FloorAim>) -> Result<Self, String> {
        Self::prepare_internal(input, count, head_center, aim, 128, None, false)
    }

    fn validate_frames(input: &Scene3d) -> Result<(), String> {
        for m in std::iter::once(&input.player.world)
            .chain(input.player.bones.iter())
            .chain([&input.player.muzzle.local, &input.camera.local])
        {
            uniform_scale(*m)?;
        }
        for (world, c) in std::iter::once((input.player.world, input.player.controller))
            .chain(input.enemies.iter().map(|e| (e.world, e.controller)))
        {
            let scale = uniform_scale(world)?;
            if (scale / f64::from(c.scale) - 1.).abs() > 0.0001 {
                return Err("controller and avatar world scale must agree".into());
            }
        }
        for c in std::iter::once(input.player.controller)
            .chain(input.enemies.iter().map(|b| b.controller))
        {
            if ![c.height, c.radius, c.skin, c.scale]
                .iter()
                .all(|v| v.is_finite())
                || c.height <= 0.
                || c.radius <= 0.
                || c.skin < 0.
                || c.scale <= 0.
            {
                return Err("invalid scene_3d controller dimensions".into());
            }
        }
        Ok(())
    }

    fn prepare_internal(
        mut input: Scene3d, count: usize, head_center: bool, aim: Option<FloorAim>,
        proxy_limit: usize, reuse: Option<&[PoseSource<'_>]>, seek_exposed_weakpoint: bool,
    ) -> Result<Self, String> {
        if input.health_orbs.iter().any(|orb| orb.position.0.iter().any(|n| !n.is_finite()) ||
            !orb.at.is_finite() || orb.at<0. || !orb.health.is_finite() || orb.health<=0.) {
            return Err("health_orbs requires finite positions, nonnegative times and positive healing".into());
        }
        if input
            .inkblot_hits
            .iter()
            .any(|hit| !hit.at.is_finite() || hit.at < 0. || hit.body >= count)
        {
            return Err("inkblot_hits needs a finite nonnegative time and an existing body".into());
        }
        input.inkblot_hits.sort_by(|a, b| a.at.total_cmp(&b.at));
        if input.cover.iter().any(|wall| {
            wall.center.0.iter().any(|c| !c.is_finite()) || wall.half_extents.iter().any(|d| !d.is_finite() || *d <= 0.)
        }) {
            return Err("cover needs a finite center and positive half extents".into());
        }
        if input.recoil.is_some_and(|r| {
            !r.kick_deg.is_finite()
                || !r.recovery_deg_per_second.is_finite()
                || r.kick_deg < 0.
                || r.recovery_deg_per_second < 0.
        }) {
            return Err("recoil needs nonnegative finite kick and recovery".into());
        }
        if input
            .player_travel
            .is_some_and(|travel| travel.velocity_mps.0.iter().any(|v| !v.is_finite()))
        {
            return Err("player_travel needs a finite XYZ velocity".into());
        }
        if input.reticle_updates.iter().any(|k| !k.at.is_finite() || k.at < 0.0 || k.point.0.iter().any(|v| !v.is_finite()))
            || input.reticle_updates.windows(2).any(|pair| pair[0].at >= pair[1].at) {
            return Err("reticle_updates needs finite points and strictly increasing times".into());
        }
        if input.incoming_fire.iter().any(|ray| !ray.at.is_finite() || ray.at < 0.0 ||
            !ray.radius_m.is_finite() || ray.radius_m < 0.0 ||
            ray.from.0.iter().chain(ray.to.0.iter()).any(|p| !p.is_finite())) {
            return Err("incoming_fire needs a finite time, segment and nonnegative radius".into());
        }
        let velocities = &input.ballistic_target_velocities_mps;
        if !velocities.is_empty() && (velocities.len() != count || velocities.iter().any(|v| v.0.iter().any(|n| !n.is_finite()))) {
            return Err("ballistic_target_velocities_mps needs one finite XYZ vector per enemy".into());
        }
        if input.projectile_wall_half_extents_m.is_some_and(|v| v.iter().any(|m| !m.is_finite() || *m <= 0.0)) {
            return Err("projectile wall half extents must be finite and positive".into());
        }
        if input.enemies.len() != count || count == 0 || count > 625 {
            return Err("scene_3d needs one model per arena enemy (maximum 625)".into());
        }
        if !(0.001..=0.1).contains(&input.frame_seconds)
            || !(0.01..=10.0).contains(&input.maximum_flight_seconds)
        {
            return Err("scene_3d frame/flight duration is out of bounds".into());
        }
        if input.guided_updates.len() > 10_000 {
            return Err("scene_3d supports up to 10,000 supplied projectile updates".into());
        }
        if input.player.reload_throw_bone.is_some_and(|bone| bone >= input.player.bones.len()) {
            return Err("scene_3d reload throw bone is outside the supplied pose".into());
        }
        if input.player.bones.is_empty()
            || input.player.bones.len() > 4096
            || !input.reference_point.0.iter().all(|v| v.is_finite())
        {
            return Err("scene_3d needs finite reference state and 1..4096 player bones".into());
        }
        // A pose update only translates enemies and replaces their local proxies.
        // The player and controller frames have already passed validation.
        if reuse.is_none() {
            Self::validate_frames(&input)?;
        } else if input.enemies.iter().any(|e| !e.world.0.iter().all(|v| v.is_finite())) {
            return Err("nonfinite scene transform".into());
        }
        let root = input.player.world.point(Vec3([0.; 3]));
        if !matches!(input.placement, Placement::Supplied) {
            let old = input.enemies[0].world.point(Vec3([0.; 3]));
            for world in [input.player.world, input.enemies[0].world] {
                let up = world
                    .direction(Vec3([0., 1., 0.]))
                    .normalized()
                    .ok_or("invalid controller up")?;
                if up.minus(Vec3([0., 1., 0.])).length() > 0.0001 {
                    return Err("automatic placement requires upright controllers".into());
                }
            }
            if matches!(input.placement, Placement::Contact) {
                if (old.0[1] - root.0[1]).abs() > 1e-6 {
                    return Err("contact/distance placement currently requires upright controllers on one floor".into());
                }
                let a = controller_segment(root, input.player.controller);
                let b = controller_segment(old, input.enemies[0].controller);
                if a.0.max(b.0) > a.1.min(b.1) {
                    return Err(
                        "automatic contact requires overlapping controller inner segments".into(),
                    );
                }
            }
            let distance = match input.placement {
                Placement::Contact => f64::from(
                    (controller_radius(input.player.controller)
                        + controller_radius(input.enemies[0].controller))
                        + input.player.controller.skin,
                ),
                Placement::CenterDistance { distance } if distance.is_finite() && distance > 0. => {
                    distance
                }
                _ => return Err("invalid center distance".into()),
            };
            let delta = old.minus(root);
            let horizontal = Vec3([delta.0[0], 0., delta.0[2]])
                .normalized()
                .ok_or("placement needs a facing direction")?;
            let floor_root = Vec3([root.0[0], old.0[1], root.0[2]]);
            let at = floor_root.along(horizontal, distance);
            let shift = at.minus(old);
            for body in &mut input.enemies {
                for i in 0..3 {
                    body.world.0[i * 4 + 3] += shift.0[i];
                }
            }
        }
        let mount = |m: &crate::model::Mount| -> Result<Affine, String> {
            let bone = input
                .player
                .bones
                .get(m.bone)
                .ok_or("player mount bone is missing")?;
            Ok(input.player.world.compose(*bone).compose(m.local))
        };
        let muzzle = mount(&input.player.muzzle)?.point(Vec3([0.; 3]));
        let camera = mount(&input.camera)?;
        let equipped_fire = input.player.equipped_fire.as_ref()
            .map(|equipment| attachment::PreparedFire::new(equipment, mount))
            .transpose()?;
        let player_radius_m = f64::from(controller_radius(input.player.controller));
        let player_skin_m = f64::from(input.player.controller.skin);
        let mut bodies = Vec::with_capacity(count);
        for (index, body) in input.enemies.iter().enumerate() {
            let translated = match reuse.map(|sources| sources[index]) {
                Some(PoseSource::Exact(scene)) => {
                    bodies.push(scene.bodies[index].clone());
                    continue;
                }
                Some(PoseSource::Translated(base)) => Some(base),
                _ => None,
            };
            if !body
                .candidate_anchor
                .0
                .iter()
                .chain(&body.steering_center.0)
                .all(|v| v.is_finite())
            {
                return Err("nonfinite scene target state".into());
            }
            if body.proxies.is_empty() || body.proxies.len() > proxy_limit {
                return Err("scene body needs 1..128 posed proxies".into());
            }
            let (mut low, mut high) = (Vec3([f64::INFINITY; 3]), Vec3([f64::NEG_INFINITY; 3]));
            let mut proxies = Vec::with_capacity(body.proxies.len());
            for (slot, source) in body.proxies.iter().enumerate() {
                let mut proxy = source.clone();
                let collider = if let Some(base) = translated {
                    let (world, collider) = Collider::translated(&base.proxies[slot], body.world, source.world)?;
                    proxy.world = world;
                    collider
                } else {
                    proxy.world = body.world.compose(source.world);
                    Collider::new(proxy.shape, proxy.world)?
                };
                for i in 0..3 {
                    low.0[i] = low.0[i].min(collider.low.0[i]);
                    high.0[i] = high.0[i].max(collider.high.0[i]);
                }
                let center = proxy.world.point(Vec3([0.; 3]));
                proxies.push(Prepared { proxy, collider, center });
            }
            let radial_proxy = body.radial_proxy.map(|p| {
                Collider::new(p.shape, body.world.compose(p.local))
            }).transpose()?;
            let melee_contact_r = player_radius_m
                + f64::from(controller_radius(body.controller))
                + player_skin_m;
            let erules = body
                .enemy_id
                .as_deref()
                .and_then(crate::data::unified_3d::enemy_rules);
            let can_lift_og0 = erules.map_or(true, |r| r.lift_og0);
            let can_kd_og0 = erules.map_or(true, |r| r.kd_og0);
            let resist_push_pull = erules.is_some_and(|r| r.resist_push_pull);
            let pose_idx = erules.and_then(|r| r.pose_idx);
            let stagger_cd_s = erules.map_or([0.0, 0.0], |r| r.stagger_cd_s);
            let hp_bucket_stagger = erules.is_some_and(|r| r.hp_bucket_stagger);
            let impact_vip_escalation = erules.is_some_and(|r| r.impact_vip_escalation);
            let cold_slow_base = erules.map_or(0.50, |r| r.cold_slow_base);
            let center = body.world.point(body.steering_center).0.map(|v| v as f32);
            let posed = Vec3(center.map(f64::from));
            let beam_attachment = proxies.iter()
                .filter(|p| p.proxy.ray_enabled && p.proxy.part != 1)
                .min_by(|a, b| a.center.minus(posed).length().total_cmp(&b.center.minus(posed).length()))
                .map_or((0, posed), |p| (p.proxy.cache_index, p.center));
            let melee_proxies = std::sync::OnceLock::new();
            if reuse.is_none() {
                let _ = melee_proxies.set(proxies.iter().map(Prepared::sweep_shape).collect::<Vec<_>>().into());
            }
            bodies.push(Body {
                world: body.world,
                radial_bounds: radial_bounds::RadialBounds::prepare(&proxies),
                proxies: proxies.into(),
                melee_proxies,
                melee_contact_r,
                radial_proxy,
                can_lift_og0,
                can_kd_og0,
                resist_push_pull,
                pose_idx,
                stagger_cd_s,
                hp_bucket_stagger,
                impact_vip_escalation,
                cold_slow_base,
                low,
                high,
                root: body.world.point(Vec3([0.; 3])),
                anchor: body.world.point(body.candidate_anchor),
                center,
                beam_attachment,
            });
        }
        for i in [input.head_proxy, input.body_proxy] {
            if !bodies[0].proxies.iter().any(|p| p.proxy.cache_index == i) {
                return Err("aimed model is missing the selected aim proxy".into());
            }
        }
        if input.preselected_target.is_some_and(|i| i >= count) {
            return Err("launch target is outside scene".into());
        }
        if let Some(aim) = aim {
            if aim.at.is_some_and(|at| !at.x.is_finite() || !at.y.is_finite())
                || bodies.get(aim.actor).is_none_or(|body| {
                    [aim.head_proxy, aim.body_proxy].iter().any(|index| {
                        !body.proxies.iter().any(|p| p.proxy.cache_index == *index)
                    })
                })
            {
                return Err("invalid floor aim or missing aim proxy".into());
            }
        }
        let bounds = if reuse.is_some() && count <= 64 { Vec::new() } else { BoundsNode::build(&bodies) };
        let soa = SceneSoA::build(&bodies, reuse);
        let fire_pos = equipped_fire
            .as_ref()
            .and_then(attachment::PreparedFire::primary_position)
            .unwrap_or(muzzle);
        let (reticles, avatar_up) = Self::prepare_reticles(
            &input, camera, fire_pos, &bodies, &bounds, Some(&soa), head_center, aim, seek_exposed_weakpoint,
        );
        let melee_gap = Self::melee_reach(&input, root, &bodies, aim);
        let slam_distance = bodies.iter().enumerate().map(|(i, body)| {
            match reuse.map(|sources| sources[i]) {
                Some(PoseSource::Exact(scene)) => scene.slam_distance[i],
                _ => body.radial_distance(root),
            }
        }).collect();
        let aim_pt = aim.map_or(bodies[0].root, |a| {
            a.at.map_or(bodies[a.actor].root, |at| Vec3([at.x, root.0[1], at.y]))
        });
        let player_heading_xz = Vec3([aim_pt.0[0] - root.0[0], 0., aim_pt.0[2] - root.0[2]])
            .normalized()
            .map_or_else(
                || {
                    let fwd = input.player.world.direction(Vec3([0., 0., 1.]));
                    Vec3([fwd.0[0], 0., fwd.0[2]])
                        .normalized()
                        .map_or((0., 1.), |v| (v.0[0], v.0[2]))
                },
                |v| (v.0[0], v.0[2]),
            );
        let player_scale = f64::from(input.player.controller.scale);
        let mut scene = Self {
            transient_pose: reuse.is_some(),
            input: std::sync::Arc::new(input),
            reference_fallback: false,
            head_center,
            floor_aim: aim,
            weakpoint_aim: None,
            miss_chance: 0.,
            muzzle,
            camera: camera.point(Vec3([0.; 3])),
            avatar_up,
            reticles,
            bodies: std::sync::Arc::new(bodies),
            bounds: std::sync::Arc::new(bounds),
            soa: std::sync::Arc::new(soa),
            radial_neighbours: None,
            melee_gap: std::sync::Arc::new(melee_gap),
            slam_distance: std::sync::Arc::new(slam_distance),
            equipped_fire,
            player_origin: root,
            room_origin: root,
            recoil_pitch_deg: 0.,
            recoil_yaw_deg: 0.,
            player_heading_xz,
            player_scale,
            aim_regime_default: 0,
            aim_regime_by_form: std::collections::BTreeMap::new(),
        };
        // The table depends only on the prepared pose. Bound retained rows for large explicit scenes.
        // Transient poses use live distances. A caller needing the table can build it on demand.
        if reuse.is_none() && (2..=64).contains(&count) {
            scene.radial_neighbours = Some(scene.compute_3d_neighbours());
        }
        Ok(scene)
    }

    pub fn using_reference_fallback(&self) -> bool {
        self.reference_fallback
    }

    pub fn with_reference_fallback(mut self) -> Self {
        self.reference_fallback = true;
        self
    }

    pub fn with_aim_regimes(
        mut self,
        default_regime: u8,
        by_form: std::collections::BTreeMap<String, u8>,
    ) -> Self {
        self.aim_regime_default = default_regime;
        self.aim_regime_by_form = by_form;
        self
    }

    pub fn active_aim_regime(&self, form_id: Option<&str>) -> u8 {
        form_id
            .and_then(|f| self.aim_regime_by_form.get(f).copied())
            .unwrap_or(self.aim_regime_default)
    }

    pub fn reference_wielder(&self) -> Self {
        let mut scene = self.clone();
        std::sync::Arc::make_mut(&mut scene.input).player.equipped_fire = None;
        scene.equipped_fire = None;
        scene
    }

    /// Lightweight yaw-rotated view of the same scene aimed at `bodies[target_idx]`,
    /// targeting its live body proxy for body shots and live head proxy for weak-point shots.
    pub(crate) fn with_aimed_body(&self, target_idx: usize) -> Self {
        let mut scene = self.clone();
        let Some(body) = self.bodies.get(target_idx) else {
            return scene;
        };
        let body_proxy_id = self.floor_aim.map_or(self.input.body_proxy, |a| a.body_proxy);
        let head_proxy_id = self.floor_aim.map_or(self.input.head_proxy, |a| a.head_proxy);
        let body_anchor = body
            .proxies
            .iter()
            .find(|p| p.proxy.cache_index == body_proxy_id)
            .or_else(|| body.proxies.iter().find(|p| p.proxy.ray_enabled && p.proxy.part == 0))
            .map_or_else(|| Vec3(body.center.map(f64::from)), |p| p.center);
        let head_anchor = body
            .proxies
            .iter()
            .find(|p| p.proxy.cache_index == head_proxy_id)
            .or_else(|| body.proxies.iter().find(|p| p.proxy.ray_enabled && p.proxy.part == 1))
            .map_or(body.anchor, |p| p.center);
        let (hx0, hz0) = self.player_heading_xz;
        let dx = body.root.0[0] - self.player_origin.0[0];
        let dz = body.root.0[2] - self.player_origin.0[2];
        let (hx1, hz1) = Vec3([dx, 0., dz])
            .normalized()
            .map_or((hx0, hz0), |v| (v.0[0], v.0[2]));
        let cos_a = (hx0 * hx1 + hz0 * hz1).clamp(-1.0, 1.0);
        let sin_a = (hz0 * hx1 - hx0 * hz1).clamp(-1.0, 1.0);
        let ox = self.player_origin.0[0];
        let oz = self.player_origin.0[2];
        let yaw = Affine([
            cos_a, 0.0, sin_a, ox - ox * cos_a - oz * sin_a,
            0.0, 1.0, 0.0, 0.0,
            -sin_a, 0.0, cos_a, oz + ox * sin_a - oz * cos_a,
        ]);
        scene.camera = yaw.point(self.camera);
        scene.muzzle = yaw.point(self.muzzle);
        scene.equipped_fire = self.equipped_fire.as_ref().map(|f| f.rotated_yaw(yaw));
        scene.player_heading_xz = (hx1, hz1);
        let ref_pt = yaw.point(self.input.reference_point);
        let avatar_fwd = Vec3([hx1, 0., hz1]);
        let make_reticle = |pt: Vec3| {
            let cam_fwd = pt
                .minus(scene.camera)
                .normalized()
                .unwrap_or(avatar_fwd);
            let fallback = eye_aim(
                scene.camera.0.map(|v| v as f32),
                cam_fwd.0.map(|v| v as f32),
                pt.0.map(|v| v as f32),
                ref_pt.0.map(|v| v as f32),
                avatar_fwd.0.map(|v| v as f32),
                self.avatar_up,
            );
            Reticle {
                anchor: pt,
                direction: cam_fwd,
                hits: Vec::new(),
                fallback,
            }
        };
        scene.reticles = [make_reticle(body_anchor), make_reticle(head_anchor)];
        scene
    }

    pub fn with_shooting_policy(mut self, weakpoint_aim: Option<f64>, miss_chance: f64) -> Self {
        self.weakpoint_aim = weakpoint_aim;
        self.miss_chance = miss_chance;
        if weakpoint_aim.is_some_and(|w| w > 0.0) {
            self.refresh_weakpoint_reticle();
        }
        self
    }

    fn refresh_weakpoint_reticle(&mut self) {
        let Ok(camera) = (|| -> Result<Affine, String> {
            let m = &self.input.camera;
            let bone = self.input.player.bones.get(m.bone).ok_or("missing camera bone")?;
            Ok(self.input.player.world.compose(*bone).compose(m.local))
        })() else {
            return;
        };
        let fire_pos = self
            .equipped_fire
            .as_ref()
            .and_then(attachment::PreparedFire::primary_position)
            .unwrap_or(self.muzzle);
        let (reticles, _) = Self::prepare_reticles(
            &self.input,
            camera,
            fire_pos,
            &self.bodies,
            &self.bounds,
            Some(&self.soa),
            self.head_center,
            self.floor_aim,
            true,
        );
        self.reticles = reticles;
    }

    pub(crate) fn with_attached_proxies(&self, extra: impl Iterator<Item = (usize, Proxy)>) -> Option<Self> {
        let mut extra = extra.peekable();
        extra.peek()?;
        let mut input = (*self.input).clone();
        for (index, mut proxy) in extra {
            let host = input.enemies.get_mut(index)?;
            proxy.world = host.world.inverse()?.compose(proxy.world);
            host.proxies.push(proxy);
        }
        self.rebuild_pose(input)
    }

    pub(crate) fn with_target_speeds(&self, factors: &[f64]) -> Option<Self> {
        let mut input = (*self.input).clone();
        input.placement = Placement::Supplied;
        for (v, factor) in input.ballistic_target_velocities_mps.iter_mut().zip(factors) {
            v.0 = v.0.map(|n| n * factor);
        }
        self.rebuild_pose(input)
    }

    pub(crate) fn with_player_offset(&self, offset: Vec3) -> Option<Self> {
        let mut input = (*self.input).clone();
        input.placement = Placement::Supplied;
        for (axis, delta) in offset.0.into_iter().enumerate() {
            input.player.world.0[axis * 4 + 3] += delta;
        }
        input.reference_point = input.reference_point.along(offset, 1.);
        self.rebuild_pose(input)
    }

    pub(crate) fn with_offsets(&self, offsets: &[Vec3]) -> Option<Self> {
        self.with_offsets_and_poses(offsets, &[])
    }

    pub fn with_offsets_and_poses(&self, offsets: &[Vec3], poses: &[u8]) -> Option<Self> {
        let scene = self.update_pose(offsets, poses, None)?;
        for body in scene.bodies.iter() {
            body.sweep_shapes();
        }
        Some(scene)
    }

    pub(crate) fn update_pose(
        &self,
        offsets: &[Vec3],
        poses: &[u8],
        previous: Option<(&Self, &[Vec3], &[u8])>,
    ) -> Option<Self> {
        self.prepare_pose(offsets, poses, previous, None)
    }

    /// Consume an exclusive cached pose. Prepared geometry remains readable
    /// after moving out the model list, including when preparation fails.
    pub(crate) fn recycle_pose(
        &self, offsets: &[Vec3], poses: &[u8], prior: &mut Self, shifts: &[Vec3], states: &[u8],
    ) -> Option<Self> {
        let enemies = std::mem::take(&mut std::sync::Arc::make_mut(&mut prior.input).enemies);
        let mut input = (*prior.input).clone();
        input.enemies = enemies;
        self.prepare_pose(offsets, poses, Some((prior, shifts, states)), Some(input))
    }

    fn prepare_pose(
        &self, offsets: &[Vec3], poses: &[u8], previous: Option<(&Self, &[Vec3], &[u8])>,
        recycled: Option<Scene3d>,
    ) -> Option<Self> {
        let recycling = recycled.is_some();
        let mut input = recycled.unwrap_or_else(|| (*self.input).clone());
        input.placement = Placement::Supplied;
        let mut sources = Vec::with_capacity(input.enemies.len());
        for (bi, body) in input.enemies.iter_mut().enumerate() {
            let st = poses.get(bi).copied().unwrap_or(0);
            if let Some((prior, shifts, states)) = previous.filter(|_| recycling) {
                if shifts.get(bi) == offsets.get(bi) && states.get(bi) == poses.get(bi) {
                    sources.push(PoseSource::Exact(prior));
                    continue;
                }
                let original = &self.input.enemies[bi];
                body.world = original.world;
                if states.get(bi) != Some(&st)
                    && states.get(bi).is_some_and(|s| crate::data::unified_3d::is_reaction_pose(*s))
                {
                    for (proxy, base) in body.proxies.iter_mut().zip(&original.proxies) {
                        proxy.world = base.world;
                    }
                }
            }
            if st == 0 && offsets.get(bi).is_none_or(|v| v.0 == [0.; 3]) {
                sources.push(PoseSource::Exact(self));
                continue;
            }
            if let Some((prior, shifts, states)) = previous.filter(|_| !recycling) {
                if shifts.get(bi) == offsets.get(bi) && states.get(bi) == poses.get(bi) {
                    body.clone_from(&prior.input.enemies[bi]);
                    sources.push(PoseSource::Exact(prior));
                    continue;
                }
            }
            if let Some(offset) = offsets.get(bi) {
                for (axis, delta) in offset.0.into_iter().enumerate() {
                    body.world.0[axis * 4 + 3] += delta;
                }
            }
            if !crate::data::unified_3d::is_reaction_pose(st) {
                sources.push(PoseSource::Translated(&self.bodies[bi]));
                continue;
            }
            if let Some((prior, _, states)) = previous {
                if states.get(bi) == Some(&st) {
                    if !recycling {
                        body.proxies.clone_from_slice(&prior.input.enemies[bi].proxies);
                    }
                    sources.push(PoseSource::Translated(&prior.bodies[bi]));
                    continue;
                }
            }
            sources.push(PoseSource::Fresh);
            let Some(locals) = crate::data::unified_3d::enemy_reaction_pose_proxies(
                self.bodies[bi].pose_idx,
                st,
                &self.input.enemies[bi].proxies,
            ) else { continue };
            if locals.len() == body.proxies.len() {
                for (proxy, local_mat) in body.proxies.iter_mut().zip(locals) {
                    proxy.world = local_mat;
                }
            }
        }
        self.rebuild_reusing(input, Some(&sources))
    }

    fn rebuild_pose(&self, input: Scene3d) -> Option<Self> {
        self.rebuild_reusing(input, None)
    }

    fn rebuild_reusing(&self, input: Scene3d, sources: Option<&[PoseSource<'_>]>) -> Option<Self> {
        let mut scene = Self::prepare_internal(input, self.bodies.len(), self.head_center, self.floor_aim,
            128 + crate::formation::MAX_COMBATANTS, sources, self.weakpoint_aim.is_some_and(|w| w > 0.)).ok()?;
        scene.room_origin = self.room_origin;
        scene.reference_fallback = self.reference_fallback;
        scene.weakpoint_aim = self.weakpoint_aim;
        scene.miss_chance = self.miss_chance;
        scene.aim_regime_default = self.aim_regime_default;
        scene.aim_regime_by_form.clone_from(&self.aim_regime_by_form);
        Some(scene)
    }

    pub(crate) fn attachment_frame(&self, index: usize, proxy: usize) -> Option<crate::rules::geometry::Affine> {
        self.bodies.get(index)?.proxies.iter().find(|p| p.proxy.cache_index == proxy).map(|p| p.proxy.world)
    }

    pub fn root(&self, index: usize) -> Vec3 {
        self.bodies[index].root
    }

    /// Three-dimensional world AABB midpoint (`Entity::GetCenter`), used by
    /// corpse-explosion upgrades (`Acid Shells`, `Thermagnetic Shells`, `Vulcan Blitz`, `Combustion Beam`).
    pub fn body_aabb_center(&self, index: usize) -> Vec3 {
        let b = &self.bodies[index];
        Vec3([
            0.5 * (b.low.0[0] + b.high.0[0]),
            0.5 * (b.low.0[1] + b.high.0[1]),
            0.5 * (b.low.0[2] + b.high.0[2]),
        ])
    }

    /// Live 3D radial status origin on `index` for `part` (`0 = TORSO`, `1 = HEAD`, `6 = ANY_PART` AABB center).
    pub fn body_part_origin(&self, index: usize, part: u8) -> Vec3 {
        if part >= 6 {
            return self.body_aabb_center(index);
        }
        let b = &self.bodies[index];
        b.proxies
            .iter()
            .find(|p| p.proxy.ray_enabled && p.proxy.part == part)
            .map_or_else(|| self.body_aabb_center(index), |p| p.center)
    }

    /// Nearest ray-enabled hit proxy `(cache_index, part)` on `recipient` to world point `origin`
    /// (3D Euclidean, matching `DamageController::FindClosestHitProxy`).
    pub fn nearest_proxy_to(&self, origin: Vec3, recipient: usize) -> (usize, u8) {
        let Some(b) = self.bodies.get(recipient) else {
            return (0, 0);
        };
        let pick = |only_ray: bool| {
            b.proxies
                .iter()
                .filter(|p| !only_ray || p.proxy.ray_enabled)
                .map(|p| {
                    let d = p.center.minus(origin);
                    ((p.proxy.cache_index, p.proxy.part), d.dot(d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(hit, _)| hit)
        };
        pick(true).or_else(|| pick(false)).unwrap_or((0, 0))
    }

    /// Exact surface distance from world `point` to a uniformly scaled rigid proxy `world`.
    #[inline]
    fn rigid_proxy_distance(point: Vec3, shape: Shape, world: Affine) -> f64 {
        let m = world.0;
        let dx = point.0[0] - m[3];
        let dy = point.0[1] - m[7];
        let dz = point.0[2] - m[11];
        let scale_sq = (m[0] * m[0] + m[4] * m[4] + m[8] * m[8]).max(1e-18);
        let inv_sq = 1.0 / scale_sq;
        let scale = libm::sqrt(scale_sq);
        let x = (m[0] * dx + m[4] * dy + m[8] * dz) * inv_sq;
        let y = (m[1] * dx + m[5] * dy + m[9] * dz) * inv_sq;
        let z = (m[2] * dx + m[6] * dy + m[10] * dz) * inv_sq;
        match shape {
            Shape::Box { half_extents: [hx, hy, hz] } => {
                let offset = Vec3([x - x.clamp(-hx, hx), y - y.clamp(-hy, hy), z - z.clamp(-hz, hz)]);
                offset.length() * scale
            }
            _ => {
                let (radius, half) = shape.radius_and_half_height();
                let offset = Vec3([x, y - y.clamp(-half, half), z]);
                (offset.length() - radius).max(0.0) * scale
            }
        }
    }

    #[inline]
    fn shifted_body_world(&self, index: usize, offset: Vec3) -> Affine {
        let mut w = self.bodies[index].world;
        w.0[3] += offset.0[0];
        w.0[7] += offset.0[1];
        w.0[11] += offset.0[2];
        w
    }

    /// Zero-allocation single-body posed surface distance and nearest ray-enabled proxy `(dist, cache_index, part)`.
    #[wfsim_gas_macro::metered]
    pub fn distance_and_nearest_proxy_posed(
        &self,
        origin: Vec3,
        index: usize,
        offset: Vec3,
        pose_code: u8,
    ) -> (f64, usize, u8) {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            let local = origin.minus(offset);
            let dist = self.distance_to_body(local, index);
            let (proxy, part) = self.nearest_proxy_to(local, index);
            return (dist, proxy, part);
        }
        let Some(body) = self.bodies.get(index) else {
            return (f64::INFINITY, 0, 0);
        };
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut best_dist = f64::INFINITY;
        let mut best_ray_sq = f64::INFINITY;
        let mut best_ray: Option<(usize, u8)> = None;
        let mut best_any_sq = f64::INFINITY;
        let mut best_any: Option<(usize, u8)> = None;
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                let src = &standing[slot];
                let world_mat = body_world.compose(local_mat);
                let center = Vec3([world_mat.0[3], world_mat.0[7], world_mat.0[11]]);
                let d = center.minus(origin);
                let sq = d.dot(d);
                if sq < best_any_sq {
                    best_any_sq = sq;
                    best_any = Some((src.cache_index, src.part));
                }
                if src.ray_enabled {
                    if sq < best_ray_sq {
                        best_ray_sq = sq;
                        best_ray = Some((src.cache_index, src.part));
                    }
                    if best_dist > 0.0 {
                        let sd = Self::rigid_proxy_distance(origin, src.shape, world_mat);
                        if sd < best_dist {
                            best_dist = sd;
                        }
                    }
                }
            },
        );
        if !ok {
            let local = origin.minus(offset);
            let dist = self.distance_to_body(local, index);
            let (proxy, part) = self.nearest_proxy_to(local, index);
            return (dist, proxy, part);
        }
        let (proxy, part) = best_ray.or(best_any).unwrap_or((0, 0));
        (best_dist, proxy, part)
    }

    /// Zero-allocation single-body posed surface distance with conservative coarse bounding-sphere reject.
    #[wfsim_gas_macro::metered]
    pub fn distance_if_near_posed(
        &self,
        origin: Vec3,
        index: usize,
        offset: Vec3,
        pose_code: u8,
        radius: f64,
    ) -> f64 {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            return self.distance_if_near(origin.minus(offset), index, radius);
        }
        let Some(body) = self.bodies.get(index) else {
            return f64::INFINITY;
        };
        let root_d = body.root.along(offset, 1.0).minus(origin);
        let bound = radius + 4.5;
        if root_d.dot(root_d) > bound * bound {
            return f64::INFINITY;
        }
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut best = f64::INFINITY;
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                if best == 0.0 {
                    return;
                }
                let src = &standing[slot];
                if !src.ray_enabled {
                    return;
                }
                let world_mat = body_world.compose(local_mat);
                let sd = Self::rigid_proxy_distance(origin, src.shape, world_mat);
                if sd < best {
                    best = sd;
                }
            },
        );
        if ok {
            best
        } else {
            self.distance_if_near(origin.minus(offset), index, radius)
        }
    }

    /// Zero-allocation single-body posed radial surface distance with conservative coarse reject.
    #[wfsim_gas_macro::metered]
    pub fn distance_if_near_radial_body_posed(
        &self,
        origin: Vec3,
        index: usize,
        offset: Vec3,
        pose_code: u8,
        radius: f64,
    ) -> f64 {
        let Some(body) = self.bodies.get(index) else {
            return f64::INFINITY;
        };
        if let Some(proxy) = &body.radial_proxy {
            return proxy.distance(origin.minus(offset));
        }
        self.distance_if_near_posed(origin, index, offset, pose_code, radius)
    }

    /// Zero-allocation single-body posed nearest ray-enabled hit proxy `(cache_index, part)`.
    #[wfsim_gas_macro::metered]
    /// Torso (non-head) proxy cache index for `index`, matching `AvatarTargetPart = TORSO`.
    pub fn torso_proxy(&self, index: usize) -> usize {
        let Some(body) = self.bodies.get(index) else {
            return 0;
        };
        let body_proxy_id = self.floor_aim.map_or(self.input.body_proxy, |a| a.body_proxy);
        body.proxies
            .iter()
            .find(|p| p.proxy.cache_index == body_proxy_id && p.proxy.part == 0)
            .or_else(|| body.proxies.iter().find(|p| p.proxy.ray_enabled && p.proxy.part == 0))
            .or_else(|| body.proxies.iter().find(|p| p.proxy.part == 0))
            .map_or(0, |p| p.proxy.cache_index)
    }

    pub fn nearest_proxy_to_posed(
        &self,
        origin: Vec3,
        index: usize,
        offset: Vec3,
        pose_code: u8,
    ) -> (usize, u8) {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            return self.nearest_proxy_to(origin.minus(offset), index);
        }
        let Some(body) = self.bodies.get(index) else {
            return (0, 0);
        };
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut best_ray_sq = f64::INFINITY;
        let mut best_ray: Option<(usize, u8)> = None;
        let mut best_any_sq = f64::INFINITY;
        let mut best_any: Option<(usize, u8)> = None;
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                let src = &standing[slot];
                let world_mat = body_world.compose(local_mat);
                let center = Vec3([world_mat.0[3], world_mat.0[7], world_mat.0[11]]);
                let d = center.minus(origin);
                let sq = d.dot(d);
                if sq < best_any_sq {
                    best_any_sq = sq;
                    best_any = Some((src.cache_index, src.part));
                }
                if src.ray_enabled && sq < best_ray_sq {
                    best_ray_sq = sq;
                    best_ray = Some((src.cache_index, src.part));
                }
            },
        );
        if ok {
            best_ray.or(best_any).unwrap_or((0, 0))
        } else {
            self.nearest_proxy_to(origin.minus(offset), index)
        }
    }

    /// Zero-allocation single-body posed nearest ray-enabled hit proxy part (`0 = TORSO`, `1 = HEAD`, ...).
    #[wfsim_gas_macro::metered]
    pub fn nearest_part_to_posed(
        &self,
        origin: Vec3,
        index: usize,
        offset: Vec3,
        pose_code: u8,
    ) -> u8 {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            return self.nearest_part_to(origin.minus(offset), index);
        }
        let Some(body) = self.bodies.get(index) else {
            return 0;
        };
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut best_ray_sq = f64::INFINITY;
        let mut best_ray: Option<u8> = None;
        let mut best_any_sq = f64::INFINITY;
        let mut best_any: Option<u8> = None;
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                let src = &standing[slot];
                let world_mat = body_world.compose(local_mat);
                let center = Vec3([world_mat.0[3], world_mat.0[7], world_mat.0[11]]);
                let d = center.minus(origin);
                let sq = d.dot(d);
                if sq < best_any_sq {
                    best_any_sq = sq;
                    best_any = Some(src.part);
                }
                if src.ray_enabled && sq < best_ray_sq {
                    best_ray_sq = sq;
                    best_ray = Some(src.part);
                }
            },
        );
        if ok {
            best_ray.or(best_any).unwrap_or(0)
        } else {
            self.nearest_part_to(origin.minus(offset), index)
        }
    }

    /// Zero-allocation single-body posed AABB midpoint (`Entity::GetCenter`).
    #[wfsim_gas_macro::metered]
    pub fn body_aabb_center_posed(&self, index: usize, offset: Vec3, pose_code: u8) -> Vec3 {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            return self.body_aabb_center(index).along(offset, 1.0);
        }
        let Some(body) = self.bodies.get(index) else {
            return Vec3([0.0; 3]);
        };
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut low = Vec3([f64::INFINITY; 3]);
        let mut high = Vec3([f64::NEG_INFINITY; 3]);
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                let src = &standing[slot];
                let world_mat = body_world.compose(local_mat);
                let m = world_mat.0;
                let scale = libm::sqrt((m[0] * m[0] + m[4] * m[4] + m[8] * m[8]).max(1e-18));
                let (ext_x, ext_y, ext_z) = match src.shape {
                    Shape::Box { half_extents: [hx, hy, hz] } => (
                        m[0].abs() * hx + m[1].abs() * hy + m[2].abs() * hz,
                        m[4].abs() * hx + m[5].abs() * hy + m[6].abs() * hz,
                        m[8].abs() * hx + m[9].abs() * hy + m[10].abs() * hz,
                    ),
                    _ => {
                        let (r, half) = src.shape.radius_and_half_height();
                        let rw = r * scale;
                        (
                            m[1].abs() * half + rw,
                            m[5].abs() * half + rw,
                            m[9].abs() * half + rw,
                        )
                    }
                };
                low.0[0] = low.0[0].min(m[3] - ext_x);
                high.0[0] = high.0[0].max(m[3] + ext_x);
                low.0[1] = low.0[1].min(m[7] - ext_y);
                high.0[1] = high.0[1].max(m[7] + ext_y);
                low.0[2] = low.0[2].min(m[11] - ext_z);
                high.0[2] = high.0[2].max(m[11] + ext_z);
            },
        );
        if ok && low.0[0].is_finite() {
            Vec3([
                0.5 * (low.0[0] + high.0[0]),
                0.5 * (low.0[1] + high.0[1]),
                0.5 * (low.0[2] + high.0[2]),
            ])
        } else {
            self.body_aabb_center(index).along(offset, 1.0)
        }
    }

    /// Zero-allocation single-body posed radial status origin (`0 = TORSO`, `1 = HEAD`, `6 = ANY_PART`).
    #[wfsim_gas_macro::metered]
    pub fn body_part_origin_posed(
        &self,
        index: usize,
        part: u8,
        offset: Vec3,
        pose_code: u8,
    ) -> Vec3 {
        if !crate::data::unified_3d::is_reaction_pose(pose_code) {
            return self.body_part_origin(index, part).along(offset, 1.0);
        }
        if part >= 6 {
            return self.body_aabb_center_posed(index, offset, pose_code);
        }
        let Some(body) = self.bodies.get(index) else {
            return Vec3([0.0; 3]);
        };
        let standing = &self.input.enemies[index].proxies;
        let body_world = self.shifted_body_world(index, offset);
        let mut found: Option<Vec3> = None;
        let ok = crate::data::unified_3d::for_each_reaction_pose_proxy(
            body.pose_idx,
            pose_code,
            standing,
            |slot, local_mat| {
                if found.is_some() {
                    return;
                }
                let src = &standing[slot];
                if src.ray_enabled && src.part == part {
                    let world_mat = body_world.compose(local_mat);
                    found = Some(Vec3([world_mat.0[3], world_mat.0[7], world_mat.0[11]]));
                }
            },
        );
        if ok {
            found.unwrap_or_else(|| self.body_aabb_center_posed(index, offset, pose_code))
        } else {
            self.body_part_origin(index, part).along(offset, 1.0)
        }
    }

    /// Nearest ray-enabled hit proxy part on `recipient` to world point `origin` (3D Euclidean).
    pub fn nearest_part_to(&self, origin: Vec3, recipient: usize) -> u8 {
        self.nearest_proxy_to(origin, recipient).1
    }

    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    pub(crate) fn pose_idx(&self, index: usize) -> Option<u8> {
        self.bodies.get(index).and_then(|b| b.pose_idx)
    }

    /// Unit XZ forward direction of enemy `index` (local `+Z` in world space).
    pub(crate) fn body_forward_xz(&self, index: usize) -> (f64, f64) {
        let Some(b) = self.bodies.get(index) else {
            return (0.0, -1.0);
        };
        let fwd = b.world.direction(Vec3([0.0, 0.0, 1.0]));
        let len = libm::hypot(fwd.0[0], fwd.0[2]);
        if len > 1e-9 {
            (fwd.0[0] / len, fwd.0[2] / len)
        } else {
            (0.0, -1.0)
        }
    }

    pub fn player_origin(&self) -> Vec3 {
        self.player_origin
    }

    #[cfg(test)]
    fn intersect_body(body: &Body, index: usize, ray: Ray) -> Option<BodyHit> {
        let zero_dir = std::array::from_fn(|i| ray.direction.0[i].abs() < 1e-15);
        let inv_dir = std::array::from_fn(|i| if zero_dir[i] { 0.0 } else { 1.0 / ray.direction.0[i] });
        Self::intersect_body_fast(
            body,
            index,
            ray,
            inv_dir,
            zero_dir,
            None,
            [f32::NEG_INFINITY; 3],
            [f32::INFINITY; 3],
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn intersect_body_fast(
        body: &Body,
        index: usize,
        ray: Ray,
        inv_dir: [f64; 3],
        zero_dir: [bool; 3],
        soa: Option<&SceneSoA>,
        seg_min: [f32; 3],
        seg_max: [f32; 3],
    ) -> Option<BodyHit> {
        Self::intersect_body_slots::<false>(body, index, ray, inv_dir, zero_dir, soa, seg_min, seg_max, 0)
    }

    #[allow(clippy::too_many_arguments)]
    fn intersect_body_slots<const MASKED: bool>(
        body: &Body, index: usize, ray: Ray, inv_dir: [f64; 3], zero_dir: [bool; 3],
        soa: Option<&SceneSoA>, seg_min: [f32; 3], seg_max: [f32; 3], mut mask: u32,
    ) -> Option<BodyHit> {
        let mut enter_slab = 0.0_f64;
        let mut exit_slab = ray.maximum;
        for i in 0..3 {
            if zero_dir[i] {
                if ray.origin.0[i] < body.low.0[i] - ray.width || ray.origin.0[i] > body.high.0[i] + ray.width {
                    return None;
                }
            } else {
                let a = (body.low.0[i] - ray.width - ray.origin.0[i]) * inv_dir[i];
                let b = (body.high.0[i] + ray.width - ray.origin.0[i]) * inv_dir[i];
                enter_slab = enter_slab.max(a.min(b));
                exit_slab = exit_slab.min(a.max(b));
                if enter_slab > exit_slab {
                    return None;
                }
            }
        }
        let pbase = soa.map(|s| s.body_proxy_base[index] as usize);
        let check_pbox = ray.width >= 0.0 && seg_min[0].is_finite() && seg_max[0].is_finite();
        let (radius, half_span, half_vert, right, up) = if let Some(w) = ray.wave {
            if let Some([hx, hy, _]) = w.resize.box_half_extents_m {
                (ray.base_width, f64::from(hx), f64::from(hy), w.right, w.up)
            } else {
                let along = body.root.minus(ray.origin).dot(ray.direction).clamp(0., ray.maximum);
                let (r, span) = crate::rules::geometry::ballistics::wave_dimensions(
                    w.resize,
                    (along * w.inv_speed) as f32,
                    1.0,
                );
                (ray.base_width.max(f64::from(r)), 0.5 * f64::from(span), 0., w.right, w.up)
            }
        } else {
            (ray.width, 0., 0., Vec3([1., 0., 0.]), Vec3([0., 1., 0.]))
        };
        let (mut enter, mut exit, mut proxy, mut part) = (f64::INFINITY, 0.0_f64, 0, 0);
        let mut cursor = 0;
        loop {
            let slot = if MASKED {
                if mask == 0 { break; }
                let i = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                i
            } else {
                if cursor == body.proxies.len() { break; }
                let i = cursor;
                cursor += 1;
                i
            };
            let p = &body.proxies[slot];
            if !p.proxy.ray_enabled {
                continue;
            }
            if check_pbox {
                if let (Some(s), Some(base)) = (soa, pbase) {
                    let pi = base + slot;
                    if seg_max[0] < s.proxy_min_x[pi]
                        || seg_min[0] > s.proxy_max_x[pi]
                        || seg_max[1] < s.proxy_min_y[pi]
                        || seg_min[1] > s.proxy_max_y[pi]
                        || seg_max[2] < s.proxy_min_z[pi]
                        || seg_min[2] > s.proxy_max_z[pi]
                    {
                        continue;
                    }
                }
            }
            let mut origin = ray.origin;
            if half_span > 1e-6 {
                let (u_min, u_max) = match p.proxy.shape {
                    Shape::Capsule { height, .. } if height > 0. => {
                        let a = p.proxy.world.point(Vec3([0., -0.5 * height, 0.])).minus(ray.origin).dot(right);
                        let b = p.proxy.world.point(Vec3([0., 0.5 * height, 0.])).minus(ray.origin).dot(right);
                        (a.min(b), a.max(b))
                    }
                    _ => {
                        let u = p.center.minus(ray.origin).dot(right);
                        (u, u)
                    }
                };
                let lo = u_min.max(-half_span);
                let hi = u_max.min(half_span);
                let lateral = if lo <= hi {
                    0.5 * (lo + hi)
                } else if u_max < -half_span {
                    -half_span
                } else {
                    half_span
                };
                origin = origin.along(right, lateral);
            }
            if half_vert > 1e-6 {
                let (v_min, v_max) = match p.proxy.shape {
                    Shape::Capsule { height, .. } if height > 0. => {
                        let a = p.proxy.world.point(Vec3([0., -0.5 * height, 0.])).minus(ray.origin).dot(up);
                        let b = p.proxy.world.point(Vec3([0., 0.5 * height, 0.])).minus(ray.origin).dot(up);
                        (a.min(b), a.max(b))
                    }
                    _ => {
                        let v = p.center.minus(ray.origin).dot(up);
                        (v, v)
                    }
                };
                let lo = v_min.max(-half_vert);
                let hi = v_max.min(half_vert);
                let vert = if lo <= hi {
                    0.5 * (lo + hi)
                } else if v_max < -half_vert {
                    -half_vert
                } else {
                    half_vert
                };
                origin = origin.along(up, vert);
            }
            let expansion = radius / p.collider.scale;
            let shape = match p.proxy.shape {
                Shape::Sphere { radius } => Shape::Sphere { radius: radius + expansion },
                Shape::Capsule { radius, height } => Shape::Capsule { radius: radius + expansion, height },
                Shape::Box { half_extents } => Shape::Box { half_extents: half_extents.map(|h| h + expansion) },
            };
            let local_origin = p.collider.inverse.point(origin);
            let local_direction = p.collider.inverse.direction(ray.direction);
            if let Some((a, b)) = shape.interval(local_origin, local_direction) {
                if a < enter {
                    enter = a;
                    proxy = slot;
                    part = p.proxy.part;
                }
                exit = exit.max(b);
            }
        }
        (enter < ray.maximum).then_some(BodyHit { body: index, proxy, part, enter, exit })
    }

    fn visit_hits(
        bodies: &[Body],
        bounds: &[BoundsNode],
        soa: Option<&SceneSoA>,
        ray: Ray,
        accepts: impl Fn(usize) -> bool,
        hit: impl FnMut(BodyHit),
    ) {
        Self::visit_screened(bodies, bounds, soa, ray, None, accepts, hit);
    }

    fn visit_screened(
        bodies: &[Body], bounds: &[BoundsNode], soa: Option<&SceneSoA>, ray: Ray,
        screen: Option<ray_screen::Candidates<'_>>, accepts: impl Fn(usize) -> bool,
        mut hit: impl FnMut(BodyHit),
    ) {
        let zero_dir = std::array::from_fn(|i| ray.direction.0[i].abs() < 1e-15);
        let inv_dir = std::array::from_fn(|i| if zero_dir[i] { 0.0 } else { 1.0 / ray.direction.0[i] });
        let bounded_seg = ray.width >= 0.0 && ray.maximum.is_finite() && ray.maximum <= 1.0e6;
        let (seg_min, seg_max) = if bounded_seg {
            let end = ray.origin.along(ray.direction, ray.maximum.max(0.0));
            let w = ray.width.max(0.0);
            (
                std::array::from_fn(|i| pad_down_4ulp(ray.origin.0[i].min(end.0[i]) - w)),
                std::array::from_fn(|i| pad_up_4ulp(ray.origin.0[i].max(end.0[i]) + w)),
            )
        } else {
            ([f32::NEG_INFINITY; 3], [f32::INFINITY; 3])
        };

        if bounded_seg {
            if let Some(s) = soa {
                if seg_max[0] < s.scene_low[0]
                    || seg_min[0] > s.scene_high[0]
                    || seg_max[1] < s.scene_low[1]
                    || seg_min[1] > s.scene_high[1]
                    || seg_max[2] < s.scene_low[2]
                    || seg_min[2] > s.scene_high[2]
                {
                    return;
                }
            }
        }

        let mut body = |index: usize, slots: Option<u32>| {
            if !accepts(index) {
                return;
            }
            let contact = match slots {
                Some(mask) => Self::intersect_body_slots::<true>(
                    &bodies[index], index, ray, inv_dir, zero_dir, soa, seg_min, seg_max, mask,
                ),
                None => Self::intersect_body_fast(
                    &bodies[index], index, ray, inv_dir, zero_dir, soa, seg_min, seg_max,
                ),
            };
            if let Some(contact) = contact {
                hit(contact);
            }
        };

        // Contiguous SoA scan for <= 64 actors (covers 1-body, 5x5=25-body and squad formations with zero tree pointer chases).
        if let Some(s) = soa.filter(|_| bounded_seg && bodies.len() <= 64) {
            let accepts_box = |i: usize| {
                !(seg_max[0] < s.actor_min_x[i]
                    || seg_min[0] > s.actor_max_x[i]
                    || seg_max[1] < s.actor_min_y[i]
                    || seg_min[1] > s.actor_max_y[i]
                    || seg_max[2] < s.actor_min_z[i]
                    || seg_min[2] > s.actor_max_z[i])
            };
            if let Some(c) = screen {
                let mut actors = c.actors;
                while actors != 0 {
                    let i = actors.trailing_zeros() as usize;
                    actors &= actors - 1;
                    let mask = c.slots(i);
                    if mask != 0 && accepts_box(i) { body(i, Some(mask)); }
                }
            } else {
                for i in 0..bodies.len() {
                    if accepts_box(i) { body(i, None); }
                }
            }
            return;
        }

        // Small transient poses take the contiguous path above. An unbounded
        // query still needs the same tree traversal and ordering.
        let deferred;
        let bounds = if bounds.is_empty() && (8..=64).contains(&bodies.len()) && soa.is_some()
            && !bounded_seg && (ray.width >= 0. || ray.width.is_nan())
        {
            deferred = BoundsNode::build(bodies);
            &deferred[..]
        } else {
            bounds
        };
        if bounds.is_empty() || ray.width < 0. {
            for index in 0..bodies.len() {
                body(index, None);
            }
            return;
        }
        let reaches_node = |low: Vec3, high: Vec3| -> bool {
            let (mut enter, mut exit) = (0.0_f64, ray.maximum);
            for i in 0..3 {
                if zero_dir[i] {
                    if ray.origin.0[i] < low.0[i] - ray.width || ray.origin.0[i] > high.0[i] + ray.width {
                        return false;
                    }
                } else {
                    let a = (low.0[i] - ray.width - ray.origin.0[i]) * inv_dir[i];
                    let b = (high.0[i] + ray.width - ray.origin.0[i]) * inv_dir[i];
                    enter = enter.max(a.min(b));
                    exit = exit.min(a.max(b));
                    if enter > exit {
                        return false;
                    }
                }
            }
            true
        };
        let mut index = 0;
        while let Some(node) = bounds.get(index) {
            if let Some(actor) = node.body {
                body(actor, None);
                index += 1;
            } else if reaches_node(node.low, node.high) {
                index += 1;
            } else {
                index = node.escape;
            }
        }
    }

    fn hits(bodies: &[Body], bounds: &[BoundsNode], soa: Option<&SceneSoA>, ray: Ray) -> Vec<BodyHit> {
        let mut out = Vec::new();
        Self::visit_hits(bodies, bounds, soa, ray, |_| true, |hit| out.push(hit));
        out.sort_by(BodyHit::cmp_entry);
        out
    }

    fn first_hit(
        &self,
        origin: Vec3,
        direction: Vec3,
        maximum: f64,
        width: f64,
        accepts: impl Fn(usize) -> bool,
    ) -> Option<BodyHit> {
        let ray = Ray::plain(origin, direction, maximum, width);
        let mut best = None;
        Self::visit_hits(&self.bodies, &self.bounds, Some(&self.soa), ray, accepts, |hit| {
            if best.as_ref().is_none_or(|current| hit.cmp_entry(current).is_lt()) {
                best = Some(hit);
            }
        });
        best
    }

    // Poses and ordered camera intersections are fixed. Only actor eligibility
    // and the head/body choice change when a round is fired.
    #[allow(clippy::too_many_arguments)]
    fn prepare_reticles(
        input: &Scene3d,
        camera: Affine,
        fire_pos: Vec3,
        bodies: &[Body],
        bounds: &[BoundsNode],
        soa: Option<&SceneSoA>,
        head_center: bool,
        aim: Option<FloorAim>,
        seek_exposed_weakpoint: bool,
    ) -> ([Reticle; 2], [f32; 4]) {
        let axis = |transform: Affine, direction| {
            transform
                .direction(Vec3(direction))
                .normalized()
                .unwrap_or(Vec3(direction))
                .0
                .map(|v| v as f32)
        };
        let camera_forward = axis(camera, [0., 0., 1.]);
        let avatar_forward = axis(input.player.world, [0., 0., 1.]);
        let [x, y, z] = axis(input.player.world, [0., 1., 0.]);
        let avatar_up = [x, y, z, 0.];
        let camera = camera.point(Vec3([0.; 3]));
        let solve = |target: Vec3| {
            eye_aim(
                camera.0.map(|v| v as f32),
                camera_forward,
                target.0.map(|v| v as f32),
                input.reference_point.0.map(|v| v as f32),
                avatar_forward,
                avatar_up,
            )
        };
        let earliest_hit = |origin: Vec3, target: Vec3| -> Option<BodyHit> {
            let delta = target.minus(origin);
            let dist = delta.length();
            let dir = delta.normalized()?;
            let ray = Ray::plain(origin, dir, dist + 1.0, 0.0);
            let mut best: Option<BodyHit> = None;
            Self::visit_hits(bodies, bounds, soa, ray, |_| true, |hit| {
                if best.as_ref().is_none_or(|cur| hit.cmp_entry(cur).is_lt()) {
                    best = Some(hit);
                }
            });
            best
        };
        let checks_weakpoint = |candidate: Vec3, want_body: usize, want_part: u8| -> (bool, bool) {
            let solved_target = Vec3(solve(candidate).target.map(f64::from));
            let fire_ok = earliest_hit(fire_pos, solved_target)
                .is_some_and(|h| h.body == want_body && h.part == want_part);
            let cam_ok = fire_ok && earliest_hit(camera, candidate)
                .is_some_and(|h| h.body == want_body && h.part == want_part);
            (fire_ok, cam_ok)
        };
        let search_exposed_proxy = |want_body: usize, prep: &Prepared| -> Option<Vec3> {
            let want_part = prep.proxy.part;
            let (f0, c0) = checks_weakpoint(prep.center, want_body, want_part);
            if f0 && c0 {
                return Some(prep.center);
            }
            const STEPS: [f64; 7] = [0.50, 0.35, 0.65, 0.20, 0.80, 0.06, 0.94];
            let low = prep.collider.low.0;
            let span = prep.collider.high.minus(prep.collider.low).0;
            let mut best_both: Option<(f64, Vec3)> = None;
            let mut best_fire: Option<(f64, Vec3)> = f0.then_some((0.0, prep.center));
            for &ty in &STEPS {
                let py = low[1] + span[1] * ty;
                for &tx in &STEPS {
                    let px = low[0] + span[0] * tx;
                    for &tz in &STEPS {
                        let candidate = Vec3([px, py, low[2] + span[2] * tz]);
                        if !prep.collider.contains_inset(candidate, 0.004) {
                            continue;
                        }
                        let d2 = candidate.minus(prep.center);
                        let dist2 = d2.dot(d2);
                        if best_both.is_some_and(|(b, _)| dist2 >= b) {
                            continue;
                        }
                        let (fo, co) = checks_weakpoint(candidate, want_body, want_part);
                        if fo && co {
                            best_both = Some((dist2, candidate));
                        } else if fo && best_fire.is_none_or(|(b, _)| dist2 < b) {
                            best_fire = Some((dist2, candidate));
                        }
                    }
                }
            }
            best_both.or(best_fire).map(|(_, pt)| pt)
        };
        let reticles = [false, true].map(|head| {
            let mut chosen_actor = aim.map_or(0, |aim| aim.actor);
            let selected = if head {
                aim.map_or(input.head_proxy, |aim| aim.head_proxy)
            } else {
                aim.map_or(input.body_proxy, |aim| aim.body_proxy)
            };
            let selected_prep = bodies[chosen_actor]
                .proxies
                .iter()
                .find(|p| p.proxy.cache_index == selected)
                .unwrap();
            let mut anchor = aim
                .and_then(|aim| aim.at)
                .map_or(selected_prep.center, |at| Vec3([at.x, selected_prep.center.0[1], at.y]));
            if seek_exposed_weakpoint && head && aim.and_then(|a| a.at).is_none() {
                if let Some(exposed) = search_exposed_proxy(chosen_actor, selected_prep) {
                    anchor = exposed;
                } else if aim.is_none() {
                    let solved_default = Vec3(solve(anchor).target.map(f64::from));
                    if let Some(blocker) = earliest_hit(fire_pos, solved_default)
                        .map(|h| h.body)
                        .filter(|&b| b != chosen_actor)
                    {
                        if let Some(blocker_wp) = bodies[blocker]
                            .proxies
                            .iter()
                            .find(|p| p.proxy.ray_enabled && p.proxy.part == 1)
                            .and_then(|prep| search_exposed_proxy(blocker, prep))
                        {
                            chosen_actor = blocker;
                            anchor = blocker_wp;
                        }
                    }
                }
            }
            let offset = anchor.minus(camera);
            let direction = offset.normalized().unwrap_or(Vec3([0., 0., 1.]));
            let ray = Ray::plain(camera, direction, offset.length() + 1e-6, 0.);
            let hits = if aim.is_some() { Vec::new() } else { Self::hits(bodies, bounds, soa, ray) }
                .into_iter()
                .map(|hit| {
                    let target = if head_center && head && hit.body == chosen_actor && hit.part == 1 {
                        anchor
                    } else {
                        camera.along(direction, hit.enter)
                    };
                    (hit.body, solve(target))
                })
                .collect();
            Reticle { anchor, direction, hits, fallback: solve(anchor) }
        });
        (reticles, avatar_up)
    }

    pub fn distance_to_body(&self, point: Vec3, index: usize) -> f64 {
        self.bodies[index].distance(point)
    }

    /// A disjoint certified box can reject a moving target in its local frame.
    /// Otherwise keep the exact surface distance, including at the radius.
    pub(crate) fn distance_if_near(&self, point: Vec3, index: usize, radius: f64) -> f64 {
        let body = &self.bodies[index];
        let query = radial_bounds::RadialBounds::query(point, radius);
        if query.zip(body.radial_bounds).is_some_and(|(q, b)| !q.overlaps(b)) {
            return f64::INFINITY;
        }
        body.distance(point)
    }

    /// Exact distances on eligible bodies which may intersect the blast.
    pub(crate) fn radial_distances<'a>(&'a self, point: Vec3, radius: f64, eligible: &'a [bool])
        -> impl Iterator<Item = (usize, f64)> + 'a
    {
        let query = radial_bounds::RadialBounds::query(point, radius);
        self.bodies.iter().zip(eligible).enumerate().filter_map(move |(i, (body, &present))| {
            if !present || query.zip(body.radial_bounds).is_some_and(|(q, b)| !q.overlaps(b)) {
                return None;
            }
            Some((i, body.distance(point)))
        })
    }

    pub(crate) fn distance_to_radial_body(&self, point: Vec3, index: usize) -> f64 {
        self.bodies[index].radial_distance(point)
    }

    pub(crate) fn contact_distance(
        &self, start: Vec3, direction: Vec3, reach: f64, eligible: &[bool],
    ) -> Option<f64> {
        self.first_hit(start, direction, reach, 0., |i| eligible.get(i) == Some(&true))
            .map(|hit| hit.enter)
    }

    pub(crate) fn contact_impact(
        &self, start: Vec3, direction: Vec3, reach: f64, width: f64, eligible: &[bool],
    ) -> Option<Impact> {
        let hit = self.first_hit(start, direction, reach, width, |i| eligible.get(i) == Some(&true))?;
        let point = start.along(direction, hit.enter);
        let exit = start.along(direction, hit.exit);
        Some(Impact {
            body: hit.body, part: hit.part, proxy: self.bodies[hit.body].proxies[hit.proxy].proxy.cache_index,
            point, exit, travel: hit.enter, material: exit.minus(point).length(),
            seconds: 0., remaining: 0., radial: false, radial_distance: 0.,
        })
    }

    pub(crate) fn target_anchor(&self, actor: usize, head: bool) -> Vec3 {
        let center = self.beam_center(actor);
        self.bodies[actor].proxies.iter()
            .find(|p| p.proxy.ray_enabled && p.proxy.part == u8::from(head))
            .map_or(center, |p| p.center)
    }

    /// Uniform random distinct body-part anchor (`0..=6`) on `actor`, matching
    /// `WeaponTraceFireBehavior::ProcessRicochets`, falling back to AABB midpoint.
    pub(crate) fn random_part_anchor(&self, actor: usize, u: f64) -> Vec3 {
        let body = &self.bodies[actor];
        let mut present = [false; 7];
        for p in body.proxies.iter() {
            if p.proxy.ray_enabled && (p.proxy.part as usize) < present.len() {
                present[p.proxy.part as usize] = true;
            }
        }
        let mut parts = [0u8; 7];
        let mut count = 0usize;
        for (part, &ok) in present.iter().enumerate() {
            if ok {
                parts[count] = part as u8;
                count += 1;
            }
        }
        if count == 0 {
            return self.body_aabb_center(actor);
        }
        let pick = ((u.clamp(0.0, 1.0 - f64::EPSILON) * count as f64) as usize).min(count - 1);
        self.body_part_origin(actor, parts[pick])
    }

    pub(crate) fn beam_center(&self, index: usize) -> Vec3 {
        Vec3(self.bodies[index].center.map(f64::from))
    }

    /// Open-arena acquisition uses root reach and the reticle angle to the posed center.
    pub(crate) fn beam_acquire(
        &self, origin: Vec3, sight: Vec3, line: Vec3, cone_deg: f64, range: f64, eligible: &[bool],
    ) -> Vec<Impact> {
        let dot_limit = libm::cos(cone_deg.to_radians());
        let player = self.input.player.world.point(Vec3([0.; 3]));
        let mut candidates: Vec<_> = (0..self.bodies.len())
            .filter(|&i| eligible.get(i) == Some(&true) && self.root(i).minus(player).length() <= range)
            .filter_map(|i| {
                let toward = self.beam_center(i).minus(sight).normalized()?;
                let score = toward.dot(line);
                (score >= dot_limit).then_some((score, i))
            })
            .collect();
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        candidates.into_iter().map(|(_, i)| self.beam_recipient(i, origin)).collect()
    }

    /// Indirect beams use a body attachment. Only the primary ray supplies a
    /// weak-point hit. Use the posed center when no body attachment is tagged.
    pub(crate) fn beam_recipient(&self, body: usize, from: Vec3) -> Impact {
        let (proxy, point) = self.bodies[body].beam_attachment;
        Impact {
            body, proxy, part: 0, point, exit: point,
            seconds: 0., travel: point.minus(from).length(), material: 0., remaining: 0.,
            radial: false, radial_distance: 0.,
        }
    }

    /// Trace a reload-thrown grenade along its kinematic arc when speed is
    /// configured, or instantaneously to reticle reach when speed is zero.
    pub(crate) fn reload_throw(
        &self,
        head: bool,
        yaw_deg: f64,
        speed_mps: f64,
        gravity_multiplier: f32,
        eligible: &[bool],
    ) -> (Flight, Vec3, f64) {
        let phase = if yaw_deg.is_sign_negative() { 0.5 } else { 0. };
        if speed_mps > 0.0 {
            let mut flight = self.launch_flight(head, yaw_deg.abs(), phase, eligible, None);
            let player = &self.input.player;
            if let Some(index) = player.reload_throw_bone {
                let hand = player.world.compose(player.bones[index]).point(Vec3([0.; 3]));
                if let Some(forward) = flight.aim_target.minus(hand).normalized() {
                    let (s, c) = libm::sincos(yaw_deg.to_radians());
                    let [x, y, z] = forward.0;
                    flight.direction = Vec3([x * c + z * s, y, z * c - x * s]);
                }
                flight.muzzle = hand;
                flight.basis_origin = hand;
            }
            let model = crate::model::ReboundBlast {
                reflections: 0,
                lifetime_seconds: self.input.maximum_flight_seconds,
                restitution: 0.0,
                start_life_on_impact: false,
            };
            let profile = crate::rules::geometry::ballistics::BallisticsRuntime {
                initial_speed_mps: speed_mps as f32,
                min_speed_mps: speed_mps as f32,
                max_speed_mps: speed_mps as f32,
                gravity_multiplier,
                explode_on_impact: true,
                explode_on_expiry: true,
                ..Default::default()
            };
            self.trace_ballistic_bursts(&mut flight, model, &profile, speed_mps, 0.0, None, None, true, eligible, &[]);
            let det = flight.detonations.first().copied();
            let endpoint = det.map(|d| d.point).or(flight.stopped_at).unwrap_or(flight.aim_target);
            let seconds = det.map_or(0.0, |d| d.seconds);
            return (flight, endpoint, seconds);
        }
        let reticle = &self.reticles[usize::from(head)];
        let aim = reticle.hits.iter()
            .find(|(body, _)| eligible.get(*body) == Some(&true))
            .map_or(&reticle.fallback, |(_, aim)| aim);
        let target = Vec3(aim.target.map(f64::from));
        let reach = target.minus(self.muzzle).length() + 1e-6;
        let flight = self.trace(head, yaw_deg.abs(), phase, None, None, 0., false, false, 0., reach, eligible, None);
        let line = flight.direction.normalized().unwrap_or(reticle.direction);
        let endpoint = flight.stopped_at.unwrap_or_else(|| flight.muzzle.along(line, reach));
        (flight, endpoint, 0.0)
    }

    pub(crate) fn launch_flight(
        &self,
        head: bool,
        deviation: f64,
        phase: f64,
        eligible: &[bool],
        fire_origin: Option<FireOrigin>,
    ) -> Flight {
        self.launch_flight_with_regime(head, deviation, phase, eligible, fire_origin, self.aim_regime_default)
    }

    pub(crate) fn launch_flight_with_regime(
        &self,
        head: bool,
        deviation: f64,
        phase: f64,
        eligible: &[bool],
        fire_origin: Option<FireOrigin>,
        regime: u8,
    ) -> Flight {
        let frame = self.launch_aim_frame(head, eligible, fire_origin, regime);
        Flight {
            muzzle: frame.muzzle,
            camera: self.camera,
            basis_origin: frame.basis_origin,
            head_anchor: frame.anchor,
            aim_target: frame.aim_target,
            direction: frame.direction(deviation, phase),
            steering_target: self.input.preselected_target,
            impacts: Vec::new(),
            blast_center: None,
            radial_impacts: Vec::new(),
            beam_endpoint: None,
            beam_contacts: Vec::new(),
            entity: None,
            redirects: Vec::new(),
            bends: Vec::new(),
            detonations: Vec::new(),
            stopped_at: None,
            fire_origin,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trace(
        &self,
        head: bool,
        deviation: f64,
        phase: f64,
        speed: Option<f64>,
        homing: Option<Homing>,
        pierce: f64,
        every_body: bool,
        projectile_reverse_query: bool,
        width: f64,
        range: f64,
        eligible: &[bool],
        fire_origin: Option<FireOrigin>,
    ) -> Flight {
        self.trace_for_form(
            None,
            head,
            deviation,
            phase,
            speed,
            homing,
            pierce,
            every_body,
            projectile_reverse_query,
            width,
            None,
            range,
            eligible,
            fire_origin,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trace_for_form(
        &self,
        form_id: Option<&str>,
        head: bool,
        deviation: f64,
        phase: f64,
        speed: Option<f64>,
        homing: Option<Homing>,
        pierce: f64,
        every_body: bool,
        projectile_reverse_query: bool,
        width: f64,
        wave_resize: Option<crate::model::WaveResize>,
        range: f64,
        eligible: &[bool],
        fire_origin: Option<FireOrigin>,
    ) -> Flight {
        self.trace_for_form_screened(form_id, head, deviation, phase, speed, homing, pierce, every_body,
            projectile_reverse_query, width, wave_resize, range, eligible, fire_origin, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn trace_for_form_screened(
        &self, form_id: Option<&str>, head: bool, deviation: f64, phase: f64, speed: Option<f64>,
        homing: Option<Homing>, pierce: f64, every_body: bool, projectile_reverse_query: bool,
        width: f64, wave_resize: Option<crate::model::WaveResize>, range: f64, eligible: &[bool],
        fire_origin: Option<FireOrigin>, screen: Option<&mut RayScreen>,
    ) -> Flight {
        let regime = self.active_aim_regime(form_id);
        let mut flight = self.launch_flight_with_regime(head, deviation, phase, eligible, fire_origin, regime);
        let phys_origin = flight.physical_origin(regime);
        if let Some(homing) = homing {
            self.trace_guided_ex(&mut flight, phys_origin, homing, speed, pierce, every_body, range, eligible, regime == 1);
            return flight;
        }

        let maximum = pierce.max(0.) as f32;
        let mut accumulated = 0.0_f32;
        let max_distance = range.min(speed.unwrap_or(100_000.) * self.input.maximum_flight_seconds);
        let line = flight.direction.normalized().unwrap_or(self.reticles[usize::from(head)].direction);
        let wall = self.wall_contact(phys_origin, line).filter(|_| pierce < crate::rules::space::INFINITE_PUNCH_THROUGH_M);
        let max_distance = if let Some((distance, _)) = wall.filter(|(d, _)| *d <= max_distance) {
            flight.stopped_at = Some(phys_origin.along(line, distance));
            distance
        } else { max_distance };
        if projectile_reverse_query && !every_body && maximum.is_finite() && wave_resize.is_none() {
            self.trace_kinematic_from(&mut flight, phys_origin, line, max_distance, width * 0.5, speed, maximum, eligible);
            return flight;
        }
        let mut live_life = wave_resize
            .filter(|w| w.initial_life_seconds > 0.0)
            .map(|w| f64::from(w.initial_life_seconds));
        let max_life_s = speed.map_or(self.input.maximum_flight_seconds, |v| {
            (max_distance / v).min(self.input.maximum_flight_seconds)
        });
        let ray = Ray::with_wave(phys_origin, line, max_distance, width * 0.5, wave_resize.zip(speed));
        let mut hits = Vec::new();
        let candidates = screen.and_then(|held| held.candidates(self, ray, head));
        Self::visit_screened(&self.bodies, &self.bounds, Some(&self.soa), ray, candidates,
            |body| eligible.get(body) == Some(&true), |hit| hits.push(hit));
        hits.sort_by(BodyHit::cmp_entry);
        for hit in hits {
            let seconds = speed.map_or(0., |v| hit.enter / v);
            if let Some(limit_s) = live_life {
                if seconds > limit_s {
                    flight.stopped_at = Some(phys_origin.along(line, speed.map_or(hit.enter, |v| limit_s * v)));
                    break;
                }
                if let Some(w) = wave_resize {
                    live_life = Some((limit_s + f64::from(w.life_per_hit_seconds)).min(max_life_s));
                }
            }
            let point = phys_origin.along(line, hit.enter);
            let exit = phys_origin.along(line, hit.exit);
            let (remaining, continues) = Self::direct_crossing(hit.body, point, exit, maximum, &mut accumulated, every_body);
            flight.impacts.push(self.direct_impact(hit, point, exit, seconds, remaining));
            if !continues {
                flight.stopped_at = Some(point);
                break;
            }
        }
        if flight.stopped_at.is_none() {
            if let (Some(limit_s), Some(v)) = (live_life, speed) {
                let limit_dist = limit_s * v;
                if limit_dist < max_distance {
                    flight.stopped_at = Some(phys_origin.along(line, limit_dist));
                }
            }
        }
        flight
    }

    #[cfg(test)]
    fn trace_guided(&self, flight: &mut Flight, homing: Homing, range: f64, eligible: &[bool]) {
        let origin = flight.muzzle;
        self.trace_guided_ex(flight, origin, homing, None, 0.0, false, range, eligible, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn trace_guided_ex(
        &self,
        flight: &mut Flight,
        phys_origin: Vec3,
        homing: Homing,
        speed: Option<f64>,
        pierce: f64,
        every_body: bool,
        range: f64,
        eligible: &[bool],
        muzzle_close_blast: bool,
    ) {
        let speed_ratio = match speed {
            Some(s) if s.is_finite() && homing.maximum_speed > 0.0 => {
                (s as f32) / homing.maximum_speed
            }
            _ => 1.0_f32,
        };
        let init_spd = if (speed_ratio - 1.0).abs() <= 1e-5 {
            homing.initial_speed
        } else {
            (homing.initial_speed * speed_ratio).max(0.10 * homing.initial_speed)
        };
        let max_spd = if (speed_ratio - 1.0).abs() <= 1e-5 {
            homing.maximum_speed
        } else {
            (homing.maximum_speed * speed_ratio).max(homing.maximum_speed)
        };
        let direction = flight.direction.normalized().unwrap_or(Vec3([0., 0., 1.]));
        let mut state = Guided::new(
            phys_origin.0.map(|v| v as f32),
            direction.0.map(|v| v as f32),
            init_spd,
        );
        let has_pierce = every_body || pierce > 0.0;
        let mut budget = pierce.max(0.0) as f32;
        let mut hit_mask: Vec<bool> = if has_pierce { eligible.to_vec() } else { Vec::new() };
        let dt = self.input.frame_seconds;
        let limit = (self.input.maximum_flight_seconds / dt).ceil() as usize;
        let cone_dot = libm::cosf(homing.seek_cone_deg * f32::from_bits(0x3c8efa35));
        let mut published = if muzzle_close_blast {
            flight.muzzle.0.map(|v| v as f32)
        } else {
            state.position
        };
        let mut step = 0;
        let default_update = GuidedUpdate { substeps: 1, publish_transform: true };
        let updates = self.input.guided_updates.iter().copied().chain(std::iter::repeat(default_update));
        for update in updates {
            if step >= limit {
                break;
            }
            let active_elig: &[bool] = if has_pierce { &hit_mask } else { eligible };
            // Refresh target acquisition once per outer update, including catch-up updates.
            flight.steering_target = self.refresh_guided_target(
                flight.steering_target, &state, homing, cone_dot, active_elig,
            );
            let target = flight
                .steering_target
                .map(|i| self.bodies[i].center);
            let world_orientation = state.orientation;
            for _ in 0..usize::from(update.substeps).min(limit - step) {
                step += 1;
                let start = state.position;
                let orientation = state.orientation;
                let traveled = f64::from(state.flight);
                let displacement = state.step_with_world(
                    target,
                    dt as f32,
                    homing.turning_seconds,
                    homing.acceleration,
                    max_spd,
                    world_orientation,
                );
                let active_elig: &[bool] = if has_pierce { &hit_mask } else { eligible };
                if let Some(mut impact) = self.guided_contact(
                    start,
                    displacement,
                    orientation,
                    homing.collision_radius,
                    (range - traveled).max(0.),
                    active_elig,
                ) {
                    impact.seconds = step as f64 * dt;
                    impact.travel += traveled;
                    let mat = impact.material as f32;
                    if has_pierce && (every_body || (budget > 0.0 && mat <= budget)) {
                        if !every_body {
                            budget = (budget - mat).max(0.0);
                        }
                        impact.remaining = budget;
                        if impact.body < hit_mask.len() {
                            hit_mask[impact.body] = false;
                        }
                        flight.impacts.push(impact);
                        // Post-pierce lock drop (`ClearLock`): cleared target re-acquires next actor on next frame.
                        flight.steering_target = None;
                    } else {
                        flight.impacts.push(impact);
                        // The original accumulator includes the attempted impact substep.
                        flight.blast_center = (state.flight > 0.25 || muzzle_close_blast)
                            .then(|| Vec3(published.map(f64::from)));
                        return;
                    }
                }
                if f64::from(state.flight) >= range {
                    return;
                }
            }
            if update.publish_transform {
                published = state.position;
            }
        }
    }

    fn refresh_guided_target(
        &self,
        retained: Option<usize>,
        state: &Guided,
        homing: Homing,
        cone_dot: f32,
        eligible: &[bool],
    ) -> Option<usize> {
        let retained = retained.filter(|&i| eligible.get(i) == Some(&true));
        if retained.is_some() || state.flight <= homing.minimum_flight_before_seek {
            return retained;
        }
        let origin = Vec3(state.position.map(f64::from));
        let [x, y, z, _] = rotation::quaternion_direction(state.orientation);
        let scores = self.bodies.iter().enumerate().filter_map(|(i, body)| {
            if eligible.get(i) != Some(&true) {
                return None;
            }
            glaive::candidate_score(
                state.position,
                [x, y, z],
                self.root(i).0.map(|v| v as f32),
                body.anchor.0.map(|v| v as f32),
                homing.seek_distance,
                cone_dot,
            )
            .map(|score| (i, score))
        });
        glaive::select_candidate(scores, |i| {
            if self.input.clear_homing_visibility {
                return true;
            }
            let offset = self.bodies[i].anchor.minus(origin);
            offset.normalized().is_none_or(|ray| {
                self.first_hit(origin, ray, offset.length() + 1e-6, 0., |body| {
                    eligible.get(body) == Some(&true)
                }).is_none_or(|hit| hit.body == i)
            })
        })
    }

    fn guided_contact(
        &self,
        start: [f32; 3],
        displacement: [f32; 3],
        orientation: [f32; 4],
        radius: f32,
        remaining_range: f64,
        eligible: &[bool],
    ) -> Option<Impact> {
        let s = &self.soa;
        let [qx, qy, qz, qw] = orientation;
        let twice_y = qy + qy;
        let twice_z = qz + qz;
        let center = [
            displacement[0] * f32::from_bits(0x3f99999a) + start[0],
            displacement[1] * f32::from_bits(0x3f99999a) + start[1],
            displacement[2] * f32::from_bits(0x3f99999a) + start[2],
        ];
        // Combined AABB covering start and all three contact ray endpoints, padded
        // beyond f32 direction/length rounding so no reachable body is ever culled.
        let eps = 1e-4_f32
            * (1.0 + displacement[0].abs() + displacement[1].abs() + displacement[2].abs());
        let pad = [
            (radius * ((1. - twice_y * qy) - twice_z * qz)).abs() + eps,
            (radius * (qx * twice_y + twice_z * qw)).abs() + eps,
            (radius * (qx * twice_z - twice_y * qw)).abs() + eps,
        ];
        let lo = [
            start[0].min(center[0] - pad[0]),
            start[1].min(center[1] - pad[1]),
            start[2].min(center[2] - pad[2]),
        ];
        let hi = [
            start[0].max(center[0] + pad[0]),
            start[1].max(center[1] + pad[1]),
            start[2].max(center[2] + pad[2]),
        ];
        if remaining_range >= 0.0
            && (hi[0] < s.scene_low[0]
                || lo[0] > s.scene_high[0]
                || hi[1] < s.scene_low[1]
                || lo[1] > s.scene_high[1]
                || hi[2] < s.scene_low[2]
                || lo[2] > s.scene_high[2])
        {
            return None;
        }
        let candidate_mask = if remaining_range >= 0.0 && self.bodies.len() <= 64 {
            let mut mask = 0u64;
            for i in 0..self.bodies.len() {
                if eligible.get(i) == Some(&true)
                    && !(hi[0] < s.actor_min_x[i]
                        || lo[0] > s.actor_max_x[i]
                        || hi[1] < s.actor_min_y[i]
                        || lo[1] > s.actor_max_y[i]
                        || hi[2] < s.actor_min_z[i]
                        || lo[2] > s.actor_max_z[i])
                {
                    mask |= 1u64 << i;
                }
            }
            if mask == 0 {
                return None;
            }
            Some(mask)
        } else {
            None
        };
        let origin = Vec3(start.map(f64::from));
        for endpoint in glaive::query_ends(start, displacement, orientation, radius, false) {
            let delta = Vec3(endpoint.map(f64::from)).minus(origin);
            let Some(line) = delta.normalized() else {
                continue;
            };
            let line = Vec3(line.0.map(|v| f64::from(v as f32)));
            let limit = f64::from(delta.length() as f32).min(remaining_range);
            // The posed-body adapter supplies distance order and an opposing normal.
            let hit = if let Some(mut bits) = candidate_mask.filter(|_| limit.is_finite() && limit <= 1.0e6) {
                let ray = Ray::plain(origin, line, limit, 0.);
                let zero_dir = std::array::from_fn(|i| line.0[i].abs() < 1e-15);
                let inv_dir = std::array::from_fn(|i| if zero_dir[i] { 0.0 } else { 1.0 / line.0[i] });
                let end = origin.along(line, limit.max(0.0));
                let seg_min = std::array::from_fn(|i| pad_down_4ulp(origin.0[i].min(end.0[i])));
                let seg_max = std::array::from_fn(|i| pad_up_4ulp(origin.0[i].max(end.0[i])));
                let mut best: Option<BodyHit> = None;
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if seg_max[0] < s.actor_min_x[i]
                        || seg_min[0] > s.actor_max_x[i]
                        || seg_max[1] < s.actor_min_y[i]
                        || seg_min[1] > s.actor_max_y[i]
                        || seg_max[2] < s.actor_min_z[i]
                        || seg_min[2] > s.actor_max_z[i]
                    {
                        continue;
                    }
                    if let Some(contact) = Self::intersect_body_fast(
                        &self.bodies[i], i, ray, inv_dir, zero_dir, Some(s), seg_min, seg_max,
                    ) {
                        if best.as_ref().is_none_or(|current| contact.cmp_entry(current).is_lt()) {
                            best = Some(contact);
                        }
                    }
                }
                best
            } else {
                self.first_hit(origin, line, limit, 0., |body| {
                    eligible.get(body) == Some(&true)
                })
            };
            let normal = line.0.map(|v| -v as f32);
            if let Some(BodyHit { body, proxy, part, enter, exit }) =
                glaive::impact_record(displacement, hit.is_some(), hit.map(|hit| (hit, true, normal)))
            {
                return Some(Impact {
                    body,
                    proxy: self.bodies[body].proxies[proxy].proxy.cache_index,
                    part,
                    point: origin.along(line, enter),
                    exit: origin.along(line, exit),
                    seconds: 0.,
                    travel: enter,
                    material: exit - enter,
                    remaining: 0.,
                    radial: false,
                    radial_distance: 0.,
                });
            }
        }
        None
    }

    #[wfsim_gas_macro::metered]
    pub fn init_melee_locomotion(&self) -> Melee3dLocomotion {
        Melee3dLocomotion {
            pos: self.player_origin,
            action_origin: self.player_origin,
            heading_xz: self.player_heading_xz,
            clip_cursor: None,
            shared_clip_hits: vec![false; self.bodies.len()],
            pet_clip_cursor: 0,
        }
    }

    /// MeleeChargeTeleport checks a one-metre approach offset, then samples
    /// alternative positions at twenty-degree intervals around the target.
    #[wfsim_gas_macro::metered]
    pub(crate) fn teleport_to_melee_target(&self, loc: &mut Melee3dLocomotion, range: f64) {
        let target = self.root(0);
        let approach = target.minus(loc.pos);
        if approach.length() > range || approach.length() <= 1.0 { return; }
        let Some(dir) = approach.normalized() else { return };
        let preferred = target.along(dir, -1.0);
        let available = |p| self.bodies.iter().all(|b| b.distance(p) >= f64::from(controller_radius(self.input.player.controller)));
        let landing = std::iter::once(preferred).chain((0..18).map(|step| {
            let angle = (step as f64 * 20.0).to_radians();
            target.along(Vec3([libm::sin(angle), 0.0, libm::cos(angle)]), 1.0)
        })).find(|p| available(*p));
        if let Some(p) = landing {
            loc.pos = p;
            loc.action_origin = p;
            loc.clip_cursor = None;
        }
    }

    pub fn can_apply_lifted(&self, body: usize) -> bool {
        self.bodies.get(body).is_none_or(|b| b.can_lift_og0)
    }

    pub fn can_apply_knockdown(&self, body: usize) -> bool {
        self.bodies.get(body).is_none_or(|b| b.can_kd_og0)
    }

    pub fn resists_push_pull(&self, body: usize) -> bool {
        self.bodies.get(body).is_some_and(|b| b.resist_push_pull)
    }

    pub fn stagger_cd_s(&self, body: usize) -> [f64; 2] {
        self.bodies
            .get(body)
            .map_or([0.0, 0.0], |b| [f64::from(b.stagger_cd_s[0]), f64::from(b.stagger_cd_s[1])])
    }

    pub fn hp_bucket_stagger(&self, body: usize) -> bool {
        self.bodies.get(body).is_some_and(|b| b.hp_bucket_stagger)
    }

    pub fn impact_vip_escalation(&self, body: usize) -> bool {
        self.bodies.get(body).is_some_and(|b| b.impact_vip_escalation)
    }

    pub fn cold_slow_base(&self, body: usize) -> f64 {
        self.bodies.get(body).map_or(0.50, |b| f64::from(b.cold_slow_base))
    }

    #[allow(clippy::too_many_arguments)]
    #[wfsim_gas_macro::metered]
    pub fn sweep_melee_event(
        &self,
        profile: &crate::rules::geometry::MeleeSweepProfile,
        binding: Option<crate::rules::geometry::MeleeClipBinding>,
        is_projectile_event: bool,
        modified_range_m: f64,
        all_around: bool,
        eligible: &[bool],
        pinned: bool,
        locomotion: &mut Melee3dLocomotion,
    ) -> Melee3dOutcome {
        self.sweep_melee_event_with_poses(
            profile,
            binding,
            is_projectile_event,
            modified_range_m,
            all_around,
            eligible,
            None,
            None,
            pinned,
            locomotion,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[wfsim_gas_macro::metered]
    pub fn sweep_melee_event_with_poses(
        &self,
        profile: &crate::rules::geometry::MeleeSweepProfile,
        binding: Option<crate::rules::geometry::MeleeClipBinding>,
        is_projectile_event: bool,
        modified_range_m: f64,
        all_around: bool,
        eligible: &[bool],
        reaction_poses: Option<&[u8]>,
        clip_clock: Option<(f64, f64)>,
        pinned: bool,
        locomotion: &mut Melee3dLocomotion,
    ) -> Melee3dOutcome {
        use crate::rules::geometry::{
            advance_player_cct, advance_root_interval, append_step_queries,
            evaluate_query_against_proxies, query_aabb, sample_channel_endpoints, MeleeSweepHit,
            SweepQuery,
        };

        let atlas = crate::data::melee_3d::atlas();

        let obstacles: Vec<(Vec3, f64)> = self
            .bodies
            .iter()
            .enumerate()
            .filter(|&(i, _)| eligible.get(i).copied().unwrap_or(false))
            .map(|(_, b)| (b.root, b.melee_contact_r))
            .collect();

        let reorient_heading = |loc: &mut Melee3dLocomotion| {
            let target_idx = if eligible.first().copied().unwrap_or(false) {
                Some(0usize)
            } else {
                self.bodies
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| eligible.get(i).copied().unwrap_or(false))
                    .min_by(|(_, a), (_, b)| {
                        let (ax, az) = (a.root.0[0] - loc.pos.0[0], a.root.0[2] - loc.pos.0[2]);
                        let (bx, bz) = (b.root.0[0] - loc.pos.0[0], b.root.0[2] - loc.pos.0[2]);
                        (ax * ax + az * az).total_cmp(&(bx * bx + bz * bz))
                    })
                    .map(|(i, _)| i)
            };
            if let Some(idx) = target_idx {
                let r = self.bodies[idx].root;
                if let Some(dir) = Vec3([r.0[0] - loc.pos.0[0], 0., r.0[2] - loc.pos.0[2]]).normalized() {
                    loc.heading_xz = (dir.0[0], dir.0[2]);
                }
            }
        };

        let mut queries: Vec<SweepQuery> = Vec::new();
        let mut trace_start = Vec3([
            locomotion.pos.0[0],
            locomotion.pos.0[1] + 1.0 * self.player_scale,
            locomotion.pos.0[2],
        ]);
        let mut trace_end = trace_start;

        let range_ratio = if !profile.radius_only
            && profile.base_range_m > 1e-4
            && modified_range_m.is_finite()
            && modified_range_m > 0.0
        {
            (modified_range_m as f32) / profile.base_range_m
        } else {
            1.0_f32
        };

        match binding {
            Some(b) => {
                let new_action = locomotion.clip_cursor.is_none_or(|(cid, _)| cid != b.clip_id);
                if new_action {
                    if let Some((old_cid, old_tau)) = locomotion.clip_cursor.take() {
                        if !pinned && old_tau < 1.0 {
                            locomotion.pos = advance_root_interval(
                                &atlas,
                                old_cid,
                                old_tau,
                                1.0,
                                locomotion.pos,
                                locomotion.heading_xz,
                                self.player_scale,
                                &obstacles,
                            );
                        }
                    }
                    reorient_heading(locomotion);
                    locomotion.action_origin = locomotion.pos;
                    locomotion.clip_cursor = Some((b.clip_id, 0.0));
                    locomotion.shared_clip_hits.fill(false);
                }

                let max_tau = locomotion.clip_cursor.map_or(0.0, |(_, t)| t);

                if is_projectile_event || b.window_ordinal == u16::MAX {
                    if b.ends_action {
                        if !pinned && max_tau < 1.0 {
                            locomotion.pos = advance_root_interval(
                                &atlas,
                                b.clip_id,
                                max_tau,
                                1.0,
                                locomotion.pos,
                                locomotion.heading_xz,
                                self.player_scale,
                                &obstacles,
                            );
                        }
                        locomotion.clip_cursor = None;
                    }
                    return self.fallback_melee_outcome(
                        locomotion.pos,
                        locomotion.heading_xz,
                        Vec::new(),
                    );
                }

                if let Some((t0, t1, ch, flags, win_id)) =
                    atlas.window(b.clip_id, b.window_ordinal as usize)
                {
                    let ch_idx = (ch as usize).min(4);
                    let proxy = &profile.channels[ch_idx];
                    let raw_r = f64::from(if proxy.radius_override > 0.0 {
                        proxy.radius_override
                    } else {
                        profile.sweep_radius_m
                    }) * self.player_scale;
                    let raw_hh = f64::from(profile.half_height_m) * self.player_scale;

                    let mut sweep_pos = if pinned {
                        locomotion.pos
                    } else if t0 < max_tau - 1e-6 {
                        advance_root_interval(
                            &atlas,
                            b.clip_id,
                            0.0,
                            t0,
                            locomotion.action_origin,
                            locomotion.heading_xz,
                            self.player_scale,
                            &obstacles,
                        )
                    } else {
                        advance_root_interval(
                            &atlas,
                            b.clip_id,
                            max_tau,
                            t0,
                            locomotion.pos,
                            locomotion.heading_xz,
                            self.player_scale,
                            &obstacles,
                        )
                    };

                    if flags == 1 || (t1 - t0).abs() <= 1e-7 {
                        if let Some((b_pt, e_pt)) = sample_channel_endpoints(
                            &atlas,
                            profile,
                            b.clip_id,
                            b.weapon_clip_id,
                            ch_idx,
                            t0,
                            sweep_pos,
                            locomotion.heading_xz,
                            self.player_scale,
                            range_ratio,
                        ) {
                            trace_start = b_pt;
                            trace_end = e_pt;
                            let center = Vec3([
                                sweep_pos.0[0],
                                sweep_pos.0[1] + 1.0 * self.player_scale,
                                sweep_pos.0[2],
                            ]);
                            let seg2_r = f64::from(range_ratio).max(1.0) * raw_r;
                            queries.push(SweepQuery {
                                time: t0,
                                channel: ch,
                                window_id: win_id,
                                shape_kind: 2,
                                radius: seg2_r,
                                start: center,
                                end: center,
                                translation: e_pt.minus(center),
                            });
                        }
                    } else {
                        let mut times = Vec::new();
                        if let Some((start, duration)) = clip_clock {
                            let dt = self.input.frame_seconds;
                            times.push(t0);
                            let first = ((start + f64::from(t0) * duration) / dt).floor() as i64 + 1;
                            let last = ((start + f64::from(t1) * duration) / dt).floor() as i64;
                            for frame in first..=last {
                                times.push(((frame as f64 * dt - start) / duration) as f32);
                            }
                            times.push(t1);
                        } else {
                            atlas.window_sample_times(b.clip_id, t0, t1, &mut times);
                        }
                        let (mut prx, mut prz) = atlas.interp_root_xz(b.clip_id, t0);
                        let mut prev_ep = sample_channel_endpoints(
                            &atlas,
                            profile,
                            b.clip_id,
                            b.weapon_clip_id,
                            ch_idx,
                            t0,
                            sweep_pos,
                            locomotion.heading_xz,
                            self.player_scale,
                            range_ratio,
                        );
                        if let Some((bp, ep)) = prev_ep {
                            trace_start = bp;
                            trace_end = ep;
                        }
                        for &tau in times.iter().skip(1) {
                            if !pinned {
                                let (rx, rz) = atlas.interp_root_xz(b.clip_id, tau);
                                sweep_pos = advance_player_cct(
                                    sweep_pos,
                                    locomotion.heading_xz,
                                    self.player_scale,
                                    rx - prx,
                                    rz - prz,
                                    &obstacles,
                                );
                                prx = rx;
                                prz = rz;
                            }
                            let curr_ep = sample_channel_endpoints(
                                &atlas,
                                profile,
                                b.clip_id,
                                b.weapon_clip_id,
                                ch_idx,
                                tau,
                                sweep_pos,
                                locomotion.heading_xz,
                                self.player_scale,
                                range_ratio,
                            );
                            if let (Some((bp, ep)), Some((bc, ec))) = (prev_ep, curr_ep) {
                                trace_end = ec;
                                append_step_queries(
                                    sweep_pos,
                                    bp,
                                    ep,
                                    bc,
                                    ec,
                                    raw_r,
                                    raw_hh,
                                    range_ratio,
                                    ch,
                                    win_id,
                                    tau,
                                    &mut queries,
                                );
                            }
                            if curr_ep.is_some() {
                                prev_ep = curr_ep;
                            }
                        }
                    }

                    let next_max_tau = if t1 > max_tau {
                        if !pinned {
                            locomotion.pos = sweep_pos;
                        }
                        t1
                    } else {
                        max_tau
                    };

                    if b.ends_action {
                        if !pinned && next_max_tau < 1.0 {
                            locomotion.pos = advance_root_interval(
                                &atlas,
                                b.clip_id,
                                next_max_tau,
                                1.0,
                                locomotion.pos,
                                locomotion.heading_xz,
                                self.player_scale,
                                &obstacles,
                            );
                        }
                        locomotion.clip_cursor = None;
                    } else {
                        locomotion.clip_cursor = Some((b.clip_id, next_max_tau));
                    }
                }
            }
            None => {
                locomotion.clip_cursor = None;
                locomotion.shared_clip_hits.fill(false);
                if is_projectile_event {
                    return self.fallback_melee_outcome(
                        locomotion.pos,
                        locomotion.heading_xz,
                        Vec::new(),
                    );
                }
                reorient_heading(locomotion);
                let reach = if modified_range_m.is_finite() && modified_range_m > 0.0 {
                    modified_range_m
                } else {
                    f64::from(profile.base_range_m).max(1.5)
                };
                let center = Vec3([
                    locomotion.pos.0[0],
                    locomotion.pos.0[1] + 1.0 * self.player_scale,
                    locomotion.pos.0[2],
                ]);
                let rad = f64::from(profile.sweep_radius_m).max(0.3) * self.player_scale;
                let hh = f64::from(profile.half_height_m).max(0.35) * self.player_scale;
                let (fx, fz) = locomotion.heading_xz;
                let tip = Vec3([center.0[0] + fx * reach, center.0[1], center.0[2] + fz * reach]);
                trace_start = center;
                trace_end = tip;
                if all_around {
                    for &(dx, dz) in &[(fx, fz), (fz, -fx), (-fx, -fz), (-fz, fx)] {
                        queries.push(SweepQuery {
                            time: 0.5,
                            channel: 0,
                            window_id: 1,
                            shape_kind: 3,
                            radius: rad,
                            start: Vec3([center.0[0], center.0[1] + hh, center.0[2]]),
                            end: Vec3([center.0[0], center.0[1] - hh, center.0[2]]),
                            translation: Vec3([dx * reach, 0.0, dz * reach]),
                        });
                    }
                } else {
                    queries.push(SweepQuery {
                        time: 0.5,
                        channel: 0,
                        window_id: 1,
                        shape_kind: 3,
                        radius: rad,
                        start: Vec3([center.0[0], center.0[1] + hh, center.0[2]]),
                        end: Vec3([center.0[0], center.0[1] - hh, center.0[2]]),
                        translation: Vec3([fx * reach, 0.0, fz * reach]),
                    });
                }
            }
        }

        let mut local_hits = vec![false; self.bodies.len()];
        if locomotion.shared_clip_hits.len() != self.bodies.len() {
            locomotion.shared_clip_hits.resize(self.bodies.len(), false);
        }
        let hit_mask: &mut [bool] = if profile.use_hand_history {
            &mut local_hits
        } else {
            &mut locomotion.shared_clip_hits
        };

        let active_cc_poses: Option<Vec<Option<CcPoseGeometry>>> = reaction_poses
            .filter(|rp| rp.iter().any(|&v| crate::data::unified_3d::is_reaction_pose(v)))
            .map(|rp| {
                self.bodies
                    .iter()
                    .enumerate()
                    .map(|(bi, body)| {
                        let st = rp.get(bi).copied().unwrap_or(0);
                        if !crate::data::unified_3d::is_reaction_pose(st) {
                            return None;
                        }
                        let locals = crate::data::unified_3d::enemy_reaction_pose_proxies(
                            body.pose_idx,
                            st,
                            self.input.enemies.get(bi)?.proxies.as_slice(),
                        )?;
                        if locals.len() != body.proxies.len() {
                            return None;
                        }
                        let mut mp_vec = Vec::with_capacity(locals.len());
                        let mut clo = Vec3([f64::INFINITY; 3]);
                        let mut chi = Vec3([f64::NEG_INFINITY; 3]);
                        for (prep, local_mat) in body.proxies.iter().zip(locals) {
                            let src_p = &prep.proxy;
                            let world_mat = body.world.compose(local_mat);
                            let collider = Collider::new(src_p.shape, world_mat).ok()?;
                            for k in 0..3 {
                                clo.0[k] = clo.0[k].min(collider.low.0[k]);
                                chi.0[k] = chi.0[k].max(collider.high.0[k]);
                            }
                            let (seg_a, seg_b, world_radius) = match src_p.shape {
                                Shape::Box { half_extents: [hx, hy, hz] } => (
                                    world_mat.point(Vec3([0., -hy, 0.])),
                                    world_mat.point(Vec3([0., hy, 0.])),
                                    crate::rules::math::Portable::hypot_portable(hx, hz) * collider.scale,
                                ),
                                _ => {
                                    let (r, half) = src_p.shape.radius_and_half_height();
                                    (
                                        world_mat.point(Vec3([0., -half, 0.])),
                                        world_mat.point(Vec3([0., half, 0.])),
                                        r * collider.scale,
                                    )
                                }
                            };
                            mp_vec.push(crate::rules::geometry::EnemyProxyShape {
                                cache_index: src_p.cache_index,
                                part: src_p.part,
                                shape: src_p.shape,
                                inv_world: collider.inverse,
                                seg_a,
                                seg_b,
                                world_radius,
                                ray_enabled: src_p.ray_enabled,
                            });
                        }
                        Some(CcPoseGeometry {
                            melee_proxies: mp_vec.into_boxed_slice(),
                            min_32: clo.0.map(pad_down_4ulp),
                            max_32: chi.0.map(pad_up_4ulp),
                        })
                    })
                    .collect()
            });

        let mut hits: Vec<MeleeSweepHit> = Vec::new();
        let mut step_hits: Vec<MeleeSweepHit> = Vec::new();

        for (step_idx, q) in queries.iter().enumerate() {
            let (qlo, qhi) = query_aabb(q);
            let qlo32 = qlo.0.map(|v| v as f32);
            let qhi32 = qhi.0.map(|v| v as f32);
            if active_cc_poses.is_none()
                && (qhi32[0] < self.soa.scene_low[0]
                    || qlo32[0] > self.soa.scene_high[0]
                    || qhi32[1] < self.soa.scene_low[1]
                    || qlo32[1] > self.soa.scene_high[1]
                    || qhi32[2] < self.soa.scene_low[2]
                    || qlo32[2] > self.soa.scene_high[2])
            {
                continue;
            }
            step_hits.clear();
            for (bi, body) in self.bodies.iter().enumerate() {
                if !eligible.get(bi).copied().unwrap_or(false) || hit_mask[bi] {
                    continue;
                }
                if let Some(pose_geom) = active_cc_poses.as_ref().and_then(|v| v.get(bi)).and_then(Option::as_ref) {
                    if qhi32[0] < pose_geom.min_32[0]
                        || qlo32[0] > pose_geom.max_32[0]
                        || qhi32[1] < pose_geom.min_32[1]
                        || qlo32[1] > pose_geom.max_32[1]
                        || qhi32[2] < pose_geom.min_32[2]
                        || qlo32[2] > pose_geom.max_32[2]
                    {
                        continue;
                    }
                    if let Some((proxy_idx, part, pt, dist)) =
                        evaluate_query_against_proxies(q, &pose_geom.melee_proxies, profile.direct_contact)
                    {
                        step_hits.push(MeleeSweepHit {
                            body: bi,
                            proxy: proxy_idx,
                            part,
                            point: pt,
                            distance: dist,
                            time_norm: q.time,
                            step_order: step_idx as u32,
                        });
                    }
                    continue;
                }
                if qhi32[0] < self.soa.actor_min_x[bi]
                    || qlo32[0] > self.soa.actor_max_x[bi]
                    || qhi32[1] < self.soa.actor_min_y[bi]
                    || qlo32[1] > self.soa.actor_max_y[bi]
                    || qhi32[2] < self.soa.actor_min_z[bi]
                    || qlo32[2] > self.soa.actor_max_z[bi]
                {
                    continue;
                }
                if let Some((proxy_idx, part, pt, dist)) =
                    evaluate_query_against_proxies(q, body.sweep_shapes(), profile.direct_contact)
                {
                    step_hits.push(MeleeSweepHit {
                        body: bi,
                        proxy: proxy_idx,
                        part,
                        point: pt,
                        distance: dist,
                        time_norm: q.time,
                        step_order: step_idx as u32,
                    });
                }
            }
            if step_hits.len() > 1 {
                step_hits.sort_unstable_by(|a, b| {
                    a.distance.total_cmp(&b.distance).then(a.body.cmp(&b.body))
                });
            }
            for h in &step_hits {
                hit_mask[h.body] = true;
                hits.push(*h);
            }
        }

        let mut outcome = self.fallback_melee_outcome(locomotion.pos, locomotion.heading_xz, hits);
        outcome.flight.muzzle = trace_start;
        outcome.flight.aim_target = trace_end;
        if let Some(dir) = trace_end.minus(trace_start).normalized() {
            outcome.flight.direction = dir;
        }
        outcome
    }

    #[wfsim_gas_macro::metered]
    fn fallback_melee_outcome(
        &self,
        player_pos: Vec3,
        heading_xz: (f64, f64),
        hits: Vec<crate::rules::geometry::MeleeSweepHit>,
    ) -> Melee3dOutcome {
        let hand = Vec3([
            player_pos.0[0],
            player_pos.0[1] + 1.0 * self.player_scale,
            player_pos.0[2],
        ]);
        let dir = Vec3([heading_xz.0, 0.0, heading_xz.1]);
        let impacts = hits
            .iter()
            .map(|h| Impact {
                body: h.body,
                proxy: h.proxy,
                part: h.part,
                point: h.point,
                exit: h.point,
                seconds: f64::from(h.time_norm),
                travel: h.distance,
                material: 0.0,
                remaining: 0.0,
                radial: false,
                radial_distance: 0.0,
            })
            .collect();
        Melee3dOutcome {
            hits,
            player_pos,
            flight: Flight {
                muzzle: hand,
                camera: self.camera,
                basis_origin: player_pos,
                head_anchor: self.bodies[0].anchor,
                aim_target: hand.along(dir, 1.0),
                direction: dir,
                steering_target: None,
                impacts,
                blast_center: None,
                radial_impacts: Vec::new(),
                beam_endpoint: None,
                beam_contacts: Vec::new(),
                entity: Some("melee_sweep_3d"),
                redirects: Vec::new(),
                bends: Vec::new(),
                detonations: Vec::new(),
                stopped_at: None,
                fire_origin: None,
            },
        }
    }

    /// Precompute exact 3D radial distances from each enemy's AABB center (`body_aabb_center`)
    /// to every enemy's PhysX radial overlap shape for area status/augment propagation
    /// (`Acid Shells`, `Thermagnetic Shells`, `Vulcan Blitz`, `Combustion Beam`, `Blast`, `Gas`, `Electricity`).
    pub fn build_3d_neighbours(&self) -> crate::rules::space::Neighbours {
        self.radial_neighbours.clone().unwrap_or_else(|| self.compute_3d_neighbours())
    }

    fn compute_3d_neighbours(&self) -> crate::rules::space::Neighbours {
        let max_reach = 25.0 + crate::rules::space::BODY_RADIUS_M;
        let near = (0..self.bodies.len())
            .map(|from| {
                let center = self.body_aabb_center(from);
                let mut row: Vec<(f64, u32)> = (0..self.bodies.len())
                    .filter_map(|j| {
                        let d = if j == from {
                            0.0
                        } else {
                            self.distance_to_radial_body(center, j)
                                + crate::rules::space::BODY_RADIUS_M
                        };
                        (d <= max_reach + 1e-9).then_some((d, j as u32))
                    })
                    .collect();
                row.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                row
            })
            .collect();
        crate::rules::space::Neighbours::from_near(near)
    }
}

#[cfg(test)]
#[path = "../../tests/fixtures/geometry/scene.rs"]
pub(crate) mod fixture;

#[cfg(test)]
mod tests;
