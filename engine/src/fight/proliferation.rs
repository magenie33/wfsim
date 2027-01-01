// SPDX-License-Identifier: AGPL-3.0-or-later
//! Companion status proliferation on kill (`Contagious Bond`).

use super::*;
use crate::fight::STATUS_DURATION;

pub(super) const RADIATION_DURATION: f64 = 12.0;

/// The 13 standard `ProcType` slots (`0..12`) eligible for Contagious Bond proliferation.
pub(super) const PROLIFERATION_TYPES: [DamageType; 13] = [
    DamageType::Impact,
    DamageType::Puncture,
    DamageType::Slash,
    DamageType::Heat,
    DamageType::Cold,
    DamageType::Electricity,
    DamageType::Toxin,
    DamageType::Blast,
    DamageType::Radiation,
    DamageType::Gas,
    DamageType::Magnetic,
    DamageType::Viral,
    DamageType::Corrosive,
];

/// Snapshot of a dying enemy's active statuses (`0..12`) and per-DoT base totals
/// captured inside `DebuffState::on_death` before the debuff bar resets.
#[derive(Clone, Copy, Debug)]
pub(super) struct ProliferationPending {
    pub(super) at: f64,
    pub(super) owner: Seat,
    /// Active stack count for each entry in [`PROLIFERATION_TYPES`].
    pub(super) counts: [u32; 13],
    /// Sum of `proc_base` across active stacks for `[Slash, Heat, Electricity, Toxin, Blast, Gas]`.
    pub(super) dot_bases: [f64; 6],
    pub(super) origin_offset: crate::rules::geometry::Vec3,
}

#[wfsim_gas_macro::metered]
impl ProliferationPending {
    pub(super) fn snapshot(d: &DebuffState, now: f64, owner: Seat) -> Option<Self> {
        let live_list = |v: &[f64]| v.iter().filter(|&&e| e > now).count() as u32;
        let mut counts = [0u32; 13];
        let mut dot_bases = [0.0f64; 6];

        counts[0] = live_list(&d.stagger);
        counts[1] = live_list(&d.weakened);

        for dot in &d.dots {
            if dot.ticks_left == 0 || dot.expiry < now {
                continue;
            }
            match dot.dtype {
                DamageType::Slash => {
                    counts[2] += 1;
                    dot_bases[0] += dot.proc_base;
                }
                DamageType::Electricity => {
                    counts[5] += 1;
                    dot_bases[2] += dot.proc_base;
                }
                DamageType::Toxin => {
                    counts[6] += 1;
                    dot_bases[3] += dot.proc_base;
                }
                DamageType::Gas => {
                    counts[9] += 1;
                    dot_bases[5] += dot.proc_base;
                }
                _ => {}
            }
        }
        // Include subtick DoT markers (when status duration <= -100% left a 1-frame active status).
        for (slot, c_idx) in [(0, 2), (1, 5), (2, 6), (3, 9)] {
            if counts[c_idx] == 0 && d.subtick_dot_until[slot].is_some_and(|e| e > now) {
                counts[c_idx] = 1;
            }
        }

        if let Some(h) = d.heat.as_ref().filter(|h| h.expiry >= now && h.stacks > 0) {
            counts[3] = h.stacks;
            dot_bases[1] = h.proc_base;
        } else if d.subtick_heat_until.is_some_and(|e| e > now) {
            counts[3] = 1;
        }

        let raw_cold = live_list(&d.freeze);
        counts[4] = if d.frozen_until.is_some_and(|e| e > now) {
            raw_cold.min(9)
        } else {
            raw_cold
        };

        for b in &d.blast {
            if b.fuse > now {
                counts[7] += 1;
                dot_bases[4] += b.proc_base;
            }
        }

        counts[8] = live_list(&d.confusion);
        counts[10] = live_list(&d.disrupt);
        counts[11] = live_list(&d.virus);
        counts[12] = live_list(&d.corrosion);

        if counts.iter().all(|&c| c == 0) {
            return None;
        }
        let clock = super::displacement::effective_clock(d, now);
        let origin_offset = d
            .displacement
            .map_or(crate::rules::geometry::Vec3([0.; 3]), |m| m.offset(clock));
        Some(Self { at: now, owner, counts, dot_bases, origin_offset })
    }

    /// Pooled per-stack base damage shared across all transferred DoTs (`sum_p (total_base[p] / count[p]) * ratio`).
    pub(super) fn shared_base(&self, ratio: f64) -> f64 {
        let dot_indices = [(2usize, 0usize), (3, 1), (5, 2), (6, 3), (7, 4), (9, 5)];
        let mut sum = 0.0;
        for (c_idx, b_idx) in dot_indices {
            let cnt = self.counts[c_idx];
            if cnt > 0 && self.dot_bases[b_idx] > 0.0 {
                sum += (self.dot_bases[b_idx] / f64::from(cnt)) * ratio;
            }
        }
        sum
    }
}

#[wfsim_gas_macro::metered]
impl FightParams {
    pub(super) fn seat_params(&self, seat: Seat) -> Option<&FightParams> {
        if seat == Seat::WIELDER {
            Some(self)
        } else {
            self.also_acting.get(seat.0.wrapping_sub(1))
        }
    }

    pub(super) fn seat_contagious_bond(&self, seat: Seat) -> Option<crate::model::ContagiousBond> {
        self.seat_params(seat).and_then(|p| p.tenno.contagious_bond)
    }

    pub(super) fn contagious_bond_seat_mask(&self) -> u8 {
        let mut mask = 0u8;
        if self.tenno.contagious_bond.is_some() {
            mask |= 1;
        }
        for (i, also) in self.also_acting.iter().enumerate().take(7) {
            if also.tenno.contagious_bond.is_some() {
                mask |= 1 << (i + 1);
            }
        }
        mask
    }

    pub(super) fn max_contagious_bond_radius(&self) -> f64 {
        let own = self.tenno.contagious_bond.map_or(0.0, |c| c.radius_m);
        self.also_acting
            .iter()
            .filter_map(|p| p.tenno.contagious_bond.map(|c| c.radius_m))
            .fold(own, f64::max)
    }

    pub(super) fn has_any_contagious_bond(&self) -> bool {
        self.contagious_bond_seat_mask() != 0
    }
}

#[wfsim_gas_macro::metered]
impl DebuffState {
    /// Apply procs rolled on a lethal companion hit to `self` right before `on_death`
    /// snapshots active statuses, without dealing damage to an already-respawned `TargetState`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add_lethal_procs_for_proliferation(
        &mut self,
        procs: &[DamageType],
        owner: Seat,
        at: f64,
        mb_live: f64,
        crit_multiplier: f64,
        part_factor: f64,
        status_damage_live: f64,
        params: &FightParams,
        active: &FightParams,
        foe: &Foe,
    ) {
        if procs.is_empty() {
            return;
        }
        let vulnerability = 1.0 + self.status_damage_vulnerability;
        let sdm = (params.status_damage_multiplier + status_damage_live) * vulnerability;
        let ecl = params.weapon_final_at(active, at);
        let source_faction = params.faction_at_time_for(at, foe);
        let caps = foe.stack_caps;
        let general_cap = caps.map(|c| c.general);
        let ten_cap = general_cap.map_or(TEN_STACK_CAP, |g| TEN_STACK_CAP.min(g));
        let stagger_cap = caps.map_or(STAGGER_CAP, |c| STAGGER_CAP.min(c.impact));
        let weakened_cap = caps.map_or(WEAKENED_CAP, |c| WEAKENED_CAP.min(c.puncture))
            + active.puncture_max_stacks_bonus;
        let corrosion_cap = params.corrosion_cap(general_cap);
        let dur_mult = params.status_duration_multiplier;
        let exp = |base: f64| at + super::debuffs::proc_duration(base, dur_mult);

        for &proc in procs {
            if foe.status_immunities.contains(&proc) {
                continue;
            }
            match proc {
                DamageType::Impact => self.push_proc_stack(ProcStackKind::Stagger, exp(STAGGER_DURATION), stagger_cap, at),
                DamageType::Puncture => self.push_proc_stack(ProcStackKind::Weakened, exp(WEAKENED_DURATION), weakened_cap, at),
                DamageType::Cold => {
                    let cap = general_cap.unwrap_or(TEN_STACK_CAP);
                    let e = exp(STATUS_DURATION);
                    Self::push_capped(&mut self.freeze, e, cap, at);
                    self.note_proc_pile_expiry(e);
                }
                DamageType::Radiation => self.push_proc_stack(ProcStackKind::Confusion, exp(STATUS_DURATION), ten_cap, at),
                DamageType::Magnetic => self.push_proc_stack(ProcStackKind::Disrupt, exp(STATUS_DURATION), ten_cap, at),
                DamageType::Viral => self.push_proc_stack(ProcStackKind::Virus, exp(STATUS_DURATION), ten_cap, at),
                DamageType::Corrosive => self.push_proc_stack(ProcStackKind::Corrosion, exp(CORROSION_DURATION), corrosion_cap, at),
                DamageType::Slash | DamageType::Toxin | DamageType::Electricity | DamageType::Gas => {
                    let coeff = if proc == DamageType::Slash { BLEED_COEFFICIENT } else { DOT_COEFFICIENT };
                    let part = if matches!(proc, DamageType::Electricity | DamageType::Gas) { part_factor } else { 1.0 };
                    let sdm_here = sdm + params.status_damage_of(proc) * vulnerability;
                    let seed = make_proc_seed(mb_live, coeff, sdm_here, crit_multiplier, part, 1.0, ecl);
                    let retained = crate::model::StoredStatusSeed::from_unbound_source(seed);
                    let proc_base = retained.snapshot_damage() / coeff * source_faction;
                    let mut dot = Dot {
                        vip_slot: 0,
                        expiry: exp(STATUS_DURATION),
                        owner,
                        native_part: None,
                        native_group: None,
                        next_tick: at + 1.0,
                        ticks_left: 6,
                        cause: u32::MAX,
                        retained,
                        proc_base,
                        landing: ProcLanding::default(),
                        bracket: if proc == DamageType::Slash || proc == DamageType::Gas { 1.0 } else { active.elem_bracket(proc) },
                        depth: super::procs::DEPTH_PROC,
                        unit: coeff * sdm_here * ecl,
                        dtype: proc,
                        ignores_armor: proc == DamageType::Slash,
                        seed: u32::MAX,
                    };
                    self.delayed_group(&mut dot, at, radial_group_key(owner, active));
                    if let Some(cap) = general_cap {
                        let _ = self.push_vip_dot(dot, cap.min(dot_family_cap(proc).unwrap_or(cap)), at);
                    } else {
                        self.push_dot_capped(dot, dot_cap_with_unit(proc, None));
                    }
                }
                DamageType::Heat => {
                    let contrib = DOT_COEFFICIENT * mb_live * sdm * crit_multiplier * part_factor * ecl;
                    let proc_base = contrib / DOT_COEFFICIENT * source_faction;
                    if self.heat.is_none() {
                        self.heat_owner = Some(owner);
                        self.heat_form = Some(active.form);
                        self.heat_proliferated = 0.0;
                    }
                    self.apply_heat(
                        at,
                        contrib,
                        exp(STATUS_DURATION),
                        general_cap,
                        HeatOrigin {
                            source: None,
                            proc_base,
                            bracket: active.elem_bracket(DamageType::Heat),
                            depth: DEPTH_PROC,
                            unit: DOT_COEFFICIENT * sdm * ecl,
                        },
                    );
                }
                DamageType::Blast => {
                    if let Some(c) = caps {
                        if self.blast.len() >= c.general {
                            self.blast.remove(0);
                        }
                    }
                    let proc_base = mb_live * sdm * crit_multiplier * part_factor * ecl * source_faction;
                    let fm2 = faction_at(source_faction, DEPTH_PROC);
                    self.blast.push(BlastStack {
                        form: active.form,
                        owner,
                        proc_base,
                        charges_gauge: false,
                        fuse: exp(BLAST_FUSE),
                        value: BLAST_COEFFICIENT * mb_live * sdm * crit_multiplier * part_factor * fm2,
                        xh_bracket: 0.0,
                        seed: u32::MAX,
                    });
                }
                _ => {}
            }
        }
    }
}

/// Deliver one queued [`ProliferationPending`] burst from dying body `from` to all
/// living neighbours within `cb.radius_m` (no LoS check; excludes `from` and dead bodies).
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn deliver_proliferation(
    from: usize,
    burst: ProliferationPending,
    cb: crate::model::ContagiousBond,
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    near: &crate::rules::space::Neighbours,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    status_rng: &mut Rng,
) {
    let mut transferred = [0u32; 13];
    let mut any_transferred = false;
    for (i, &src) in burst.counts.iter().enumerate() {
        let n = cb.transferred(src);
        transferred[i] = n;
        any_transferred |= n > 0;
    }
    if !any_transferred {
        return;
    }
    let shared_base = burst.shared_base(cb.spread_ratio);
    let reach_max = cb.radius_m + crate::rules::space::BODY_RADIUS_M + 1e-9;
    let at = burst.at;
    let owner = burst.owner;
    let seat_p = params.seat_params(owner).unwrap_or(params);

    let dynamic = burst.origin_offset != crate::rules::geometry::Vec3([0.; 3])
        || bodies.iter().any(|b| b.debuffs.displacement.is_some());
    let mut targets: Vec<usize> = Vec::new();
    if !dynamic {
        for &(centre_gap, j_u32) in near.list_from(from) {
            if centre_gap > reach_max {
                break;
            }
            let j = j_u32 as usize;
            if j != from {
                targets.push(j);
            }
        }
    } else if let Some(scene) = params.scene_3d.as_deref() {
        let origin = scene.body_aabb_center(from).along(burst.origin_offset, 1.);
        for (j, foe) in bodies.iter().enumerate() {
            if j != from && super::displacement::distance(foe, scene, j, origin, at) <= cb.radius_m + 1e-9 {
                targets.push(j);
            }
        }
    } else if let Some(from_spec) = params.body(from) {
        let origin = crate::rules::space::Vec2::new(
            from_spec.at.x + burst.origin_offset.0[0],
            from_spec.at.y + burst.origin_offset.0[2],
        );
        for (j, foe) in bodies.iter().enumerate() {
            if j != from {
                if let Some(j_spec) = params.body(j) {
                    if origin.distance(super::displacement::live_floor_at(foe, j_spec.at, at)) <= reach_max {
                        targets.push(j);
                    }
                }
            }
        }
    }

    for j in targets {
        let Some(spec) = params.body(j) else { continue };
        if bodies.get(j).is_none_or(|b| b.state.phase != crate::fight::target_state::Phase::Physical) {
            continue;
        }
        let fp = spec.params;
        let caps = fp.stack_caps;
        let general_cap = caps.map(|c| c.general);
        let ten_cap = general_cap.map_or(TEN_STACK_CAP, |g| TEN_STACK_CAP.min(g));
        let stagger_cap = caps.map_or(STAGGER_CAP, |c| STAGGER_CAP.min(c.impact));
        let weakened_cap = caps.map_or(WEAKENED_CAP, |c| WEAKENED_CAP.min(c.puncture))
            + active.puncture_max_stacks_bonus;
        let corrosion_cap = params.corrosion_cap(general_cap);

        let mut needs_immediate_tick = false;
        let mut recipient_died = false;

        {
            let here = &mut bodies[j];
            let (state, dbf) = (&mut here.state, &mut here.debuffs);
            let vulnerability = 1.0 + dbf.status_damage_vulnerability;
            let base_each = shared_base * vulnerability;

            for (idx, &dtype) in PROLIFERATION_TYPES.iter().enumerate() {
                let count = transferred[idx];
                if count == 0 || fp.status_immunities.contains(&dtype) {
                    continue;
                }
                match dtype {
                    DamageType::Impact => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Stagger, at + STAGGER_DURATION, stagger_cap, at);
                            r.procs += 1;
                        }
                    }
                    DamageType::Puncture => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Weakened, at + WEAKENED_DURATION, weakened_cap, at);
                            r.procs += 1;
                        }
                    }
                    DamageType::Cold => {
                        for _ in 0..count {
                            let _ = dbf.apply_cold_to_target(state, fp, at, 1.0);
                            r.procs += 1;
                        }
                    }
                    DamageType::Radiation => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Confusion, at + RADIATION_DURATION, ten_cap, at);
                            r.procs += 1;
                        }
                    }
                    DamageType::Magnetic => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Disrupt, at + STATUS_DURATION, ten_cap, at);
                            r.procs += 1;
                        }
                        state.sync_shield_block(fp, at, dbf);
                        dbf.last_disrupt_source = Some((radial_group_key(owner, seat_p), owner));
                    }
                    DamageType::Viral => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Virus, at + STATUS_DURATION, ten_cap, at);
                            r.procs += 1;
                        }
                    }
                    DamageType::Corrosive => {
                        for _ in 0..count {
                            dbf.push_proc_stack(ProcStackKind::Corrosion, at + CORROSION_DURATION, corrosion_cap, at);
                            r.procs += 1;
                        }
                    }
                    DamageType::Slash | DamageType::Toxin | DamageType::Electricity | DamageType::Gas => {
                        let coeff = if dtype == DamageType::Slash { BLEED_COEFFICIENT } else { DOT_COEFFICIENT };
                        let radial = matches!(dtype, DamageType::Electricity | DamageType::Gas);
                        let delay = if radial { 0.0 } else { 1.0 };
                        let ticks = if radial { 7 } else { 6 };
                        let expiry = at + if general_cap.is_some() {
                            dbf.vip_lifetime(STATUS_DURATION, params)
                        } else {
                            STATUS_DURATION
                        };
                        let (first_tick, tick_count) = if general_cap.is_some() {
                            let first = if radial {
                                dbf.first_live_consolidated_clock(dtype).unwrap_or_else(|| {
                                    at + params.scene_3d.as_ref().map_or(1.0 / 60.0, |s| s.input().frame_seconds)
                                })
                            } else {
                                at + vip_dot_delay(params)
                            };
                            let span = expiry - first;
                            let cnt = if radial { span.ceil() } else { span.floor() + 1.0 };
                            (first, cnt.max(0.0) as u32)
                        } else {
                            (at + delay, ticks)
                        };
                        let base_seed = make_proc_seed(shared_base, coeff, vulnerability, 1.0, 1.0, 1.0, 1.0);
                        let retained = crate::model::StoredStatusSeed::from_unbound_source(base_seed);
                        let group_key = radial_group_key(owner, seat_p);
                        for _ in 0..count {
                            let native_group = if radial && tick_count > 0 {
                                dbf.resolve_radial_group(group_key)
                            } else {
                                None
                            };
                            let mut dot = Dot {
                                vip_slot: 0,
                                expiry,
                                owner,
                                native_part: None,
                                native_group,
                                next_tick: first_tick,
                                ticks_left: tick_count,
                                cause: u32::MAX,
                                retained,
                                proc_base: base_each,
                                landing: ProcLanding::default(),
                                bracket: 1.0,
                                depth: crate::fight::dot::DEPTH_NON_WEAPON,
                                unit: coeff * vulnerability,
                                dtype,
                                ignores_armor: dtype == DamageType::Slash,
                                seed: if rec.is_on() { rec.seed(base_seed) } else { u32::MAX },
                            };
                            dbf.delayed_group(&mut dot, at, group_key);
                            if let Some(cap) = general_cap {
                                let _ = dbf.push_vip_dot(dot, cap.min(dot_family_cap(dtype).unwrap_or(cap)), at);
                            } else if tick_count > 0 {
                                dbf.push_dot_capped(dot, dot_cap_with_unit(dtype, None));
                            }
                            r.procs += 1;
                        }
                        if radial && tick_count > 0 {
                            needs_immediate_tick = true;
                        }
                    }
                    DamageType::Heat => {
                        let contrib_each = DOT_COEFFICIENT * base_each;
                        let expiry = at + if general_cap.is_some() {
                            dbf.vip_lifetime(STATUS_DURATION, params)
                        } else {
                            STATUS_DURATION
                        };
                        if general_cap.is_some() {
                            let origin = HeatOrigin {
                                source: Some(HeatSource {
                                    group: radial_group_key(owner, seat_p),
                                    owner,
                                    panel: 0,
                                    faction: 1.0,
                                    first_delay: vip_dot_delay(params),
                                }),
                                proc_base: base_each,
                                bracket: 1.0,
                                depth: crate::fight::dot::DEPTH_NON_WEAPON,
                                unit: DOT_COEFFICIENT * vulnerability,
                            };
                            for _ in 0..count {
                                dbf.apply_heat(at, contrib_each, expiry, general_cap, origin);
                                r.procs += 1;
                            }
                        } else {
                            // Prune expired burn before deciding whether Heat Inherit applies.
                            if dbf.heat.as_ref().is_some_and(|h| h.expiry < at) {
                                dbf.heat_decay = Some((
                                    dbf.heat.as_ref().unwrap().expiry,
                                    dbf.heat_ramp_up(dbf.heat.as_ref().unwrap().expiry, params.status_duration_multiplier),
                                ));
                                dbf.heat = None;
                                dbf.heat_owner = None;
                                dbf.heat_form = None;
                                dbf.heat_proliferated = 0.0;
                            }
                            dbf.heat_gen = dbf.heat_gen.wrapping_add(1);
                            match &mut dbf.heat {
                                Some(h) => {
                                    // Preserve existing HeatEntity owner, bracket and depth (Heat Inherit).
                                    dbf.heat_proliferated += f64::from(count) * contrib_each;
                                    h.proc_base += f64::from(count) * base_each;
                                    h.stacks += count;
                                    h.expiry = h.expiry.max(expiry);
                                }
                                None => {
                                    dbf.heat_owner = Some(owner);
                                    dbf.heat_form = Some(active.form);
                                    dbf.heat_proliferated = f64::from(count) * contrib_each;
                                    dbf.heat = Some(HeatEntity {
                                        proc_base: f64::from(count) * base_each,
                                        born: at,
                                        expiry,
                                        next_tick: at + 1.0,
                                        value: 0.0,
                                        bracket: 1.0,
                                        depth: crate::fight::dot::DEPTH_NON_WEAPON,
                                        unit: DOT_COEFFICIENT * vulnerability,
                                        recent: Vec::<HeatContribution>::new(),
                                        stacks: count,
                                    });
                                }
                            }
                            r.procs += count;
                        }
                    }
                    DamageType::Blast => {
                        let val_each = BLAST_COEFFICIENT * base_each;
                        for _ in 0..count {
                            if let Some(c) = caps {
                                if dbf.blast.len() >= c.general && c.general < TEN_STACK_CAP {
                                    dbf.blast.remove(0);
                                }
                            }
                            let seed_id = if rec.is_on() {
                                rec.seed(crate::record::Seed {
                                    attrition: 1.0,
                                    ability_final: 1.0,
                                    faction: 1.0,
                                    ..make_proc_seed(shared_base, BLAST_COEFFICIENT, vulnerability, 1.0, 1.0, 1.0, 1.0)
                                })
                            } else {
                                u32::MAX
                            };
                            dbf.blast.push(BlastStack {
                                form: active.form,
                                owner,
                                proc_base: base_each,
                                charges_gauge: false,
                                fuse: at + BLAST_FUSE,
                                value: val_each,
                                xh_bracket: 0.0,
                                seed: seed_id,
                            });
                            r.procs += 1;
                            if dbf.blast.len() >= TEN_STACK_CAP {
                                let fired = std::mem::take(&mut dbf.blast);
                                let sum_proc_base: f64 = fired.iter().map(|b| b.proc_base).sum();
                                dbf.queue_area_hit(AreaHit {
                                    at,
                                    owner,
                                    damage: sum_proc_base * BLAST_AOE_COEFFICIENT,
                                    radius_m: BLAST_AOE_RADIUS_M,
                                    shares: TypeShares::single(DamageType::Blast),
                                    linear_falloff: false,
                                    blast_xh_bracket: 0.0,
                                    blast_and_stagger: false,
                                    corpse_explosion: false,
                                    origin_offset: dbf.displacement.map_or(
                                        crate::rules::geometry::Vec3([0.; 3]),
                                        |m| m.offset(super::displacement::effective_clock(dbf, at)),
                                    ),
                                });
                                let mit = dbf.mitigation(
                                    at,
                                    params.status_duration_multiplier,
                                    params.armor_strip_per_puncture,
                                    params.squad.enemy_armor_multiplier,
                                );
                                let mut killed = false;
                                let mut broke_any = None;
                                for b in &fired {
                                    let mut breakdown = watching(rec);
                                    let settled = state.apply(
                                        b.value,
                                        TypeShares::single(DamageType::Blast),
                                        false,
                                        at,
                                        fp,
                                        false,
                                        &mit,
                                        WeaponDamageRules { owner, ..params.weapon_damage_rules() },
                                        breakdown.as_mut(),
                                    );
                                    let (eff, k, broke) = (settled.effective, settled.killed, settled.broken);
                                    r.sources.add_status(DamageType::Blast, eff);
                                    let stack = b.value;
                                    let part = rec.is_on().then(|| b.seed_part(rec));
                                    ledger::settle(
                                        r, rec, at, owner, j, || DamageType::Blast, PopKind::Blast,
                                        breakdown.as_ref(), settled, Some(dbf),
                                        ledger::Clock::Dot,
                                        || Instance {
                                            origin: crate::record::Origin::Status,
                                            base: stack,
                                            layers: part.map_or_else(Vec::new, |x| vec![crate::record::Layer::Sum {
                                                factor: crate::record::Factor::StatusSeeds,
                                                out: x.amount,
                                                parts: vec![x],
                                            }]),
                                            ..Instance::default()
                                        },
                                    );
                                    if broke.is_some() {
                                        broke_any = broke;
                                    }
                                    if k {
                                        killed = true;
                                        break;
                                    }
                                }
                                if killed {
                                    r.note_kills(1, at, params.drop_is_in_reach(state.at));
                                    gal.bump_on_kill(params, at);
                                    arc.body_kill(owner, params, active, at, j, state.at, dbf);
                                    dbf.on_death(at, owner, None, fp);
                                    recipient_died = true;
                                    break;
                                }
                                if let Some(pool) = broke_any {
                                    if push_break_proc(dbf, owner, params, at, pool, active, fp,
                                        state, gal, arc, r, rec, status_rng, 0.0, j) {
                                        recipient_died = true;
                                        break;
                                    }
                                }
                            }
                        }
                        if recipient_died {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }

        // Fire immediate t + 0.0 s ticks for transferred Electricity & Gas stacks.
        if needs_immediate_tick && !recipient_died {
            process_ticks(
                w, &mut bodies[j], gal, arc, at + 1e-9,
                params, active, r, rec, status_rng, fp, j,
            );
        }
    }
}

/// Queued Saxum Mod Set on-death explosion of a Lifted enemy (`FemurModSetBonusAbility.lua`).
#[derive(Clone, Copy, Debug)]
pub(super) struct PendingSaxumExplosion {
    pub(super) at: f64,
    pub(super) owner: Seat,
    pub(super) raw_damage: f64,
    pub(super) origin_offset: crate::rules::geometry::Vec3,
}

/// Queued Mecha Mod Set on-death status proliferation (`KubrowMarkMechaAbility.lua`).
///
/// DoT types sum per-second DPS across active stacks (`GetTotalProcDamage`) and
/// retain remaining time (`GetProcRemainingTime`) to install ONE combined custom
/// DoT per active DoT type; non-DoT types install ONE fresh stack each.
#[derive(Clone, Copy, Debug)]
pub(super) struct MechaSpreadPending {
    pub(super) at: f64,
    pub(super) owner: Seat,
    pub(super) spread_radius_m: f64,
    /// Combined per-tick DPS and remaining duration for `[Slash, Heat, Electricity, Toxin, Gas]`.
    pub(super) dot_dps: [f64; 5],
    pub(super) dot_remaining: [f64; 5],
    /// Bitmask of active non-DoT standard proc types (`PROLIFERATION_TYPES` indices + Void/Tau).
    pub(super) non_dot_mask: u32,
    pub(super) origin_offset: crate::rules::geometry::Vec3,
}

#[wfsim_gas_macro::metered]
impl MechaSpreadPending {
    pub(super) fn snapshot(
        d: &DebuffState,
        now: f64,
        owner: Seat,
        spread_radius_m: f64,
        origin_offset: crate::rules::geometry::Vec3,
    ) -> Option<Self> {
        let mut dot_dps = [0.0f64; 5];
        let mut dot_remaining = [0.0f64; 5];
        for dot in &d.dots {
            if dot.ticks_left == 0 || dot.expiry < now {
                continue;
            }
            let rem = if dot.expiry.is_finite() { (dot.expiry - now).max(0.0) } else { f64::from(dot.ticks_left) };
            let tick_dmg = dot.snapshot_damage() * dot.bracket;
            let idx = match dot.dtype {
                DamageType::Slash => Some(0),
                DamageType::Electricity => Some(2),
                DamageType::Toxin => Some(3),
                DamageType::Gas => Some(4),
                _ => None,
            };
            if let Some(i) = idx {
                dot_dps[i] += tick_dmg;
                dot_remaining[i] = dot_remaining[i].max(rem);
            }
        }
        if let Some(h) = d.heat.as_ref().filter(|h| h.expiry >= now && h.stacks > 0) {
            dot_dps[1] += (h.value + h.unit) * h.bracket;
            dot_remaining[1] = dot_remaining[1].max((h.expiry - now).max(0.0));
        }
        let mut mask = 0u32;
        let has_live = |v: &[f64]| v.iter().any(|&e| e > now);
        if has_live(&d.stagger) { mask |= 1 << 0; }
        if has_live(&d.weakened) { mask |= 1 << 1; }
        if has_live(&d.freeze) || d.frozen_until.is_some_and(|e| e > now) { mask |= 1 << 4; }
        if d.blast.iter().any(|b| b.fuse > now) { mask |= 1 << 7; }
        if has_live(&d.confusion) { mask |= 1 << 8; }
        if has_live(&d.disrupt) { mask |= 1 << 10; }
        if has_live(&d.virus) { mask |= 1 << 11; }
        if has_live(&d.corrosion) { mask |= 1 << 12; }
        if has_live(&d.attractor) { mask |= 1 << 13; }
        if has_live(&d.tau) { mask |= 1 << 14; }
        let any_dot = dot_dps.iter().any(|&v| v > 0.0);
        if !any_dot && mask == 0 {
            return None;
        }
        Some(Self {
            at: now,
            owner,
            spread_radius_m,
            dot_dps,
            dot_remaining,
            non_dot_mask: mask,
            origin_offset,
        })
    }
}

/// Deliver a Saxum Mod Set explosion (`FemurModSetBonusAbility.lua`):
/// - Outer packet (`4/8/12 m`, flat `1.0x`, `ignore_cover = true`, excludes `from`):
///   `DT_IMPACT`, PowerSuit-owned (`Roar` applies; weapon `Bane`/mods/CO/crit/extra-hits skip),
///   forced `PT_BIG_STAGGER` on surviving non-Overguard neighbors.
/// - Inner packet (`2/4/6 m`, `0` dmg, excludes `from`):
///   forced `PT_RAGDOLL` + outward impulse (`horiz = 50`, `vert = 15`) on surviving non-Overguard neighbors.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn deliver_saxum_explosion(
    from: usize,
    ev: PendingSaxumExplosion,
    saxum: crate::model::SaxumSet,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    near: &crate::rules::space::Neighbours,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    status_rng: &mut Rng,
) {
    let at = ev.at;
    let scene_3d = params.scene_3d.as_ref();
    let dynamic = bodies.iter().any(|b| b.debuffs.displacement.is_some());
    let reach_outer = saxum.damage_radius_m + crate::rules::space::BODY_RADIUS_M;
    let mut recipients: Vec<(usize, f64)> = Vec::new();
    if let Some(scene) = scene_3d {
        let origin = scene.root(from).along(ev.origin_offset, 1.0);
        for (j, foe) in bodies.iter().enumerate() {
            if j == from || foe.state.phase != crate::fight::target_state::Phase::Physical {
                continue;
            }
            let local = origin.minus(super::displacement::live_offset(foe, at));
            let d = scene.distance_if_near(local, j, saxum.damage_radius_m + 1e-9);
            if d <= saxum.damage_radius_m + 1e-9 {
                recipients.push((j, d));
            }
        }
    } else if !dynamic {
        for &(centre_gap, j_u32) in near.list_from(from) {
            if centre_gap > reach_outer {
                break;
            }
            let j = j_u32 as usize;
            if j != from {
                recipients.push((j, centre_gap));
            }
        }
    } else if let Some(from_spec) = params.body(from) {
        let origin = crate::rules::space::Vec2::new(
            from_spec.at.x + ev.origin_offset.0[0],
            from_spec.at.y + ev.origin_offset.0[2],
        );
        for (j, foe) in bodies.iter().enumerate() {
            if j == from {
                continue;
            }
            if let Some(j_spec) = params.body(j) {
                let d = origin.distance(super::displacement::live_floor_at(foe, j_spec.at, at));
                if d <= reach_outer {
                    recipients.push((j, d));
                }
            }
        }
    }

    let roar = params.roar_factor_at(at);
    let raw = ev.raw_damage * roar;
    let rules = WeaponDamageRules { owner: ev.owner, ..params.weapon_damage_rules() };
    for (j, gap) in recipients {
        let (Some(spec), Some(here)) = (params.body(j), bodies.get_mut(j)) else { continue };
        if here.state.phase != crate::fight::target_state::Phase::Physical {
            continue;
        }
        let (state, dbf, fp) = (&mut here.state, &mut here.debuffs, spec.params);
        let mit = dbf.mitigation(
            at,
            params.status_duration_multiplier,
            params.armor_strip_per_puncture,
            params.squad.enemy_armor_multiplier,
        );
        let mut breakdown = watching(rec);
        let settled = state.apply(
            raw,
            TypeShares::single(DamageType::Impact),
            false,
            at,
            fp,
            false,
            &mit,
            rules,
            breakdown.as_mut(),
        );
        let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
        r.sources.add_status(DamageType::Impact, eff);
        ledger::settle(
            r, rec, at, ev.owner, j, || DamageType::Impact, PopKind::BlastArea,
            breakdown.as_ref(), settled, Some(dbf),
            ledger::Clock::Dot,
            || Instance {
                origin: crate::record::Origin::Splash,
                base: ev.raw_damage,
                layers: if (roar - 1.0).abs() > 1e-12 {
                    mul_layers(ev.raw_damage, &[(crate::record::Factor::Faction, roar)])
                } else {
                    Vec::new()
                },
                ..Instance::default()
            },
        );
        r.note_kills(u32::from(killed), at, params.drop_is_in_reach(spec.at));
        if let Some(pool) = broke.filter(|_| !killed) {
            if push_break_proc(dbf, ev.owner, params, at, pool, active, fp,
                state, gal, arc, r, rec, status_rng, 0.0, j) {
                continue;
            }
        }
        if killed {
            gal.bump_on_kill(params, at);
            arc.body_kill(ev.owner, params, active, at, j, spec.at, dbf);
            dbf.on_death(at, ev.owner, None, fp);
        } else if state.overguard <= 0.0 {
            // Outer forced PT_BIG_STAGGER.
            let dir_quad = scene_3d.map_or(0, |scene| {
                let p_from = scene.root(from).along(ev.origin_offset, 1.0);
                let j_off = super::displacement::live_offset(&bodies[j], at);
                super::displacement::blast_dir_quadrant(scene, j, p_from, j_off)
            });
            bodies[j].debuffs.apply_stagger(at, true, dir_quad);
            // Inner 0-damage forced PT_RAGDOLL + impulse (2/4/6 m).
            let in_inner = if scene_3d.is_some() {
                gap <= saxum.knockback_radius_m + 1e-9
            } else {
                gap <= saxum.knockback_radius_m + crate::rules::space::BODY_RADIUS_M
            };
            if in_inner && scene_3d.is_none_or(|s| s.can_apply_knockdown(j)) {
                bodies[j].debuffs.apply_ragdoll(
                    at,
                    0.6,
                    scene_3d.and_then(|s| s.pose_idx(j)),
                    params.status_duration_multiplier,
                );
                if let Some(scene) = scene_3d {
                    let p_from = scene.root(from).along(ev.origin_offset, 1.0);
                    super::displacement::flinch_from(
                        &mut bodies[j],
                        scene,
                        j,
                        p_from,
                        (saxum.knockback_impulse * 0.04).min(3.5),
                        0.6,
                        at,
                    );
                }
            }
        }
    }
}

/// Deliver a Mecha Mod Set status spread (`KubrowMarkMechaAbility.lua`) to all
/// living enemies within `spread_radius_m`.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn deliver_mecha_spread(
    from: usize,
    ev: MechaSpreadPending,
    bodies: &mut [Body],
    params: &FightParams,
    near: &crate::rules::space::Neighbours,
) {
    let at = ev.at;
    let scene_3d = params.scene_3d.as_ref();
    let dynamic = bodies.iter().any(|b| b.debuffs.displacement.is_some());
    let reach = ev.spread_radius_m + crate::rules::space::BODY_RADIUS_M;
    let mut recipients: Vec<usize> = Vec::new();
    if let Some(scene) = scene_3d {
        let origin = scene.root(from).along(ev.origin_offset, 1.0);
        for (j, foe) in bodies.iter().enumerate() {
            if j == from || foe.state.phase != crate::fight::target_state::Phase::Physical {
                continue;
            }
            let local = origin.minus(super::displacement::live_offset(foe, at));
            if scene.distance_if_near(local, j, ev.spread_radius_m + 1e-9) <= ev.spread_radius_m + 1e-9 {
                recipients.push(j);
            }
        }
    } else if !dynamic {
        for &(centre_gap, j_u32) in near.list_from(from) {
            if centre_gap > reach {
                break;
            }
            let j = j_u32 as usize;
            if j != from {
                recipients.push(j);
            }
        }
    } else if let Some(from_spec) = params.body(from) {
        let origin = crate::rules::space::Vec2::new(
            from_spec.at.x + ev.origin_offset.0[0],
            from_spec.at.y + ev.origin_offset.0[2],
        );
        for (j, foe) in bodies.iter().enumerate() {
            if j == from {
                continue;
            }
            if let Some(j_spec) = params.body(j) {
                if origin.distance(super::displacement::live_floor_at(foe, j_spec.at, at)) <= reach {
                    recipients.push(j);
                }
            }
        }
    }

    const DOT_TYPES: [DamageType; 5] = [
        DamageType::Slash,
        DamageType::Heat,
        DamageType::Electricity,
        DamageType::Toxin,
        DamageType::Gas,
    ];
    for j in recipients {
        let (Some(spec), Some(here)) = (params.body(j), bodies.get_mut(j)) else { continue };
        if here.state.phase != crate::fight::target_state::Phase::Physical {
            continue;
        }
        let (dbf, fp) = (&mut here.debuffs, spec.params);
        let caps = fp.stack_caps;
        let general_cap = caps.map(|c| c.general);
        let ten_cap = general_cap.map_or(TEN_STACK_CAP, |g| TEN_STACK_CAP.min(g));
        let stagger_cap = caps.map_or(STAGGER_CAP, |c| STAGGER_CAP.min(c.impact));
        let weakened_cap = caps.map_or(WEAKENED_CAP, |c| WEAKENED_CAP.min(c.puncture));
        let corrosion_cap = params.corrosion_cap(general_cap);

        // 1. Combined custom DoT per active DoT type for remaining duration.
        for (idx, dtype) in DOT_TYPES.into_iter().enumerate() {
            let dps = ev.dot_dps[idx];
            if dps <= 0.0 || fp.status_immunities.contains(&dtype) {
                continue;
            }
            let rem = ev.dot_remaining[idx].max(1.0);
            let ticks = rem.floor().max(1.0) as u32;
            let seed = crate::model::StatusSeed {
                base: dps,
                coefficient: 1.0,
                status_damage: 1.0,
                critical: 1.0,
                body_part: 1.0,
                attrition: 1.0,
                faction: 1.0,
                ability_final: 1.0,
            };
            let retained = crate::model::StoredStatusSeed::from_unbound_source(seed);
            let mut dot = Dot {
                vip_slot: 0,
                expiry: at + rem,
                owner: ev.owner,
                native_part: None,
                native_group: None,
                next_tick: at + 1.0,
                ticks_left: ticks,
                cause: u32::MAX,
                retained,
                proc_base: dps,
                landing: ProcLanding::default(),
                bracket: 1.0,
                depth: super::procs::DEPTH_PROC,
                unit: 0.0,
                dtype,
                ignores_armor: dtype == DamageType::Slash,
                seed: u32::MAX,
            };
            dbf.delayed_group(&mut dot, at, radial_group_key(ev.owner, params));
            dbf.push_dot(dot);
        }

        // 2. Non-DoT statuses: 1 fresh stack per active proc type (`DamageDD` once).
        let apply_non_dot = |bit: u32, dtype: DamageType| -> bool {
            (ev.non_dot_mask & (1 << bit)) != 0 && !fp.status_immunities.contains(&dtype)
        };
        if apply_non_dot(0, DamageType::Impact) {
            dbf.push_proc_stack(ProcStackKind::Stagger, at + STAGGER_DURATION, stagger_cap, at);
        }
        if apply_non_dot(1, DamageType::Puncture) {
            dbf.push_proc_stack(ProcStackKind::Weakened, at + WEAKENED_DURATION, weakened_cap, at);
        }
        if apply_non_dot(4, DamageType::Cold) {
            let cap = general_cap.unwrap_or(TEN_STACK_CAP);
            DebuffState::push_capped(&mut dbf.freeze, at + STATUS_DURATION, cap, at);
            dbf.note_proc_pile_expiry(at + STATUS_DURATION);
        }
        if apply_non_dot(8, DamageType::Radiation) {
            dbf.push_proc_stack(ProcStackKind::Confusion, at + RADIATION_DURATION, ten_cap, at);
        }
        if apply_non_dot(10, DamageType::Magnetic) {
            dbf.push_proc_stack(ProcStackKind::Disrupt, at + STATUS_DURATION, ten_cap, at);
        }
        if apply_non_dot(11, DamageType::Viral) {
            dbf.push_proc_stack(ProcStackKind::Virus, at + STATUS_DURATION, ten_cap, at);
        }
        if apply_non_dot(12, DamageType::Corrosive) {
            dbf.push_proc_stack(ProcStackKind::Corrosion, at + CORROSION_DURATION, corrosion_cap, at);
        }
        if apply_non_dot(13, DamageType::Void) {
            if fp.sentient_adaptation.is_some() { here.state.sentient.clear_adapted_resistances(); }
            if !fp.suppress_void_attractor {
                let end = at + 3.0;
                dbf.apply_radiant_attractor(at, end, crate::scene::AttractorPart::AnyPart);
                dbf.attractor.clear();
                dbf.attractor.push(end);
            }
        }
        if apply_non_dot(14, DamageType::Tau) {
            dbf.push_proc_stack(ProcStackKind::Tau, at + 8.0, ten_cap, at);
        }
    }
}
