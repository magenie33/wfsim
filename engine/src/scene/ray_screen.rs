// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{Prepared, Ray, Scene, Shape, Vec3};
use std::sync::Arc;

const BINS: usize = 128;
const EDGE: f64 = 1.0;

pub(super) struct Candidates<'a> {
    pub(super) actors: u64,
    x: &'a [u64],
    y: &'a [u64],
}

#[wfsim_gas_macro::metered]
impl Candidates<'_> {
    pub(super) fn slots(&self, body: usize) -> u32 {
        let both = self.x[body] & self.y[body];
        both as u32 | (both >> 32) as u32
    }
}

struct AxisBins {
    actors: [u64; BINS],
    slots: Vec<u64>,
}

#[wfsim_gas_macro::metered]
impl AxisBins {
    fn new(count: usize) -> Self {
        Self { actors: [0; BINS], slots: vec![0; BINS * count] }
    }

    fn mark(&mut self, count: usize, body: usize, slot: usize, lo: f64, hi: f64) {
        if hi < -EDGE || lo > EDGE { return; }
        for i in bin(lo)..=bin(hi) {
            self.actors[i] |= 1 << body;
            self.slots[i * count + body] |= 1 << slot;
        }
    }
}

#[wfsim_gas_macro::metered]
fn bin(slope: f64) -> usize {
    (((slope + EDGE) * (BINS as f64 / (2. * EDGE))) as usize).min(BINS - 1)
}

struct Screen {
    origin: [u64; 3],
    width: u64,
    forward: usize,
    sign: f64,
    x: AxisBins,
    y: AxisBins,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key { origin: [u64; 3], width: u64 }

#[derive(Default)]
struct Row {
    screen: Option<Screen>,
    pending: Option<Key>,
}

#[wfsim_gas_macro::metered]
impl Screen {
    fn build(scene: &Scene, ray: Ray) -> Self {
        let count = scene.body_count();
        let forward = (0..3).max_by(|&a, &b| ray.direction.0[a].abs().total_cmp(&ray.direction.0[b].abs())).unwrap();
        let sign = ray.direction.0[forward].signum();
        let mut s = Self { origin: ray.origin.0.map(f64::to_bits), width: ray.width.to_bits(),
            forward, sign, x: AxisBins::new(count), y: AxisBins::new(count) };
        for (body, b) in scene.bodies.iter().enumerate() {
            for (slot, p) in b.proxies.iter().enumerate().filter(|(_, p)| p.proxy.ray_enabled) {
                if b.radial_bounds.is_some() && s.mark_proxy(p, ray, count, body, slot) { continue; }
                s.x.mark(count, body, slot, -EDGE, EDGE);
                s.y.mark(count, body, slot, -EDGE, EDGE);
            }
        }
        s
    }

    // Project a box onto the chosen forward face. A box crossing the eye plane
    // has an unbounded slope only on the side that reaches the plane.
    fn mark_box(&mut self, lo: [f64; 3], hi: [f64; 3], count: usize, body: usize, slot: usize) {
        let f = self.forward;
        let (near, far) = if self.sign > 0. { (lo[f], hi[f]) } else { (-hi[f], -lo[f]) };
        if far < 0. { return; }
        let slope = |axis: usize| {
            if far <= 1e-10 { return (-EDGE, EDGE); }
            let lower = if lo[axis] >= 0. { lo[axis] / far }
                else if near > 1e-10 { lo[axis] / near } else { -EDGE };
            let upper = if hi[axis] <= 0. { hi[axis] / far }
                else if near > 1e-10 { hi[axis] / near } else { EDGE };
            (lower - 1e-9, upper + 1e-9)
        };
        let (xmin, xmax) = slope((f + 1) % 3);
        let (ymin, ymax) = slope((f + 2) % 3);
        if xmin > EDGE || xmax < -EDGE || ymin > EDGE || ymax < -EDGE { return; }
        self.x.mark(count, body, slot, xmin, xmax);
        self.y.mark(count, body, slot, ymin, ymax);
    }

    fn mark_proxy(&mut self, p: &Prepared, ray: Ray, count: usize, body: usize, slot: usize) -> bool {
        let (radius, half) = match p.proxy.shape {
            Shape::Capsule { radius, height } => (radius, 0.5 * height),
            Shape::Sphere { radius } => (radius, 0.),
            Shape::Box { .. } => return false,
        };
        let c = &p.collider;
        if !(0.5..=2.).contains(&c.scale) || !(0.0..=16.).contains(&half)
            || !(0.0..=16.).contains(&radius) || p.center.0.iter().any(|v| v.abs() > 256.) { return false; }
        let [a, b] = [-half, half].map(|y| p.proxy.world.point(Vec3([0., y, 0.])));
        for (end, y) in [(a, -half), (b, half)] {
            let diff = c.inverse.point(end).minus(Vec3([0., y, 0.]));
            if !diff.0.iter().all(|v| v.abs() <= 1e-6) { return false; }
        }
        let a = a.minus(ray.origin).0;
        let b = b.minus(ray.origin).0;
        if !a.iter().chain(&b).all(|v| v.abs() <= 128.) { return false; }
        let reach = (17. / 16.) * (c.scale * radius + ray.width) + 0.02;
        self.mark_box(std::array::from_fn(|i| a[i].min(b[i]) - reach),
            std::array::from_fn(|i| a[i].max(b[i]) + reach), count, body, slot);
        if half > 0. {
            // Nearly axial directions retain the reference's subnormal cylinder roots.
            let Some(axis) = p.proxy.world.direction(Vec3([0., 1., 0.])).normalized() else { return false; };
            let local_axis = c.inverse.direction(axis);
            if !(local_axis.0[0].abs() + local_axis.0[2].abs() <= 1e-6
                && local_axis.0[1].abs() >= 0.49) { return false; }
            for sign in [-1., 1.] {
                self.mark_box(axis.0.map(|v| v * sign - 0.025), axis.0.map(|v| v * sign + 0.025),
                    count, body, slot + 32);
            }
        }
        true
    }

    fn candidates(&self, ray: Ray, n: usize) -> Option<Candidates<'_>> {
        let f = self.forward;
        let depth = ray.direction.0[f] * self.sign;
        if depth < 0.5 { return None; }
        let x = ray.direction.0[(f + 1) % 3] / depth;
        let y = ray.direction.0[(f + 2) % 3] / depth;
        if x.abs() > EDGE || y.abs() > EDGE { return None; }
        let (x, y) = (bin(x), bin(y));
        Some(Candidates { actors: self.x.actors[x] & self.y.actors[y],
            x: &self.x.slots[x * n..][..n], y: &self.y.slots[y * n..][..n] })
    }
}

/// A bounded angle index for the posed scene and the current firing origins.
pub(crate) struct RayScreen {
    scene: Arc<Scene>,
    enabled: bool,
    rows: [Row; 2],
}

#[wfsim_gas_macro::metered]
impl RayScreen {
    pub(crate) fn bind<'a>(slot: &'a mut Option<Box<Self>>, scene: &Arc<Scene>) -> Option<&'a mut Self> {
        // A moving crowd invalidates the angle index on each pose. Trace its rays directly.
        if scene.transient_pose { return None; }
        if slot.as_ref().is_none_or(|s| !Arc::ptr_eq(&s.scene, scene)) {
            let enabled = scene.body_count() <= 64 && scene.bodies.iter().all(|b| b.proxies.len() <= 32);
            *slot = Some(Box::new(Self { scene: Arc::clone(scene), enabled, rows: Default::default() }));
        }
        slot.as_deref_mut().filter(|s| s.enabled)
    }

    pub(super) fn candidates(&mut self, scene: &Scene, ray: Ray, head: bool) -> Option<Candidates<'_>> {
        if ray.wave.is_some() || !std::ptr::eq(&*self.scene, scene) || !(0.0..=8.).contains(&ray.width)
            || !ray.origin.0.iter().all(|v| v.abs() <= 256.) || !(0.99..=1.01).contains(&ray.direction.dot(ray.direction)) {
            return None;
        }
        let row = &mut self.rows[usize::from(head)];
        let key = Key { origin: ray.origin.0.map(f64::to_bits), width: ray.width.to_bits() };
        if row.screen.as_ref().is_none_or(|s| s.origin != key.origin || s.width != key.width) {
            if row.pending != Some(key) { row.pending = Some(key); return None; }
            row.screen = Some(Screen::build(scene, ray));
            row.pending = None;
        }
        row.screen.as_ref()?.candidates(ray, scene.body_count())
    }
}

#[cfg(test)]
#[path = "tests/ray_screen.rs"]
mod tests;
