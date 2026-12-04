// SPDX-License-Identifier: AGPL-3.0-or-later
//! A projector belongs to the living enemy. Its bubble intercepts fire from outside.
use crate::rules::geometry::{Shape, Vec3};

#[derive(Debug, Clone, Copy)]
pub(super) struct Contact {
    pub(super) from: Vec3,
    pub(super) dir: Vec3,
    pub(super) center: Vec3,
    pub(super) max_radius: f64,
    pub(super) speed: f64,
    pub(super) fired_at: f64,
    pub(super) limit: f64,
}

#[wfsim_gas_macro::metered]
impl Contact {
    pub(super) fn entry(self, radius: f64) -> Option<f64> {
        if radius <= 0. {
            return None;
        }
        let dist = (Shape::Sphere { radius }).intersect(self.from.minus(self.center), self.dir)?;
        (dist > 1e-8 && dist <= self.limit).then_some(self.fired_at + dist / self.speed)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Projector {
    scale: f64,
    last: f64,
    destroyed: bool,
}

#[wfsim_gas_macro::metered]
impl Default for Projector {
    fn default() -> Self {
        Self {
            scale: 1.,
            last: 0.,
            destroyed: false,
        }
    }
}

#[wfsim_gas_macro::metered]
impl Projector {
    pub(super) fn radius(self, max: f64, at: f64) -> f64 {
        if self.destroyed {
            return 0.;
        }
        let scale = (self.scale + (at - self.last - 4.).max(0.) * 0.2).min(1.);
        if scale < 0.35 {
            0.
        } else {
            max * scale
        }
    }
    pub(super) fn strike(&mut self, at: f64, damage: f64, magnetic: bool, broken: bool) {
        self.destroyed = broken;
        self.scale = self.radius(1., at) * (1. - damage.clamp(100., 400.) * (if magnetic { 3. } else { 1. }) * 0.0006);
        if self.scale < 0.35 {
            self.scale = 0.;
        }
        self.last = at;
    }
}
