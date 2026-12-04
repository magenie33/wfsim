// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ballistarii Might is shared by the wielders standing in a deployed spear's field.
use super::*;
use crate::rules::geometry::Vec3;

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub(super) center: Vec3,
    pub(super) start: f64,
    pub(super) end: f64,
    pub(super) radius: f64,
}

#[derive(Default)]
pub(super) struct Boon {
    pub(super) inside_until: f64,
    pub(super) until: f64,
    pub(super) earned: bool,
}

#[wfsim_gas_macro::metered]
pub(super) fn sample(seats: &mut [Combatant], index: usize, at: f64) {
    let me = &mut seats[index];
    let Some(scene) = me.params.scene_3d.as_deref() else {
        return;
    };
    let mut point = scene.player_origin();
    if let Some(travel) = scene.input().player_travel {
        point = point.along(
            me.arc
                .wielder_at(&me.params.tenno, at)
                .travel_offset(travel),
            1.,
        );
    }
    if let Some(shift) = me.bespoke.teleport_shift {
        point = point.along(shift, 1.);
    }
    let inside = seats
        .iter()
        .flat_map(|s| &s.bespoke.support_fields)
        .filter(|f| f.start <= at && at < f.end && point.minus(f.center).length() <= f.radius)
        .map(|f| f.end)
        .fold(0., f64::max);
    let me = &mut seats[index];
    let boon = &mut me.arc.support;
    if inside > at {
        boon.until = inside;
    } else if boon.inside_until > 0. {
        let exit = at.min(boon.inside_until);
        boon.until = if boon.earned { exit + 40. } else { exit };
        boon.earned = false;
    }
    boon.inside_until = inside;
    me.windows.support_until = boon.until;
    let capacity = if at < boon.until {
        me.params.unmodded_reserve
    } else {
        0.
    };
    if capacity > me.ammo.reserve_bonus && !me.params.infinite_reserve {
        me.ammo.reserve = (me.ammo.reserve + capacity).min(me.params.reserve_ammo + capacity);
    }
    me.ammo.reserve_bonus = capacity;
}
