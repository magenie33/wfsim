// SPDX-License-Identifier: AGPL-3.0-or-later
//! Timed target displacement in the posed combat scene.
use super::*;
use crate::rules::geometry::Vec3;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    from: Vec3,
    to: Vec3,
    start: f64,
    end: f64,
}

#[wfsim_gas_macro::metered]
impl Motion {
    pub(super) fn offset(self, at: f64) -> Vec3 {
        let progress = ((at - self.start) / (self.end - self.start).max(1e-9)).clamp(0., 1.);
        self.from.along(self.to.minus(self.from), progress)
    }
}

#[derive(Clone)]
pub(super) struct MovedScene {
    base: Arc<crate::scene::Scene>,
    offsets: Vec<Vec3>,
    moved: Arc<crate::scene::Scene>,
}

#[wfsim_gas_macro::metered]
pub(super) fn posed(
    base: Arc<crate::scene::Scene>,
    bodies: &[Body],
    at: f64,
    cache: &mut Option<MovedScene>,
) -> Arc<crate::scene::Scene> {
    if !bodies.iter().any(|b| b.debuffs.displacement.is_some()) {
        return base;
    }
    let offsets: Vec<_> = bodies
        .iter()
        .map(|b| {
            b.debuffs
                .displacement
                .map_or(Vec3([0.; 3]), |m| m.offset(at))
        })
        .collect();
    if let Some(saved) = cache
        .as_ref()
        .filter(|s| Arc::ptr_eq(&s.base, &base) && s.offsets == offsets)
    {
        return saved.moved.clone();
    }
    let Some(scene) = base.with_offsets(&offsets) else {
        return base;
    };
    let moved = Arc::new(scene);
    *cache = Some(MovedScene {
        base,
        offsets,
        moved: moved.clone(),
    });
    moved
}

#[wfsim_gas_macro::metered]
pub(super) fn reel(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    hook: crate::model::Harpoon,
    at: f64,
) -> bool {
    if body.state.overguard > 0.
        || body.debuffs.stunned_until > at
        || !scene.can_apply_knockdown(index)
    {
        return false;
    }
    let root = scene.root(index);
    let offset = body
        .debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(at));
    let from = root.along(offset, 1.);
    let player = scene.player_origin();
    let horizontal = Vec3([from.0[0] - player.0[0], 0., from.0[2] - player.0[2]]);
    let near = player.along(horizontal.normalized().unwrap_or(Vec3([0.; 3])), 0.8);
    let delta = near.minus(from);
    let distance = delta.length().min(hook.pull_limit_m);
    let travel = distance / hook.reel_mps;
    let to = offset.along(delta.normalized().unwrap_or(Vec3([0.; 3])), distance);
    body.debuffs.displacement = Some(Motion {
        from: offset,
        to,
        start: at,
        end: at + travel,
    });
    body.debuffs.last_interrupt = Some(at);
    body.debuffs.stunned_until = at + travel.max(hook.hold_seconds);
    body.debuffs.knockdown = Some(body.debuffs.stunned_until);
    true
}

#[wfsim_gas_macro::metered]
pub(super) fn distance(
    body: &Body,
    scene: &crate::scene::Scene,
    index: usize,
    point: Vec3,
    at: f64,
) -> f64 {
    let local = body
        .debuffs
        .displacement
        .map_or(point, |m| point.minus(m.offset(at)));
    scene.distance_to_body(local, index)
}

#[wfsim_gas_macro::metered]
pub(super) fn attract(
    body: &mut Body,
    scene: &crate::scene::Scene,
    index: usize,
    point: Vec3,
    speed: f64,
    at: f64,
) {
    if body.state.overguard > 0. || !scene.can_apply_knockdown(index) {
        return;
    }
    let root = scene.root(index);
    let from = body
        .debuffs
        .displacement
        .map_or(Vec3([0.; 3]), |m| m.offset(at));
    let to = Vec3([point.0[0] - root.0[0], 0., point.0[2] - root.0[2]]);
    body.debuffs.displacement = Some(Motion {
        from,
        to,
        start: at,
        end: at + to.minus(from).length() / speed,
    });
}
