// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scenario attacks resolve on their source's animation clock.

use super::*;
use crate::data::tenno::IncomingHit;

#[derive(Clone, Copy)]
pub(super) struct IncomingAttack {
    seat: usize,
    hit: IncomingHit,
    clock: f64,
    remaining: f64,
}

#[wfsim_gas_macro::metered]
impl IncomingAttack {
    pub(super) fn new(seat: usize, hit: IncomingHit) -> Self {
        Self {
            seat,
            hit,
            clock: hit.at,
            remaining: hit.windup_seconds,
        }
    }

    fn advance(&mut self, until: f64, source: Option<&Body>) {
        while self.remaining > 0.0 && self.clock < until {
            let mut speed: f64 = 1.0;
            let mut boundary = until;
            if let Some(body) = source {
                let mut chill = 0_u32;
                for &expiry in &body.debuffs.freeze {
                    if expiry > self.clock {
                        chill += 1;
                        boundary = boundary.min(expiry);
                    }
                }
                if chill > 0 {
                    // Freeze's action-speed table spans 50% to 90% reduction.
                    speed = 0.5 - 0.05 * f64::from(chill.min(9) - 1);
                }
                for &(_, _, expiry, multiplier) in &body.debuffs.slow_fields {
                    if expiry > self.clock {
                        speed = speed.min(multiplier);
                        boundary = boundary.min(expiry);
                    }
                }
            }
            let elapsed = boundary - self.clock;
            if self.remaining <= elapsed * speed {
                self.clock += self.remaining / speed;
                self.remaining = 0.0;
            } else {
                self.remaining -= elapsed * speed;
                self.clock = boundary;
            }
        }
    }
}

/// Advance every pending windup only to the next world event. A slam may change its rate there.
#[wfsim_gas_macro::metered]
pub(super) fn next(
    attacks: &mut Vec<IncomingAttack>,
    bodies: &[Body],
    before: f64,
    end: f64,
) -> Option<(usize, IncomingHit)> {
    attacks.retain(|attack| {
        let Some(index) = attack.hit.source_body else {
            return true;
        };
        let Some(body) = bodies.get(index) else {
            return false;
        };
        let interrupted = body
            .debuffs
            .last_interrupt
            .into_iter()
            .chain(body.state.last_death_at)
            .any(|at| attack.hit.at <= at && at <= attack.clock);
        !interrupted
    });
    let mut next = None;
    let mut limit = before.min(end);
    for (i, attack) in attacks.iter().enumerate() {
        if attack.clock > limit {
            continue;
        }
        let mut predicted = *attack;
        predicted.advance(limit, attack.hit.source_body.and_then(|b| bodies.get(b)));
        if predicted.remaining == 0.0
            && predicted.clock < end
            && (next.is_none() || predicted.clock < limit)
        {
            limit = predicted.clock;
            next = Some(i);
        }
    }
    for attack in attacks.iter_mut() {
        attack.advance(limit, attack.hit.source_body.and_then(|b| bodies.get(b)));
    }
    next.map(|i| {
        let event = attacks.remove(i);
        (
            event.seat,
            IncomingHit {
                at: event.clock,
                ..event.hit
            },
        )
    })
}
