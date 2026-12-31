// SPDX-License-Identifier: AGPL-3.0-or-later
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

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

/// Min-heap key ordered by ascending timestamp, breaking ties (including `-0.0 == 0.0`)
/// by ascending insertion sequence `id`. Only non-NaN timestamps are pushed into the heap.
#[derive(Clone, Copy, Debug)]
struct HeapEntry {
    t: f64,
    id: usize,
}

#[wfsim_gas_macro::metered]
impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.t == other.t && self.id == other.id
    }
}

#[wfsim_gas_macro::metered]
impl Eq for HeapEntry {}

#[wfsim_gas_macro::metered]
impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[wfsim_gas_macro::metered]
impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .t
            .partial_cmp(&self.t)
            .unwrap_or(Ordering::Equal)
            .then_with(|| other.id.cmp(&self.id))
    }
}

/// Insertion-ordered slot ring backed by an O(log n) min-heap of `(time, id)` keys.
/// Removals clear a slot in place (zero memmove of `Arrival` payloads) and trim leading
/// tombstones so `iter()` / `iter_mut()` stay compact and in exact insertion order.
pub(super) struct LandingQueue {
    slots: VecDeque<Option<Arrival>>,
    head_offset: usize,
    len: usize,
    has_nan: bool,
    heap: BinaryHeap<HeapEntry>,
}

#[wfsim_gas_macro::metered]
impl LandingQueue {
    pub(super) fn new() -> Self {
        Self {
            slots: VecDeque::new(),
            head_offset: 0,
            len: 0,
            has_nan: false,
            heap: BinaryHeap::new(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Arrival> {
        self.slots.iter().flatten()
    }

    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Arrival> {
        self.slots.iter_mut().flatten()
    }

    pub(super) fn time_at(&self, id: usize) -> f64 {
        self.slots[id - self.head_offset]
            .as_ref()
            .expect("live landing slot")
            .time()
    }

    fn is_live(&self, id: usize) -> bool {
        id.checked_sub(self.head_offset)
            .and_then(|rel| self.slots.get(rel))
            .is_some_and(Option::is_some)
    }

    fn trim_heap_top(&mut self) {
        while let Some(&top) = self.heap.peek() {
            if self.is_live(top.id) {
                break;
            }
            self.heap.pop();
        }
    }

    fn push_arrival(&mut self, event: Arrival) {
        let t = event.time();
        let id = self.head_offset + self.slots.len();
        self.slots.push_back(Some(event));
        self.len += 1;
        if t.is_nan() {
            self.has_nan = true;
        } else {
            self.heap.push(HeapEntry { t, id });
        }
    }

    pub(super) fn push_back(&mut self, event: Landing) {
        self.push_arrival(Arrival::Shot(event));
    }

    pub(super) fn push_spatial(&mut self, event: SpatialArrival) {
        self.push_arrival(Arrival::Spatial(event));
    }

    /// Append a batch sorted by `f64::total_cmp` with the given endpoint times.
    pub(super) fn extend_sorted_iter(
        &mut self,
        _first: f64,
        _last: f64,
        events: impl ExactSizeIterator<Item = Arrival>,
    ) {
        let n = events.len();
        if n == 0 {
            return;
        }
        self.slots.reserve(n);
        self.heap.reserve(n);
        for event in events {
            self.push_arrival(event);
        }
    }

    #[cfg(test)]
    fn extend_sorted(&mut self, events: Vec<Landing>) {
        let first = events.first().map_or(0.0, |event| event.t);
        let last = events.last().map_or(0.0, |event| event.t);
        self.extend_sorted_iter(first, last, events.into_iter().map(Arrival::Shot));
    }

    pub(super) fn replace_rebound(&mut self, contact: &SpatialArrival, replacements: impl Iterator<Item = Arrival>) {
        for slot in &mut self.slots {
            let remove = matches!(slot.as_ref(), Some(Arrival::Spatial(s)) if s.same_shot(contact)
                && s.spatial.instance == contact.spatial.instance && s.t > contact.t);
            if remove {
                *slot = None;
                self.len -= 1;
            }
        }
        for event in replacements {
            self.push_arrival(event);
        }
        while matches!(self.slots.front(), Some(None)) {
            self.slots.pop_front();
            self.head_offset += 1;
        }
        let mut last = None;
        for (rel, slot) in self.slots.iter_mut().enumerate() {
            if let Some(Arrival::Spatial(s)) = slot.as_mut() {
                if s.same_shot(contact) {
                    s.spatial.last = false;
                    if last.is_none_or(|(_, t)| s.t >= t) {
                        last = Some((rel, s.t));
                    }
                }
            }
        }
        if let Some((rel, _)) = last {
            if let Some(Arrival::Spatial(s)) = self.slots[rel].as_mut() {
                s.spatial.last = true;
            }
        }
        self.heap.clear();
        self.has_nan = false;
        for (rel, slot) in self.slots.iter().enumerate() {
            if let Some(ev) = slot {
                let t = ev.time();
                if t.is_nan() {
                    self.has_nan = true;
                } else {
                    self.heap.push(HeapEntry { t, id: self.head_offset + rel });
                }
            }
        }
        if self.len == 0 {
            self.slots.clear();
            self.head_offset = 0;
        }
    }

    pub(super) fn remove(&mut self, id: usize) -> Option<Arrival> {
        let rel = id.checked_sub(self.head_offset)?;
        let event = self.slots.get_mut(rel)?.take()?;
        self.len -= 1;
        while matches!(self.slots.front(), Some(None)) {
            self.slots.pop_front();
            self.head_offset += 1;
        }
        if self.len == 0 {
            self.slots.clear();
            self.heap.clear();
            self.head_offset = 0;
            self.has_nan = false;
        } else {
            self.trim_heap_top();
            if self.has_nan && event.time().is_nan() {
                self.has_nan = self.slots.iter().flatten().any(|a| a.time().is_nan());
            }
        }
        Some(event)
    }

    /// Earliest eligible arrival inside `[..end)` and `<= by` that improves on `best_so_far`,
    /// breaking ties by insertion order. Runs in O(1) whenever no NaN timestamp is queued.
    pub(super) fn peek_best(
        &self,
        by: Option<f64>,
        end: f64,
        best_so_far: Option<f64>,
    ) -> Option<(usize, f64)> {
        if self.len == 0 {
            return None;
        }
        if !self.has_nan {
            let top = *self.heap.peek()?;
            if top.t >= end || by.is_some_and(|b| top.t > b) {
                return None;
            }
            if best_so_far.is_none_or(|bt| top.t < bt) {
                return Some((top.id, top.t));
            }
            return None;
        }
        let mut best: Option<(usize, f64)> = None;
        let mut best_t = best_so_far;
        for (rel, slot) in self.slots.iter().enumerate() {
            let Some(ev) = slot else { continue };
            let t = ev.time();
            if t >= end || by.is_some_and(|b| t > b) {
                continue;
            }
            if best_t.is_none_or(|bt| t < bt) {
                best = Some((self.head_offset + rel, t));
                best_t = Some(t);
            }
        }
        best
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
            n_pellets: 1,
            beam_merge: 1.0,
            blob_stacks: 0, link_cap: 0,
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
        let mut best_t = None;
        for (si, q) in seats.iter().enumerate() {
            if let Some((k, t)) = q.peek_best(by, end, best_t) {
                best = Some((si, k));
                best_t = Some(t);
            }
        }
        best
    }

    fn legacy_pick(seats: &[LandingQueue], by: Option<f64>, end: f64) -> Option<(usize, usize)> {
        let mut best = None;
        let mut best_t = f64::INFINITY;
        for (si, q) in seats.iter().enumerate() {
            for (rel, slot) in q.slots.iter().enumerate() {
                let Some(l) = slot else { continue };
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
                    best = Some((si, q.head_offset + rel));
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
        assert!(seats.iter().all(|q| !q.has_nan));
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
        assert!(!seats[0].has_nan);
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
        assert_eq!(seats[0].len(), 0);
        seats[0].push_back(landing(0.0, 6));
        assert_eq!(seats[0].len(), 1);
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
        assert!(seats[1].has_nan);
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
            assert!(q.has_nan);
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
        assert!(seats.iter().all(|q| !q.has_nan && q.len() == 0));
    }

    #[test]
    fn heap_peek_handles_out_of_order_insertions_and_trims_slots() {
        let mut q = LandingQueue::new();
        assert_eq!(q.peek_best(None, f64::INFINITY, None), None);
        q.push_back(landing(1.0, 0));
        q.extend_sorted((1..256).map(|id| landing(1.0 + id as f64 * 0.01, id)).collect());
        q.push_back(landing(0.5, 256));
        let (id, t) = q.peek_best(None, f64::INFINITY, None).unwrap();
        assert_eq!((t, q.remove(id).unwrap().shot().shot), (0.5, Some(256)));
        assert_eq!(q.len(), 256);
    }
}
