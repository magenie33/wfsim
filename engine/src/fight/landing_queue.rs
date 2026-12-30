// SPDX-License-Identifier: AGPL-3.0-or-later
use std::collections::{vec_deque, VecDeque};

use super::flight::Landing;
use super::spatial::SpatialArrival;

// Keep ordinary delayed shots inline so they need no additional allocation.
#[allow(clippy::large_enum_variant)]
pub(super) enum Arrival {
    Shot(Landing),
    Spatial(SpatialArrival),
}

#[wfsim_gas_macro::metered]
impl Arrival {
    pub(super) fn time(&self) -> f64 {
        match self {
            Self::Shot(shot) => shot.t,
            Self::Spatial(arrival) => arrival.t,
        }
    }

    pub(super) fn shot(&self) -> &Landing {
        match self {
            Self::Shot(shot) => shot,
            Self::Spatial(arrival) => arrival.shot(),
        }
    }

    pub(super) fn radial_only(&self) -> bool {
        match self {
            Self::Shot(shot) => shot.radial_only,
            Self::Spatial(arrival) => arrival.radial_only,
        }
    }
}

/// Insertion order for all readers, with a front-only pick while arrivals are ordered.
pub(super) struct LandingQueue {
    events: VecDeque<Arrival>,
    /// When true, every timestamp is comparable and the deque is nondecreasing.
    ordered: bool,
}

#[wfsim_gas_macro::metered]
impl LandingQueue {
    pub(super) const fn new() -> Self {
        Self {
            events: VecDeque::new(),
            ordered: true,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.events.len()
    }

    pub(super) fn iter(&self) -> vec_deque::Iter<'_, Arrival> {
        self.events.iter()
    }

    pub(super) fn iter_mut(&mut self) -> vec_deque::IterMut<'_, Arrival> {
        self.events.iter_mut()
    }

    pub(super) fn time_at(&self, index: usize) -> f64 {
        self.events[index].time()
    }

    pub(super) fn push_back(&mut self, event: Landing) {
        if self.ordered {
            self.ordered = match self.events.back() {
                Some(last) => last.time() <= event.t,
                None => !event.t.is_nan(),
            };
        }
        self.events.push_back(Arrival::Shot(event));
    }

    pub(super) fn push_spatial(&mut self, event: SpatialArrival) {
        if self.ordered {
            self.ordered = match self.events.back() {
                Some(last) => last.time() <= event.t,
                None => !event.t.is_nan(),
            };
        }
        self.events.push_back(Arrival::Spatial(event));
    }

    /// Append a batch sorted by `f64::total_cmp` with the given endpoint times.
    pub(super) fn extend_sorted_iter(
        &mut self,
        first: f64,
        last: f64,
        events: impl ExactSizeIterator<Item = Arrival>,
    ) {
        if self.ordered && events.len() != 0 {
            // A total_cmp sort places every NaN at one of the two ends.
            self.ordered = first <= last
                && match self.events.back() {
                    Some(tail) => tail.time() <= first,
                    None => true,
                };
        }
        self.events.extend(events);
    }

    #[cfg(test)]
    fn extend_sorted(&mut self, events: Vec<Landing>) {
        let first = events.first().map_or(0.0, |event| event.t);
        let last = events.last().map_or(0.0, |event| event.t);
        self.extend_sorted_iter(first, last, events.into_iter().map(Arrival::Shot));
    }

    pub(super) fn replace_rebound(&mut self, contact: &SpatialArrival, replacements: impl Iterator<Item = Arrival>) {
        self.events.retain(|a| {
            !matches!(a, Arrival::Spatial(s) if s.same_shot(contact)
            && s.spatial.instance == contact.spatial.instance && s.t > contact.t)
        });
        self.events.extend(replacements);
        let mut last = None;
        for (i, event) in self.events.iter_mut().enumerate() {
            if let Arrival::Spatial(s) = event {
                if s.same_shot(contact) {
                    s.spatial.last = false;
                    if last.is_none_or(|(_, t)| s.t >= t) {
                        last = Some((i, s.t));
                    }
                }
            }
        }
        if let Some((i, _)) = last {
            if let Arrival::Spatial(s) = &mut self.events[i] {
                s.spatial.last = true;
            }
        }
        self.ordered = false;
    }

    pub(super) fn remove(&mut self, index: usize) -> Option<Arrival> {
        let event = self.events.remove(index);
        if self.events.is_empty() {
            self.ordered = true;
        }
        event
    }

    /// An ordered front either wins its seat or misses an upper bound along with its tail.
    pub(super) fn candidates(&self) -> std::iter::Take<vec_deque::Iter<'_, Arrival>> {
        self.events
            .iter()
            .take(if self.ordered { 1 } else { usize::MAX })
    }
}

#[cfg(test)]
pub(in crate::fight) mod tests {
    use super::*;
    use crate::fight::resolve::Rounds;

    pub(in crate::fight) fn landing(t: f64, id: u32) -> Landing {
        Landing {
            marked_body: None,
            sampled_sweep: None,
            falloff_scale: 1.,
            t,
            shot_seq: id,
            magazine: 0,
            shot: Some(id),
            spread: None,
            radial_only: false,
            pellet_aims: Vec::new(),
            base_form: true,
            special_heavy: false,
            profile: None,
            combo_spent_at_release: false,
            flash: false,
            qvec: Default::default(),
            direct_pre_snap: Default::default(),
            modded_base: 0.0,
            co_base: Default::default(),
            combo_now: 0.0,
            combo_multiplier: 1.0,
            swing: None,
            swing_mult: 1.0,
            throw_factor: 1.0,
            swing_forced_types: Vec::new(),
            swing_forced_independent: Vec::new(),
            tennokai: false,
            tennokai_heavy: false,
            tennokai_chained: false,
            tennokai_kill_mark: 0,
            detonates: false,
            recalls: false,
            melee_struck: Vec::new(),
            pierce_live_m: 0.0,
            flight_speed_multiplier: 1.0,
            effective_cc: 0.0,
            direct_flat_crit: 0.0,
            frenzy_down: false,
            piled_element_count: 0,
            crit_chance_relative: 0.0,
            flat_crit: 0.0,
            cc_mult: 1.0,
            sc_mult: 1.0,
            sc_arc_shot: 0.0,
            weakpoint_cd: 0.0,
            weakpoint_sc: 0.0,
            power_shot_crit_damage: 0.0,
            bd_reload_add: 0.0,
            bd_eximus_add: 0.0,
            dt_mult: 1.0,
            ms_damage: 1.0,
            live_rate: 1.0,
            beam_ramp: 1.0,
            next_shot_bonus: 0.0,
            undamaged: false,
            n_pellets: 1,
            beam_merge: 1.0,
            blob_stacks: 0,
            rounds: Rounds::single(1, 1.0),
            shot_head_landing: 0.0,
            pellets_before: 0,
            headshots_before: 0,
            burst_completed: None,
            burst_starts: false,
            fired_form: crate::model::FormKind::Base,
            pellet_spool_sc_scale: 1.0,
            passthrough_crit_damage_multiplier: 1.0,
            spend_this_shot: 0.0,
            orb_pos: super::super::interactive_orbs::OrbCentre::Planar(crate::rules::space::Vec2::ORIGIN),
        }
    }

    fn pick(seats: &[LandingQueue], by: Option<f64>, end: f64) -> Option<(usize, usize)> {
        let mut best = None;
        let mut best_t = f64::INFINITY;
        for (si, q) in seats.iter().enumerate() {
            for (k, l) in q.candidates().enumerate() {
                let t = l.time();
                if t >= end || by.is_some_and(|b| t > b) {
                    continue;
                }
                if best.is_none() || t < best_t {
                    best = Some((si, k));
                    best_t = t;
                }
            }
        }
        best
    }

    fn legacy_pick(seats: &[LandingQueue], by: Option<f64>, end: f64) -> Option<(usize, usize)> {
        let mut best = None;
        let mut best_t = f64::INFINITY;
        for (si, q) in seats.iter().enumerate() {
            for (k, l) in q.iter().enumerate() {
                let t = l.time();
                if t >= end {
                    continue;
                }
                if let Some(b) = by {
                    if t > b {
                        continue;
                    }
                }
                if best.is_none() || t < best_t {
                    best = Some((si, k));
                    best_t = t;
                }
            }
        }
        best
    }

    fn pop(seats: &mut [LandingQueue], by: Option<f64>, end: f64) -> Option<u32> {
        let choice = pick(seats, by, end);
        assert_eq!(choice, legacy_pick(seats, by, end));
        let (si, k) = choice?;
        let selected_time = seats[si].time_at(k);
        let event = seats[si].remove(k).unwrap();
        assert_eq!(event.time().to_bits(), selected_time.to_bits());
        event.shot().shot
    }

    #[test]
    fn ordered_ties_keep_seat_and_insertion_order() {
        let mut seats = [LandingQueue::new(), LandingQueue::new()];
        seats[0].push_back(landing(0.0, 0));
        seats[0].extend_sorted(vec![landing(-0.0, 1), landing(0.0, 2), landing(0.0, 3)]);
        seats[0].extend_sorted(Vec::new());
        seats[1].push_back(landing(-0.0, 4));
        assert!(seats.iter().all(|q| q.ordered));
        assert_eq!(pop(&mut seats, None, 0.0), None);
        assert_eq!(pop(&mut seats, Some(-1.0), 1.0), None);
        for id in 0..5 {
            assert_eq!(pop(&mut seats, Some(-0.0), 1.0), Some(id));
        }
        assert_eq!(pop(&mut seats, None, f64::INFINITY), None);
    }

    #[test]
    fn shuffled_arrivals_leave_survivors_in_insertion_order() {
        let mut seats = [LandingQueue::new(), LandingQueue::new()];
        seats[0].extend_sorted(vec![landing(4.0, 0), landing(7.0, 1)]);
        seats[0].extend_sorted(vec![landing(1.0, 2), landing(4.0, 3)]);
        seats[1].push_back(landing(4.0, 4));
        seats[0].push_back(landing(2.0, 5));
        assert!(!seats[0].ordered);
        assert_eq!(pop(&mut seats, Some(1.0), 7.0), Some(2));
        assert_eq!(seats[0].len(), 4);
        assert_eq!(
            seats[0].iter().map(|l| l.shot().shot.unwrap()).collect::<Vec<_>>(),
            [0, 1, 3, 5]
        );
        for id in [5, 0, 3, 4] {
            assert_eq!(pop(&mut seats, None, 7.0), Some(id));
        }
        assert_eq!(pop(&mut seats, None, 7.0), None);
        assert_eq!(pop(&mut seats, None, 8.0), Some(1));
        assert!(seats[0].ordered);
        seats[0].push_back(landing(0.0, 6));
        assert!(seats[0].ordered);
    }

    #[test]
    fn nan_only_locks_selection_when_it_is_the_first_eligible_event() {
        let mut seats = [
            LandingQueue::new(),
            LandingQueue::new(),
            LandingQueue::new(),
        ];
        seats[0].push_back(landing(2.0, 0));
        seats[1].extend_sorted(vec![
            landing(-f64::NAN, 1),
            landing(1.0, 2),
            landing(f64::NAN, 3),
        ]);
        seats[2].extend_sorted(vec![
            landing(f64::NEG_INFINITY, 4),
            landing(f64::INFINITY, 5),
        ]);
        assert!(!seats[1].ordered);
        assert_eq!(pick(&seats, None, 3.0), Some((2, 0)));
        assert_eq!(pick(&seats[..2], None, 3.0), Some((1, 1)));
        assert_eq!(pop(&mut seats, Some(1.0), 3.0), Some(1));
        assert_eq!(pop(&mut seats, None, 3.0), Some(4));
        assert_eq!(pop(&mut seats, Some(f64::NAN), 3.0), Some(2));
        assert_eq!(pop(&mut seats, None, 3.0), Some(0));
        assert_eq!(pop(&mut seats, None, 3.0), Some(3));
        assert_eq!(pop(&mut seats, None, f64::INFINITY), None);
        assert_eq!(pop(&mut seats, None, f64::NAN), Some(5));

        for nan in [-f64::NAN, f64::NAN] {
            let q = &mut seats[0];
            q.extend_sorted(vec![landing(nan, 6)]);
            assert!(!q.ordered);
            assert_eq!(pop(&mut seats, Some(f64::NEG_INFINITY), 0.0), Some(6));
        }
    }

    #[test]
    fn mixed_batches_and_bounds_match_legacy_scan() {
        const TIMES: [f64; 8] = [
            f64::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            3.0,
            f64::INFINITY,
            -f64::NAN,
            f64::NAN,
        ];
        let mut seats = [
            LandingQueue::new(),
            LandingQueue::new(),
            LandingQueue::new(),
        ];
        let mut state = 42u32;
        let mut draw = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as usize
        };
        for next_id in (0..900).step_by(3) {
            let q = &mut seats[draw() % 3];
            if draw() % 2 == 0 {
                q.push_back(landing(TIMES[draw() % TIMES.len()], next_id));
            } else {
                let mut batch: Vec<_> = (0..3)
                    .map(|offset| landing(TIMES[draw() % TIMES.len()], next_id + offset))
                    .collect();
                batch.sort_by(|a, b| a.t.total_cmp(&b.t));
                q.extend_sorted(batch);
            }
            for end in TIMES {
                assert_eq!(pick(&seats, None, end), legacy_pick(&seats, None, end));
                for b in TIMES {
                    assert_eq!(
                        pick(&seats, Some(b), end),
                        legacy_pick(&seats, Some(b), end)
                    );
                }
            }
            for _ in 0..2 {
                pop(
                    &mut seats,
                    Some(TIMES[draw() % TIMES.len()]),
                    TIMES[draw() % TIMES.len()],
                );
            }
        }
        while pop(&mut seats, None, f64::NAN).is_some() {}
        assert!(seats.iter().all(|q| q.ordered && q.len() == 0));
    }

    #[test]
    fn ordered_selection_visits_one_entry_at_any_length() {
        let mut q = LandingQueue::new();
        assert_eq!(q.candidates().count(), 0);
        q.push_back(landing(1.0, 0));
        assert_eq!(q.candidates().count(), 1);
        q.extend_sorted((1..256).map(|id| landing(1.0, id)).collect());
        assert_eq!(q.candidates().count(), 1);
        q.push_back(landing(0.0, 256));
        assert_eq!(q.candidates().count(), 257);
    }
}
