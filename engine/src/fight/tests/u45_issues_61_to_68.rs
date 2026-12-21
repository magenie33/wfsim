//! U45 client-verified regression tests for Issues #61–#64, #66, and #68
//! (Controls 1–10 from `2026.12.18.12.51` + `Shotgun Chipflip` & `Melee Influence`).

use super::*;
use crate::data::arcanes::ArcaneFx;
use crate::data::enemies;
use crate::data::tenno::default_tenno;
use crate::model::{StackPolicy, WeaponBase};

fn dummy_foe(hp: f64) -> Foe {
    Foe {
        base_health: hp,
        mode: TargetMode::InstantRespawn,
        ..Foe::training_dummy()
    }
}

fn run_seed(p: &FightParams, seed: u64) -> RunResult {
    run_once(p, &mut Rng::new(seed))
}

fn plain_mit() -> Mitigation {
    DebuffState::default().mitigation(0.0, 1.0, 0.0, 0.0)
}

fn crewman_foe(level: u32, steel_path: bool, shield: f64, armor: f64) -> Foe {
    let spec = enemies::all().into_iter().find(|e| e.id == "crewman").expect("crewman");
    let mut foe = spec.target_params(level, steel_path, false, TargetMode::InstantRespawn).unwrap();
    foe.base_health = 1_000_000.0;
    foe.base_shield = shield;
    foe.base_armor = armor;
    foe
}

#[test]
fn control_1_to_3_crewman_destructible_helmet_pipeline() {
    let mit = plain_mit();

    // Control 1a: unshielded 480 headshot -> helmet absorbs 100 (breaks), HP loses 380;
    // second shot deals full 480 to bare head.
    let foe = crewman_foe(1, false, 0.0, 0.0);
    let mut st = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    assert_eq!(st.head_armor, 100.0);
    let s1 = st.apply(480.0, TypeShares::single(DamageType::Impact), true, 0.0, &foe, false, &mit, 1.0, None);
    assert!((s1.helmet_absorbed - 100.0).abs() < 1e-9);
    assert!((s1.health - 380.0).abs() < 1e-9);
    assert_eq!(st.head_armor, 0.0);
    let s2 = st.apply(480.0, TypeShares::single(DamageType::Impact), true, 0.5, &foe, false, &mit, 1.0, None);
    assert_eq!(s2.helmet_absorbed, 0.0);
    assert!((s2.health - 480.0).abs() < 1e-9);

    // Control 1b: shielded (120) 480 headshot -> 120 shield + 100 helmet + 260 health.
    let foe_sh = crewman_foe(1, false, 120.0, 0.0);
    let mut st_sh = TargetState::spawn(&foe_sh, crate::rules::space::Vec2::ORIGIN);
    let sh1 = st_sh.apply(480.0, TypeShares::single(DamageType::Impact), true, 0.0, &foe_sh, false, &mit, 1.0, None);
    assert!((sh1.helmet_absorbed - 100.0).abs() < 1e-9);
    assert!((sh1.health - 260.0).abs() < 1e-9);
    assert_eq!(st_sh.shield, 0.0);
    assert_eq!(st_sh.head_armor, 0.0);

    // Control 2a: 4 x 83 HEAD pellets at 0 armor -> HP losses [0, 66, 83, 83].
    let mut st0 = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    let losses0: Vec<f64> = (0..4)
        .map(|i| st0.apply(83.0, TypeShares::single(DamageType::Impact), true, i as f64 * 0.01, &foe, false, &mit, 1.0, None).health)
        .collect();
    assert_eq!(losses0, vec![0.0, 66.0, 83.0, 83.0]);

    // Control 2b: 4 x 83 HEAD pellets at 300 armor (0.7x -> 58.1 -> 58 pre-helmet) -> [0, 16, 58.1, 58.1].
    let foe300 = crewman_foe(1, false, 0.0, 300.0);
    let mut st300 = TargetState::spawn(&foe300, crate::rules::space::Vec2::ORIGIN);
    let p1 = st300.apply(83.0, TypeShares::single(DamageType::Impact), true, 0.0, &foe300, false, &mit, 1.0, None);
    let p2 = st300.apply(83.0, TypeShares::single(DamageType::Impact), true, 0.01, &foe300, false, &mit, 1.0, None);
    let p3 = st300.apply(83.0, TypeShares::single(DamageType::Impact), true, 0.02, &foe300, false, &mit, 1.0, None);
    let p4 = st300.apply(83.0, TypeShares::single(DamageType::Impact), true, 0.03, &foe300, false, &mit, 1.0, None);
    assert_eq!((p1.health, p1.helmet_absorbed), (0.0, 58.0));
    assert_eq!((p2.health, p2.helmet_absorbed), (16.0, 42.0));
    assert!((p3.health - 58.1).abs() < 1e-6 && (p4.health - 58.1).abs() < 1e-6);

    // Control 2c: 150 Toxin headshot vs 120 Shield -> Shield stays 120, helmet breaks, HP loses 50.
    let mut st_tox = TargetState::spawn(&foe_sh, crate::rules::space::Vec2::ORIGIN);
    let stox = st_tox.apply(150.0, TypeShares::single(DamageType::Toxin), true, 0.0, &foe_sh, false, &mit, 1.0, None);
    assert_eq!(st_tox.shield, 120.0);
    assert_eq!(st_tox.head_armor, 0.0);
    assert_eq!((stox.helmet_absorbed, stox.health), (100.0, 50.0));

    // Control 3: Boundary 99 + 1 + 50, 100, 101, and flat 100 HP at Lv 170 Steel Path.
    let foe_sp = crewman_foe(170, true, 0.0, 0.0);
    let mut st_sp = TargetState::spawn(&foe_sp, crate::rules::space::Vec2::ORIGIN);
    assert_eq!(st_sp.head_armor, 100.0);
    let b1 = st_sp.apply(99.0, TypeShares::single(DamageType::Impact), true, 0.0, &foe_sp, false, &mit, 1.0, None);
    assert_eq!((b1.health, b1.helmet_absorbed, st_sp.head_armor), (0.0, 99.0, 1.0));
    assert!(b1.contacted_damage() > 0.0, "fully helmet-absorbed hit still notifies weapon triggers");
    let b2 = st_sp.apply(1.0, TypeShares::single(DamageType::Impact), true, 0.1, &foe_sp, false, &mit, 1.0, None);
    assert_eq!((b2.health, b2.helmet_absorbed, st_sp.head_armor), (0.0, 1.0, 0.0));
    let b3 = st_sp.apply(50.0, TypeShares::single(DamageType::Impact), true, 0.2, &foe_sp, false, &mit, 1.0, None);
    assert_eq!((b3.health, b3.helmet_absorbed), (50.0, 0.0));
}

#[test]
fn control_4_to_6_enemy_shield_gate_matrix_and_exact_expiry() {
    let mit = plain_mit();
    let foe = shielded_target(100.0, 1e9);

    // Control 4: 4 shots of 75 Impact at t = 0.00, 0.05, 0.10, and 4th at 0.145 vs exact 0.150.
    for (t4, expected) in [(0.145, 110.0), (0.150, 181.25), (0.155, 181.25)] {
        let mut st = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        let mut total = 0.0;
        for t in [0.0, 0.05, 0.10, t4] {
            total += st.apply(75.0, TypeShares::single(DamageType::Impact), false, t, &foe, false, &mit, 1.0, None).effective;
        }
        assert!((total - expected).abs() < 1e-9, "t4={t4}: got {total}, expected {expected}");
    }

    // Control 5: Mixed 100 Impact + 100 Toxin vs 25 Shield (0 armor -> 103.75 HP; 300 armor -> 72.625 HP).
    let mixed = TypeShares::of(&DamageVector::new().with(DamageType::Impact, 100.0).with(DamageType::Toxin, 100.0));
    for (armor, expected_hp) in [(0.0, 103.75), (300.0, 72.625)] {
        let mut f = shielded_target(25.0, 1e9);
        f.base_armor = armor;
        let mut st = TargetState::spawn(&f, crate::rules::space::Vec2::ORIGIN);
        let s = st.apply(200.0, mixed, false, 0.0, &f, false, &mit, 1.0, None);
        assert!((s.health - expected_hp).abs() < 1e-6, "armor={armor}: got {}", s.health);
    }

    // Control 5b & Control 6: In-window attack-class matrix at dt = 0.05 s vs outside at dt = 0.10 s.
    let mut st = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    let _ = st.apply(150.0, TypeShares::single(DamageType::Impact), false, 0.0, &foe, false, &mit, 1.0, None);
    let body_rules = WeaponDamageRules::from(1.0);
    let null_proxy = WeaponDamageRules { hit_proxy: false, ..1.0.into() };

    // Inside window (t = 0.05):
    assert!((st.apply(100.0, TypeShares::single(DamageType::Impact), false, 0.05, &foe, false, &mit, body_rules, None).health - 5.0).abs() < 1e-9);
    assert!((st.apply(100.0, TypeShares::single(DamageType::Impact), true, 0.05, &foe, false, &mit, body_rules, None).health - 100.0).abs() < 1e-9);
    assert!((st.apply(100.0, TypeShares::single(DamageType::Toxin), false, 0.05, &foe, false, &mit, null_proxy, None).health - 100.0).abs() < 1e-9);
    assert!((st.apply(200.0, mixed, false, 0.05, &foe, false, &mit, body_rules, None).health - 105.0).abs() < 1e-9);
    assert_eq!(st.apply(100.0, TypeShares::single(DamageType::Heat), false, 0.05, &foe, false, &mit, null_proxy, None).health, 0.0);
    assert_eq!(st.apply(100.0, TypeShares::single(DamageType::Cinematic), false, 0.05, &foe, true, &mit, null_proxy, None).health, 0.0);
    assert_eq!(st.apply(100.0, TypeShares::single(DamageType::Void), false, 0.05, &foe, false, &mit, null_proxy, None).health, 0.0);
    assert!((st.apply(100.0, TypeShares::single(DamageType::True), false, 0.05, &foe, true, &mit, null_proxy, None).health - 100.0).abs() < 1e-9);

    // Outside window (exact t = 0.10):
    assert!((st.apply(100.0, TypeShares::single(DamageType::Impact), false, 0.10, &foe, false, &mit, body_rules, None).health - 100.0).abs() < 1e-9);
    assert!((st.apply(200.0, mixed, false, 0.10, &foe, false, &mit, body_rules, None).health - 200.0).abs() < 1e-9);
    assert!((st.apply(100.0, TypeShares::single(DamageType::Cinematic), false, 0.10, &foe, true, &mit, null_proxy, None).health - 100.0).abs() < 1e-9);

    // Partial re-arm: restoring +1 shield grants another full 0.1 s gate upon breaking.
    st.shield = 1.0;
    let brk = st.apply(101.0, TypeShares::single(DamageType::Impact), false, 0.50, &foe, false, &mit, body_rules, None);
    assert!((brk.health - 5.0).abs() < 1e-9);
    assert!((st.apply(100.0, TypeShares::single(DamageType::Impact), false, 0.55, &foe, false, &mit, body_rules, None).health - 5.0).abs() < 1e-9);
    assert!((st.apply(100.0, TypeShares::single(DamageType::Impact), false, 0.60, &foe, false, &mit, body_rules, None).health - 100.0).abs() < 1e-9);
}

#[test]
fn control_7_and_8_primary_plated_round_incarnon_per_shell_and_synth() {
    let def = crate::data::arcanes::for_slot("primary", "primary_plated_round").unwrap();
    let fx = def.fx(5, StackPolicy::Emergent, &[], default_tenno());

    // Control 7: Boar Prime (clip 20) — Magazine Incarnon (Beh[0] bulk load on Enter, Beh[1] no-op on Exit).
    let boar_base = WeaponBase::from_data("boar_prime", true, &["boar_prime_evo1_incarnon_form"]);
    let base_panel = crate::build::loadout::resolve(&boar_base, &[], StackPolicy::Emergent);
    assert!(base_panel.by_round_reload.is_none());

    // Direct Plated Round formula + smaller-delta overwrite check (Control 7a–7d).
    let p_pr = FightParams { arcane: fx.clone(), ..no_status() };
    let mut rt = ArcRuntime::init(&p_pr);
    // Fire 4 -> reload 4 -> +30.0% at t = 1.0 (expires at 11.0).
    rt.note_plated_round(&p_pr.arcane, 4.0, 20.0, 1.0);
    assert!((rt.plated_round_bonus - 0.30).abs() < 1e-6);
    assert!((rt.plated_round_until - 11.0).abs() < 1e-9);
    // Full mag Enter (delta = 0) -> retains +30.0% and unrefreshed timer 11.0.
    rt.note_plated_round(&p_pr.arcane, 0.0, 20.0, 3.0);
    assert!((rt.plated_round_bonus - 0.30).abs() < 1e-6);
    assert!((rt.plated_round_until - 11.0).abs() < 1e-9);
    // Fire 1 -> Enter (delta = 1) -> unconditionally overwrites down to +7.5% & resets 10.0 s.
    rt.note_plated_round(&p_pr.arcane, 1.0, 20.0, 4.0);
    assert!((rt.plated_round_bonus - 0.075).abs() < 1e-6);
    assert!((rt.plated_round_until - 14.0).abs() < 1e-9);

    // Live Magazine Incarnon cycle (Boar Prime shape: clip 20, fire 4 shots to charge -> Enter loads 4 -> +30% in Incarnon).
    let mk_incarnon = |with_arcane: bool, by_round: Option<(f64, f64, f64)>, base_mag: f64| {
        let base_form = FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            magazine_size: base_mag,
            reload_seconds: 2.0,
            by_round_reload: by_round,
            fire_rate: 4.0,
            multishot: 1.0,
            ammo_cost: 1.0,
            infinite_reserve: true,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            body_parts: mono_body(1.0),
            ..no_status()
        };
        FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            magazine_size: 4.0,
            reload_seconds: 1.0,
            fire_rate: 4.0,
            multishot: 1.0,
            ammo_cost: 1.0,
            ammo_efficiency_applies: false,
            infinite_reserve: true,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            arcane: if with_arcane { fx.clone() } else { ArcaneFx::none() },
            duration_seconds: 2.5,
            foe: dummy_foe(1_000_000.0),
            body_parts: mono_body(1.0),
            cycle: Some(IncarnonCycle {
                starts_primed: false,
                base_form: Box::new(base_form),
                arms: Arms::Gauge { charge_on: crate::model::ChargeOn::DirectHits, charges_to_fill: 4 },
                ends: Ends::ChargeMagazine,
                transmute_seconds: 0.1,
                transmute_out_seconds: 0.1,
                reload_bucket: 0.0,
            }),
            ..no_status()
        }
    };
    // Boar shape (bulk Enter loads 4/20 -> +30% during Incarnon shots):
    let boar_inc_bare = run_seed(&mk_incarnon(false, None, 20.0), 1).tally.effective();
    let boar_inc_plated = run_seed(&mk_incarnon(true, None, 20.0), 1).tally.effective();
    assert!(boar_inc_plated > boar_inc_bare * 1.1,
        "Enter Incarnon reload must trigger Primary Plated Round (not clear it): bare={boar_inc_bare} plated={boar_inc_plated}");

    // Strun Prime shape (by_round Enter loads only +1/10 -> +10.6066% during Incarnon,
    // then Exit bulk-loads remaining +3/10 -> +31.8198% on subsequent base shots):
    let mut strun_inc = mk_incarnon(true, Some((0.4, 0.4, 0.2)), 10.0);
    strun_inc.duration_seconds = 3.5;
    let mut strun_inc_bare = mk_incarnon(false, Some((0.4, 0.4, 0.2)), 10.0);
    strun_inc_bare.duration_seconds = 3.5;
    let s_inc_bare = run_seed(&strun_inc_bare, 1).tally.effective();
    let s_inc_plated = run_seed(&strun_inc, 1).tally.effective();
    assert!(s_inc_plated > s_inc_bare * 1.1,
        "Per-shell Incarnon Enter (+1) & Exit (+3) must trigger Plated Round: bare={s_inc_bare} plated={s_inc_plated}");

    // Control 8: Strun Prime (clip 10, by_round_reload (0.4, 0.4, 0.2)):
    // 1-shell bonus = 0.15 * sqrt(10/5) * 5 * (1/10) = 0.106066017...; 3-shell = 0.31819805...
    let one_shell = fx.plated_round_bonus(1.0, 10.0);
    let three_shells = fx.plated_round_bonus(3.0, 10.0);
    assert!((one_shell - 0.106066017).abs() < 1e-6);
    assert!((three_shells - 0.31819805).abs() < 1e-6);

    // Live fight with Strun Prime base form: normal per-shell reload gives 1-shell bonus (+10.6066%),
    // NOT 10-shell bulk bonus (+106.066%).
    let strun = WeaponBase::from_data("strun_prime", true, &[]);
    let strun_panel = crate::build::loadout::resolve(&strun, &[], StackPolicy::Emergent);
    assert_eq!(strun_panel.by_round_reload, Some((0.4, 0.4, 0.2)));
    let mk_strun = |with_arcane: bool, by_round: Option<(f64, f64, f64)>| {
        FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            magazine_size: 10.0,
            reload_seconds: 4.6,
            by_round_reload: by_round,
            fire_rate: 10.0,
            multishot: 1.0,
            ammo_cost: 1.0,
            infinite_reserve: true,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            arcane: if with_arcane { fx.clone() } else { ArcaneFx::none() },
            duration_seconds: 6.5,
            foe: dummy_foe(1_000_000.0),
            body_parts: mono_body(1.0),
            ..no_status()
        }
    };
    let bare = run_seed(&mk_strun(false, Some((0.4, 0.4, 0.2))), 1).tally.effective();
    let by_round_eff = run_seed(&mk_strun(true, Some((0.4, 0.4, 0.2))), 1).tally.effective();
    let bulk_eff = run_seed(&mk_strun(true, None), 1).tally.effective();
    // 10 shots before reload (1000) + 10 shots after reload:
    // by_round gains +10.6066% (~1106.07 -> 2106.07) vs bulk +106.066% (~2060.66 -> 3060.66).
    assert!((bare - 2000.0).abs() < 1e-3, "bare={bare}");
    assert!((by_round_eff - (1000.0 + 1000.0 * (1.0 + one_shell))).abs() < 1e-1, "by_round={by_round_eff}");
    assert!((bulk_eff - (1000.0 + 1000.0 * (1.0 + fx.plated_round_bonus(10.0, 10.0)))).abs() < 1e-1, "bulk={bulk_eff}");
}

#[test]
fn control_10_eval_condition_overload_independent_procs() {
    let mut d = DebuffState {
        big_stagger_until: 5.0,
        stagger_until: 5.0,
        knockdown: Some(5.0),
        ..Default::default()
    };
    assert_eq!(d.distinct_statuses(), 0, "PT_BIG_STAGGER and PT_KNOCKED_DOWN contribute 0 CO stacks");

    d.stagger.push(6.0); // PT_KNOCKBACK (Impact)
    assert_eq!(d.distinct_statuses(), 1, "PT_KNOCKBACK + PT_BIG_STAGGER = 1 CO stack");

    d.lifted = Some(5.0); // PT_LIFT_HIT
    assert_eq!(d.distinct_statuses(), 2, "PT_LIFT_HIT adds 1 CO stack while lifted");
}

#[test]
fn issue_66_shotgun_chipflip_shared_stage2_counter_minimal_repros() {
    let def = crate::data::arcanes::for_slot("primary", "shotgun_chipflip").unwrap();
    let p = FightParams {
        arcane: def.fx(5, StackPolicy::Emergent, &[], default_tenno()),
        ..FightParams::default()
    };

    // Repro 1: Single shot on 1 target, sequence BBBHHHHBBBBB (R5, N=3).
    // Entry 8 gains CC (from hit 7 H), entry 11 gains CD (from hit 10 B).
    let mut rt = ArcRuntime::init(&p);
    let seq1 = "BBBHHHHBBBBB";
    let mut pre1 = String::new();
    for (idx, ch) in seq1.chars().enumerate() {
        let t = idx as f64 * 0.0005;
        let cc = rt.chipflip_cc(&p, t) > 0.0;
        let cd = rt.chipflip_cd(&p, t) > 0.0;
        pre1.push(match (cc, cd) {
            (false, false) => '0',
            (true, false) => '1',
            (false, true) => '2',
            (true, true) => '3',
        });
        rt.note_chipflip_pellet(&p, 1, (0, 0), ch == 'H', false, t, 1);
    }
    assert_eq!(pre1, "000000011133");

    // Repro 2: Two targets, all non-WP, target sequence 11122222111 -> CD visible at entry 8.
    let mut rt2 = ArcRuntime::init(&p);
    let seq2 = [0usize, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0];
    let mut first_cd_hit = None;
    for (idx, &target) in seq2.iter().enumerate() {
        let t = idx as f64 * 0.0005;
        if first_cd_hit.is_none() && rt2.chipflip_cd(&p, t) > 0.0 {
            first_cd_hit = Some(idx + 1);
        }
        rt2.note_chipflip_pellet(&p, 1, (target, 0), false, false, t, 1);
    }
    assert_eq!(first_cd_hit, Some(8));

    // Repro 3: 4 shots x 12 non-WP hits spaced > 6 s apart -> first CD hit per shot is 6, 5, 4, 6.
    let mut rt3 = ArcRuntime::init(&p);
    let mut firsts = Vec::new();
    for (shot_idx, start_t) in [0.0, 6.314, 12.548, 18.835].into_iter().enumerate() {
        let mut first = None;
        for hit in 0..12 {
            let t = start_t + hit as f64 * 0.0005;
            if first.is_none() && rt3.chipflip_cd(&p, t) > 0.0 {
                first = Some(hit + 1);
            }
            rt3.note_chipflip_pellet(&p, (shot_idx + 1) as u64, (0, 0), false, false, t, 1);
        }
        firsts.push(first.unwrap());
    }
    assert_eq!(firsts, vec![6, 5, 4, 6]);
}

#[test]
fn marrow_link_rounds_after_pool_mitigation_and_preserves_the_helmet() {
    use DamageType::{Cinematic, Impact, Puncture, Slash, Toxin};
    for (armor, raw, a, b, expected) in [
        (300.0, 12.0, Impact, Puncture, 11.0),
        (0.0, 8.8, Impact, Slash, 9.0),
        (300.0, 8.0, Impact, Impact, 6.0),
        (300.0, 8.0, Cinematic, Cinematic, 8.0),
    ] {
        let foe = crewman_foe(1, false, 0.0, armor);
        let mut st = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        let shares = TypeShares::of(&DamageVector::new().with(a, 1.0).with(b, 1.0));
        let mut out = DamageVector::new();
        let hit = st.apply_link(raw, shares, 0.0, &foe, &plain_mit(), Seat::WIELDER, None, &mut out);
        assert_eq!((hit.health, st.head_armor), (expected, 100.0));
        assert!((out.total() - expected).abs() < 1e-6);
    }
    let foe = crewman_foe(1, false, 120.0, 0.0);
    let mut st = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    for (t, ty, hp) in [(0.0, Impact, 0.0), (0.05, Impact, 0.0), (0.06, Toxin, 500.0), (0.11, Impact, 500.0)] {
        let hit = st.apply_link(500.0, TypeShares::single(ty), t, &foe, &plain_mit(),
            Seat::WIELDER, None, &mut DamageVector::new());
        assert_eq!((hit.health, st.shield, st.head_armor), (hp, 0.0, 100.0));
    }
}

#[test]
fn marrow_incoming_weights_and_capped_pre_mitigation_shares() {
    use crate::data::abilities::{self, AbilityPick, Caster};
    use crate::data::tenno::IncomingHit;
    use crate::target::{StartingConditions, StartingStatus};
    use crate::rules::space::Vec2;
    use serde_json::json;
    let event = |weights| serde_json::from_value::<IncomingHit>(json!({
        "at":0.5, "damage":40.0, "blocking":false, "damage_types":weights
    }));
    for bad in [json!({"heat":-1}), json!({"unknown":1}), json!({"impact":0})] {
        assert!(event(bad).is_err());
    }
    let mut foe = crewman_foe(1, false, 120.0, 0.0);
    let status = |stacks| StartingStatus { stacks, seconds:8.0, damage_per_tick:0.0, slow_pct:0.0 };
    foe.starting_conditions = Some(Box::new(StartingConditions {
        armor_strip_pct:0.0, shield_strip_pct:0.0, fixed_types:None, extra_types:0,
        statuses: [("tau_puncture".into(), status(6))].into(),
    }));
    let mut p = FightParams {
        others: (1..3).map(|i| crate::formation::FoeSpec {
            id: i.to_string(), params: foe.clone(), body_parts: BodyPart::humanoid(), at: Vec2::new(i as f64, 0.0),
        }).collect(),
        foe, fire_rate:0.1, duration_seconds:1.0, multishot:0.0, ..FightParams::default()
    };
    p.tenno.overguard = 500.0;
    p.tenno.incoming_hits = vec![event(json!({"puncture":1})).unwrap()];
    let r = run_seed(&p, 42);
    assert!((r.incoming.wielder - 8.0).abs() < 1e-5);
    assert_eq!(r.incoming.health_damage, 0.0);
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Puncture as usize], 48.0);
    p.others.clear();
    p.foe.stack_caps = Some(crate::target::StackCaps { general:4, impact:3, puncture:3 });
    p.foe.starting_conditions.as_mut().unwrap().statuses.insert("viral".into(), status(1));
    p.abilities = abilities::resolve(&[AbilityPick { id:"roar", ..Default::default() }], &Caster::default(), "", "primary");
    p.tenno.incoming_hits = vec![event(json!({"impact":2, "toxin":2})).unwrap()];
    let r = run_seed(&p, 42);
    assert!((r.incoming.wielder - 28.0).abs() < 1e-5);
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Impact as usize], 9.0);
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Toxin as usize], 18.0);
}
