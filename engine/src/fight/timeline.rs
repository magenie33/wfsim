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
    loop {
        let at = next_status_at(bodies, until);
        if at >= until {
            break;
        }
        // Tick readers take an exclusive upper bound. Include exactly this
        // instant without swallowing a distinct event just after it.
        let bound = at.next_up();
        let mut source = Seat::WIELDER;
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
        if crowd && bodies.iter().any(|b| b.debuffs.has_area_pending(at)) {
            let owner = bodies
                .iter()
                .find_map(|b| b.debuffs.next_area(bound))
                .map_or(source, |(_, s)| s);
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
