// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::scene::Scene;

const MIN_BODIES: usize = 8;
const MAX_BODIES: usize = 64;

#[derive(Default)]
enum Row {
    #[default]
    Unseen,
    Observed,
    Ready(Box<[(f64, usize)]>),
}

#[derive(Default)]
pub(super) struct ChainOrder {
    rows: Vec<Row>,
}

#[wfsim_gas_macro::metered]
impl ChainOrder {
    pub(super) fn row(
        &mut self,
        scene: &Scene,
        from: usize,
        bodies: usize,
    ) -> Option<&[(f64, usize)]> {
        if !(MIN_BODIES..=MAX_BODIES).contains(&bodies)
            || bodies != scene.body_count()
            || scene.using_reference_fallback()
        {
            return None;
        }
        let rows = &mut self.rows;
        if rows.is_empty() {
            rows.resize_with(bodies, Row::default);
        }
        let row = &mut rows[from];
        match row {
            Row::Unseen => {
                // A one-off origin takes the ordinary scan.
                *row = Row::Observed;
                return None;
            }
            Row::Observed => *row = Row::Ready(build_row(scene, from, bodies)),
            Row::Ready(_) => {}
        }
        match row {
            Row::Ready(order) => Some(order),
            _ => unreachable!(),
        }
    }
}

#[wfsim_gas_macro::metered]
fn build_row(scene: &Scene, from: usize, bodies: usize) -> Box<[(f64, usize)]> {
    // Chain reach uses squared 3D root distances. Radial neighbours use collider distances.
    let root = scene.root(from);
    let mut row = Vec::with_capacity(bodies - 1);
    for body in 0..bodies {
        if body != from {
            let gap = scene.root(body).minus(root);
            let squared = gap.dot(gap);
            if !squared.is_nan() {
                row.push((squared, body));
            }
        }
    }
    row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    row.into_boxed_slice()
}

#[wfsim_gas_macro::metered]
pub(super) fn next_link(
    row: &[(f64, usize)],
    reach_sq: f64,
    eligible: &[bool],
    taken: &[bool],
    seen: &[bool],
    fanout: bool,
) -> Option<usize> {
    let mut revisit = None;
    for &(squared, body) in row {
        if squared > reach_sq {
            break;
        }
        if !eligible[body] || seen[body] {
            continue;
        }
        if !taken[body] {
            return Some(body);
        }
        if !fanout && revisit.is_none() {
            revisit = Some(body);
        }
    }
    revisit
}

#[wfsim_gas_macro::metered]
pub(super) fn fanout_targets(
    row: &[(f64, usize)],
    reach_sq: f64,
    eligible: &[bool],
    taken: &[bool],
    hops: usize,
    node_radius: bool,
) -> Vec<(f64, usize)> {
    // Node splash can consume later candidates, so keep the full in-range tail.
    let limit = if node_radius { usize::MAX } else { hops };
    let mut targets = Vec::new();
    for &(squared, body) in row {
        if squared > reach_sq || targets.len() == limit {
            break;
        }
        if eligible[body] && !taken[body] {
            targets.push((squared, body));
        }
    }
    targets
}

#[cfg(test)]
#[path = "../../tests/chain_order.rs"]
mod tests;
