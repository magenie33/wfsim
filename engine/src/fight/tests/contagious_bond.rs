// SPDX-License-Identifier: AGPL-3.0-or-later
//! Companion Contagious Bond status proliferation (`data/companion_mods/contagious_bond.yaml`)
//! and newly added Corrosive dual-stat, weak-point elemental, and Kinbound set mods.

use super::*;
use crate::formation::FoeSpec;
use crate::rules::damage::DamageType::{
    Cold, Corrosive, Electricity, Heat, Toxin,
};
use crate::rules::space::Vec2;

fn cb_at(rank: u32) -> crate::model::ContagiousBond {
    crate::data::companions::companion_mod("contagious_bond")
        .and_then(|m| m.contagious_bond_at(rank))
        .expect("Contagious Bond")
}

#[test]
fn rank_ladder_and_odd_stack_rounding_obey_exact_ratio_and_per_type_cap() {
    let r0 = cb_at(0);
    let r5 = cb_at(5);
    assert!((r0.radius_m - 1.5).abs() < 1e-12);
    assert!((r5.radius_m - 9.0).abs() < 1e-12);
    assert!((r0.spread_ratio - 0.0833).abs() < 1e-6);
    assert!((r5.spread_ratio - r0.spread_ratio * 6.0).abs() < 1e-15);

    // At R5, 0.083300002 * 6 = 0.499800012 < 0.5, so odd counts round down and 100 caps per event.
    let table = [
        (1, 0, 0),
        (2, 0, 1),
        (3, 0, 1),
        (4, 0, 2),
        (5, 0, 2),
        (10, 1, 5),
        (100, 8, 50),
        (200, 17, 100),
        (250, 21, 100),
    ];
    for (src, want_r0, want_r5) in table {
        assert_eq!(r0.transferred(src), want_r0, "R0 src={src}");
        assert_eq!(r5.transferred(src), want_r5, "R5 src={src}");
    }
}

fn dummy_foe(hp: f64) -> Foe {
    let mut f = Foe::training_dummy();
    f.base_health = hp;
    f.base_armor = 0.0;
    f.base_shield = 0.0;
    f.mode = TargetMode::InstantRespawn;
    f
}

fn make_crowd(positions: &[(f64, f64)], hps: &[f64], rank: Option<u32>) -> FightParams {
    let mut p = FightParams {
        damage: DamageVector::new().with(Heat, 32.0),
        dot_modified_base: Some(32.0),
        status_chance: 0.0,
        fire_rate: 1.0,
        multishot: 1.0,
        magazine_size: 100.0,
        no_magazine: true,
        arcane: ArcaneFx::none(),
        foe: dummy_foe(hps[0]),
        target_at: Vec2::new(positions[0].0, positions[0].1),
        player_at: Vec2::new(0.0, -5.0),
        duration_seconds: 10.0,
        ..FightParams::default()
    };
    p.tenno.contagious_bond = rank.map(cb_at);
    for (i, (&(x, y), &hp)) in positions.iter().zip(hps.iter()).enumerate().skip(1) {
        p.others.push(FoeSpec {
            id: format!("foe_{i}"),
            params: dummy_foe(hp),
            body_parts: BodyPart::humanoid(),
            at: Vec2::new(x, y),
        });
    }
    p
}

#[test]
fn heat_spread_skips_weapon_brackets_on_clean_recipient_and_preserves_heat_inherit_when_burning() {
    use crate::fight::dot::HeatOrigin;
    use crate::fight::procs::{drain_area_procs, AreaProcs, DEPTH_PROC};
    use crate::fight::ticks::process_ticks;

    let mut p = make_crowd(&[(0.0, 0.0), (3.0, 0.0), (5.0, 0.0)], &[100.0, 10_000.0, 10_000.0], Some(5));
    // Simulate +90% Heat and +30% Faction on the companion weapon.
    p.elem_dot_bonus = vec![(Heat, 1.90)];
    p.faction_multiplier = 1.30;

    let cb_mask = p.contagious_bond_seat_mask();
    let mut bodies: Vec<Body> = (0..p.body_count())
        .map(|i| {
            let spec = p.body(i).unwrap();
            let mut b = starting_conditions::spawn(spec.params, spec.at);
            b.debuffs.contagious_bond_seats = cb_mask;
            b
        })
        .collect();

    // Seed Enemy A (body 0) with 10 weapon Heat stacks (32.0 base, +90% Heat, +30% Faction -> proc_base 41.6 each).
    bodies[0].debuffs.heat_owner = Some(Seat::WIELDER);
    for _ in 0..10 {
        bodies[0].debuffs.apply_heat(
            0.0,
            16.0,
            6.0,
            None,
            HeatOrigin { source: None, proc_base: 41.6, bracket: 1.90, depth: DEPTH_PROC, unit: 0.5 },
        );
    }

    // Neighbor B1 (body 1) is clean; Neighbor B2 (body 2) already has 1 weapon Heat stack (Heat Inherit).
    bodies[2].debuffs.heat_owner = Some(Seat::WIELDER);
    bodies[2].debuffs.apply_heat(
        0.0,
        16.0,
        6.0,
        None,
        HeatOrigin { source: None, proc_base: 41.6, bracket: 1.90, depth: DEPTH_PROC, unit: 0.5 },
    );

    // Companion kills Enemy A at t = 0.0.
    bodies[0].debuffs.on_death(0.0, Seat::WIELDER, None, &p.foe);
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(&p.body_positions(), 9.25));
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(7);
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.0, &mut rng);

    assert_eq!(bodies[1].debuffs.heat.as_ref().map(|h| h.stacks), Some(5));
    assert_eq!(bodies[2].debuffs.heat.as_ref().map(|h| h.stacks), Some(6));

    // Advance to t = 1.0 s to read the first Heat tick on Clean B1 vs Inherited B2.
    let hp1_before = bodies[1].state.health;
    process_ticks(&mut w, &mut bodies[1], &mut gal, &mut arc, 1.0 + 1e-9, &p, &p, &mut r, &mut rec, &mut rng, &p.others[0].params, 1);
    let clean_tick = hp1_before - bodies[1].state.health;
    // Clean B1: 5 * (41.6 * 0.4998000115) * 0.5 + 0.5 accumulator = 51.979201 + 0.5 = 52.479201 (1.0x Heat%, 1.0x Faction).
    assert!((clean_tick - 52.).abs() < 1e-3, "clean Heat tick={clean_tick}");

    let hp2_before = bodies[2].state.health;
    process_ticks(&mut w, &mut bodies[2], &mut gal, &mut arc, 1.0 + 1e-9, &p, &p, &mut r, &mut rec, &mut rng, &p.others[1].params, 2);
    let inherit_tick = hp2_before - bodies[2].state.health;
    // Inherited B2: (16 * 1.9 * 1.69 + 51.979201 * 1.9 * 1.3) + 0.5 * 1.9 * 1.3 = 179.764627 + 1.235 = 180.999627.
    assert!((inherit_tick - 181.).abs() < 1e-3, "inherited Heat tick={inherit_tick}");
}

#[test]
fn cross_dot_pooling_amplifies_transferred_base_and_chains_a_to_b_to_c() {
    use crate::fight::dot::{Dot, HeatOrigin, ProcLanding};
    use crate::fight::procs::{drain_area_procs, make_proc_seed, AreaProcs, DEPTH_PROC};
    use crate::fight::ticks::process_ticks;

    // A at x=0, B at x=8 (within 9 m of A), C at x=16 (within 9 m of B, >9 m from A), D at x=26 (>9 m from C).
    let p = make_crowd(
        &[(0.0, 0.0), (8.0, 0.0), (16.0, 0.0), (26.0, 0.0)],
        &[100.0, 300.0, 150.0, 150.0],
        Some(5),
    );
    let cb_mask = p.contagious_bond_seat_mask();
    let mut bodies: Vec<Body> = (0..p.body_count())
        .map(|i| {
            let spec = p.body(i).unwrap();
            let mut b = starting_conditions::spawn(spec.params, spec.at);
            b.debuffs.contagious_bond_seats = cb_mask;
            b
        })
        .collect();

    // Seed Enemy A with 10 Heat + 10 Toxin + 10 Electricity @ proc_base = 41.6 each.
    bodies[0].debuffs.heat_owner = Some(Seat::WIELDER);
    let seed = make_proc_seed(41.6, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0);
    let retained = crate::model::StoredStatusSeed::from_unbound_source(seed);
    for _ in 0..10 {
        bodies[0].debuffs.apply_heat(
            0.0, 20.8, 6.0, None,
            HeatOrigin { source: None, proc_base: 41.6, bracket: 1.0, depth: DEPTH_PROC, unit: 0.5 },
        );
        for dtype in [Toxin, Electricity] {
            bodies[0].debuffs.push_dot_capped(
                Dot {
                    vip_slot: 0, expiry: 6.0, owner: Seat::WIELDER, native_part: None, native_group: None,
                    next_tick: 1.0, ticks_left: 6, cause: u32::MAX, retained, proc_base: 41.6,
                    landing: ProcLanding::default(), bracket: 1.0, depth: DEPTH_PROC, unit: 0.5,
                    dtype, ignores_armor: false, seed: u32::MAX,
                },
                None,
            );
        }
    }

    // Companion kills A at t = 0.0.
    // 3-DoT pooled shared_base = 3 * 20.79168 = 62.37504 per stack (~1.4994x per-stack amplification).
    bodies[0].debuffs.on_death(0.0, Seat::WIELDER, None, &p.foe);
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(&p.body_positions(), 9.25));
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(11);

    // At t = 0.0, A spreads 5 Heat + 5 Toxin + 5 Electricity to B (8 m); C (16 m) is out of range of A.
    // B's immediate t = 0.0 Electricity tick deals ~156.44 (< 300 HP), leaving B alive at t = 0.0.
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.0, &mut rng);
    assert!(bodies[1].state.health < 150.0 && bodies[1].state.health > 130.0, "B took immediate Elec tick: {}", bodies[1].state.health);
    assert_eq!(bodies[2].state.health, 150.0, "C untouched before B dies");

    // At t = 1.0, B's Heat + Toxin + 2nd Electricity ticks kill B (r.kills: 0 -> 1) -> B proliferates 2 stacks each to C (8 m from B)!
    // C's immediate t = 1.0 Electricity tick (~94) + t = 2.0 ticks kill C (r.kills: 1 -> 2); D (10 m from C > 9.25 m) stays untouched!
    for step in [1.0, 2.0] {
        for (b_idx, body) in bodies.iter_mut().enumerate().skip(1) {
            let fp = p.others[b_idx - 1].params.clone();
            process_ticks(&mut w, body, &mut gal, &mut arc, step + 1e-9, &p, &p, &mut r, &mut rec, &mut rng, &fp, b_idx);
        }
        drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, step, &mut rng);
    }

    assert_eq!(r.kills, 2, "B died to A's spread (kill 1) and C died to B's recursive spread (kill 2)");
    assert_eq!(bodies[3].state.health, 150.0, "D at 10 m from C is outside 9 m sphere");
}

#[test]
fn blast_ten_stack_detonation_cold_freeze_overguard_cap_and_non_standard_exclusion_hold() {
    use crate::fight::debuffs::ProcStackKind;
    use crate::fight::dot::BlastStack;
    use crate::fight::procs::{drain_area_procs, AreaProcs};

    // A at (0,0), B (normal, at +6 m), C (Overguard=500, at -4 m: inside A's 9 m, 10 m from B),
    // D (clean, at +10 m: outside A's 9 m, 4 m from B so only B's 5 m Blast reaches D).
    let mut p = make_crowd(
        &[(0.0, 0.0), (6.0, 0.0), (-4.0, 0.0), (10.0, 0.0)],
        &[100.0, 5_000.0, 5_000.0, 5_000.0],
        Some(5),
    );
    p.others[1].params.base_overguard = 500.0;

    let cb_mask = p.contagious_bond_seat_mask();
    let mut bodies: Vec<Body> = (0..p.body_count())
        .map(|i| {
            let spec = p.body(i).unwrap();
            let mut b = starting_conditions::spawn(spec.params, spec.at);
            b.debuffs.contagious_bond_seats = cb_mask;
            b
        })
        .collect();

    // Enemy A carries 12 Blast (@ 41.6), 12 Cold, 10 Viral, PLUS excluded Tau (5) and Void (1).
    for _ in 0..12 {
        bodies[0].debuffs.blast.push(BlastStack {
            form: crate::model::FormKind::Base,
            owner: Seat::WIELDER, proc_base: 41.6, charges_gauge: false,
            fuse: 1.5, value: 0.3 * 41.6, xh_bracket: 0.0, seed: u32::MAX,
        });
    }
    bodies[0].debuffs.freeze = vec![6.0; 12];
    for _ in 0..10 {
        bodies[0].debuffs.push_proc_stack(ProcStackKind::Virus, 6.0, 10, 0.0);
    }
    for _ in 0..5 {
        bodies[0].debuffs.push_proc_stack(ProcStackKind::Tau, 8.0, 10, 0.0);
    }
    bodies[0].debuffs.push_proc_stack(ProcStackKind::Attractor, 3.0, 1, 0.0);

    // Neighbor B starts with 4 unmodded Blast (@ 32.0) and 4 Cold.
    for _ in 0..4 {
        bodies[1].debuffs.blast.push(BlastStack {
            form: crate::model::FormKind::Base,
            owner: Seat::WIELDER, proc_base: 32.0, charges_gauge: false,
            fuse: 1.5, value: 0.3 * 32.0, xh_bracket: 0.0, seed: u32::MAX,
        });
        let _ = bodies[1].debuffs.apply_cold_proc(0.0, 1.0, false, None, false);
    }

    // Companion kills A -> spreads 6 Blast, 6 Cold, 5 Viral to B and C; 0 Tau and 0 Void.
    bodies[0].debuffs.on_death(0.0, Seat::WIELDER, None, &p.foe);
    // Drop A's own death AreaHit to isolate Neighbor B's 4 + 6 = 10 Blast early detonation.
    bodies[0].debuffs.area_hit.clear();

    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(&p.body_positions(), 9.25));
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(19);
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.0, &mut rng);

    // Neighbor B: 4 + 6 = 10 Blast detonated -> 0 Blast left; 4 + 6 = 10 Cold -> Frozen; 5 Viral; 0 Tau; 0 Void.
    assert_eq!(bodies[1].debuffs.blast.len(), 0, "B's 10 Blast stacks detonated immediately");
    assert!(bodies[1].debuffs.frozen_until.is_some(), "B froze on reaching 10th Cold");
    assert_eq!(bodies[1].debuffs.virus.len(), 5);
    assert_eq!(bodies[1].debuffs.tau.len(), 0, "Tau excluded from 0..12");
    assert_eq!(bodies[1].debuffs.attractor.len(), 0, "Void excluded from 0..12");

    // Neighbor C (-4 m, Overguard): holds 6 Blast, capped at 4 Cold without freezing.
    assert_eq!(bodies[2].debuffs.blast.len(), 6);
    assert_eq!(bodies[2].debuffs.freeze.len(), 4, "Overguard caps Cold at 4 stacks");
    assert!(bodies[2].debuffs.frozen_until.is_none(), "Overguard prevents Frozen");

    // Bystander D (+10 m, outside A's 9 m spread, 4 m from B): 0 procs from A, took B's exact 758.2503 10-stack Blast AoE!
    let d_damage_taken = 5_000.0 - bodies[3].state.health;
    assert_eq!(bodies[3].debuffs.virus.len(), 0);
    assert!((d_damage_taken - 758.).abs() < 0.05, "D took B's 10-stack Blast AoE: {d_damage_taken}");
}

#[test]
fn lethal_hit_procs_count_before_snapshot_and_warframe_kills_never_trigger_contagious_bond() {
    // Companion rifle with 100% status chance dealing pure Toxin kills Enemy A in one shot:
    // - If A starts with 0 Toxin: lethal hit adds 1 Toxin -> floor(1 * 0.4998 + 0.5) = 0 Toxin on B.
    // - If A starts with 1 Toxin: lethal hit adds 1 Toxin (total 2) -> floor(2 * 0.4998 + 0.5) = 1 Toxin on B.
    let run_case = |initial_toxin: usize, with_cb: bool| -> usize {
        let mut p = make_crowd(&[(0.0, 0.0), (3.0, 0.0)], &[50.0, 5_000.0], with_cb.then_some(5));
        p.damage = DamageVector::new().with(Toxin, 100.0);
        p.dot_modified_base = Some(100.0);
        p.status_chance = 1.0;
        p.foe.base_health = if initial_toxin > 0 { 150.0 } else { 50.0 };
        p.fire_rate = 10.0;
        p.duration_seconds = if initial_toxin > 0 { 0.15 } else { 0.05 };
        let res = run_once(&p, &mut Rng::new(3));
        res.procs as usize
    };

    // 1-shot kill: 0 procs proliferated to B.
    assert_eq!(run_case(0, true), 0);
    // 2-shot kill (shot 1 lands 1 Toxin, shot 2 kills and lands 2nd Toxin -> 2 stacks on A -> 1 proliferated to B):
    // Shot 1 recorded 1 proc on A, plus 1 proliferated proc on B = 2 total procs (vs 1 without Contagious Bond!).
    assert_eq!(run_case(1, false), 1);
    assert_eq!(run_case(1, true), 2);
}

#[test]
fn new_corrosive_weakpoint_and_kinbound_set_mods_resolve_exact_buckets() {
    use crate::build::loadout::resolve;
    use crate::model::{StackPolicy, WeaponBase};

    // 1. Caustic Trigger (+60% Corrosive, +40% Fire Rate) adds Corrosive outside primary hierarchy:
    // pairing with Hellfire (+90% Heat) leaves Heat pure alongside Corrosive.
    let braton = WeaponBase::from_data("braton_prime", false, &[]);
    let rifle_pool = crate::data::mods::pool_for_weapon("braton_prime");
    let r_mod = |id: &str| rifle_pool.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
    let bare_r = resolve(&braton, &[], StackPolicy::Emergent);
    let caustic_heat = resolve(&braton, &[r_mod("hellfire"), r_mod("caustic_trigger")], StackPolicy::Emergent);
    assert!((caustic_heat.damage.get(Heat) - bare_r.modified_base * 0.9).abs() < 1e-6);
    assert!((caustic_heat.damage.get(Corrosive) - bare_r.modified_base * 0.6).abs() < 1e-6);
    assert!((caustic_heat.fire_rate / bare_r.fire_rate - 1.4).abs() < 1e-6);

    // 2. Focus Fire (+180% Weak Point Damage, +60% Electricity), Overkill (+180% WP, +60% Toxin),
    // and Crack Shot (+180% WP, +60% Cold).
    let focus = resolve(&braton, &[r_mod("focus_fire")], StackPolicy::Emergent);
    assert!((focus.weakpoint_damage - bare_r.weakpoint_damage - 1.8).abs() < 1e-6);
    assert!((focus.damage.get(Electricity) - bare_r.modified_base * 0.6).abs() < 1e-6);

    let boar = WeaponBase::from_data("boar_prime", false, &[]);
    let sg_pool = crate::data::mods::pool_for_weapon("boar_prime");
    let s_mod = |id: &str| sg_pool.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
    let bare_s = resolve(&boar, &[], StackPolicy::Emergent);
    let ok = resolve(&boar, &[s_mod("overkill"), s_mod("caustic_ravage")], StackPolicy::Emergent);
    assert!((ok.weakpoint_damage - bare_s.weakpoint_damage - 1.8).abs() < 1e-6);
    assert!((ok.damage.get(Toxin) - bare_s.modified_base * 0.6).abs() < 1e-6);
    assert!((ok.damage.get(Corrosive) - bare_s.modified_base * 0.6).abs() < 1e-6);
    assert!((ok.crit_damage / bare_s.crit_damage - 1.4).abs() < 1e-6);

    // 3. Kinbound 2-piece Umbra Pistol set: alone +220% Damage / +132% Fire Rate; together x1.25 -> +275% / +165%.
    let lex = WeaponBase::from_data("lex_prime", false, &[]);
    let p_pool = crate::data::mods::pool_for_weapon("lex_prime");
    let p_mod = |id: &str| p_pool.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id}"));
    assert_eq!(p_mod("kinbound_hornet_strike").family, p_mod("hornet_strike").family);
    assert_eq!(p_mod("kinbound_gunslinger").family, p_mod("gunslinger").family);

    let bare_p = resolve(&lex, &[], StackPolicy::Emergent);
    let khs_alone = resolve(&lex, &[p_mod("kinbound_hornet_strike")], StackPolicy::Emergent);
    let kg_alone = resolve(&lex, &[p_mod("kinbound_gunslinger")], StackPolicy::Emergent);
    assert!((khs_alone.base_damage_bonus - 2.2).abs() < 1e-6);
    assert!((kg_alone.fire_rate / bare_p.fire_rate - 2.32).abs() < 1e-6);

    let pair = resolve(&lex, &[p_mod("kinbound_hornet_strike"), p_mod("kinbound_gunslinger")], StackPolicy::Emergent);
    assert!((pair.base_damage_bonus - 2.75).abs() < 1e-6, "2-piece Kinbound scales +220% to +275%: {}", pair.base_damage_bonus);
    assert!((pair.fire_rate / bare_p.fire_rate - 2.65).abs() < 1e-6, "2-piece Kinbound scales +132% to +165%: {}", pair.fire_rate / bare_p.fire_rate);

    // PistolAllianceModA/B declare RainMad alongside Sentient and TauSentient.
    use crate::model::Faction;
    for (panel, bonus) in [(&khs_alone, 0.33), (&kg_alone, 0.33), (&pair, 0.825)] {
        for filter in ["Sentient", "TauSentient", "RainMad"] {
            let faction = Faction::from_name(filter);
            let value: f64 = panel.faction_damage.iter().filter(|(f, _)| *f == faction).map(|(_, v)| v).sum();
            assert!((value - bonus).abs() < 1e-6, "{filter}: {value}");
        }
    }
    assert_eq!(Faction::from_name("TauSentient"), Faction::TauSentient);
    assert_ne!(Faction::from_name("RainMad"), Faction::Sentient);
    assert_ne!(Faction::from_name("RainMad"), Faction::Unknown);

    let crack = resolve(&lex, &[p_mod("crack_shot"), p_mod("caustic_scope")], StackPolicy::Emergent);
    assert!((crack.weakpoint_damage - bare_p.weakpoint_damage - 1.8).abs() < 1e-6);
    assert!((crack.damage.get(Cold) - bare_p.modified_base * 0.6).abs() < 1e-6);
    assert!((crack.damage.get(Corrosive) - bare_p.modified_base * 0.6).abs() < 1e-6);
    assert!((crack.crit_chance / bare_p.crit_chance - 1.4).abs() < 1e-6);
}
