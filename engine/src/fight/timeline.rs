// SPDX-License-Identifier: AGPL-3.0-or-later
//! Advance status damage and its immediate consequences in event time.
use super::*;

#[wfsim_gas_macro::metered]
impl<'a> Combatant<'a> {
    pub(super) fn current_form(&self) -> &'a FightParams {
        match &self.params.cycle {
            Some(cycle) if self.incarnon.in_base_form => &cycle.base_form,
            _ => self.params,
        }
    }
}

#[wfsim_gas_macro::metered]
impl DebuffState {
    pub(super) fn tick_owner(&self, key: TickKey) -> Seat {
        match key.class {
            0 => self.dots[key.index as usize].owner,
            1 => self
                .heat
                .as_ref()
                .and_then(|heat| heat.due_source(key.t))
                .map(|(source, _)| source.owner)
                .or(self.heat_owner)
                .unwrap_or(Seat::WIELDER),
            _ => self.blast[key.index as usize].owner,
        }
    }

    #[inline]
    fn next_status_lb(&self) -> f64 {
        if self.idle() {
            return f64::INFINITY;
        }
        let mut t = match self.dots_due {
            Some(due) => due,
            None if self.dots.is_empty() && self.live_dot_types == 0 => f64::INFINITY,
            None => f64::NEG_INFINITY,
        };
        if let Some(h) = &self.heat {
            if h.next_tick <= h.expiry && h.next_tick < t {
                t = h.next_tick;
            }
        }
        for b in &self.blast {
            if b.fuse < t {
                t = b.fuse;
            }
        }
        for s in &self.external {
            if s.due(t) {
                t = s.next;
            }
        }
        t
    }

    fn next_status(&self, until: f64) -> Option<(f64, Seat)> {
        if self.idle() || !self.tick_pass_needed(until) {
            return None;
        }
        let native = self.scan_next(until);
        let external = self
            .external
            .iter()
            .filter(|s| s.due(until))
            .map(|s| s.next)
            .min_by(f64::total_cmp);
        if let Some(t) = external.filter(|t| native.is_none_or(|key| *t <= key.t)) {
            return Some((t, Seat::WIELDER));
        }
        native.map(|key| (key.t, self.tick_owner(key)))
    }

    fn next_area(&self, until: f64) -> Option<(f64, Seat)> {
        if self.radial_ticks.is_empty()
            && self.corpse_clouds.is_empty()
            && self.area_hit.is_empty()
        {
            return None;
        }
        self.radial_ticks
            .iter()
            .map(|p| (p.at, p.owner))
            .chain(
                self.corpse_clouds
                    .iter()
                    .filter(|(p, expiry)| p.at < *expiry)
                    .map(|(p, _)| (p.at, p.owner)),
            )
            .chain(self.area_hit.iter().map(|h| (h.at, h.owner)))
            .filter(|(t, _)| *t < until)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn next_status_at(bodies: &[Body], until: f64) -> f64 {
    let crowd = bodies.len() > 1;
    let mut at = until;
    for body in bodies.iter() {
        let db = &body.debuffs;
        if let Some((t, _)) = db.next_status(at) {
            at = t;
        }
        if crowd {
            if let Some((t, _)) = db.next_area(at) {
                at = t;
            }
        }
    }
    at
}

/// All bodies share one clock. Finish a timestamp before advancing any
/// recipient's mitigation or producing its next pulse. A kill can replace
/// the recipient, so read the next event from the live body after delivery.
#[wfsim_gas_macro::metered]
pub(super) fn advance_status(
    seats: &mut [Combatant],
    bodies: &mut [Body],
    area: &mut AreaProcs,
    until: f64,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
) {
    let crowd = bodies.len() > 1;
    let multiple = seats.len() > 1;
    let world = seats[0].params;
    if !crowd && !multiple {
        let me = &mut seats[0];
        process_ticks(
            &mut me.windows,
            &mut bodies[0],
            &mut me.gal,
            &mut me.arc,
            until,
            world,
            me.fixed.field_active,
            r,
            rec,
            &mut me.d.status,
            &world.foe,
            0,
        );
        return;
    }
    let masked = bodies.len() <= 128;
    let mut lbs = [f64::INFINITY; 128];
    loop {
        let mut at = until;
        let mut cap = until;
        let mut due_mask = 0u128;
        let mut area_owner = None;
        let check_area = crowd
            && bodies
                .first()
                .and_then(|b| b.debuffs.pending_events.as_ref())
                .is_none_or(|p| p.area_flag());
        if masked {
            let mut min_lb = until;
            let mut min_lb_idx = usize::MAX;
            for (index, body) in bodies.iter().enumerate() {
                let db = &body.debuffs;
                let lb = db.next_status_lb();
                lbs[index] = lb;
                if lb < min_lb {
                    min_lb = lb;
                    min_lb_idx = index;
                }
                if check_area {
                    if let Some((t, owner)) = db.next_area(cap) {
                        if t < at {
                            at = t;
                            cap = t.next_up();
                            area_owner = Some(owner);
                        } else if area_owner.is_none() {
                            area_owner = Some(owner);
                        }
                    }
                }
            }
            if min_lb_idx != usize::MAX && min_lb < cap {
                if let Some((t, _)) = bodies[min_lb_idx].debuffs.next_status(cap) {
                    if t < at {
                        at = t;
                        cap = t.next_up();
                        due_mask = 1u128 << min_lb_idx;
                        area_owner = None;
                    } else {
                        due_mask |= 1u128 << min_lb_idx;
                    }
                }
                for (index, body) in bodies.iter().enumerate() {
                    if index == min_lb_idx || lbs[index] >= cap {
                        continue;
                    }
                    if let Some((t, _)) = body.debuffs.next_status(cap) {
                        if t < at {
                            at = t;
                            cap = t.next_up();
                            due_mask = 1u128 << index;
                            area_owner = None;
                        } else {
                            due_mask |= 1u128 << index;
                        }
                    }
                }
            }
        } else {
            for body in bodies.iter() {
                let db = &body.debuffs;
                if let Some((t, _)) = db.next_status(cap) {
                    if t < at {
                        at = t;
                        cap = t.next_up();
                        area_owner = None;
                    }
                }
                if check_area {
                    if let Some((t, owner)) = db.next_area(cap) {
                        if t < at {
                            at = t;
                            cap = t.next_up();
                            area_owner = Some(owner);
                        } else if area_owner.is_none() {
                            area_owner = Some(owner);
                        }
                    }
                }
            }
        }
        if at >= until {
            break;
        }
        // Tick readers take an exclusive upper bound. Include exactly this
        // instant without swallowing a distinct event just after it.
        let bound = at.next_up();
        let mut source = Seat::WIELDER;
        if masked {
            let mut m = due_mask;
            while m != 0 {
                let index = m.trailing_zeros() as usize;
                m &= m - 1;
                let body = &mut bodies[index];
                while let Some((_, owner)) = body.debuffs.next_status(bound) {
                    source = owner;
                    let me = &mut seats[if owner.0 < seats.len() { owner.0 } else { 0 }];
                    let active = me.current_form();
                    let foe = world.body(index).expect("spawned body").params;
                    process_due_ticks(
                        &mut me.windows,
                        body,
                        &mut me.gal,
                        &mut me.arc,
                        bound,
                        me.params,
                        active,
                        r,
                        rec,
                        &mut me.d.status,
                        foe,
                        index,
                        multiple.then_some(owner),
                    );
                }
            }
        } else {
            for (index, body) in bodies.iter_mut().enumerate() {
                while let Some((_, owner)) = body.debuffs.next_status(bound) {
                    source = owner;
                    let me = &mut seats[if owner.0 < seats.len() { owner.0 } else { 0 }];
                    let active = me.current_form();
                    let foe = world.body(index).expect("spawned body").params;
                    process_due_ticks(
                        &mut me.windows,
                        body,
                        &mut me.gal,
                        &mut me.arc,
                        bound,
                        me.params,
                        active,
                        r,
                        rec,
                        &mut me.d.status,
                        foe,
                        index,
                        multiple.then_some(owner),
                    );
                }
            }
        }
        let any_area = crowd
            && bodies
                .first()
                .and_then(|b| b.debuffs.pending_events.as_ref())
                .map_or_else(
                    || bodies.iter().any(|b| b.debuffs.has_area_pending(at)),
                    |p| p.area_due(bodies, at),
                );
        if any_area {
            let owner = area_owner
                .or_else(|| bodies.iter().find_map(|b| b.debuffs.next_area(bound)).map(|(_, s)| s))
                .unwrap_or(source);
            let me = &mut seats[if owner.0 < seats.len() { owner.0 } else { 0 }];
            let active = me.current_form();
            drain_area_for(
                &mut me.windows,
                bodies,
                me.params,
                active,
                area,
                &mut me.gal,
                &mut me.arc,
                r,
                rec,
                at,
                &mut me.d.status,
                multiple.then_some(owner),
            );
        }
    }
}
