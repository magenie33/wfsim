// SPDX-License-Identifier: AGPL-3.0-or-later
//! Native damage submission identity and counted ordinary status payloads.

pub use crate::rules::status::{ProcCounters, ProcType};

/// Offset-bound part tags retain ANY_PART and unspecified independently of HEAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitPart(pub u8);

#[wfsim_gas_macro::metered]
impl HitPart {
    pub const BODY: Self = Self(0);
    pub const HEAD: Self = Self(1);
    pub const ANY_PART: Self = Self(6);
    pub const UNSPECIFIED: Self = Self(7);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceId(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponId(pub u32);

/// Semantic members with unrecovered native spellings retain Rust role names.
#[derive(Debug, Clone, Copy)]
pub struct DamageData<Scalar: Copy> {
    pub scalar: Scalar,
    /// None represents the constructor's PT sentinel 33.
    pub origin_proc: Option<ProcType>,
    pub source: Option<SourceId>,
    pub source_weapon: Option<WeaponId>,
    pub part: HitPart,
    pub position: [f32; 4],
    pub selected_proxy: Option<u32>,
    pub procs: ProcCounters,
    /// GetNumHits is independent of the status counters.
    pub num_hits: u32,
}

#[wfsim_gas_macro::metered]
impl<Scalar: Copy> DamageData<Scalar> {
    pub fn new(scalar: Scalar) -> Self {
        Self { scalar, origin_proc: None, source: None, source_weapon: None,
            part: HitPart::UNSPECIFIED, position: [0.0; 4], selected_proxy: None,
            procs: ProcCounters::default(), num_hits: 1 }
    }

    /// DefaultExplosionProcEvaluator and the three Sentient physical evaluators reject their own proc.
    pub fn evaluate_default_procs(&mut self, bypass: bool) {
        if !bypass {
            if let Some(origin) = self.origin_proc.filter(|p| matches!(p.id(), 7 | 15..=17)) {
                self.procs.reject_origin(origin);
            }
        }
    }

    /// R78 c5d170: an existing style-0 or keyed match consumes an equal origin
    /// without adding its payload or refreshing duration, even after bypass.
    pub fn merge_existing(&self, handler: ProcType, duration: &mut f32, amount: &mut f32,
        incoming_duration: f32, incoming_amount: f32)
    {
        if self.origin_proc != Some(handler) {
            *duration = duration.max(incoming_duration);
            *amount += incoming_amount;
        }
    }

    #[allow(non_snake_case)]
    pub fn GetNumHits(&self) -> u32 { self.num_hits }

    /// Count projection only: the caller supplies the native comparator's verdict.
    /// This does not merge scalars, procs, geometry or notification ownership.
    pub fn accumulate_num_hits(&mut self, other: &Self, compatible: bool) -> bool {
        if compatible { self.num_hits = self.num_hits.wrapping_add(other.num_hits); }
        compatible
    }

    /// Primary's scalar copy and explicit source setters leave fresh geometry.
    pub fn derived_packet(&self) -> Self {
        let mut packet = Self::new(self.scalar);
        packet.source = self.source;
        packet.source_weapon = self.source_weapon;
        packet
    }
}

#[wfsim_gas_macro::metered]
impl DamageData<crate::rules::upgrades::NativeScalar> {
    pub fn apply_proc_upgrades(&mut self, kind: ProcType,
        entries: impl IntoIterator<Item = crate::rules::upgrades::ProcFilteredUpgrade>,
        mutation: crate::rules::upgrades::ScalarMutation)
    {
        let stat = crate::rules::upgrades::UpgradeType::WEAPON_PROC_DAMAGE;
        self.scalar.install_selected(stat, entries.into_iter().filter_map(|entry| entry.for_proc(kind)), mutation);
    }

    pub fn retained_proc_seed(&self, kind: ProcType,
        entries: impl IntoIterator<Item = crate::rules::upgrades::ProcFilteredUpgrade>) -> f32
    {
        self.scalar.query_selected(crate::rules::upgrades::UpgradeType::WEAPON_PROC_DAMAGE,
            entries.into_iter().filter_map(|entry| entry.for_proc(kind)), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn num_hits_copy_merge_and_fresh_packet_boundaries_are_independent_of_status() {
        let mut a = DamageData::new(10.0_f32);
        assert_eq!(a.GetNumHits(), 1);
        a.num_hits = 20;
        a.procs.add(ProcType::new(5).unwrap(), 7);
        let copied = a;
        assert_eq!(copied.GetNumHits(), 20);
        assert_eq!(a.derived_packet().GetNumHits(), 1);
        assert!(!a.accumulate_num_hits(&copied, false));
        assert_eq!(a.GetNumHits(), 20);
        assert!(a.accumulate_num_hits(&copied, true));
        assert_eq!(a.GetNumHits(), 40);
        assert_eq!(a.procs.count(ProcType::new(5).unwrap()), 7);
        a.num_hits = u32::MAX;
        a.accumulate_num_hits(&DamageData::new(0.0), true);
        assert_eq!(a.GetNumHits(), 0);
    }

    #[test]
    fn hit_count_accumulation_tracks_compatible_groups() {
        for n in [1_u32, 2, 5, 20] {
            let mut packet = DamageData::new(1.0_f32);
            for _ in 1..n {
                packet.accumulate_num_hits(&DamageData::new(1.0), true);
            }
            assert_eq!(packet.GetNumHits(), n);
        }
        let mut separate = DamageData::new(1.0_f32);
        let mut other = DamageData::new(1.0_f32);
        other.num_hits = 4;
        assert!(!separate.accumulate_num_hits(&other, false));
        assert_eq!(separate.GetNumHits(), 1);
    }

    #[test]
    fn default_proc_origin_filter_only_blocks_blast_and_tau_physical() {
        use crate::rules::damage::DamageType::*;
        for id in 0..18 {
            let proc = ProcType::new(id).unwrap();
            let mut packet = DamageData::new(1.0_f32);
            packet.origin_proc = Some(proc);
            packet.procs.add(proc, 2);
            packet.evaluate_default_procs(true);
            assert_eq!(packet.procs.count(proc), 2);
            packet.evaluate_default_procs(false);
            let blocked = matches!(proc.damage_type().unwrap(), Blast | TauImpact | TauPuncture | TauSlash);
            assert_eq!(packet.procs.count(proc), if blocked { 0 } else { 2 }, "proc {id}");
        }
    }

    #[test]
    fn equal_origin_consumes_a_matched_entry_without_refresh_even_after_bypass() {
        let handler = ProcType::new(5).unwrap();
        for origin in [5, 9, 33] {
            let mut packet = DamageData::new(12.0_f32);
            packet.origin_proc = ProcType::new(origin);
            packet.procs.add(handler, 2);
            packet.evaluate_default_procs(true);
            assert_eq!(packet.procs.count(handler), 2);
            let (mut duration, mut amount) = (4.0, 20.0);
            packet.merge_existing(handler, &mut duration, &mut amount, 8.0, packet.scalar);
            assert_eq!((duration, amount), if origin == 5 { (4.0, 20.0) } else { (8.0, 32.0) });
            packet.evaluate_default_procs(false);
            assert_eq!(packet.procs.count(handler), 2);
        }
    }

    #[test]
    fn forced_setters_coalesce_while_counter_increments_saturate() {
        let kind = ProcType::new(5).unwrap();
        let mut counters = ProcCounters::default();
        counters.set_forced(kind);
        counters.set_forced(kind);
        assert_eq!(counters.count(kind), 1);
        counters.add(kind, 255);
        assert_eq!(counters.count(kind), 255);
        assert_eq!(counters.mask(), 1 << 5);
        assert!(ProcType::new(33).is_none());
    }

    #[test]
    fn accepted_callback_counts_compound_presence_and_coalesces_components() {
        use crate::rules::rng::NativeRng;
        let magnetic = ProcType::new(10).unwrap();
        for seed in 0..128 {
            let mut single = ProcCounters::default();
            single.add(magnetic, 1);
            let mut many = ProcCounters::default();
            many.add(magnetic, 20);
            let a = single.split_combined(1 << 10, &mut NativeRng::new(seed));
            let b = many.split_combined(1 << 10, &mut NativeRng::new(seed));
            assert_eq!(a, b);
            assert_eq!(a.types().count(), 1);
            assert!(a.present().all(|kind| [4, 5].contains(&kind.id())));
            assert_eq!(many.split_combined(0, &mut NativeRng::new(seed)), ProcCounters::default());
        }
        let mut incoming = ProcCounters::default();
        for kind in 7..13 { incoming.add(ProcType::new(kind).unwrap(), 20); }
        for seed in 0..128 {
            let result = incoming.split_combined(0x3f << 7, &mut NativeRng::new(seed));
            assert!((1..=4).contains(&result.types().count()));
            assert!(result.present().all(|kind| result.count(kind) == 1 && (3..7).contains(&kind.id())));
        }
    }

    #[test]
    fn forced_counter_clears_prior_stacks_while_direct_add_increments() {
        for initial in [0_u8, 1, 5, 254, 255] {
            let kind = ProcType::new(5).unwrap();
            let mut counters = ProcCounters::default();
            counters.add(kind, initial);
            let mut direct = counters;
            direct.add(kind, 1);
            assert_eq!(direct.count(kind), initial.saturating_add(1));
            counters.set_forced(kind);
            counters.set_forced(kind);
            assert_eq!(counters.count(kind), 1);
        }
    }

    #[test]
    fn combined_element_split_selects_valid_constituent_element() {
        use crate::rules::rng::NativeRng;
        let pairs: &[(u8, [u8; 2])] = &[
            (7, [3, 4]), (8, [3, 5]), (9, [3, 6]), (10, [4, 5]), (11, [4, 6]), (12, [5, 6]),
        ];
        for &(compound, choices) in pairs {
            let kind = ProcType::new(compound).unwrap();
            for seed in 1..=16_u64 {
                let mut incoming = ProcCounters::default();
                incoming.add(kind, 5);
                let mut random = NativeRng::new(seed);
                let output = incoming.split_combined(1 << kind.id(), &mut random);
                let selected: Vec<u8> = output.present().map(ProcType::id).collect();
                assert_eq!(selected.len(), 1);
                assert!(choices.contains(&selected[0]), "compound {compound} -> {selected:?}");
                assert_eq!(output.count(ProcType::new(selected[0]).unwrap()), 1);
            }
        }
    }

    #[test]
    fn each_ordinary_proc_maps_by_id_and_retains_its_count() {
        for id in 0..18 {
            let kind = ProcType::new(id).unwrap();
            assert_eq!(ProcType::from_damage_type(kind.damage_type().unwrap()), Some(kind));
            let mut counters = ProcCounters::default();
            counters.add(kind, 20);
            assert_eq!(ProcCounters::from_types(counters.types()), counters);
        }
    }

    #[test]
    fn scalar_copy_preserves_each_fresh_constructor_boundary() {
        for part in [HitPart::BODY, HitPart::HEAD, HitPart::ANY_PART] {
            for scalar in [0.0_f32, 123.25, 4096.0] {
                let mut parent = DamageData::new(scalar);
                parent.source = Some(SourceId(2));
                parent.source_weapon = Some(WeaponId(3));
                parent.part = part;
                parent.position = [10.0, 20.0, 30.0, 1.0];
                parent.selected_proxy = Some(4);
                parent.procs.add(ProcType::new(10).unwrap(), 20);
                let child = parent.derived_packet();
                assert_eq!(child.scalar.to_bits(), scalar.to_bits());
                assert_eq!((child.source, child.source_weapon),
                    (Some(SourceId(2)), Some(WeaponId(3))));
                assert_eq!(child.part, HitPart::UNSPECIFIED);
                assert_eq!(child.position, [0.0; 4]);
                assert_eq!(child.selected_proxy, None);
                assert_eq!(child.procs.mask(), 0);
            }
        }
    }

    #[test]
    fn parent_and_child_proc_queries_respect_materialization_mode() {
        use crate::rules::upgrades::{NativeScalar, OperationType, ProcFilteredUpgrade,
            ScalarMutation, UpgradeEntry, UpgradeType};
        let parent_proc = ProcType::new(3).unwrap();
        let child_proc = ProcType::new(5).unwrap();
        let entry = ProcFilteredUpgrade {
            entry: UpgradeEntry { UpgradeType: UpgradeType::WEAPON_PROC_DAMAGE,
                OperationType: OperationType::STACKING_MULTIPLY, Value: 0.5 },
            proc_mask: (1 << 3) | (1 << 5),
        };
        let mut materialized = DamageData::new(NativeScalar::new(100.0));
        materialized.origin_proc = Some(parent_proc);
        materialized.procs.set_forced(child_proc);
        materialized.apply_proc_upgrades(parent_proc, [entry], ScalarMutation::Materialize);
        assert_eq!(materialized.scalar.value(false), 150.0);
        assert_eq!(materialized.scalar.base(), 150.0);
        assert_eq!(materialized.retained_proc_seed(child_proc, [entry]), 225.0);

        let mut retained = DamageData::new(NativeScalar::new(100.0));
        retained.origin_proc = Some(parent_proc);
        retained.procs.set_forced(child_proc);
        retained.apply_proc_upgrades(parent_proc, [entry], ScalarMutation::RetainOperations);
        assert_eq!(retained.scalar.value(false), 150.0);
        assert_eq!(retained.scalar.base(), 100.0);
        assert_eq!(retained.retained_proc_seed(child_proc, [entry]), 150.0);
    }
}
