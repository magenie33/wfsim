use super::*;

/// A DoT IS APPENDED THROUGH `DebuffState::push_dot` AND NOWHERE ELSE: that is
/// what keeps `dots_due` a lower bound, and a tick pass that trusts a stale one
/// skips a tick that was due, with nothing to say so.
#[test]
fn every_dot_is_appended_through_push_dot() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/fight");
    let mut direct = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("src/fight") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).expect("a source file");
        let n = src.matches(".dots.push(").count();
        let allowed = usize::from(path.ends_with("debuffs.rs"));
        if n > allowed {
            direct.push(format!("{} ({n})", path.display()));
        }
    }
    assert!(direct.is_empty(), "append through push_dot instead: {direct:?}");
}

#[test]
fn longer_status_duration_slows_the_heat_strip_ramp() {
    // ignite.yaml: the ramp steps scale WITH status duration —
    // +100% duration means 1.0 s steps, full strip only at 4 s
    // (counter-intuitive: longer duration = SLOWER strip).
    let d = DebuffState {
        heat: Some(HeatEntity { proc_base: 0.0,
            bracket: 1.0,
            depth: 0,
            unit: 0.0,
            born: 0.0,
            expiry: 12.0,
            next_tick: 1.0,
            value: 1.0,
            recent: Vec::new(),
            stacks: 1,
        }),
        ..Default::default()
    };
    // status_damage = 2.0: steps at 1.0 s intervals.
    assert_eq!(d.heat_strip(0.9, 2.0), 0.0);
    assert_eq!(d.heat_strip(1.1, 2.0), 0.15);
    assert_eq!(d.heat_strip(3.9, 2.0), 0.40);
    assert_eq!(d.heat_strip(4.1, 2.0), 0.50);
    // status_damage = 0.5: full strip already at 1.0 s.
    assert_eq!(d.heat_strip(1.1, 0.5), 0.50);
}

/// M99: a Braton Prime at +165% base and +200% Heat, status duration
/// -87.5%, on a Steel Path level 210 Corrupted Heavy Gunner. Armour is at
/// the 2700 cap, so the five strip steps read 29/50/73/89/107.
#[test]
fn m99_heat_strip_climbs_without_a_tick_on_capped_armour() {
    let unit = crate::data::enemies::all()
        .into_iter()
        .find(|e| e.id == "corrupted_heavy_gunner")
        .expect("the roster has one");
    let target = unit
        .target_params(210, true, false, TargetMode::InfiniteHealth)
        .expect("a level 210 Steel Path unit is legal");
    let mb = 35.0 * 2.65;
    let p = FightParams {
        foe: target,
        damage: DamageVector::new()
            .with(DamageType::Impact, 1.75 * 2.65)
            .with(DamageType::Puncture, 12.25 * 2.65)
            .with(DamageType::Slash, 21.0 * 2.65)
            .with(DamageType::Heat, 2.0 * mb),
        dot_modified_base: Some(mb),
        status_duration_multiplier: 0.125,
        // Shots at 0, 0.1, 0.2, 0.3 s: the burn lasts 0.75 s and never
        // reaches its +1 s tick, and the steps are 0.0625 s apart.
        fire_rate: 10.0,
        duration_seconds: 0.35,
        ..bare(DamageType::Heat)
    };
    let s = monte_carlo(&p, 1, 1);
    // The quantized hit: Puncture 31.88 x1.5 (Orokin), Impact 5.80,
    // Slash 55.07, Heat 185.5 — 294.22 before armour.
    let raw = 31.882_812_5 * 1.5 + 5.796_875 + 55.070_312_5 + 185.5;
    let at = |strip: f64| {
        let factor = 1.0 - 0.9 * (1.0 - strip).sqrt();
        pool_loss((raw - 5.796_875) * factor + (5.796_875 * factor).max(1.))
    };
    let expected = at(0.0) + at(0.15) + at(0.40) + at(0.50);
    assert!(
        (s.mean_effective_damage - expected).abs() < 1e-6,
        "eff {} vs {expected}",
        s.mean_effective_damage
    );
    assert!((at(0.50) - 107.0).abs() < 0.05, "the measured 107: {}", at(0.50));
    assert!((raw - 185.5) * 0.1 < 11.0 && (raw - 185.5) * 0.1 > 10.5, "the measured 11");
}

/// PAST -100% STATUS DURATION NO DOT LANDS: "all duration/DoT procs are
/// nullified" (MECHANICS §6). Tesla and Gas tick at once, so they are the
/// two a one-tick floor would leak.
#[test]
fn no_dot_ticks_once_status_duration_is_gone() {
    for dtype in [DamageType::Electricity, DamageType::Gas, DamageType::Slash, DamageType::Heat, DamageType::Toxin] {
        let ticks = |sd: f64| {
            let p = FightParams { status_duration_multiplier: sd, ..bare(dtype) };
            monte_carlo(&p, 4, 1).mean_dot_ticks
        };
        assert_eq!(ticks(0.0), 0.0, "{dtype:?} at -100%");
        assert_eq!(ticks(-0.5), 0.0, "{dtype:?} at -150%");
        assert!(ticks(1.0) > 0.0, "{dtype:?} at +0%");
    }
}

/// M99, held fire: the same build keeps its 0.75 s burn alive by refreshing
/// it, so the one entity ticks every second and its tick grows with the
/// procs folded in — the measured 1164 is 23 of them at the full strip.
#[test]
fn m99_a_refreshed_short_burn_ticks_every_second() {
    let unit = crate::data::enemies::all()
        .into_iter()
        .find(|e| e.id == "corrupted_heavy_gunner")
        .expect("the roster has one");
    let target = unit
        .target_params(210, true, false, TargetMode::InfiniteHealth)
        .expect("a level 210 Steel Path unit is legal");
    let mb = 35.0 * 2.65;
    let p = FightParams {
        foe: target,
        damage: DamageVector::new()
            .with(DamageType::Impact, 1.75 * 2.65)
            .with(DamageType::Puncture, 12.25 * 2.65)
            .with(DamageType::Slash, 21.0 * 2.65)
            .with(DamageType::Heat, 2.0 * mb),
        dot_modified_base: Some(mb),
        elem_dot_bonus: vec![(DamageType::Heat, 3.0)],
        status_duration_multiplier: 0.125,
        // Held fire and no reload inside the window: a proc every 0.1 s
        // against a 0.75 s burn.
        fire_rate: 10.0,
        magazine_size: 100.0,
        duration_seconds: 3.05,
        ..bare(DamageType::Heat)
    };
    let ignite = DEBUFF_ROSTER.iter().position(|(id, _)| *id == "ignite").expect("a row");
    let mut rec = crate::record::Record::window(0.0, 10.0, 100_000, 0);
    let _ = run_once_traced(&p, &mut crate::rules::rng::Rng::new(1), None, &mut rec);
    let ticks: Vec<(f64, f64)> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            crate::record::Kind::Damage(d)
                if d.origin == crate::record::Origin::Status && d.dtype == DamageType::Heat =>
            {
                // `debuffs` is (stacks, expiry) per roster row.
                Some((f64::from(d.debuffs[ignite].0), d.effective))
            }
            _ => None,
        })
        .collect();
    assert_eq!(ticks.len(), 3, "one tick a second: {ticks:?}");
    // 0.5 × 92.75 × (1 + 2) per proc, through the 50% strip on 2700.
    let per_proc = 0.5 * mb * 3.0 * (1.0 - 0.9 * 0.5_f64.sqrt());
    for (n, eff) in &ticks {
        assert!(*n >= 9.0, "the procs fold into one entity: {ticks:?}");
        assert!((eff / n - per_proc).abs() < 0.5, "{eff} over {n} vs {per_proc}");
    }
    assert!((per_proc * 23.0 - 1164.0).abs() < 1.0, "the measured 1164: {}", per_proc * 23.0);
}

/// M100: the Electricity tick takes the hit's whole head ladder (x5.4) in
/// its seed and, where the tick itself lands on a head, the headshot
/// brackets over a 1x base on top (x1.8) — 24 off a body, 234 off a head,
/// and 130 on a neighbour's body off a head. Gas lands the same way.
#[test]
fn m100_an_electricity_tick_lands_on_a_part_of_its_own() {
    let e = DamageType::Electricity;
    let body = m100_first_ticks(&m100_fixture(e, false, 0), 1, e);
    let head = m100_first_ticks(&m100_fixture(e, true, 0), 1, e);
    assert_eq!(body, vec![Some(24.0)], "the measured body tick");
    assert_eq!(head, vec![Some(234.0)], "the measured head tick");

    let crowd = m100_first_ticks(&m100_fixture(e, true, 8), 1, e);
    assert_eq!(crowd[0], Some(234.0));
    for (i, t) in crowd.iter().enumerate().skip(1) {
        assert_eq!(
            *t, Some(130.0),
            "neighbour {i}: without 3D scene geometry, the arc keeps the 5.4x head seed with 1.0x body landing: {crowd:?}"
        );
    }

    for g in [false, true] {
        let t = m100_first_ticks(&m100_fixture(DamageType::Gas, g, 0), 1, DamageType::Gas);
        let v = t[0].expect("a gas tick");
        assert_eq!(v, if g { 234.0 } else { 24.0 }, "gas, head {g}");
    }
}

/// M100 follow-up: unarmoured gas body/head readings, including yellow crits.
#[test]
fn m100_gas_body_head_and_critical_readings_match_to_the_digit() {
    for (head, crit, hit, tick) in [
        (false, false, 480.0, 242.0),
        (false, true, 1058.0, 530.0),
        (true, false, 2592.0, 2336.0),
        (true, true, 11424.0, 10284.0),
    ] {
        let mut p = m100_fixture(DamageType::Gas, head, 0);
        p.foe.base_armor = 0.0;
        p.base_crit_chance = if crit { 1.0 } else { 0.0 };
        if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_chance(p.base_crit_chance, p.unmodded_crit_chance); }
        p.crit_multiplier = crate::rules::damage::quantize_base_crit_damage(2.2);
        if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_damage(p.crit_multiplier, p.unmodded_crit_damage, p.crit_multiplier_below_crit_chance); }
        p.fire_rate = 0.1;
        let rec = record(&p, 100, 0.0, f64::INFINITY, 10_000, 0);
        let first = |origin| rec.events().iter().find_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) if d.origin == origin => Some(d.effective.round()),
            _ => None,
        });
        assert_eq!(first(crate::record::Origin::Own), Some(hit), "head={head} crit={crit}");
        assert_eq!(first(crate::record::Origin::Status), Some(tick), "head={head} crit={crit}");
    }
}

/// M100's other half: the SAME fixture on Heat, Toxin and Blast keeps the
/// hit's ladder and nothing more — 5.4x the body tick, not 9.7x.
#[test]
fn m100_heat_toxin_and_blast_take_the_hits_part_alone() {
    for (dtype, body_tick, head_tick) in [
        (DamageType::Toxin, 24.0, 130.0),
        (DamageType::Blast, 5.0, 26.0),
    ] {
        let body = m100_first_ticks(&m100_fixture(dtype, false, 0), 1, dtype)[0];
        let head = m100_first_ticks(&m100_fixture(dtype, true, 0), 1, dtype)[0];
        assert_eq!((body, head), (Some(body_tick), Some(head_tick)), "{dtype:?}");
    }
    assert!(!lands_on_a_part(DamageType::Heat));
}

#[test]
fn a_burn_nullified_by_negative_duration_strips_nothing() {
    // Status duration -110%: the proc's expiry is before its own instant.
    let sd = -0.1;
    let mut d = DebuffState::default();
    d.apply_heat(1.0, 3.0, 1.0 + 6.0 * sd, None, HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 0, unit: 0.0 });
    assert!(d.heat.is_none());
    for now in [1.5, 5.0, 60.0] {
        d.prune(now, sd);
        assert_eq!(d.heat_strip(now, sd), 0.0, "at {now}");
    }
}

#[test]
fn a_tick_on_a_strip_boundary_sees_the_step_taken() {
    // 0.0292 + 1.0 - 0.0292 is 0.9999… in f64, so a bare floor read the
    // +1 s tick one step short.
    let born = 0.0292;
    let d = DebuffState {
        heat: Some(HeatEntity { proc_base: 0.0,
            bracket: 1.0,
            depth: 0,
            unit: 0.0,
            born,
            expiry: born + 6.0,
            next_tick: born + 1.0,
            value: 1.0,
            recent: Vec::new(),
            stacks: 1,
        }),
        ..Default::default()
    };
    assert!((born + 1.0 - born) / 0.5 < 2.0, "the fixture must sit under the boundary");
    assert_eq!(d.heat_strip(born, 1.0), 0.0);
    assert_eq!(d.heat_strip(born + 1.0, 1.0), 0.30);
    assert_eq!(d.heat_strip(born + 1.0, 0.5), 0.50);
}

#[test]
fn heat_cap_keeps_the_most_recent_contributions_fifo() {
    // Uncapped: every contribution folds into the consolidated tick.
    let mut d = DebuffState::default();
    for c in [1.0, 2.0, 3.0, 4.0, 5.0] {
        d.apply_heat(0.0, c, 6.0, None, HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 0, unit: 0.0 });
    }
    assert_eq!(d.heat.as_ref().unwrap().value, 15.0);

    // Capped at 3 (a per-unit cap): hold the 3 MOST RECENT contributions,
    // FIFO dropping the oldest — {3,4,5}=12, NOT the first three (the old
    // ignore-new model would have frozen it at 1+2+3=6).
    let mut d = DebuffState::default();
    for c in [1.0, 2.0, 3.0, 4.0, 5.0] {
        d.apply_heat(0.0, c, 6.0, Some(3), HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 0, unit: 0.0 });
    }
    let h = d.heat.as_ref().unwrap();
    assert_eq!(h.recent.iter().map(|entry| entry.value).collect::<Vec<_>>(), [3.0, 4.0, 5.0]);
    assert_eq!(h.value, 12.0);
}

#[test]
fn capped_heat_expires_each_hit_even_when_a_later_hit_lasts_longer() {
    let mut state = DebuffState::default();
    for (at, value, expiry) in [(0.0, 8.0, 6.0), (1.0, 2.0, 3.0), (2.0, 4.0, 8.0)] {
        state.apply_heat(at, value, expiry, Some(4),
            HeatOrigin { source: None, proc_base: value * 2.0, bracket: 1.0, depth: 0, unit: 0.0 });
    }
    for (at, expected, count) in [(3.0, 14.0, 3), (3.1, 12.0, 2), (6.1, 4.0, 1)] {
        state.prune(at, 1.0);
        let heat = state.heat.as_ref().unwrap();
        assert_eq!((heat.value, heat.proc_base, heat.stacks), (expected, expected * 2.0, count));
    }
    state.prune(8.1, 1.0);
    assert!(state.heat.is_none());
}

/// GAS IS THE ONLY DoT FAMILY WITH A STACK CAP, and the other three say so
/// in as many words — see `dot_family_cap` for all four wiki sentences.
///
/// The engine had it wrong in BOTH directions at once until 2026-08-21: the
/// area path capped every family at ten, the direct path capped none, and a
/// Torid carried 34 live Gas instances where the game allows 10.
#[test]
fn only_gas_has_a_dot_stack_cap() {
    assert_eq!(dot_family_cap(DamageType::Gas), Some(TEN_STACK_CAP));
    for open in [DamageType::Slash, DamageType::Toxin, DamageType::Electricity] {
        assert_eq!(dot_family_cap(open), None, "{open:?} is uncapped on its own page");
    }
    // …and the ROSTER agrees, because the chart's stated cap is what a
    // reader compares a pile against: a row that says /10 and routinely
    // reaches 22 pins at the top and misinforms.
    let row = |id: &str| DEBUFF_ROSTER.iter().find(|(k, _)| *k == id).expect(id).1;
    assert_eq!(row("gas"), Some(TEN_STACK_CAP as u32));
    for open in ["bleed", "poison", "tesla", "ignite"] {
        assert_eq!(row(open), None, "{open} is drawn as uncapped");
    }
}

/// A BURN REPORTS HOW MANY PROCS ARE IN IT.
///
/// Heat is the one status DoT that CONSOLIDATES — every proc folds into a
/// single entity whose tick grows linearly — so there is no list to count
/// and the debuff row read `heat.is_some()`, which is 0 or 1. A player
/// watching a twenty-stack burn was told it was one stack, and the ramp is
/// most of what Heat does (a player report).
#[test]
fn a_heat_pile_reports_its_depth_and_not_just_that_it_is_burning() {
    let ignite = DEBUFF_ROSTER.iter().position(|(k, _)| *k == "ignite").expect("ignite");
    let mut d = DebuffState::default();
    for _ in 0..7 {
        d.apply_heat(0.0, 3.0, 6.0, None, HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 0, unit: 0.0 });
    }
    assert_eq!(d.sample(1.0)[ignite].0, 7, "seven procs, seven stacks");
    // The DAMAGE was always right — this is the number that was thrown away.
    assert!((d.heat.as_ref().expect("burning").value - 21.0).abs() < 1e-9);
    // UNDER A CAP it holds at the cap, because the oldest contribution is
    // dropped as the new one lands.
    let mut c = DebuffState::default();
    for _ in 0..7 {
        c.apply_heat(0.0, 3.0, 6.0, Some(3), HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 0, unit: 0.0 });
    }
    assert_eq!(c.sample(1.0)[ignite].0, 3);
    // …and an expired burn is no stacks at all rather than a stale count.
    c.prune(99.0, 1.0);
    assert_eq!(c.sample(99.0)[ignite].0, 0);
}

#[test]
fn independent_dots_cap_per_type_fifo() {
    let dot = |v: f64, ty| Dot {
        vip_slot: 0, expiry: f64::INFINITY, proc_base: 0.0, native_part: None,
        native_group: None,
        owner: Seat::WIELDER,
        cause: u32::MAX,
        next_tick: 0.0,
        ticks_left: 6,
        retained: crate::model::StoredStatusSeed::supplied(v),
        landing: ProcLanding::default(),
        bracket: 1.0,
        depth: 0,

        unit: 0.0,
        dtype: ty,
        ignores_armor: false,
        seed: u32::MAX,
    };
    let mut d = DebuffState::default();
    // Cap 2 per type: four Toxin procs keep only the two newest (3,4).
    for v in [1.0, 2.0, 3.0, 4.0] {
        d.push_dot_capped(dot(v, DamageType::Toxin), Some(2));
    }
    // A different DoT type is capped independently.
    d.push_dot_capped(dot(9.0, DamageType::Slash), Some(2));
    let tox: Vec<f64> = d
        .dots
        .iter()
        .filter(|x| x.dtype == DamageType::Toxin)
        .map(|x| x.snapshot_damage())
        .collect();
    let sla: Vec<f64> = d
        .dots
        .iter()
        .filter(|x| x.dtype == DamageType::Slash)
        .map(|x| x.snapshot_damage())
        .collect();
    assert_eq!(tox, vec![3.0, 4.0]);
    assert_eq!(sla, vec![9.0]);
}

fn tagged_dot(tag: u32, dtype: DamageType) -> Dot {
    Dot {
        vip_slot: 0, expiry: f64::INFINITY, proc_base: 0.0, native_part: None,
        native_group: None,
        owner: Seat::WIELDER, cause: tag, next_tick: 0.0, ticks_left: 6,
        retained: crate::model::StoredStatusSeed::supplied(f64::from(tag)), landing: ProcLanding::default(), bracket: 1.0,
        depth: 0, unit: 0.0, dtype, ignores_armor: false, seed: tag,
    }
}

#[test]
fn shared_dot_clock_requires_identical_live_family_and_clock() {
    use DamageType::{Electricity, Gas};
    use crate::rules::status::radial::GroupKey;
    let dot = tagged_dot(1, Electricity);
    let custom = GroupKey { refCellAt28: 1, refCellAt30: 0, byteAt18: 0, opaqueIdentityAt38: 0 };
    let custom_id = DebuffState::default().intern_group(custom);
    for second in [
        Dot { dtype: Gas, ..dot },
        Dot { next_tick: 5e-10, ..dot },
        Dot { next_tick: -0.0, ..dot },
        Dot { next_tick: f64::INFINITY, ..dot },
        Dot { ticks_left: 0, ..dot },
        Dot { proc_base: 0.0, native_group: custom_id, ..dot },
    ] {
        let mut state = DebuffState::default();
        state.push_dot(dot);
        assert!(state.dots_share_clock);
        state.push_dot(second);
        assert!(!state.dots_share_clock);
        state.retain_dots(|_| false);
        assert!(!state.dots_share_clock);
        state.push_dot(dot);
        assert!(state.dots_share_clock);
    }
}

#[test]
fn shared_dot_clock_keeps_the_first_live_slot_and_counts_one_type() {
    let dot = tagged_dot(1, DamageType::Electricity);
    let mut state = DebuffState::default();
    state.push_dot(dot);
    state.push_dot(Dot { cause: 2, ..dot });
    state.dots[0].ticks_left = 0;
    state.dots[0].next_tick += 1.0;
    state.blast.push(BlastStack {
        form: crate::model::FormKind::Base,
        owner: Seat::WIELDER, proc_base: 1.0 / BLAST_COEFFICIENT,
        charges_gauge: false, fuse: dot.next_tick, value: 1.0, xh_bracket: 1.0, seed: u32::MAX,
    });
    let keys = |state: &DebuffState| {
        let mut q = std::collections::BinaryHeap::new();
        state.refill_tick_queue(&mut q, 0.5);
        q
    };
    assert!(state.dots_share_clock);
    assert_eq!(state.distinct_statuses(), 2);
    let mut fast = keys(&state);
    let dot_key = fast.pop().unwrap().0;
    assert_eq!((dot_key.class, dot_key.index), (0, 1));
    assert_eq!(state.scan_next(0.5), Some(dot_key));
    let blast_key = fast.pop().unwrap().0;
    assert_eq!(blast_key.class, 2);
    assert!(fast.is_empty());
    state.push_dot(Dot { cause: 3, ..dot });
    assert!(!state.dots_share_clock);
    assert_eq!(state.distinct_statuses(), 2);
    let mut reference = keys(&state);
    assert_eq!(reference.pop().unwrap().0, dot_key);
    assert_eq!(reference.pop().unwrap().0, blast_key);
    assert!(reference.is_empty());
    for cause in [4, 5] {
        state.push_dot_capped(Dot { cause, ..dot }, Some(1));
        assert!(state.dots_share_clock);
        assert_eq!(state.dots.len(), 1);
        assert_eq!(state.dots[0].cause, cause);
    }
}

#[test]
fn a_future_radial_stack_cannot_hide_the_next_tick() {
    let dot = Dot { next_tick: 43.0, ..tagged_dot(1, DamageType::Electricity) };
    let mut state = DebuffState::default();
    state.push_dot(Dot { next_tick: dot.next_tick.next_up(), ..dot });
    state.push_dot(Dot { cause: 2, ..dot });
    assert!(!state.dots_share_clock);
    let mut q = std::collections::BinaryHeap::new();
    let until = dot.next_tick.next_up();
    state.refill_tick_queue(&mut q, until);
    let scanned = state.scan_next(until).unwrap();
    assert_eq!(scanned.index, 1);
    assert_eq!(q.pop().map(|k| k.0), Some(scanned));
    state.invalidate_dot_types();
    state.refill_tick_queue(&mut q, until);
    assert_eq!(q.pop().map(|k| k.0), Some(scanned));
}

#[test]
fn death_clears_shared_clock_even_when_gas_survives() {
    let mut state = DebuffState::default();
    state.push_dot(tagged_dot(1, DamageType::Gas));
    state.push_dot(tagged_dot(2, DamageType::Gas));
    assert!(state.dots_share_clock);
    let foe = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    state.on_death(0.0, Seat::WIELDER, None, &foe);
    assert!(!state.dots_share_clock);
    assert!(state.dots.is_empty());
    assert_eq!(state.distinct_statuses(), 0);
    assert_eq!(state.corpse_clouds.len(), 1);
}

#[test]
fn capped_dot_eviction_preserves_interleaved_order_and_the_original_clock() {
    use DamageType::{Electricity, Gas, Toxin};
    let mut d = DebuffState::default();
    for (i, dtype) in [Toxin, Gas, Electricity, Gas, Toxin, Gas, Electricity, Gas, Gas].into_iter().enumerate() {
        d.push_dot(tagged_dot(i as u32 + 1, dtype));
    }
    d.dots[1].ticks_left = 0;
    d.dots[1].next_tick = 99.0;
    d.dots[3].next_tick = 7.25;
    let mut next = tagged_dot(10, Gas);
    next.next_tick = 3.5;
    next.landing = ProcLanding { factor: 1.8, head: true, weak_point: true };
    d.push_dot_capped(next, Some(2));
    assert_eq!(d.active_dots().map(|dot| dot.cause).collect::<Vec<_>>(), [1, 3, 5, 7, 9, 10]);
    let last = d.active_dots().last().unwrap();
    assert_eq!(last.next_tick, 7.25, "the first live clock is read before eviction");
    assert_eq!(last.ticks_left, 6, "alignment preserves the application's lifetime");
    assert_eq!(d.proc_landing(last), next.landing);
    assert_eq!(d.active_dots().nth(4).unwrap().landing, ProcLanding::default(), "existing hit seeds keep their landing");
}

#[test]
fn a_zero_dot_cap_replaces_only_its_own_type() {
    let mut d = DebuffState::default();
    for (tag, dtype) in [(1, DamageType::Gas), (2, DamageType::Electricity), (3, DamageType::Gas)] {
        d.push_dot(tagged_dot(tag, dtype));
    }
    for tag in [4, 5] {
        d.push_dot_capped(tagged_dot(tag, DamageType::Gas), Some(0));
        assert_eq!(d.active_dots().map(|dot| dot.cause).collect::<Vec<_>>(), [2, tag]);
    }
}

#[test]
fn dead_dot_replacement_drops_the_last_counted_type() {
    use DamageType::{Gas, Slash};
    let mut state = DebuffState::default();
    state.push_dot(tagged_dot(1, Slash));
    state.push_dot(tagged_dot(2, Gas));
    state.push_dot_capped(Dot { ticks_left: 0, ..tagged_dot(3, Gas) }, Some(1));
    assert_eq!(state.distinct_statuses(), 1);
    state.retain_dots(|_| true);
    assert_eq!(state.distinct_statuses(), 1);
    state.push_dot(tagged_dot(4, Gas));
    assert_eq!(state.distinct_statuses(), 2);
}

#[test]
fn expiry_callbacks_count_live_types_before_compaction() {
    use DamageType::{Electricity, Gas, Slash};
    let mut state = DebuffState::default();
    state.push_dot(tagged_dot(1, Gas));
    state.push_dot(tagged_dot(2, Slash));
    assert_eq!(state.distinct_statuses(), 2);

    state.invalidate_dot_types();
    state.dots[0].ticks_left = 0;
    assert_eq!(state.distinct_statuses(), 1);
    state.push_dot(tagged_dot(3, Electricity));
    assert_eq!(state.distinct_statuses(), 2);
    state.dots[1].ticks_left = 0;
    assert_eq!(state.distinct_statuses(), 1);
    state.retain_dots(|dot| dot.ticks_left > 0);
    assert_eq!(state.distinct_statuses(), 1);
    assert_eq!(state.dots[0].dtype, Electricity);
}

#[test]
fn pruned_expiry_piles_match_lazy_fifo_at_repeated_and_later_times() {
    let mut state = DebuffState::default();
    let mut reference = Vec::new();
    for (now, expiry, cap) in [(0., 2., 4), (0., 4., 4), (0., 1., 4),
        (1., 1., 3), (1., 6., 3), (1., 8., 1), (1., f64::NAN, 2), (1., 3., 2),
        (6., 9., 0), (8., 12., 4)] {
        state.prune(now, 1.0);
        reference.retain(|&e| e > now);
        if expiry > now || expiry.is_nan() {
            if reference.len() >= cap { reference.remove(0); }
            reference.push(expiry);
        }
        state.push_proc_stack(crate::fight::debuffs::ProcStackKind::Stagger, expiry, cap, now);
        assert!(state.stagger.iter().map(|e| e.to_bits()).eq(reference.iter().map(|e| e.to_bits())));
    }
}

#[test]
fn expiry_bound_tracks_shorter_stacks_nonfinite_entries_and_thaw() {
    use crate::fight::debuffs::ProcStackKind::{Stagger, Tau};

    let mut state = DebuffState::default();
    state.prune(0.0, 1.0);
    state.push_proc_stack(Stagger, 6.0, 5, 0.0);
    state.push_proc_stack(Stagger, 2.0, 5, 0.5);
    state.push_proc_stack(Tau, 8.0, 10, 0.5);
    state.push_proc_stack(Tau, f64::NAN, 10, 0.5);
    assert_eq!(state.received_proc_chance(1.0, 0.5), 1.1_f32 as f64);
    state.prune(1.0, 1.0);
    assert_eq!(state.tau, [8.0]);
    assert_eq!(state.proc_piles_due, Some(2.0));
    state.prune(2.0, 1.0);
    assert_eq!(state.stagger, [6.0]);

    for _ in 0..TEN_STACK_CAP {
        assert!(state.apply_cold_proc(2.0, 1.0, false, None, false));
    }
    state.prune(5.0, 1.0);
    assert_eq!(state.freeze, [11.0; FROZEN_RESET_STACKS]);
    state.prune(8.0, 1.0);
    assert_eq!(state.proc_piles_due, Some(11.0));
    assert_eq!(state.received_proc_chance(1.0, 8.0), 1.0);
    state.prune(11.0, 1.0);
    assert!(state.freeze.is_empty());
}

#[test]
fn inactive_tick_pass_preserves_strict_cutoff_and_inclusive_heat_expiry() {
    let mut state = DebuffState::default();
    assert!(!state.tick_pass_needed(2.0));
    state.push_dot(Dot { next_tick: 3.0, ..tagged_dot(1, DamageType::Slash) });
    state.apply_heat(1.0, 3.0, 2.0, None, HeatOrigin { source: None, proc_base: 0.0, bracket: 1.0, depth: 2, unit: 0.5 });
    state.blast.push(BlastStack {
        form: crate::model::FormKind::Base,
        owner: Seat::WIELDER, proc_base: 7.0 / BLAST_COEFFICIENT,
        charges_gauge: false, fuse: 2.5, value: 7.0, xh_bracket: 1.0, seed: u32::MAX,
    });
    assert!(!state.tick_pass_needed(2.0));
    assert!(state.tick_pass_needed(2.125));
    assert_eq!(state.scan_next(2.125).map(|k| k.class), Some(1));
    state.heat.as_mut().unwrap().next_tick += 1.0;
    assert!(!state.tick_pass_needed(2.5));
    assert!(state.tick_pass_needed(2.625));
    assert_eq!(state.scan_next(2.625).map(|k| k.class), Some(2));
    state.blast.clear();
    assert!(!state.tick_pass_needed(3.0));
    assert!(state.tick_pass_needed(3.125));
    assert_eq!(state.scan_next(3.125).map(|k| k.class), Some(0));
}

#[test]
fn capped_family_search_matches_a_full_scan_across_compaction() {
    use DamageType::{Electricity, Gas, Slash, Toxin};
    let mut state = DebuffState::default();
    let mut reference: Vec<Dot> = Vec::new();
    let mut random = 73u32;
    for tag in 1..=4096 {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let dtype = [Electricity, Gas, Slash, Toxin][(random >> 30) as usize];
        if tag % 31 == 0 {
            let keep = |d: &Dot| d.cause % 3 != tag % 3;
            state.retain_dots(keep);
            reference.retain(keep);
        }
        let mut dot = tagged_dot(tag, dtype);
        dot.next_tick = f64::from((random >> 12) % 17) * 0.125;
        dot.ticks_left = (random >> 22) % 7;
        let cap = [None, Some(10), Some(1), Some(0), Some(4)][((random >> 16) % 5) as usize];
        state.push_dot_capped(dot, cap);
        if matches!(dtype, Electricity | Gas) {
            if let Some(first) = reference.iter().find(|d| d.dtype == dtype && d.ticks_left > 0) {
                dot.next_tick = dot.next_tick.max(first.next_tick);
            }
        }
        if let Some(cap) = cap {
            while reference.iter().filter(|d| d.dtype == dtype).count() >= cap.max(1) {
                let oldest = reference.iter().position(|d| d.dtype == dtype).unwrap();
                reference.remove(oldest);
            }
        }
        reference.push(dot);
        let identity = |d: &Dot| (d.cause, d.next_tick.to_bits(), d.ticks_left);
        assert!(state.active_dots().map(identity).eq(reference.iter().map(identity)), "step {tag}");
        let types = reference.iter().filter(|d| d.ticks_left > 0)
            .fold(0u32, |mask, dot| mask | (1 << dot.dtype as u32));
        assert_eq!(state.distinct_statuses(), types.count_ones() as usize, "step {tag}");
        for family in [Electricity, Gas, Slash, Toxin] {
            let want_live = reference.iter().filter(|d| d.dtype == family && d.ticks_left > 0).count();
            assert_eq!(state.live_dot_count(family), want_live, "step {tag} {family:?}");
        }
    }
    let identity = |d: &Dot| (d.cause, d.next_tick.to_bits(), d.ticks_left);
    state.retain_dots(|_| true);
    assert!(state.dots.iter().map(identity).eq(reference.iter().map(identity)));
}

#[test]
fn corrosion_strips_armor_multiplicatively() {
    // Capped armor (90% DR): forced Corrosive procs stack 20%+6%/stack
    // strip, so later shots take less DR than the first. Exact: shot k
    // has n = k−1 stacks; strip(0)=0, strip(n)=0.20+0.06n.
    let p = FightParams {
        foe: frail_target(TargetMode::InfiniteHealth, 2700.0, 0.0),
        ..bare(DamageType::Corrosive)
    };
    let s = monte_carlo(&p, 20, 5);
    // Stack counts before each shot (8 s expiry, 1 shot/s):
    // 0,1,2,...,7 then a steady 7.
    let expected: f64 = [0, 1, 2, 3, 4, 5, 6, 7, 7, 7]
        .iter()
        .map(|&n| {
            let strip = if n == 0 { 0.0 } else { 0.20 + 0.06 * n as f64 };
            let dr = 0.9 * ((2700.0 * (1.0 - strip)) / 2700.0_f64).sqrt();
            pool_loss(75.0 * (1.0 - dr))
        })
        .sum();
    assert!(
        (s.mean_effective_damage - expected).abs() < 1e-9,
        "eff {} vs {expected}",
        s.mean_effective_damage
    );
}

#[test]
fn enervate_raises_crit_rate_above_base() {
    // Base crit is 5%, but Enervate stacks flat crit as the fight goes on, so
    // the observed crit rate should exceed 5%.
    let s = monte_carlo(&FightParams::default(), 2000, 3);
    assert!(
        s.mean_crit_rate > 0.05,
        "crit rate was {}",
        s.mean_crit_rate
    );
}

/// A magazine reloads when the NEXT SHOT cannot be paid for, and the test
/// is `cost <= ceil(current)` — not `current > 0`.
///
/// Both cases are the owner's, and the rule hid for as long
/// as it did because it only bites above 1: for any cost <= 1 the two
/// tests agree on every positive magazine, since `ceil(x) >= 1` there.
/// Ammo efficiency put costs in the 0.x range and exposed nothing. The
/// Larkspur Prime's alt-fire costs TEN, and there they part company.
#[test]
fn a_reload_is_decided_by_what_the_next_shot_costs() {
    // 7 left, the shot costs 10: it does NOT fire. Under `current > 0` it
    // did, and landed on −3 — a debt one whole-round draw cannot clear.
    assert!(!can_fire(7.0, 10.0), "7 cannot pay for 10");
    assert!(can_fire(10.0, 10.0), "10 pays for 10 exactly");
    // 0.2 left, the shot costs 1: it DOES fire, because ceil(0.2) is 1.
    assert!(can_fire(0.2, 1.0), "the ceiling is what lets this through");
    assert!(!can_fire(0.0, 1.0), "empty is empty");
    // A beam tick at 0.5 clears the same ceiling with room to spare.
    assert!(can_fire(0.2, 0.5), "0.5 <= ceil(0.2)");
    // A FREE shot is not a special case, it is `cost == 0`: the ceiling
    // lets it through on an empty magazine, so no `free_shot` flag is
    // needed.
    assert!(can_fire(0.0, 0.0), "0 <= ceil(0)");
    assert!(can_fire(-0.8, 0.0), "and on an overdrawn one");

    // The overdraw the second case creates is bounded to (−1, 0], which is
    // what keeps `reload_draw`'s whole-round rule (M14) correct: a
    // magazine sitting at −0.8 comes back at capacity − 0.8, not capacity.
    let after = -0.8 + reload_draw(100.0, -0.8);
    assert!((after - 99.2).abs() < 1e-9, "capacity - 0.8: {after}");
}

/// The DEFAULT is what this is about. `finite_reserve_stops_the_gun`
/// already proves a finite pool ends the run; what matters for the data
/// path is that switching it on is the ONLY thing that does, and that the
/// size of the pool is then worth modding for.
///
/// Ammo PICKUPS are not modelled, so a weapon that can be resupplied
/// mid-fight must keep the infinite default or it would run dry for a
/// reason the game does not have. A ground Arch-Gun is the case that
/// cannot: "Archguns only have a limited amount of ammo", and when it is
/// gone the weapon is removed for a five-minute cooldown (wiki Arch-Gun).
#[test]
fn only_a_finite_reserve_ends_a_run_early_and_its_size_then_matters() {
    let params = |finite: bool, reserve: f64| FightParams {
        magazine_size: 10.0,
        fire_rate: 20.0,
        reload_seconds: 0.1,
        duration_seconds: 30.0,
        infinite_reserve: !finite,
        reserve_ammo: reserve,
        arcane: crate::data::arcanes::ArcaneFx::none(),
        ..Default::default()
    };
    let shots = |p: &FightParams| monte_carlo(p, 1, 5).mean_shots;

    // The same weapon, the same reserve, one flag apart: 600 rounds of
    // clock against 35 rounds of ammunition.
    let finite = shots(&params(true, 25.0));
    let infinite = shots(&params(false, 25.0));
    assert!(finite < 40.0 && infinite > 300.0, "{finite} vs {infinite}");

    // A bigger pool lasts longer, which is what makes Ammo Chain and a
    // riven's Ammo Maximum worth a slot on such a weapon at all.
    assert!(shots(&params(true, 90.0)) > finite);

    // And the reserve is not the magazine: with none, the magazine is all
    // there is.
    let one = shots(&params(true, 0.0));
    assert!((one - 10.0).abs() < 1e-9, "just the magazine: {one}");
}

/// A STATUS DAMAGE NAMED FOR ONE ELEMENT PAYS THAT ELEMENT'S TICKS AND NO
/// OTHER: Emerald's *"Toxin Status Effects deal +30% (+45%) more damage"*,
/// *"additive with other sources of Status Damage such as Rifle
/// Elementalist"* (W`Archon_Shard`).
#[test]
fn a_toxin_status_damage_pays_toxin_ticks_and_nothing_else() {
    let dot = |t: DamageType, extra: Vec<(DamageType, f64)>, sdm: f64| {
        let p = FightParams { status_damage_of_type: extra, status_damage_multiplier: sdm, ..bare(t) };
        monte_carlo(&p, 4, 1).mean_dot_damage
    };
    let tox = dot(DamageType::Toxin, vec![], 1.0);
    assert!(tox > 0.0);
    let with = dot(DamageType::Toxin, vec![(DamageType::Toxin, 0.3)], 1.0);
    assert!((with / tox - 49. / 38.).abs() < 1e-9, "x{}", with / tox);
    // ADDITIVE with the global bucket: 1 + 0.6 + 0.3, not 1.6 x 1.3.
    let both = dot(DamageType::Toxin, vec![(DamageType::Toxin, 0.3)], 1.6);
    assert!((both / tox - 72. / 38.).abs() < 1e-9, "x{}", both / tox);
    let heat = dot(DamageType::Heat, vec![], 1.0);
    assert_eq!(dot(DamageType::Heat, vec![(DamageType::Toxin, 0.3)], 1.0), heat);
}

#[test]
fn capped_family_ring_and_fast_schedule_match_reference_across_compaction() {
    use DamageType::{Electricity, Gas, Slash, Toxin};
    let push_ref = |list: &mut Vec<Dot>, mut dot: Dot, cap: Option<usize>| {
        if matches!(dot.dtype, Electricity | Gas) {
            if let Some(shared) = list.iter().find(|d| d.dtype == dot.dtype && d.ticks_left > 0).map(|d| d.next_tick) {
                if shared > dot.next_tick {
                    dot.next_tick = shared;
                }
            }
        }
        if let Some(c) = cap {
            let keep = c.saturating_sub(1);
            let mut drop_n = list.iter().filter(|d| d.dtype == dot.dtype).count().saturating_sub(keep);
            list.retain(|d| {
                if d.dtype == dot.dtype && drop_n > 0 {
                    drop_n -= 1;
                    false
                } else {
                    true
                }
            });
        }
        list.push(dot);
    };

    for aligned in [true, false] {
        let mut fast = DebuffState::default();
        let mut reference: Vec<Dot> = Vec::new();
        for step in 0..320u32 {
            let tick_at = if aligned {
                1.25 - f64::from(step) * 0.002
            } else {
                0.25 + f64::from(step) * 0.002
            };
            let (dtype, cap, next_tick) = match step % 8 {
                0..=3 => (Gas, Some(10), tick_at),
                4..=5 => (Electricity, None, tick_at + 0.15),
                6 => (Slash, Some(12), 1.0 + f64::from(step % 5) * 0.1),
                _ => (Toxin, Some(12), 1.1 + f64::from(step % 7) * 0.1),
            };
            let mut d = tagged_dot(step + 1, dtype);
            d.next_tick = next_tick;
            fast.push_dot_capped(d, cap);
            push_ref(&mut reference, d, cap);

            assert_eq!(
                fast.active_dots().map(|x| (x.cause, x.dtype, x.next_tick.to_bits())).collect::<Vec<_>>(),
                reference.iter().map(|x| (x.cause, x.dtype, x.next_tick.to_bits())).collect::<Vec<_>>(),
                "aligned={aligned} step={step}",
            );
            for fam in [Slash, Electricity, Toxin, Gas] {
                assert_eq!(
                    fast.live_dot_count(fam),
                    reference.iter().filter(|x| x.dtype == fam && x.ticks_left > 0).count(),
                    "count {fam:?} aligned={aligned} step={step}",
                );
            }
            if aligned {
                assert!(fast.has_fast_dot_schedule(), "fast schedule holds at {step}");
                let ref_due = reference.iter().filter(|x| x.ticks_left > 0).map(|x| x.next_tick).fold(f64::INFINITY, f64::min);
                assert_eq!(fast.fast_dots_due().to_bits(), ref_due.to_bits());
            }
            let until = if aligned { 1.30 } else { 0.85 };
            let mut q = std::collections::BinaryHeap::new();
            fast.refill_tick_queue(&mut q, until);
            let mut popped = Vec::new();
            while let Some(std::cmp::Reverse(k)) = q.pop() {
                popped.push((k.t.to_bits(), fast.dots[k.index as usize].cause));
            }
            let expected_first = reference.iter()
                .filter(|x| x.ticks_left > 0 && x.next_tick < until)
                .min_by(|a, b| a.next_tick.total_cmp(&b.next_tick))
                .map(|x| (x.next_tick.to_bits(), x.cause));
            assert_eq!(fast.scan_next(until).map(|k| (k.t.to_bits(), fast.dots[k.index as usize].cause)), expected_first);
            assert_eq!(popped.first().copied(), expected_first);
        }
    }
}

#[test]
fn hit_procs_spills_past_inline_capacity_without_reordering() {
    let mut procs = crate::rules::status::HitProcs::default();
    let seq: Vec<DamageType> = (0..25).map(|i| DamageType::ALL[i % DamageType::ALL.len()]).collect();
    for &ty in &seq {
        procs.push(ty);
    }
    assert_eq!(&*procs, seq.as_slice());
    assert_eq!(procs.into_iter().collect::<Vec<_>>(), seq);
}

#[test]
fn the_earliest_radial_tick_wins_even_with_eight_future_groups() {
    use DamageType::{Electricity, Gas};
    let mut state = DebuffState::default();
    for k in 0..8u32 {
        let mut future = tagged_dot(k + 1, Electricity);
        future.next_tick = 10.0 + f64::from(k);
        state.push_dot(future);
    }
    let mut gas_late = tagged_dot(100, Gas);
    gas_late.next_tick = 1.0 + 5e-10;
    state.push_dot(gas_late);
    let mut elec_mid = tagged_dot(101, Electricity);
    elec_mid.next_tick = 1.0 + 2e-10;
    state.push_dot(elec_mid);
    let mut gas_early = tagged_dot(102, Gas);
    gas_early.next_tick = 1.0;
    state.push_dot(gas_early);

    let mut q = std::collections::BinaryHeap::new();
    state.refill_tick_queue(&mut q, 1.0 + 1e-9);
    let first = q.pop().unwrap().0;
    assert_eq!(state.dots[first.index as usize].cause, 102);
}

#[test]
fn zero_or_negative_status_duration_boosts_same_batch_pellets_only_with_zero_dot_ticks() {
    for sd in [0.0, -0.2] {
        for dtype in [
            DamageType::Heat,
            DamageType::Slash,
            DamageType::Toxin,
            DamageType::Electricity,
            DamageType::Gas,
            DamageType::Viral,
        ] {
            let mut foe = Foe::training_dummy();
            foe.status_immunities.clear();
            let p = FightParams {
                foe,
                arcane: ArcaneFx::none(),
                body_parts: mono_body(1.0),
                damage: DamageVector::new().with(dtype, 20.0),
                co_per_type: 1.2,
                co_behavior: crate::model::CoBehavior::AdditiveWithBaseDamage,
                multishot: 2.0,
                base_multishot: 1.0,
                continuous: false,
                status_chance: 1.0,
                base_crit_chance: 0.0,
                status_duration_multiplier: sd,
                fire_rate: 10.0,
                magazine_size: 10.0,
                duration_seconds: 0.15,
                ..FightParams::default()
            };
            let mut rec = crate::record::Record::window(0.0, 1.0, 100, 0);
            let res = run_once_traced(&p, &mut Rng::new(3), None, &mut rec);
            assert_eq!(res.dot_ticks, 0, "{dtype:?} at sd={sd} must deal 0 DoT ticks");
            let hits: Vec<f64> = rec.events().iter().filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if matches!(d.origin, crate::record::Origin::Own | crate::record::Origin::Multishot) => Some(d.raw),
                _ => None,
            }).collect();
            assert_eq!(hits.len(), 4, "{dtype:?} at sd={sd}: 2 shots x 2 pellets");
            assert!((hits[0] - 20.0).abs() < 1e-6, "{dtype:?} shot 1 pellet 1 unboosted: {}", hits[0]);
            assert!((hits[1] - 44.0).abs() < 1e-6, "{dtype:?} shot 1 pellet 2 boosted (+120% CO): {}", hits[1]);
            assert!((hits[2] - 20.0).abs() < 1e-6, "{dtype:?} shot 2 pellet 1 expired/unboosted: {}", hits[2]);
            assert!((hits[3] - 44.0).abs() < 1e-6, "{dtype:?} shot 2 pellet 2 boosted: {}", hits[3]);
        }

        // Continuous beam merges multishot into 1 packet per tick, so solo beam ticks stay unboosted.
        let beam = FightParams {
            foe: Foe::training_dummy(),
            arcane: ArcaneFx::none(),
            body_parts: mono_body(1.0),
            damage: DamageVector::new().with(DamageType::Heat, 100.0),
            co_per_type: 1.2,
            co_behavior: crate::model::CoBehavior::AdditiveWithBaseDamage,
            multishot: 2.0,
            base_multishot: 1.0,
            continuous: true,
            beam_ramp_floor: 1.0,
            status_chance: 1.0,
            base_crit_chance: 0.0,
            status_duration_multiplier: sd,
            fire_rate: 12.0,
            magazine_size: 10.0,
            duration_seconds: 0.2,
            ..FightParams::default()
        };
        let mut beam_rec = crate::record::Record::window(0.0, 1.0, 100, 0);
        let beam_res = run_once_traced(&beam, &mut Rng::new(3), None, &mut beam_rec);
        assert_eq!(beam_res.dot_ticks, 0);
        for e in beam_rec.events() {
            if let crate::record::Kind::Damage(d) = &e.kind {
                assert!((d.raw - 200.0).abs() < 1e-6, "merged beam tick stays unboosted at sd={sd}: {}", d.raw);
            }
        }
    }
}

#[test]
fn fixed_controller_pool_routing_matches_a5_and_a8() {
    let unit = crate::data::enemies::all().into_iter().find(|u| u.id == "misery").unwrap();
    let profile = unit.target_params(100, false, false, TargetMode::InstantRespawn).unwrap().attenuation;
    let foe = Foe { base_health: 10000., base_shield: 1500., level: 100, base_level: 100,
        attenuation: profile, ..frail_target(TargetMode::InstantRespawn, 0., 0.) };
    let pos = crate::rules::space::Vec2::new(0., 0.);
    let mit = DebuffState::default().mitigation(0., 1., 0., 1.);
    for (ty, rate, raw, shield, expected_health, kill) in [
        (DamageType::Impact, 2., 20000., 1500., 12786., true),
        (DamageType::Toxin, 2., 20000., 1500., 14286., true),
        (DamageType::Cinematic, 2., 20000., 1500., 14286., true),
        (DamageType::Impact, 8., 39900., 0., 9518., false),
        (DamageType::Impact, 8., 50000., 0., 10000., true),
        (DamageType::Impact, 10., 10000000., 0., 9990., false),
    ] {
        let mut state = TargetState::spawn(&foe, pos);
        state.shield = shield;
        let rules = WeaponDamageRules { rate, ..1.0.into() };
        let hit = state.apply(raw, TypeShares::single(ty), false, 0., &foe, false, &mit, rules, None);
        assert_eq!((hit.health, hit.killed), (expected_health, kill), "{ty:?} at {rate}");
    }
}

#[test]
fn vip_heat_issues_separate_packets_and_a_short_hit_evicts_the_oldest_source() {
    let p = bare(DamageType::Heat);
    let mut a = DebuffState::default();
    let delay = super::super::procs::vip_dot_delay(&p);
    let add = |db: &mut DebuffState, seat: Seat, at: f64, expiry: f64, value: f64, bracket: f64| {
        db.apply_heat(at, value, expiry, Some(4), HeatOrigin {
            proc_base: value, bracket, depth: 0, unit: 0.5,
            source: Some(super::super::dot::HeatSource {
                group: radial_group_key(seat, &p), owner: seat, panel: &p as *const FightParams as usize,
                faction: 1., first_delay: delay,
            }),
        });
    };
    add(&mut a, Seat(0), 0., 6., 100., 2.5);
    for _ in 0..3 { add(&mut a, Seat(1), 0., 6., 10., 1.3); }
    let mut body = Body { state: TargetState::spawn(&p.foe, p.target_at), debuffs: a, fallen: false, irradiate: Default::default() };
    let mut record = crate::record::Record::window(0., 8., 1000, 0);
    let mut result = RunResult::default();
    process_ticks(&mut windows_for(&p), &mut body, &mut GalStacks::default(), &mut ArcRuntime::init(&p),
        1.1, &p, &p, &mut result, &mut record, &mut Rng::new(1), &p.foe, 0);
    let hits: Vec<_> = record.events().iter().filter_map(|e| match &e.kind {
        crate::record::Kind::Damage(d) => Some((d.combatant, d.base)), _ => None,
    }).collect();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].0, Seat(0));
    assert_eq!(hits[1].0, Seat(1));
    assert!((hits[0].1 - 251.25).abs() < 1e-6);
    assert!((hits[1].1 - f64::from(39.65_f32)).abs() < 1e-6);
    add(&mut body.debuffs, Seat(1), 1.1, 1.5, 1., 1.3);
    body.debuffs.prune(1.51, 1.);
    let h = body.debuffs.heat.as_ref().unwrap();
    assert_eq!((h.stacks, h.value), (3, 30.));
}

#[test]
fn detached_gas_retains_mean_lifetime_and_phase() {
    let mut db = DebuffState::default();
    for (seed, expiry) in [(100, 6.), (150, 4.)] {
        db.push_dot(Dot { next_tick: 2., expiry, unit: 0.5, ..tagged_dot(seed, DamageType::Gas) });
    }
    db.on_death(1.25, Seat::WIELDER, None, &Foe::training_dummy());
    let (pulse, end) = db.corpse_clouds[0];
    assert_eq!((pulse.at, end - 1.25, pulse.radius_m, pulse.base_damage), (2., 3.75, 3.6, 250.5));
    assert_eq!(db.distinct_statuses(), 0);
}


#[test]
fn vip_frame_clocks_separate_final_damage_from_slot_expiry() {
    let p = FightParams { duration_seconds: 10., ..bare(DamageType::Heat) };
    let mut db = DebuffState::default();
    let delay = super::super::procs::vip_dot_delay(&p);
    assert!((delay - 61. / 60.).abs() < 1e-12);
    for (duration, frames, ticks) in [(6.0, 360, 5), (2.0, 121, 2)] {
        let lifetime = db.vip_lifetime(duration, &p);
        assert_eq!((lifetime * 60.).round() as u32, frames);
        assert_eq!(((lifetime - delay + 1e-12).floor() + 1.) as u32, ticks);
    }
}

#[test]
fn persistent_spawn_scales_stripped_health_damage_before_attenuation() {
    let unit = crate::data::enemies::all().into_iter().find(|u| u.id == "angst").unwrap();
    let foe = unit.target_params(101, true, false, TargetMode::InstantRespawn).unwrap();
    assert_eq!(foe.armor(), 682.);
    let mut state = TargetState::spawn(&foe, crate::rules::space::Vec2::new(0., 0.));
    state.shield = 0.;
    let mut mit = DebuffState::default().mitigation(0., 1., 0., 1.);
    mit.armor_multiplier = 0.;
    let hit = state.apply(400., TypeShares::single(DamageType::Impact), false, 0., &foe, false, &mit, 1., None);
    assert_eq!(hit.health, 100.);
    assert_eq!(state.health, 507705.);
}

#[test]
fn spawned_acolyte_neutral_pool_replays_armor_and_complete_strip() {
    let unit = crate::data::enemies::all().into_iter().find(|u| u.id == "angst").unwrap();
    for (level, armor, input, armored, stripped) in [(101, 682., 400., 55., 100.), (676, 2698., 1000., 25., 250.)] {
        let foe = unit.target_params(level, true, false, TargetMode::InstantRespawn).unwrap();
        assert_eq!(foe.armor(), armor);
        for ty in [DamageType::Impact, DamageType::Heat] {
            for (armor_multiplier, expected) in [(1., armored), (0., stripped)] {
                let mut state = TargetState::spawn(&foe, crate::rules::space::Vec2::new(0., 0.));
                state.shield = 0.;
                let mut mit = DebuffState::default().mitigation(0., 1., 0., 1.);
                mit.armor_multiplier = armor_multiplier;
                let hit = state.apply(input, TypeShares::single(ty), false, 0., &foe, false, &mit, 1., None);
                assert_eq!(hit.health, expected, "level {level}, {ty:?}");
            }
        }
    }
}

/// Native `DamageProc` (`0x140864e3f..0x140864eba`, `0x14131216d..0x1413121c0`):
/// Electricity and Gas reset their 1.0 s radial timer ONLY on an inactive -> active
/// transition. Under rapid fire with sub-second duration (`0.87 s`), the handler
/// remains active across shots and fires strictly once per second instead of once
/// per shot; when shots are spaced wider than the duration (`0.5 s > 0.3 s`), the
/// handler expires between shots and each shot resets the timer cleanly.
#[test]
fn subsecond_electricity_and_gas_keep_one_second_radial_clock_while_active() {
    for dtype in [DamageType::Electricity, DamageType::Gas] {
        // Rapid fire (12 ticks/s = 0.083 s) with duration = 0.87 s (sd = 0.145):
        // handler stays active for the entire 2.5 s window -> strictly 3 pulses (t = 0, 1, 2).
        let rapid = FightParams {
            status_duration_multiplier: 0.145,
            fire_rate: 12.0,
            magazine_size: 100.0,
            duration_seconds: 2.5,
            continuous: true,
            beam_ramp_floor: 1.0,
            ..bare(dtype)
        };
        let mut rec = crate::record::Record::window(0.0, 2.5, 100_000, 0);
        let _ = run_once_traced(&rapid, &mut crate::rules::rng::Rng::new(1), None, &mut rec);
        let pulse_times: Vec<f64> = rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if d.origin == crate::record::Origin::Status && d.dtype == dtype =>
                {
                    Some(e.t)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            pulse_times.len(),
            3,
            "{dtype:?} rapid fire at sd=0.145 must emit 1 pulse/s (t=0,1,2), got {pulse_times:?}"
        );
        for (k, &t) in pulse_times.iter().enumerate() {
            assert!((t - k as f64).abs() < 1e-6, "{dtype:?} pulse {k} at {t}");
        }

        // Slow fire (2 shots/s = 0.5 s gap) with duration = 0.30 s (sd = 0.05):
        // handler expires between every shot (0.30 < 0.50), so each shot gets 1 instant pulse.
        let slow = FightParams {
            status_duration_multiplier: 0.05,
            fire_rate: 2.0,
            magazine_size: 100.0,
            duration_seconds: 1.25,
            ..bare(dtype)
        };
        let mut slow_rec = crate::record::Record::window(0.0, 1.25, 100_000, 0);
        let _ = run_once_traced(&slow, &mut crate::rules::rng::Rng::new(1), None, &mut slow_rec);
        let slow_pulses: Vec<f64> = slow_rec
            .events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if d.origin == crate::record::Origin::Status && d.dtype == dtype =>
                {
                    Some(e.t)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            slow_pulses.len(),
            3,
            "{dtype:?} slow fire (0.5 s > 0.3 s) resets handler each shot: {slow_pulses:?}"
        );

        // Single shot at duration = 1.14 s (sd = 0.19): ticks at t = 0.0 and t = 1.0 (ceil(1.14) = 2).
        let single = FightParams {
            status_duration_multiplier: 0.19,
            fire_rate: 0.2,
            magazine_size: 1.0,
            duration_seconds: 2.5,
            ..bare(dtype)
        };
        let mut single_rec = crate::record::Record::window(0.0, 2.5, 100_000, 0);
        let _ = run_once_traced(&single, &mut crate::rules::rng::Rng::new(1), None, &mut single_rec);
        let single_pulses = single_rec
            .events()
            .iter()
            .filter(|e| matches!(&e.kind, crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Status && d.dtype == dtype))
            .count();
        assert_eq!(single_pulses, 2, "{dtype:?} 1.14 s single proc ticks at t=0 and t=1");
    }
}
