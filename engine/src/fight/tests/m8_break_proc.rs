use super::*;

struct Probe {
    p: FightParams,
    body: Body,
    gal: GalStacks,
    arc: ArcRuntime,
    r: RunResult,
    rec: crate::record::Record,
    rng: Rng,
    w: CardWindows,
}

impl Probe {
    fn new() -> Self {
        let mut foe = Foe::training_dummy();
        foe.base_overguard = 100_000.0;
        foe.base_shield = 100_000.0;
        let p = FightParams { arcane: ArcaneFx::none(), foe, ..FightParams::default() };
        let mut state = TargetState::spawn(&p.foe, p.target_at);
        state.overguard = 0.0;
        state.shield = 0.0;
        Self { body: Body { state, debuffs: DebuffState::default(), fallen: false, irradiate: Default::default() },
            gal: GalStacks::default(), arc: ArcRuntime::init(&p), r: RunResult::default(),
            rec: crate::record::Record::window(0.0, 30.0, 10000, 0),
            rng: Rng::new(41), w: windows_for(&p), p }
    }

    fn break_pool(&mut self, pool: BrokenPool, at: f64) {
        push_break_proc(&mut self.body.debuffs, Seat::WIELDER, &self.p, at, pool,
            &self.p, &self.p.foe, &mut self.body.state, &mut self.gal, &mut self.arc,
            &mut self.r, &mut self.rec, &mut self.rng, 0.0, 0);
    }

    fn electric(&mut self, head: bool, at: f64) {
        let part = if head { all_head().remove(0) } else { mono_body(1.0).remove(0) };
        let mit = self.body.debuffs.mitigation(at, 1.0, 0.0, 1.0);
        settle_procs(&[DamageType::Electricity], Seat::WIELDER, at, 0, InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None,
            mb_live: 160.0, crit_multiplier: 1.0, part_factor: if head { 5.4 } else { 1.0 },
            landing: ProcLanding::at(if head { 1.8 } else { 1.0 }, &part),
            attrition: 1.0, xh_bracket: 1.0, status_damage_live: 0.0,
        }, &mut self.body.debuffs, &mut self.gal, &mut self.arc, &mut self.body.state,
            &self.p, &self.p, &mit, &mut self.r, &mut self.rec, &mut self.rng, &self.p.foe, DEPTH_PROC);
    }

    fn tick(&mut self, until: f64) {
        process_ticks(&mut self.w, &mut self.body, &mut self.gal, &mut self.arc, until,
            &self.p, &self.p, &mut self.r, &mut self.rec, &mut self.rng, &self.p.foe, 0);
    }
}

#[test]
fn chipflip_excludes_electric_ticks_on_both_hit_locations() {
    // OnShotgunMultiTorsoConditionRanked and OnShotgunMultiWeakpointConditionRanked ignore DHT_DOT.
    for head in [false, true] {
        let mut q = Probe::new();
        q.p.arcane = crate::data::arcanes::for_slot("primary", "shotgun_chipflip").unwrap()
            .fx(5, crate::model::StackPolicy::Emergent, &[], crate::data::tenno::default_tenno());
        q.arc = ArcRuntime::init(&q.p);
        assert_eq!(q.p.arcane.chipflip_threshold, 3);
        q.electric(head, 0.0);
        q.tick(2.01);
        assert_eq!(q.r.dot_ticks, 3);
        assert_eq!(q.arc.chipflip_passes, 0);
    }
}

#[test]
fn native_status_query_preserves_the_bucket_before_its_display_factor_rounds() {
    let mut q = Probe::new();
    q.rec.enable_native_trace(1);
    q.body.debuffs.disrupt = vec![6.0; 10];
    let native: f32 = "0.15000001".parse().unwrap();
    q.p.native_status_damage_bonus = Some(native);
    q.p.status_damage_multiplier = (1.0_f32 + native) as f64;
    assert_ne!((q.p.status_damage_multiplier - 1.0) as f32, native);
    q.break_pool(BrokenPool::Overguard, 0.0);
    assert_eq!(q.rec.native_steps()[0].entries[0].Value.to_bits(), native.to_bits());
}

#[test]
fn native_trace_captures_actual_queries_without_changing_the_combat_record() {
    let mut plain = Probe::new();
    let mut traced = Probe::new();
    traced.rec.enable_native_trace(3);
    for q in [&mut plain, &mut traced] {
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.p.status_damage_multiplier = 1.5;
        q.break_pool(BrokenPool::Overguard, 0.0);
        q.tick(0.01);
    }
    assert_eq!(plain.r.tally.effective(), traced.r.tally.effective());
    // Untracked expiry timestamps are NaN, which is not equal to itself.
    assert_eq!(format!("{:?}", plain.rec.events()), format!("{:?}", traced.rec.events()));
    assert!(plain.rec.native_steps().is_empty());
    let steps = traced.rec.native_steps();
    assert_eq!(steps.len(), 3);
    assert!(traced.rec.native_steps_dropped() > 0);
    assert_eq!(steps[0].input_bits, [5000.0_f32.to_bits()]);
    assert_eq!(steps[0].output_bits, 7500.0_f32.to_bits());
    assert_eq!(steps[0].proc_type, Some(10));
    assert_eq!(steps[0].part, Some(6));
    assert_eq!(steps[0].entries[0].UpgradeType.0, 371);
    assert_eq!(steps[2].input_bits, [7500.0_f32.to_bits()]);
    assert_eq!(steps[2].output_bits, 11250.0_f32.to_bits());
    assert_eq!(steps[2].proc_type, Some(5));
}

#[test]
fn radial_tick_emission_uses_the_calling_seats_formation() {
    for dtype in [DamageType::Electricity, DamageType::Gas] {
        for native in [false, true] {
            let tick = |seat_has_neighbours, active_has_neighbours| {
                let mut q = Probe::new();
                q.rec = crate::record::Record::off();
                q.electric(false, 0.0);
                let template = q.body.debuffs.dots[0];
                q.body.debuffs.retain_dots(|_| false);
                let retained = if native {
                    crate::model::StoredStatusSeed::Radial { retained_seed: 160.0, coefficient: 0.5 }
                } else {
                    crate::model::StoredStatusSeed::supplied(80.0)
                };
                q.body.debuffs.push_dot(Dot { proc_base: 0.0, owner: Seat(1), dtype, retained, ..template });

                let mut with_neighbours = q.p.clone();
                with_neighbours.others.push(crate::formation::FoeSpec {
                    id: "neighbour".into(), params: q.p.foe.clone(), body_parts: mono_body(1.0),
                    at: crate::rules::space::Vec2::new(1.0, 0.0),
                });
                let seat = if seat_has_neighbours { &with_neighbours } else { &q.p };
                let active = if active_has_neighbours { &with_neighbours } else { &q.p };
                process_ticks(&mut q.w, &mut q.body, &mut q.gal, &mut q.arc, 0.01,
                    seat, active, &mut q.r, &mut q.rec, &mut q.rng, &seat.foe, 0);
                q
            };
            let without = tick(false, true);
            let with = tick(true, false);
            assert_eq!(without.r.dot_ticks, 1);
            assert_eq!(with.r.dot_ticks, 1);
            assert_eq!(without.r.effective_damage().to_bits(), with.r.effective_damage().to_bits());
            assert_eq!(without.rng.state(), with.rng.state());
            assert!(without.body.debuffs.radial_ticks.is_empty());
            let [pulse] = with.body.debuffs.radial_ticks.as_slice() else { panic!("one radial pulse expected") };
            assert_eq!(pulse.dtype, dtype);
            assert_eq!(pulse.owner, Seat(1));
        }
    }
}

#[test]
fn queued_radial_ticks_preserve_distinct_opaque_groups_at_the_same_time() {
    use crate::rules::status::radial::GroupKey;
    let mut q = Probe::new();
    q.electric(false, 0.0);
    let template = q.body.debuffs.dots[0];
    q.body.debuffs.retain_dots(|_| false);
    for index in 0..48 {
        let group = q.body.debuffs.intern_group(GroupKey {
            refCellAt28: index % 2,
            refCellAt30: 0,
            byteAt18: 0,
            opaqueIdentityAt38: 0,
        });
        q.body.debuffs.push_dot(Dot { proc_base: 0.0, native_group: group, ..template });
    }
    q.tick(0.01);
    assert_eq!(q.r.tally.effective(), 3842.0);
    assert_eq!(q.r.dot_ticks, 2);
    assert!(q.body.debuffs.dots.iter().all(|d| d.ticks_left == 5));
}

#[test]
fn native_provenance_matches_the_group_scan_and_record() {
    use crate::model::StoredStatusSeed;
    for count in [3, TICK_QUEUE_MIN + 3] {
        let run = |had_fallback| {
            let mut q = Probe::new();
            q.rec.enable_native_trace(400);
            q.electric(false, 0.0);
            let template = q.body.debuffs.dots[0];
            let debuffs = &mut q.body.debuffs;
            for i in 1..count {
                debuffs.push_dot(Dot {
                    cause: i as u32,
                    retained: StoredStatusSeed::Radial { retained_seed: if i == 1 { 1e7 } else { 0.25 }, coefficient: 0.5 },
                    next_tick: if i % 2 == 0 { 5e-10 } else { template.next_tick },
                    bracket: 1.0 + i as f64 / 16.0,
                    ..template
                });
            }
            if had_fallback {
                debuffs.push_dot(Dot {
                    cause: u32::MAX - 1,
                    retained: StoredStatusSeed::Radial { retained_seed: 1.0, coefficient: 0.25 },
                    ..template
                });
                debuffs.retain_dots(|d| d.cause != u32::MAX - 1);
            }
            assert_eq!(debuffs.has_only_native_radial_seeds(DamageType::Electricity), !had_fallback);
            q.tick(0.01);
            assert_eq!(q.r.dot_ticks, 1);
            assert_eq!(q.rec.native_steps().len(), count + 3);
            q
        };
        let fast = run(false);
        let reference = run(true);
        assert_eq!(fast.r.tally.effective().to_bits(), reference.r.tally.effective().to_bits());
        assert_eq!(fast.rng.state(), reference.rng.state());
        let clocks = |q: &Probe| q.body.debuffs.dots.iter()
            .map(|d| (d.next_tick.to_bits(), d.ticks_left)).collect::<Vec<_>>();
        assert_eq!(clocks(&fast), clocks(&reference));
        assert_ne!(clocks(&fast)[0].0, clocks(&fast)[2].0);
        assert_eq!(format!("{:?}", fast.rec.events()), format!("{:?}", reference.rec.events()));
        for (a, b) in fast.rec.native_steps().iter().zip(reference.rec.native_steps()) {
            assert_eq!(a.input_bits, b.input_bits);
            assert_eq!(a.output_bits, b.output_bits);
        }
    }
}

#[test]
fn a_single_phase_stays_current_when_the_dot_ring_overflows() {
    let mut q = Probe::new();
    q.body.state.health = 1e12;
    q.electric(false, 0.0);
    let dot = Dot { next_tick: 2.0, ..q.body.debuffs.dots[0] };
    q.body.debuffs.push_dot(dot);
    q.tick(1.5);
    // The two clocks now agree. Overflow the ring and advance that single phase.
    for _ in 0..32 {
        q.body.debuffs.push_dot(dot);
    }
    q.tick(2.5);
    q.body.debuffs.push_dot(Dot { next_tick: 3.0, ..dot });
    q.tick(3.5);
    assert!(q.body.debuffs.active_dots().all(|d| d.next_tick == 4.0));
}

#[test]
fn multi_phase_dot_clocks_and_uncapped_batches_match_full_queue() {
    for recorded in [false, true] {
        let setup = |use_fast: bool| {
            let mut q = Probe::new();
            if recorded {
                q.rec.enable_native_trace(2000);
            } else {
                q.rec = crate::record::Record::off();
            }
            q.body.state.health = 1e12;
            q.electric(false, 0.0);
            let template = q.body.debuffs.dots[0];
            q.body.debuffs.retain_dots(|_| false);
            let mut cause = 1u32;
            for (phase, ticks_left) in [(0.05, 1), (0.11, 2), (0.17, 3), (0.23, 6)] {
                let d = Dot {
                    cause,
                    dtype: DamageType::Electricity,
                    next_tick: phase,
                    ticks_left,
                    ..template
                };
                cause += 1;
                for _ in 0..12 {
                    q.body.debuffs.push_dot_capped(d, None);
                }
            }
            for (phase, batch) in [(0.07, 4usize), (0.13, 4), (0.19, 5)] {
                let d = Dot {
                    cause,
                    dtype: DamageType::Gas,
                    next_tick: phase,
                    ticks_left: 2,
                    ..template
                };
                cause += 1;
                for _ in 0..batch {
                    q.body.debuffs.push_dot_capped(d, Some(10));
                }
            }
            assert!(!q.body.debuffs.consolidated_clocks[0].shared);
            if use_fast {
                assert!(q.body.debuffs.has_fast_dot_schedule());
            } else {
                q.body.debuffs.consolidated_clocks[0].phases_invalid = true;
                q.body.debuffs.consolidated_clocks[1].phases_invalid = true;
                q.body.debuffs.dot_rings[3].exact = false;
                assert!(!q.body.debuffs.has_fast_dot_schedule());
            }
            q
        };
        let mut fast = setup(true);
        let mut reference = setup(false);
        for until in [0.06, 0.14, 0.30, 1.15, 2.50, 7.00] {
            if !fast.body.debuffs.dots.is_empty() {
                assert!(fast.body.debuffs.has_fast_dot_schedule());
                reference.body.debuffs.consolidated_clocks[0].phases_invalid = true;
                reference.body.debuffs.consolidated_clocks[1].phases_invalid = true;
                reference.body.debuffs.dot_rings[3].exact = false;
            }
            assert_eq!(fast.body.debuffs.scan_next(until), reference.body.debuffs.scan_next(until));
            let mut fast_keys = std::collections::BinaryHeap::new();
            let mut reference_keys = std::collections::BinaryHeap::new();
            let fast_due = fast.body.debuffs.refill_tick_queue(&mut fast_keys, until);
            let ref_due = reference.body.debuffs.refill_tick_queue(&mut reference_keys, until);
            assert_eq!(fast_due.to_bits(), ref_due.to_bits());
            assert_eq!(fast_keys.into_sorted_vec(), reference_keys.into_sorted_vec());
            fast.tick(until);
            reference.tick(until);
            assert_eq!(fast.r.dot_ticks, reference.r.dot_ticks);
            assert_eq!(fast.r.tally.effective().to_bits(), reference.r.tally.effective().to_bits());
            assert_eq!(fast.body.debuffs.dots_due.map(f64::to_bits), reference.body.debuffs.dots_due.map(f64::to_bits));
            let clocks = |q: &Probe| {
                q.body.debuffs.active_dots().map(|d| (d.cause, d.dtype, d.next_tick.to_bits(), d.ticks_left)).collect::<Vec<_>>()
            };
            assert_eq!(clocks(&fast), clocks(&reference));
        }
        if recorded {
            assert_eq!(format!("{:?}", fast.rec.events()), format!("{:?}", reference.rec.events()));
            assert_eq!(fast.rec.native_steps().len(), reference.rec.native_steps().len());
            for (a, b) in fast.rec.native_steps().iter().zip(reference.rec.native_steps()) {
                assert_eq!(a.input_bits, b.input_bits);
                assert_eq!(a.output_bits, b.output_bits);
            }
        }
    }
}

#[test]
fn shared_dot_clock_matches_full_queue_with_expiry_and_blast() {
    for blast in [false, true] {
        let setup = |shared| {
            let mut q = Probe::new();
            q.rec.enable_native_trace(400);
            q.electric(false, 0.0);
            let template = q.body.debuffs.dots[0];
            let debuffs = &mut q.body.debuffs;
            debuffs.dots[0].ticks_left = 1;
            for i in 1..TICK_QUEUE_MIN + 3 {
                debuffs.push_dot(Dot { cause: i as u32, ticks_left: 2, ..template });
            }
            if blast {
                debuffs.blast.push(BlastStack {
                    form: crate::model::FormKind::Base,
                    owner: Seat::WIELDER, proc_base: 7.0 / BLAST_COEFFICIENT,
                    charges_gauge: false, fuse: template.next_tick, value: 7.0,
                    xh_bracket: 1.0, seed: u32::MAX,
                });
            }
            assert!(debuffs.dots_share_clock);
            debuffs.dots_share_clock = shared;
            debuffs.consolidated_clocks[0].shared = shared;
            q
        };
        let mut fast = setup(true);
        let mut reference = setup(false);
        for (step, until) in [0.0, 1.5, 1.5, 3.0].into_iter().enumerate() {
            let mut fast_keys = std::collections::BinaryHeap::new();
            let mut reference_keys = std::collections::BinaryHeap::new();
            fast.body.debuffs.refill_tick_queue(&mut fast_keys, until);
            reference.body.debuffs.refill_tick_queue(&mut reference_keys, until);
            assert_eq!(fast_keys.into_sorted_vec(), reference_keys.into_sorted_vec());
            fast.tick(until);
            reference.tick(until);
            assert_eq!(fast.r.dot_ticks, reference.r.dot_ticks);
            if step == 1 {
                assert_eq!(fast.r.dot_ticks, if blast { 2 } else { 1 });
            }
            assert_eq!(fast.r.tally.effective().to_bits(), reference.r.tally.effective().to_bits());
            assert_eq!(fast.rng.state(), reference.rng.state());
            let clocks = |q: &Probe| q.body.debuffs.dots.iter()
                .map(|d| (d.cause, d.next_tick.to_bits(), d.ticks_left)).collect::<Vec<_>>();
            assert_eq!(clocks(&fast), clocks(&reference));
            assert_eq!(fast.body.debuffs.dots_due.map(f64::to_bits), reference.body.debuffs.dots_due.map(f64::to_bits));
        }
        assert_eq!(fast.r.dot_ticks, 2);
        assert_eq!(fast.r.blast_pops, u32::from(blast));
        assert_eq!(format!("{:?}", fast.rec.events()), format!("{:?}", reference.rec.events()));
        assert_eq!(fast.rec.native_steps().len(), reference.rec.native_steps().len());
        for (a, b) in fast.rec.native_steps().iter().zip(reference.rec.native_steps()) {
            assert_eq!(a.input_bits, b.input_bits);
            assert_eq!(a.output_bits, b.output_bits);
        }
    }
}

#[test]
fn magnetic_parent_and_electric_child_filter_status_upgrades_independently() {
    for (dtype, parent, stored) in [
        (DamageType::Electricity, 5000.0, 7500.0_f32),
        (DamageType::Magnetic, 7500.0, 7500.0_f32),
    ] {
        let mut q = Probe::new();
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.p.status_damage_of_type = vec![(dtype, 0.5)];
        q.break_pool(BrokenPool::Overguard, 0.0);
        assert_eq!(q.r.tally.effective(), parent);
        let (retained, coefficient) = q.body.debuffs.dots[0].retained.radial_values().unwrap();
        assert_eq!(retained.to_bits(), stored.to_bits());
        assert_eq!(coefficient, 0.5);
        assert_eq!(q.body.debuffs.dots[0].native_part, Some(crate::model::HitPart::ANY_PART));
    }
}

#[test]
fn m8_break_uses_the_breaking_weapons_normal_electric_modifiers_and_duration() {
    for pool in [BrokenPool::Overguard, BrokenPool::Shield, BrokenPool::ShieldAndOverguard] {
        let mut q = Probe::new();
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.p.elem_dot_bonus = vec![(DamageType::Electricity, 2.65)];
        q.p.status_duration_multiplier = 2.0;
        q.p.status_damage_multiplier = 1.6;
        q.p.faction_multiplier = 1.55;
        q.break_pool(pool, 0.0);
        let dot = &q.body.debuffs.dots[0];
        assert_eq!(dot.ticks_left, 12);
        assert_eq!(dot.bracket, 2.65);
        assert_eq!(dot.depth, DEPTH_PROC);
        assert_eq!(dot.landing, ProcLanding::default());
        let source = match pool {
            BrokenPool::Overguard => 5000.0_f32,
            BrokenPool::Shield => 500.0,
            BrokenPool::ShieldAndOverguard => 5500.0,
        };
        let parent_source = source * (1.0_f32 + 0.6_f32);
        let parent = parent_source as f64 * 1.55;
        let child = parent_source * (1.0_f32 + 0.6_f32);
        let retained = (child as f64 * 1.55) as f32;
        let accumulated = 1.0_f32 + retained;
        let prepared = (0.5_f32 * accumulated).max(1.0) * (1.0_f32 + 1.65_f32);
        let expected = parent + pool_loss(prepared as f64 * 1.55);
        assert!((q.r.tally.effective() - parent).abs() < 1e-8);
        q.tick(0.01);
        assert!((q.r.tally.effective() - expected).abs() < 1e-7,
            "{} != {expected}", q.r.tally.effective());
    }
}

#[test]
fn m8_break_snapshots_the_magnetic_count_and_keeps_the_common_electric_clock() {
    let mut q = Probe::new();
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.break_pool(BrokenPool::Overguard, 0.0);
    let parent = q.r.tally.effective();
    let frozen = q.body.debuffs.dots[0].snapshot_damage();
    q.body.debuffs.disrupt = vec![6.0; 1];
    q.tick(0.01);
    let first = q.r.tally.effective();
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.tick(1.01);
    assert_eq!(q.body.debuffs.dots[0].snapshot_damage(), frozen);
    assert!((q.r.tally.effective() - parent - 2.0 * (first - parent)).abs() < 1e-8);
    q.break_pool(BrokenPool::Overguard, 1.1);
    assert_eq!(q.body.debuffs.dots[1].next_tick, q.body.debuffs.dots[0].next_tick);
}

#[test]
fn m8_body_break_resets_the_pile_and_a_new_head_electric_proc_restores_it() {
    for restore_head in [false, true] {
        let mut q = Probe::new();
        q.p.weakness_bonus = Some(0.5);
        q.p.foe.magnetic_break_proxy = Some(crate::rules::status::HitProxy {
            body_part: None,
            weakness: 1.0, damage_multiplier: Some(2.0),
        });
        q.p.arcane = arc("secondary_deadhead");
        q.arc = ArcRuntime::init(&q.p);
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.electric(true, 0.0);
        q.break_pool(BrokenPool::Overguard, 0.0);
        assert_eq!(q.body.debuffs.proc_landing(&q.body.debuffs.dots[0]), ProcLanding::default());
        if restore_head { q.electric(true, 0.0); }
        q.p.foe.mode = TargetMode::InstantRespawn;
        q.body.state.health = 1.0;
        q.tick(0.01);
        assert_eq!(q.r.kills, 1);
        assert_eq!(q.arc.states[0].stacks, u32::from(restore_head));
        let events: Vec<_> = q.rec.events().iter().filter_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) => Some(d), _ => None,
        }).collect();
        assert_eq!(events.len(), 2);
        assert!(!events[0].head);
        assert_eq!(events[1].head, restore_head);
    }
}

#[test]
fn m8_fixed_target_measured_ticks_follow_the_declared_weapon_and_proxy() {
    let spec = crate::data::enemies::all().into_iter()
        .find(|enemy| enemy.id == "corrupted_heavy_gunner").unwrap();
    for (id, electricity, measured, weakness, frozen) in [
        ("laetum", 1.0, 3455.0, 0.5, 3454.0),
        ("laetum", 2.65, 9154.0, 0.5, 3454.0),
        ("torid", 1.0, 4319.0, 0.2, 4318.0),
        ("kuva_nukor", 1.0, 5182.0, 0.0, 5181.0),
    ] {
        let evolutions: &[&str] = if id == "laetum" { &["laetum_caput_mortuum"] } else { &[] };
        let weapon = crate::model::WeaponBase::from_data(id, true, evolutions);
        let panel = crate::build::loadout::resolve(&weapon, &[], crate::model::StackPolicy::AssumedMax);
        for aim in ["body", "head"] {
            let mut arena = crate::arena::Arena::training(10.0);
            arena.target = spec.target_params(50, true, true, TargetMode::InfiniteHealth).unwrap();
            arena.body_parts = spec.aim_parts(&[(aim, 1.0)]).unwrap();
            let mut q = Probe::new();
            q.p = FightParams::from_panel(&panel, &arena, &arc("secondary_deadhead"));
            q.arc = ArcRuntime::init(&q.p);
            assert_eq!(q.p.weakness_bonus, Some(weakness));
            q.p.elem_dot_bonus = vec![(DamageType::Magnetic, 3.0), (DamageType::Electricity, electricity)];
            q.body.state = TargetState::spawn(&q.p.foe, q.p.target_at);
            q.body.state.overguard = 0.0;
            q.body.state.shield = 0.0;
            q.body.debuffs.canticle_armor_strip = 1.0;
            q.body.debuffs.disrupt = vec![6.0; 10];
            q.break_pool(BrokenPool::Overguard, 0.0);
            assert_eq!(q.body.debuffs.dots[0].snapshot_damage(), frozen);
            assert_eq!(q.body.debuffs.dots[0].landing, ProcLanding::default());
            let parent = q.r.tally.effective();
            assert_eq!(parent, 2.0 * frozen);
            q.tick(0.01);
            assert_eq!((q.r.tally.effective() - parent).round(), measured, "{id}/{aim}, Electricity{electricity}");
        }
    }
}

#[test]
fn source_bound_ocucor_weakness_reaches_the_existing_magnetic_consumer() {
    let probe = |id: &str, unbound: bool| {
        let enemy = crate::data::enemies::all().into_iter()
            .find(|enemy| enemy.id == "corrupted_heavy_gunner").unwrap();
        let base = crate::model::WeaponBase::from_data(id, true, &[]);
        let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.target = enemy.target_params(50, true, true, TargetMode::InfiniteHealth).unwrap();
        arena.body_parts = enemy.aim_parts(&[("body", 1.0)]).unwrap();
        let mut q = Probe::new();
        q.p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        assert_eq!(q.p.weakness_bonus, Some(0.2));
        if unbound { q.p.weakness_bonus = None; }
        q.arc = ArcRuntime::init(&q.p);
        q.body.state = TargetState::spawn(&q.p.foe, q.p.target_at);
        q.body.state.overguard = 0.0;
        q.body.state.shield = 0.0;
        q.body.debuffs.canticle_armor_strip = 1.0;
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.break_pool(BrokenPool::Overguard, 0.0);
        let frozen = q.body.debuffs.dots[0].snapshot_damage();
        let parent = q.r.tally.effective();
        assert_eq!(q.body.debuffs.dots[0].landing, ProcLanding::default());
        q.tick(0.01);
        (frozen, parent, q.r.tally.effective() - parent)
    };
    let ocucor = probe("ocucor", false);
    let reference = probe("torid", false);
    let unbound = probe("ocucor", true);
    assert_eq!(ocucor, reference);
    assert_ne!(ocucor, unbound);
    println!("WB-01 Ocucor (seed,parent,tick): unbound={unbound:?}, source_bound={ocucor:?}");
}

#[test]
fn m8_steel_corrupted_crewman_shield_break_uses_measured_maxima_and_client_coefficient() {
    let mut spec = crate::data::enemies::all().into_iter()
        .find(|enemy| enemy.id == "crewman").unwrap();
    spec.id = "corrupted_crewman".into();
    spec.name = "Corrupted Crewman".into();
    spec.combat_faction = Some("corrupted".into());
    spec.scaling_faction = crate::data::enemies::ScalingFaction::Corrupted;
    spec.stats.health = 50.0;
    let weapon = crate::model::WeaponBase::from_data("kuva_nukor", true, &[]);
    let panel = crate::build::loadout::resolve(&weapon, &[], crate::model::StackPolicy::AssumedMax);
    for (level, disruption, maximum, measured, predicted) in [
        (80, false, 16128.0, 807.0, 80.5),
        (100, false, 19157.0, 958.0, 95.5),
        (120, false, 21948.0, 1098.0, 109.5),
        (80, true, 13225.0, 662.0, 66.5),
    ] {
        let mut arena = crate::arena::Arena::training(10.0);
        arena.target = spec.target_params(level, true, false, TargetMode::InfiniteHealth).unwrap();
        if disruption {
            arena.tenno.auras = vec![crate::data::auras::AuraPick {
                id: "shield_disruption".into(), count: 1,
            }];
        }
        arena.others.push(crate::formation::FoeSpec {
            id: "neighbor".into(), params: arena.target.clone(),
            body_parts: mono_body(1.0), at: crate::rules::space::Vec2 { x: 2.0, y: 0.0 },
        });
        let mut q = Probe::new();
        q.p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        assert_eq!(q.p.foe.max_shield(), maximum);
        // M8 measured a 0.005 Shield coefficient. Keep the measured control separate
        // from the current client prediction (2x proxy, 0.5x tick, unit accumulator).
        let control = (maximum as f32 * 0.005_f32 * 10.0).trunc();
        assert_eq!((control + 0.5).round() as f64, measured);
        assert_eq!(q.p.others[0].params.max_shield(), maximum);
        q.p.elem_dot_bonus = vec![(DamageType::Magnetic, 3.0)];
        q.body.state = TargetState::spawn(&q.p.foe, q.p.target_at);
        assert_eq!(q.body.state.shield, maximum);
        q.body.state.shield = 0.0;
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.break_pool(BrokenPool::Shield, 0.0);
        let mut previous = q.r.tally.effective();
        for until in [0.01, 1.01, 2.01] {
            q.tick(until);
            let tick = q.r.tally.effective() - previous;
            assert_eq!(tick, pool_loss(predicted), "level={level}, aura={disruption}, tick={tick}");
            previous = q.r.tally.effective();
        }
    }
}

#[test]
fn m8_break_electricity_uses_the_normal_area_proc_path() {
    let mut q = Probe::new();
    q.p.others.push(crate::formation::FoeSpec {
        id: "b".into(),
        params: q.p.foe.clone(),
        body_parts: q.p.body_parts.clone(),
        at: crate::rules::space::Vec2 { x: 2.0, y: 0.0 },
    });
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.break_pool(BrokenPool::Overguard, 0.0);
    assert_eq!(q.r.procs, 1);
    assert_eq!(q.body.debuffs.dots.len(), 1);
    assert_eq!(q.body.debuffs.dots[0].dtype, DamageType::Electricity);
    assert!(q.body.debuffs.radial_ticks.is_empty());
    q.tick(0.01);
    assert_eq!(q.body.debuffs.radial_ticks.len(), 1);
    assert_eq!(q.body.debuffs.radial_ticks[0].dtype, DamageType::Electricity);
    assert_eq!(q.body.debuffs.radial_ticks[0].origin_part, 6);
}

#[test]
fn m8_forced_break_electricity_uses_the_normal_immunity_filter() {
    let mut q = Probe::new();
    q.p.others.push(crate::formation::FoeSpec {
        id: "b".into(),
        params: q.p.foe.clone(),
        body_parts: q.p.body_parts.clone(),
        at: crate::rules::space::Vec2 { x: 2.0, y: 0.0 },
    });
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.p.foe.status_immunities = vec![DamageType::Electricity];
    q.break_pool(BrokenPool::Overguard, 0.0);
    assert!(q.body.debuffs.dots.is_empty());
    assert!(q.body.debuffs.radial_ticks.is_empty());
    assert_eq!(q.r.procs, 0);
    assert_eq!(q.r.tally.effective(), 5000.0);
}

#[test]
fn m8_the_breaking_context_does_not_come_from_older_magnetic_stacks() {
    let mut q = Probe::new();
    q.p.status_duration_multiplier = 3.0;
    q.body.debuffs.disrupt = vec![18.0; 10];
    q.p.status_duration_multiplier = 0.5;
    q.p.elem_dot_bonus = vec![(DamageType::Electricity, 2.65)];
    q.break_pool(BrokenPool::Overguard, 0.0);
    assert_eq!(q.body.debuffs.dots[0].ticks_left, 3);
    assert_eq!(q.body.debuffs.dots[0].bracket, 2.65);
    assert_eq!(q.body.debuffs.disrupt, vec![18.0; 10]);
}

#[test]
fn m8_break_uses_the_receiving_bodys_pool_and_ignores_weapon_base_damage() {
    let mut q = Probe::new();
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.p.dot_modified_base = Some(1e12);
    let mut receiver = q.p.foe.clone();
    receiver.base_overguard = 1000.0;
    push_break_proc(&mut q.body.debuffs, Seat::WIELDER, &q.p, 0.0,
        BrokenPool::Overguard, &q.p, &receiver, &mut q.body.state, &mut q.gal,
        &mut q.arc, &mut q.r, &mut q.rec, &mut q.rng, 0.0, 0);
    assert_eq!(q.body.debuffs.dots[0].snapshot_damage(), 0.0025 * 10.0 * receiver.overguard());
}

#[test]
fn m8_mixed_weapon_and_break_seeds_pay_one_accumulator_at_the_latest_anchor() {
    for restore_head in [false, true] {
        let mut q = Probe::new();
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.electric(true, 0.0);
        q.break_pool(BrokenPool::Overguard, 0.0);
        if restore_head { q.electric(true, 0.0); }
        let seeds = 432.0 * if restore_head { 2.0 } else { 1.0 }
            + 0.0025 * 10.0 * q.p.foe.overguard();
        let expected = 0.005 * 10.0 * q.p.foe.overguard()
            + pool_loss((seeds + 0.5) * if restore_head { 1.8 } else { 1.0 });
        q.tick(0.01);
        assert!((q.r.tally.effective() - expected).abs() < 1e-8);
        assert_eq!(q.r.dot_ticks, 1);
    }
}

#[test]
fn m8_break_packet_is_immediate_while_its_proc_waits_for_the_shared_clock() {
    let mut q = Probe::new();
    q.electric(true, 0.0);
    q.tick(0.01);
    let old_seed = q.body.debuffs.dots[0].snapshot_damage();
    let before = q.r.tally.effective();
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.p.status_damage_multiplier = 1.9;
    q.break_pool(BrokenPool::Overguard, 0.25);
    assert_eq!(q.r.tally.effective() - before, 9500.0);
    assert_eq!(q.body.debuffs.dots[0].snapshot_damage(), old_seed);
    assert!((q.body.debuffs.dots[1].snapshot_damage() - 9025.0).abs() < 1e-9);
    assert_eq!(q.body.debuffs.dots[1].next_tick, 1.0);
    let after = q.r.tally.effective();
    q.tick(0.26);
    assert_eq!(q.r.tally.effective(), after);
}

#[test]
fn m8_break_packet_kill_earns_one_kill_and_leaves_no_proc_on_the_fresh_spawn() {
    for (id, expected) in [("primary_deadhead", 0), ("primary_merciless", 1)] {
        let mut q = Probe::new();
        q.p.foe.mode = TargetMode::InstantRespawn;
        q.body.state.health = 1.0;
        q.p.arcane = arc(id);
        q.arc = ArcRuntime::init(&q.p);
        q.body.debuffs.disrupt = vec![6.0; 10];
        q.break_pool(BrokenPool::Overguard, 0.0);
        assert_eq!(q.r.kills, 1);
        assert_eq!(q.arc.states[0].stacks, expected, "{id}");
        assert!(q.body.debuffs.dots.is_empty());
        assert!(q.body.debuffs.disrupt.is_empty());
        assert_eq!(q.body.state.generation, 1);
        let prior_damage = q.r.sources.magnetic_break;
        for (pool, raw) in [(BrokenPool::Overguard, q.body.state.overguard),
                            (BrokenPool::Shield, q.body.state.shield)] {
            let mit = q.body.debuffs.mitigation(0.1, 1.0, 0.0, 1.0);
            let settled = q.body.state.apply(raw, TypeShares::single(DamageType::Impact), true,
                0.1, &q.p.foe, false, &mit, 1.0, None);
            assert!(!settled.killed);
            assert_eq!(settled.broken, Some(pool));
            q.break_pool(pool, 0.1);
            assert!(q.body.debuffs.dots.is_empty());
            assert_eq!(q.r.sources.magnetic_break, prior_damage);
        }
        q.tick(1.01);
        assert_eq!(q.r.kills, 1);
    }
}

#[test]
fn m8_break_packet_credits_the_receiving_body_and_matches_the_record() {
    let mut q = Probe::new();
    q.body.debuffs.disrupt = vec![6.0; 10];
    push_break_proc(&mut q.body.debuffs, Seat::WIELDER, &q.p, 0.0,
        BrokenPool::Overguard, &q.p, &q.p.foe, &mut q.body.state, &mut q.gal,
        &mut q.arc, &mut q.r, &mut q.rec, &mut q.rng, 0.0, 3);
    assert_eq!(q.r.taken.by_body().0[3], 5000.0);
    assert_eq!(q.r.taken.by_body().0[0], 0.0);
    let events: Vec<_> = q.rec.events().iter().filter_map(|e| match &e.kind {
        crate::record::Kind::Damage(d) => Some((e, d)), _ => None,
    }).collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0.subject, Some(3));
    assert_eq!(events[0].1.effective, q.r.tally.effective());
    assert_eq!(events[0].1.part.as_deref(), Some("body"));
    assert_eq!(events[0].1.origin, crate::record::Origin::MagneticBreak);
    assert_eq!(events[0].1.dtype, DamageType::Electricity);
    assert_eq!(events[0].1.kind, PopKind::Direct);
    assert_eq!(q.r.sources.magnetic_break, 5000.0);
    assert_eq!(q.r.sources.status[DamageType::Electricity as usize], 0.0);
    assert_eq!(q.r.tally.dot(), 0.0);
    q.tick(0.01);
    let dot = q.r.sources.status[DamageType::Electricity as usize];
    assert!(dot > 0.0);
    assert_eq!(q.r.sources.magnetic_break + dot, q.r.tally.effective());
    assert_eq!(q.r.tally.dot(), dot);
}

#[test]
fn m8_forced_proc_side_effect_cannot_pay_the_packet_into_a_fresh_spawn() {
    let mut q = Probe::new();
    q.p.foe.mode = TargetMode::InstantRespawn;
    q.body.state.health = 1.0;
    q.p.arcane.flat_damage_on_status = 750.0;
    q.body.debuffs.disrupt = vec![6.0; 10];
    q.break_pool(BrokenPool::Overguard, 0.0);
    assert_eq!(q.r.kills, 1);
    assert_eq!(q.body.state.generation, 1);
    assert_eq!(q.body.state.health, q.p.foe.max_health());
    assert_eq!(q.r.sources.arcane_on_status, 750.0);
    assert_eq!(q.r.tally.effective(), 750.0);
    assert!(q.body.debuffs.dots.is_empty());
}

#[test]
fn eg01_magnetic_break_inherits_latest_magnetic_group_and_reverts_head_landing_on_expiry() {
    // Case 4: Cross-mode/seat Magnetic stack splits break Electricity from Weapon A's Head Electricity.
    let mut split = Probe::new();
    split.p.arcane = arc("primary_deadhead");
    split.arc = ArcRuntime::init(&split.p);
    split.electric(true, 0.0);
    let mut other_mode = split.p.clone();
    other_mode.form = crate::model::FormKind::AltFire;
    let mit = split.body.debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
    settle_procs(
        &[DamageType::Magnetic; 10], Seat::WIELDER, 0.0, 0,
        InstanceScale { extra_proc_seconds: 0.0,
            native_source: None, native_part: None, mb_live: 10.0, crit_multiplier: 1.0,
            part_factor: 1.0, landing: ProcLanding::default(), attrition: 1.0,
            xh_bracket: 1.0, status_damage_live: 0.0,
        },
        &mut split.body.debuffs, &mut split.gal, &mut split.arc, &mut split.body.state,
        &split.p, &other_mode, &mit, &mut split.r, &mut split.rec, &mut split.rng,
        &split.p.foe, DEPTH_PROC,
    );
    split.break_pool(BrokenPool::Overguard, 0.0);
    split.tick(0.01);
    assert_eq!(split.r.dot_ticks, 2, "cross-behavior Magnetic break splits into 2 radial groups");
    let expected_split = 5000.0 + 779.0 + 2501.0;
    assert!((split.r.tally.effective() - expected_split).abs() < 1e-6, "got {}", split.r.tally.effective());

    // Case 5: Longer Head Electricity (12 s -> 12 ticks) followed by shorter same-weapon Magnetic
    // break Electricity (3 s -> 3 ticks) ticks at 1.0x for ticks 0..2, then reverts to 1.8x HEAD!
    let mut rev = Probe::new();
    rev.p.foe.mode = TargetMode::InstantRespawn;
    rev.p.arcane = arc("primary_deadhead");
    rev.arc = ArcRuntime::init(&rev.p);
    rev.p.status_duration_multiplier = 2.0;
    let head_part = all_head().remove(0);
    let mit0 = rev.body.debuffs.mitigation(0.0, 2.0, 0.0, 1.0);
    settle_procs(
        &[DamageType::Electricity], Seat::WIELDER, 0.0, 0,
        InstanceScale { extra_proc_seconds: 0.0,
            native_source: None, native_part: None, mb_live: 160.0, crit_multiplier: 1.0,
            part_factor: 5.4, landing: ProcLanding::at(1.8, &head_part), attrition: 1.0,
            xh_bracket: 1.0, status_damage_live: 0.0,
        },
        &mut rev.body.debuffs, &mut rev.gal, &mut rev.arc, &mut rev.body.state,
        &rev.p, &rev.p, &mit0, &mut rev.r, &mut rev.rec, &mut rev.rng, &rev.p.foe, DEPTH_PROC,
    );
    rev.p.status_duration_multiplier = 0.5;
    let mit1 = rev.body.debuffs.mitigation(0.0, 0.5, 0.0, 1.0);
    settle_procs(
        &[DamageType::Magnetic; 10], Seat::WIELDER, 0.0, 0,
        InstanceScale { extra_proc_seconds: 0.0,
            native_source: None, native_part: None, mb_live: 10.0, crit_multiplier: 1.0,
            part_factor: 1.0, landing: ProcLanding::default(), attrition: 1.0,
            xh_bracket: 1.0, status_damage_live: 0.0,
        },
        &mut rev.body.debuffs, &mut rev.gal, &mut rev.arc, &mut rev.body.state,
        &rev.p, &rev.p, &mit1, &mut rev.r, &mut rev.rec, &mut rev.rng, &rev.p.foe, DEPTH_PROC,
    );
    rev.body.state.health = 100_000.0;
    rev.break_pool(BrokenPool::Overguard, 0.0);
    rev.tick(2.01);
    assert_eq!(rev.r.dot_ticks, 3, "merged ticks at t=0, 1, 2");
    let before_revert = rev.r.tally.dot();
    assert!((before_revert - 3.0 * 2933.0).abs() < 1e-6, "got {before_revert}");

    // At t = 3.0, the 3-tick break stack has expired; the surviving Head stack reverts to 1.8x and grants Deadhead!
    rev.body.state.health = 500.0;
    rev.tick(3.01);
    assert_eq!(rev.r.kills, 1);
    assert_eq!(rev.arc.states[0].stacks, 1, "reverted HEAD tick kill grants Primary Deadhead");
}

#[test]
fn simultaneous_pool_break_combines_sources_before_truncation_and_forces_one_proc() {
    for stacks in [1, 0] {
        let mut q = Probe::new();
        q.p.foe.mode = TargetMode::InstantRespawn;
        q.p.foe.shield_gating_enabled = false;
        q.p.foe.base_shield = 1000.0;
        q.p.foe.base_overguard = 550.0;
        q.p.foe.base_health = 1_000_000.0;
        q.body.state = TargetState::spawn(&q.p.foe, q.p.target_at);
        assert_eq!((q.body.state.shield, q.body.state.overguard), (1000.0, 550.0));
        q.body.debuffs.disrupt = vec![6.0; stacks];
        let hit = |q: &mut Probe, now| {
            let mit = q.body.debuffs.mitigation(now, 1.0, 0.0, 1.0);
            q.body.state.apply(2000.0, TypeShares::single(DamageType::Impact), true,
                now, &q.p.foe, false, &mit, 1.0, None)
        };
        let settled = hit(&mut q, 0.0);
        assert!(!settled.killed);
        assert_eq!((q.body.state.shield, q.body.state.overguard), (0.0, 0.0));
        q.break_pool(settled.broken.unwrap(), 0.0);
        // M8: truncate the sum of 0.5 (Shield) and 2.75 (Overguard) once.
        assert_eq!(q.r.sources.magnetic_break, 3.0 * stacks as f64);
        assert_eq!(q.body.debuffs.dots.len(), stacks);
        assert!(hit(&mut q, 0.2).broken.is_none());
    }
}

#[test]
fn blast_detonations_force_electricity_only_on_a_magnetized_neighbours_shield_break() {
    for stacks in [0, 1] {
        let mut q = Probe::new();
        let at = crate::rules::space::Vec2::new(2.0, 0.0);
        let foe = Foe { base_shield: 1000.0, base_health: 1e6, mode: TargetMode::InstantRespawn, ..Foe::training_dummy() };
        let mut neighbour = Body { state: TargetState::spawn(&foe, at), debuffs: DebuffState::default(),
            fallen: false, irradiate: Default::default() };
        neighbour.debuffs.disrupt = vec![6.0; stacks];
        q.p.target_at = crate::rules::space::Vec2::ORIGIN;
        q.p.others.push(crate::formation::FoeSpec { id: "neighbour".into(), params: foe, at, body_parts: mono_body(1.0) });
        let blast = AreaHit { at: 0.0, owner: Seat::WIELDER, damage: 2000.0, radius_m: 5.0,
            shares: TypeShares::single(DamageType::Blast), linear_falloff: false,
            blast_xh_bracket: 0.0, blast_and_stagger: false, corpse_explosion: false,
            origin_offset: crate::rules::geometry::Vec3([0.; 3]) };
        q.body.debuffs.area_hit.extend([blast, blast]);
        let mut area = AreaProcs::new(crate::rules::space::Neighbours::build(&q.p.body_positions()));
        let mut bodies = vec![q.body, neighbour];
        drain_area_procs(&mut q.w, &mut bodies, &q.p, &q.p, &mut area, &mut q.gal, &mut q.arc,
            &mut q.r, &mut q.rec, 0.0, &mut q.rng);
        assert_eq!(bodies[1].state.shield, 0.0);
        assert_eq!(bodies[1].debuffs.live_dot_count(DamageType::Electricity), stacks);
    }
}

#[test]
fn crewman_recharge_matches_native_frame_controls_and_preserves_pool_ownership() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "crewman").unwrap();
    let foe = spec.target_params(1, false, false, TargetMode::InstantRespawn).unwrap();
    let mut q = Probe::new();
    q.p.foe = foe.clone();
    let hit = |q: &mut Probe, at: f64, amount: f64| {
        let mit = q.body.debuffs.mitigation(at, 1.0, 0.0, 1.0);
        q.body.state.apply(amount, TypeShares::single(DamageType::Cinematic), false,
            at, &q.p.foe, false, &mit, 1.0, None)
    };
    // Native 60 Hz controls for the 120-shield RifleSpaceman.
    for (depletion, blocked, expected) in [
        (60.0, false, [66.0, 82.0, 101.0, 120.0]),
        (120.0, false, [0.0, 0.0, 14.0, 31.0]),
        (120.0, true, [0.0, 0.0, 0.0, 14.0]),
    ] {
        q.body.state = TargetState::spawn(&foe, q.p.target_at);
        let shield = q.body.state.shield;
        q.body.state.finish(&foe, 0.0, 0.0, depletion, 0.0, Default::default(), false);
        assert_eq!(shield, 120.0);
        if blocked {
            let mit = q.body.debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
            settle_procs(&[DamageType::Magnetic], Seat::WIELDER, 0.0, 0,
                InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None, mb_live: 0.0,
                    crit_multiplier: 1.0, part_factor: 1.0, landing: ProcLanding::default(),
                    attrition: 1.0, xh_bracket: 1.0, status_damage_live: 0.0 },
                &mut q.body.debuffs, &mut q.gal, &mut q.arc, &mut q.body.state,
                &q.p, &q.p, &mit, &mut q.r, &mut q.rec, &mut q.rng, &foe, DEPTH_PROC);
        }
        for (t, points) in [4.0, 5.0, 6.0, 7.0].into_iter().zip(expected) {
            assert_eq!(q.body.state.shield_at(&foe, t), points, "t={t}, depleted={depletion}, blocked={blocked}");
        }
        assert_eq!(q.body.state.generation, 0);
    }
    assert!(hit(&mut q, 7.0, 1e9).killed);
    assert_eq!(q.body.state.generation, 1);
    assert_eq!(q.body.state.shield_at(&foe, 7.0), 120.0);
}

#[test]
fn shield_recharge_uses_enemy_level_curves_and_the_receivers_own_clock() {
    let crew = crate::data::enemies::all().into_iter().find(|e| e.id == "crewman").unwrap();
    for (level, scale) in [(1, 0x3f800000), (50, 0x409d70a4), (76, 0x410decb8),
        (79, 0x412b0aa5), (80, 0x413191bb), (100, 0x41581698), (250, 0x41ed74ba), (9999, 0x44474489)] {
        let foe = crew.target_params(level, false, false, TargetMode::InstantRespawn).unwrap();
        assert_eq!(foe.shield_recharge.unwrap().acceleration_scale.to_bits(), scale, "level {level}");
    }
    // FNV-1a of both delay endpoints and the rate curve across the public level range.
    let mut digest = 0xcbf29ce484222325_u64;
    for level in 1..=9999 {
        let p = crew.target_params(level, false, false, TargetMode::InstantRespawn).unwrap().shield_recharge.unwrap();
        for byte in [p.min_delay, p.max_delay, p.acceleration_scale].into_iter().flat_map(f32::to_le_bytes) {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    assert_eq!(digest, 0x65de915a9793fb8c);
    let foe = crew.target_params(100, false, true, TargetMode::InstantRespawn).unwrap();
    let mut a = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    let mut b = a.clone();
    let og = a.overguard;
    let max = a.max_shield;
    a.finish(&foe, 0.0, og, max, 0.0, Default::default(), false);
    b.finish(&foe, 0.0, og, max, 0.0, Default::default(), false);
    let mut debuffs = DebuffState::default();
    debuffs.disrupt.push(6.0);
    a.sync_shield_block(&foe, 0.0, &debuffs);
    assert_eq!(a.shield_at(&foe, 4.0), 0.0);
    assert!(b.shield_at(&foe, 4.0) > 0.0);
    assert_eq!((a.overguard, b.overguard), (0.0, 0.0));
    for _ in 0..10 { debuffs.apply_cold_to_target(&mut a, &foe, 5.5, 1.0); }
    assert_eq!(a.shield_at(&foe, 8.0), 0.0);
    assert!(a.shield_at(&foe, 9.0) > 0.0);
}
