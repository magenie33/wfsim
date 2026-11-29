// SPDX-License-Identifier: AGPL-3.0-or-later
//! Electric/Gas retained-record reduction; packet-context fixture binds the offsets.

/// Ordered opaque identities; their producer/ownership semantics remain caller-bound.
#[allow(non_snake_case)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct GroupKey {
    pub refCellAt28: u64,
    pub refCellAt30: u64,
    pub byteAt18: u8,
    pub opaqueIdentityAt38: u64,
}

#[allow(non_snake_case)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecordContext {
    pub payload40: u32,
    pub payload70: u32,
    pub payload60: u8,
    pub part74: u8,
}

#[allow(non_snake_case)]
#[derive(Debug, Clone, Copy)]
pub struct RadialGroup {
    pub accumulator: f32,
    pub count: u32,
    pub payload4c: u32,
    pub payload50: u32,
    pub payload54: u8,
    pub part55: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct PreparedRadial {
    pub scaled: f32,
    pub clamped: f32,
    pub element: f32,
    pub damage: f32,
}

#[wfsim_gas_macro::metered]
impl Default for RadialGroup {
    fn default() -> Self {
        Self { accumulator: 1.0, count: 0, payload4c: 0, payload50: 0, payload54: 0, part55: 7 }
    }
}

#[wfsim_gas_macro::metered]
impl RadialGroup {
    /// Native visitation order is significant; the last visited record writes the context.
    pub fn visit(&mut self, retained_seed: f32, context: RecordContext) {
        self.accumulator += retained_seed;
        self.count = self.count.wrapping_add(1);
        self.payload4c = context.payload40;
        self.payload50 = context.payload70;
        self.payload54 = context.payload60;
        self.part55 = context.part74;
    }

    /// The local minimum precedes the own-element lookup, not final recipient mitigation.
    pub fn prepare(self, coefficient: f32, own_element_percentage: f32) -> f32 {
        self.prepare_steps(coefficient, own_element_percentage).damage
    }

    pub fn prepare_steps(self, coefficient: f32, own_element_percentage: f32) -> PreparedRadial {
        let scaled = coefficient * self.accumulator;
        let clamped = scaled.max(1.0);
        let element = 1.0_f32 + own_element_percentage;
        PreparedRadial { scaled, clamped, element, damage: clamped * element }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    #[wfsim_gas_macro::metered]
    fn radial_groups_accumulate_by_key_and_prepare_scaled_damage() {
        let mut groups = BTreeMap::new();
        let k1 = GroupKey { refCellAt28: 1, refCellAt30: 2, byteAt18: 0, opaqueIdentityAt38: 10 };
        let k2 = GroupKey { refCellAt28: 1, refCellAt30: 2, byteAt18: 0, opaqueIdentityAt38: 11 };
        let g1 = groups.entry(k1).or_insert_with(RadialGroup::default);
        g1.visit(100.0, RecordContext { part74: 1, ..Default::default() });
        g1.visit(50.0, RecordContext { part74: 0, ..Default::default() });
        assert_eq!(g1.accumulator, 151.0);
        assert_eq!(g1.part55, 0);
        assert_eq!(g1.prepare(0.5, 0.0), 75.5);
        groups.entry(k2).or_insert_with(RadialGroup::default)
            .visit(40.0, RecordContext { part74: 2, ..Default::default() });
        assert_eq!(groups.len(), 2);
    }

    #[test]
    #[wfsim_gas_macro::metered]
    fn payload_bits_and_own_element_follow_the_last_visited_record() {
        let mut group = RadialGroup::default();
        group.visit(6908.0, RecordContext { payload40: 3, payload70: 4, payload60: 5, part74: 1 });
        group.visit(0.0, RecordContext { payload40: 7, payload70: 8, payload60: 9, part74: 0 });
        assert_eq!((group.payload4c, group.payload50, group.payload54, group.part55), (7, 8, 9, 0));
        assert_eq!(group.prepare(0.5, 1.65).to_bits(), 9154.426_f32.to_bits());
    }
}
