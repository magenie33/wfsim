// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{beam::ForkedDirect, FightParams};
use crate::model::BeamSpreadMode;
use crate::scene::{FireOrigin, Impact, Scene};
use std::sync::{Arc, Weak};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    head: bool,
    rays: u32,
    eligible: u64,
    attractors: u64,
    origin: Option<([u64; 3], usize, Option<usize>, usize)>,
    cone: u64,
    width: u64,
    pierce: u64,
}

#[wfsim_gas_macro::metered]
impl Key {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn for_tick(
        cone: Option<f64>, active: &FightParams, tendrils: u32, recording: bool,
        eligible: &[bool], attractors: &[bool], fire_origin: Option<FireOrigin>, head: bool,
        rays: u32, width: f64, pierce: f64,
    ) -> Option<Self> {
        let cone = cone?;
        // Only these sampler branches leave both RNG streams and per-ray state untouched.
        let fixed = match active.spread_scaling?.runtime.beam_mode? {
            BeamSpreadMode::ChildQuat { .. } => cone <= 0.,
            BeamSpreadMode::Fan { .. } => true,
            BeamSpreadMode::Smoothed { .. } => false,
        };
        if !fixed || recording || eligible.len() > 64 || attractors.len() != eligible.len()
            || active.beam.is_some_and(|b| b.chain_hops > 0 || b.damage_radius_m > 0. || b.beams_count > 1)
            || (tendrils > 0 && active.tendril_max > 0)
        {
            return None;
        }
        let mask = |flags: &[bool]| flags.iter().enumerate().fold(0, |m, (i, &v)| m | (u64::from(v) << i));
        Some(Self {
            head, rays, eligible: mask(eligible), attractors: mask(attractors),
            origin: fire_origin.map(FireOrigin::identity), cone: cone.to_bits(),
            width: width.to_bits(), pierce: pierce.to_bits(),
        })
    }

    fn slot(self) -> usize {
        usize::from(self.head) * 4 + (self.rays as usize % 4)
    }
}

struct Row {
    key: Key,
    direct: Vec<(Impact, u32)>,
}

/// Ordered physical contacts for repeated deterministic fans within one fight.
pub(in crate::fight) struct ForkContacts<'p> {
    active: &'p FightParams,
    scene: Weak<Scene>,
    rows: [Option<Row>; 8],
}

#[wfsim_gas_macro::metered]
impl<'p> ForkContacts<'p> {
    pub(super) fn get<'a>(
        held: &'a Option<Box<Self>>, active: &FightParams, scene: &Arc<Scene>, key: Key,
    ) -> Option<&'a [(Impact, u32)]> {
        let held = held.as_ref()?;
        if !std::ptr::eq(held.active, active) || held.scene.as_ptr() != Arc::as_ptr(scene) {
            return None;
        }
        let row = held.rows[key.slot()].as_ref()?;
        (row.key == key).then_some(&row.direct)
    }

    pub(super) fn store(
        held: &mut Option<Box<Self>>, active: &'p FightParams, scene: &Arc<Scene>,
        key: Key, direct: &[ForkedDirect],
    ) {
        if held.as_ref().is_none_or(|h| !std::ptr::eq(h.active, active) || h.scene.as_ptr() != Arc::as_ptr(scene)) {
            *held = Some(Box::new(Self { active, scene: Arc::downgrade(scene), rows: Default::default() }));
        }
        let slot = &mut held.as_mut().unwrap().rows[key.slot()];
        let row = slot.get_or_insert_with(|| Row { key, direct: Vec::new() });
        row.key = key;
        row.direct.clear();
        row.direct.extend(direct.iter().map(|d| (d.impact, d.tags)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Spread, SpreadRuntime, SpreadScaling};

    #[test]
    fn deterministic_contacts_require_identical_live_geometry() {
        let mut p = FightParams::default();
        let mode = BeamSpreadMode::ChildQuat { horizontal_ratio: 0.5, quats: &[[0., 0., 0., 1.]; 4] };
        p.spread_scaling = Some(SpreadScaling {
            base: Spread { min_deg: 0., max_deg: 0., sampling: None },
            accuracy_bonus: 0., added_spread: 0.,
            runtime: SpreadRuntime { beam_mode: Some(mode), ..Default::default() },
        });
        let scene = Arc::new(Scene::new(serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap(), 1).unwrap());
        let flags = [true];
        let key = |p: &FightParams, cone, rec, alive: &[bool], redirected: &[bool]| {
            Key::for_tick(Some(cone), p, 0, rec, alive, redirected, None, false, 6, 0.6, 0.)
        };
        let ordinary = key(&p, 0., false, &flags, &[false]).unwrap();
        assert!(key(&p, f64::MIN_POSITIVE, false, &flags, &[false]).is_none());
        assert!(key(&p, 0., true, &flags, &[false]).is_none());
        assert!(key(&p, 0., false, &[true; 65], &[false; 65]).is_none());
        let mut cached = None;
        ForkContacts::store(&mut cached, &p, &scene, ordinary, &[]);
        assert!(ForkContacts::get(&cached, &p, &scene, ordinary).unwrap().is_empty());
        for other in [
            key(&p, 0., false, &[false], &[false]).unwrap(),
            key(&p, 0., false, &flags, &[true]).unwrap(),
            Key { rays: 10, ..ordinary }, Key { head: true, ..ordinary },
            Key { width: 0.6_f64.next_up().to_bits(), ..ordinary },
            Key { pierce: (-0.0_f64).to_bits(), ..ordinary },
            Key { origin: Some(([0; 3], 2, Some(1), 0)), ..ordinary },
        ] {
            assert!(ForkContacts::get(&cached, &p, &scene, other).is_none());
        }
        assert!(ForkContacts::get(&cached, &p.clone(), &scene, ordinary).is_none());
        assert!(ForkContacts::get(&cached, &p, &Arc::new((*scene).clone()), ordinary).is_none());
    }
}
