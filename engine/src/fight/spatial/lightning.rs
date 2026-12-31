// SPDX-License-Identifier: AGPL-3.0-or-later
//! Direct-hit lightning callbacks use the struck part and a bounded chain.
use super::*;
use crate::scene::{Impact, Scene};

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn schedule(scene: &Scene, rule: crate::model::LightningChain, hit: Impact, fired: f64,
    instance: u32, eligible: &[bool], failures: &mut u32, rng: &mut Rng, events: &mut Vec<PendingLanding>) {
    if *failures < rule.max_failures && !rng.chance(rule.chance) {
        *failures += 1;
        return;
    }
    *failures = 0;
    let mut current = hit.body;
    let mut seconds = hit.seconds;
    for (hop, delay) in rule.delays.into_iter().enumerate() {
        if hop > 0 && !rng.chance(rule.chain_chance) { break; }
        let origin = scene.body_aabb_center(current);
        let mut candidates = Vec::new();
        let mut total = 0.0;
        for (body, &live) in eligible.iter().enumerate() {
            if !live || scene.input().enemies[body].in_rift != scene.input().enemies[hit.body].in_rift { continue; }
            if hop > 0 && body == current { continue; }
            let delta = scene.body_aabb_center(body).minus(origin);
            let distance = delta.length();
            if distance > rule.range_m { continue; }
            if delta.normalized().is_some_and(|line| scene.floor_contact(origin, line, None, distance)
                .is_some_and(|(_, d, _)| d < distance)) { continue; }
            let weight = if body == hit.body { rule.initial_victim_weight } else { 1.0 };
            total += weight / (1.0 + rule.distance_weight * distance);
            candidates.push((body, total));
        }
        let roll = rng.next_f64() * total;
        let Some(&(body, _)) = candidates.iter().find(|(_, end)| *end > roll) else { break };
        let center = scene.body_aabb_center(body);
        let part = if hit.part == 1 { 1 } else { scene.nearest_part_to(center, body) };
        let point = scene.body_part_origin(body, part);
        seconds += delay;
        let impact = Impact { body, part, point, exit: point, seconds, travel: hit.travel,
            proxy: 0, material: 0.0, remaining: 0.0, radial: false, radial_distance: 0.0 };
        events.push(PendingLanding { lightning: true, instance, follows: instance > 0,
            ..PendingLanding::new(fired + seconds, impact) });
        current = body;
    }
}
