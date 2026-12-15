// SPDX-License-Identifier: AGPL-3.0-or-later
use super::FightParams;
use crate::scene::{FireOrigin, Flight, Scene};
use std::sync::{Arc, Weak};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    head: bool,
    eligible: u64,
    origin: Option<([u64; 3], usize, Option<usize>, usize)>,
    width: u64,
    range: u64,
    pierce: u64,
    every_body: bool,
}

#[wfsim_gas_macro::metered]
impl Key {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        scene: &Scene,
        head: bool,
        eligible: &[bool],
        head_attractors: &[bool],
        fire_origin: Option<FireOrigin>,
        width: f64,
        range: f64,
        pierce: f64,
        every_body: bool,
    ) -> Option<Self> {
        if !(2..=64).contains(&eligible.len()) || eligible.len() != scene.body_count()
            || head_attractors.len() != eligible.len()
        {
            return None;
        }
        let mut mask = 0;
        for (i, (&live, &attractor)) in eligible.iter().zip(head_attractors).enumerate() {
            if attractor {
                return None;
            }
            mask |= u64::from(live) << i;
        }
        Some(Self {
            head,
            eligible: mask,
            origin: fire_origin.map(FireOrigin::identity),
            width: width.to_bits(),
            range: range.to_bits(),
            pierce: pierce.to_bits(),
            every_body,
        })
    }
}

struct Row {
    key: Key,
    pristine: Flight,
}

/// One unmodified trace per aim choice for this seat's current form and pose.
pub(in crate::fight) struct StraightFlights<'p> {
    active: &'p FightParams,
    scene: Weak<Scene>,
    rows: [Option<Row>; 2],
}

#[wfsim_gas_macro::metered]
impl<'p> StraightFlights<'p> {
    pub(super) fn get(
        held: &Option<Box<Self>>, active: &FightParams, scene: &Arc<Scene>, key: Key,
    ) -> Option<Flight> {
        let held = held.as_ref()?;
        if !std::ptr::eq(held.active, active) || held.scene.as_ptr() != Arc::as_ptr(scene) {
            return None;
        }
        let row = held.rows[usize::from(key.head)].as_ref()?;
        (row.key == key).then(|| row.pristine.clone())
    }

    pub(super) fn store(
        held: &mut Option<Box<Self>>, active: &'p FightParams, scene: &Arc<Scene>, key: Key,
        path: &Flight,
    ) {
        if held.as_ref().is_none_or(|h| !std::ptr::eq(h.active, active) || h.scene.as_ptr() != Arc::as_ptr(scene)) {
            *held = Some(Box::new(Self { active, scene: Arc::downgrade(scene), rows: Default::default() }));
        }
        held.as_mut().unwrap().rows[usize::from(key.head)] = Some(Row { key, pristine: path.clone() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_trace_is_pristine_and_bound_to_live_inputs() {
        let input = serde_json::from_value(crate::scene::fixture::scene(1, 2, false, false, false)).unwrap();
        let scene = Arc::new(Scene::new(input, 4).unwrap());
        let active = FightParams::default();
        let live = [true; 4];
        let key = |live: &[bool], attracted: &[bool], width: f64| {
            Key::new(&scene, false, live, attracted, None, width, 20., 0., true)
        };
        let ordinary = key(&live, &[false; 4], 0.).unwrap();
        let mut saved = scene.launch_flight(false, 0., 0., &live, None);
        let expected = serde_json::to_value(&saved).unwrap();
        let mut held = None;
        StraightFlights::store(&mut held, &active, &scene, ordinary, &saved);
        saved.beam_endpoint = Some(scene.muzzle());
        let mut hit = StraightFlights::get(&held, &active, &scene, ordinary).unwrap();
        assert_eq!(serde_json::to_value(&hit).unwrap(), expected);
        hit.detonations.extend_from_slice(&[crate::scene::DetonationTrace {
            point: scene.muzzle(), seconds: 0., travel: 0., body: None, expired: true,
        }]);
        assert!(StraightFlights::get(&held, &active, &scene, ordinary).unwrap().detonations.is_empty());
        assert!(key(&live, &[false, true, false, false], 0.).is_none());
        for changed in [key(&[false, true, true, true], &[false; 4], 0.).unwrap(),
                        key(&live, &[false; 4], -0.).unwrap()] {
            assert!(StraightFlights::get(&held, &active, &scene, changed).is_none());
        }
        assert!(StraightFlights::get(&held, &FightParams::default(), &scene, ordinary).is_none());
        let other = Arc::new((*scene).clone());
        assert!(StraightFlights::get(&held, &active, &other, ordinary).is_none());
    }
}
