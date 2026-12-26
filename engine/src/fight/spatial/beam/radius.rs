// SPDX-License-Identifier: AGPL-3.0-or-later
use super::chain_order::ChainOrder;
use crate::rules::geometry::Vec3;
use crate::scene::Scene;
use std::sync::{Arc, Weak};

const ENDPOINT_SLOTS: usize = 8;
const NODE_SLOTS: usize = 16;
const BODY_WORDS: usize = 10;
const MIN_BODIES: usize = 8;
const MAX_BODIES: usize = BODY_WORDS * u64::BITS as usize;

#[derive(Clone, Copy)]
pub(super) struct Query {
    pub center: Vec3,
    pub radius: f64,
    pub node: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    center: [u64; 3],
    radius: u64,
}

#[derive(Default)]
struct Slot {
    pending: Option<Key>,
    row: Option<Row>,
}

struct Row {
    key: Key,
    members: [u64; BODY_WORDS],
}

#[derive(Default)]
struct Rows {
    endpoints: [Slot; ENDPOINT_SLOTS],
    nodes: [Slot; NODE_SLOTS],
}

/// One combatant's beam geometry queries against its currently bound scene.
#[derive(Default)]
pub(in crate::fight) struct RadiusCache {
    scene: Option<Weak<Scene>>,
    rows: Option<Box<Rows>>,
    chain_order: ChainOrder,
}

#[wfsim_gas_macro::metered]
impl RadiusCache {
    pub(in crate::fight::spatial) fn bind_scene(&mut self, scene: &Arc<Scene>) {
        if self.scene.as_ref().is_some_and(|previous| previous.as_ptr() == Arc::as_ptr(scene)) {
            return;
        }
        self.scene = Some(Arc::downgrade(scene));
        self.rows = None;
        self.chain_order = ChainOrder::default();
    }

    pub(super) fn chain_row(
        &mut self, scene: &Scene, root: usize, bodies: usize, reach_sq: f64,
    ) -> Option<&[(f64, usize)]> {
        if !reach_sq.is_finite() || !self.scene.as_ref().is_some_and(|bound| std::ptr::eq(bound.as_ptr(), scene)) {
            return None;
        }
        self.chain_order.row(scene, root, bodies)
    }

    pub(super) fn members(&mut self, scene: &Scene, query: Query, bodies: usize) -> Option<&[u64; BODY_WORDS]> {
        if !(MIN_BODIES..=MAX_BODIES).contains(&bodies) || bodies != scene.body_count()
            || !query.radius.is_finite() || !query.center.0.iter().all(|v| v.is_finite())
        {
            return None;
        }
        let key = Key { center: query.center.0.map(f64::to_bits), radius: query.radius.to_bits() };
        let rows = self.rows.get_or_insert_with(Box::default);
        let slot = if let Some(body) = query.node {
            &mut rows.nodes[body % NODE_SLOTS]
        } else {
            let [x, y, z] = key.center;
            let hash = x.rotate_left(11) ^ y.rotate_left(27) ^ z.rotate_left(43) ^ key.radius;
            let hash = (hash ^ (hash >> 27)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            &mut rows.endpoints[(hash >> (u64::BITS - ENDPOINT_SLOTS.trailing_zeros())) as usize]
        };
        if !slot.row.as_ref().is_some_and(|row| row.key == key) {
            // A one-off center takes the ordinary filtered path and preserves the cached row.
            if slot.pending != Some(key) {
                slot.pending = Some(key);
                return None;
            }
            let mut members = [0; BODY_WORDS];
            let sphere = scene.beam_radius_query(query.center, query.radius);
            for body in 0..bodies {
                if sphere.contains(body) {
                    members[body / 64] |= 1 << (body % 64);
                }
            }
            slot.row = Some(Row { key, members });
            slot.pending = None;
        }
        slot.row.as_ref().map(|row| &row.members)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn visit(
        &mut self, scene: &Scene, query: Query, eligible: &[bool], taken: &mut [bool],
        mut seen: Option<&mut [bool]>, mut hit: impl FnMut(usize),
    ) {
        let members = self.members(scene, query, eligible.len());
        let sphere = if members.is_none() {
            Some(scene.beam_radius_query(query.center, query.radius))
        } else {
            None
        };
        let mut visit = |body: usize| {
            if eligible[body] && !taken[body] && seen.as_deref().is_none_or(|seen| !seen[body])
                && sphere.as_ref().is_none_or(|query| query.contains(body))
            {
                taken[body] = true;
                if let Some(seen) = seen.as_deref_mut() {
                    seen[body] = true;
                }
                hit(body);
            }
        };
        if let Some(members) = members {
            // Enumerate hits in body order, including ties and overlapping proxies.
            for (word, &mask) in members.iter().enumerate() {
                let mut mask = mask;
                while mask != 0 {
                    let bit = mask.trailing_zeros() as usize;
                    visit(word * 64 + bit);
                    mask &= mask - 1;
                }
            }
        } else {
            for body in 0..eligible.len() {
                visit(body);
            }
        }
    }
}
