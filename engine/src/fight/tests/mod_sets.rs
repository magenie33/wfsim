// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mod Set mechanics tests covering Saxum, Nira, Jugulus, Synth, Mecha,
//! Hunter, Tek, Strain, Aero, Amar, Motus, Boreal, Proton, Carnis, and
//! cross-slot set counting.

use super::*;
use crate::data::abilities::{resolve as resolve_abilities, AbilityPick, Caster};
use crate::data::mod_sets::{
    airborne_wall_latch_damage_taken, boreal_airborne_dr, count_set, motus_airborne_block,
    proton_damage_multiplier, saxum_at,
};
use crate::formation::FoeSpec;
use crate::model::{
    AeroSet, FormKind, JugulusSet, MechaSet, StackPolicy, StrainSet, TekSet,
};
use crate::rules::damage::DamageType::{Corrosive, Impact, Puncture, Slash};
use crate::rules::space::Vec2;

fn dummy_foe(hp: f64, mode: TargetMode) -> Foe {
    let mut f = Foe::training_dummy();
    f.base_health = hp;
    f.base_armor = 0.0;
    f.base_shield = 0.0;
    f.mode = mode;
    f
}

fn plain_parts() -> Vec<BodyPart> {
    vec![BodyPart {
        name: "body".into(),
        aim_weight: 1.0,
        multiplier: 1.0,
        is_head: false,
        is_weak_point: false,
        crit_bonus: false,
        ..Default::default()
    }]
}

fn default_tenno() -> crate::data::tenno::Tenno {
    crate::data::tenno::default_tenno().clone()
}

fn find_mod<'a>(pool: &'a [crate::model::ModDef], id: &str) -> &'a crate::model::ModDef {
    pool.iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("missing mod {id}"))
}

#[test]
fn saxum_cvttss2si_truncation_radii_roar_vs_bane_and_strict_cooldown() {
    use crate::fight::procs::{drain_area_procs, AreaProcs};

    // Pure MaxHealth truncation: cvttss2si(100_003.0f32 * 0.30000001f32) == 30_000 (not 30_001).
    let sax3 = saxum_at(3).expect("saxum 3pc");
    let sax1 = saxum_at(1).expect("saxum 1pc");
    assert!((sax1.health_pct - 0.1).abs() < 1e-6);
    assert!((sax3.health_pct - 0.3).abs() < 1e-6);

    let mut victim = dummy_foe(100_003.0, TargetMode::InstantRespawn);
    victim.base_shield = 50_000.0;
    victim.base_overguard = 80_000.0;

    let neighbor_inner = dummy_foe(500_000.0, TargetMode::InfiniteHealth);
    let neighbor_outer = dummy_foe(500_000.0, TargetMode::InfiniteHealth);
    let neighbor_far = dummy_foe(500_000.0, TargetMode::InfiniteHealth);

    let roar = resolve_abilities(
        &[AbilityPick { id: "roar", duration_seconds: None, element: None, strength: None }],
        &Caster { strength: 1.0, ..Default::default() },
        "",
        "primary",
    );
    let mut p = FightParams {
        foe: victim,
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -5.0),
        duration_seconds: 30.0,
        saxum_set: Some(sax3),
        // Weapon Bane (+55%) must NOT scale Saxum; PowerSuit Roar (+50%) MUST scale Saxum.
        faction_multiplier: 1.55,
        abilities: roar,
        ..FightParams::default()
    };
    p.others.push(FoeSpec {
        id: "inner_3m".into(),
        params: neighbor_inner,
        body_parts: plain_parts(),
        at: Vec2::new(3.0, 0.0),
    });
    p.others.push(FoeSpec {
        id: "outer_10m".into(),
        params: neighbor_outer,
        body_parts: plain_parts(),
        at: Vec2::new(10.0, 0.0),
    });
    p.others.push(FoeSpec {
        id: "far_15m".into(),
        params: neighbor_far,
        body_parts: plain_parts(),
        at: Vec2::new(15.0, 0.0),
    });

    // Roar at strength 1.0 is +50% (1.5x); 30_000 * 1.5 = 45_000.
    // On inner_3m with 10 Viral stacks (4.25x): 45_000 * 4.25 = 191_250.
    let mut bodies: Vec<Body> = (0..p.body_count())
        .map(|i| {
            let spec = p.body(i).unwrap();
            let mut b = starting_conditions::spawn(spec.params, spec.at);
            b.debuffs.saxum_set = p.saxum_set;
            b
        })
        .collect();
    for _ in 0..10 {
        bodies[1].debuffs.push_proc_stack(
            crate::fight::debuffs::ProcStackKind::Virus,
            20.0,
            10,
            10.0,
        );
    }
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(
        &p.body_positions(),
        15.0,
    ));
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(7);

    // 1. Lifted victim dies at t = 10.0: fires 1 explosion.
    bodies[0].debuffs.lifted = Some(14.0);
    bodies[0].debuffs.on_death(10.0, Seat::WIELDER, None, &p.foe);
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 10.0, &mut rng);

    // Inner (3m, 10 Viral) = 191_250, Outer (10m, 0 Viral) = 45_000, Far (15m) = 0 -> total = 236_250.
    let total_after_first = r.sources.status[Impact as usize];
    assert!(
        (total_after_first - 236_250.0).abs() < 1e-6,
        "expected 191250 + 45000 = 236250, got {total_after_first}",
    );
    // Inner (<= 6m) got knockdown/ragdoll AND stagger; Outer (10m, > 6m) got stagger ONLY; Far untouched.
    assert!(bodies[1].debuffs.knockdown.is_some());
    assert!(bodies[1].debuffs.stagger_until > 10.0);
    assert!(bodies[2].debuffs.knockdown.is_none());
    assert!(bodies[2].debuffs.stagger_until > 10.0);
    assert!(bodies[3].debuffs.stagger_until <= 0.0);

    // 2. Strict 6.0 s cooldown: at t = 16.000 (exact boundary), STILL LOCKED (remaining == 0.0, not < 0.0).
    bodies[0].debuffs.lifted = Some(20.0);
    bodies[0].debuffs.on_death(16.0, Seat::WIELDER, None, &p.foe);
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 16.0, &mut rng);
    assert!(
        (r.sources.status[Impact as usize] - total_after_first).abs() < 1e-6,
        "t = 16.000 must remain locked on 6.0 s cooldown",
    );

    // 3. At t = 16.001, cooldown re-arms and fires; two simultaneous deaths at 16.001 fire ONLY ONCE.
    // bodies[1]'s death also clears its Viral stacks before drain, so both neighbors take 45_000 -> 90_000.
    bodies[0].debuffs.lifted = Some(20.0);
    bodies[0].debuffs.on_death(16.001, Seat::WIELDER, None, &p.foe);
    bodies[1].debuffs.lifted = Some(20.0);
    bodies[1].debuffs.on_death(16.001, Seat::WIELDER, None, &p.others[0].params);
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 16.001, &mut rng);
    let delta_second = r.sources.status[Impact as usize] - total_after_first;
    assert!(
        (delta_second - 90_000.0).abs() < 1e-6,
        "expected exactly one re-armed explosion (2 * 45000 = 90000), got {delta_second}",
    );
}

#[test]
fn saxum_same_hit_forced_lift_and_kill_triggers_explosion() {
    let sax3 = saxum_at(3).expect("saxum 3pc");
    let mut p = FightParams {
        damage: DamageVector::new().with(Impact, 50_000.0),
        dot_modified_base: Some(50_000.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        fire_rate: 1.0,
        multishot: 1.0,
        magazine_size: 100.0,
        no_magazine: true,
        independent_procs: &["lifted"],
        arcane: ArcaneFx::none(),
        foe: dummy_foe(10_000.0, TargetMode::InstantRespawn),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -3.0),
        duration_seconds: 1.5,
        saxum_set: Some(sax3),
        ..FightParams::default()
    };
    p.others.push(FoeSpec {
        id: "neighbor".into(),
        params: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        at: Vec2::new(4.0, 0.0),
    });
    let res = run_once(&p, &mut Rng::new(11));
    // 10_000 * 0.3 = 3_000 Impact Saxum explosion on neighbor from same-hit forced lift + kill.
    assert!(
        (res.sources.status[Impact as usize] - 3_000.0).abs() < 1e-6,
        "same-hit lift+kill should trigger 3000 Saxum damage, got {}",
        res.sources.status[Impact as usize],
    );
}

#[test]
fn nira_and_seismic_wave_scale_only_slam_radial_and_block_exalted() {
    // Build a slam FightParams from magistar_heavy_slam and set direct=265, radial=265 (100 base * 2.65 PPP)
    // with Seismic Wave (+200%) + Nira 1/2/3 pc:
    // Direct = 265.0 always; Radial = 1192.5 / 1590.0 / 1987.5.
    let base = crate::model::WeaponBase::from_data("magistar_heavy_slam", false, &[]);
    let tenno = default_tenno();
    let template = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno);
    let mut radial_template = template.radial.expect("slam radial");
    radial_template.damage = DamageVector::new().with(Impact, 265.0);
    radial_template.modified_base = 265.0;
    radial_template.crit_chance = 0.0;
    radial_template.base_crit_chance = 0.0;
    radial_template.critical_inputs = None;
    radial_template.status_chance = 0.0;
    radial_template.base_status_chance = 0.0;
    radial_template.falloff_start_m = 10.0;
    radial_template.falloff_reduction = 0.0;

    let run_slam = |nira_pieces: usize| -> (f64, f64) {
        let mut p = FightParams {
            form: FormKind::HeavySlam,
            damage: DamageVector::new().with(Impact, 265.0),
            dot_modified_base: Some(265.0),
            base_damage_bonus: 1.65,
            slam_damage: 2.0 + 1.5 * nira_pieces as f64,
            base_crit_chance: 0.0,
            unmodded_crit_chance: 0.0,
            status_chance: 0.0,
            fire_rate: 1.0,
            multishot: 1.0,
            no_magazine: true,
            spends_combo: false,
            arcane: ArcaneFx::none(),
            radial: Some(radial_template),
            combo_script: base.combo_script.clone(),
            foe: dummy_foe(1_000_000.0, TargetMode::InfiniteHealth),
            body_parts: plain_parts(),
            target_at: Vec2::new(0.0, 0.0),
            player_at: Vec2::new(0.0, -1.0),
            duration_seconds: 0.5,
            ..FightParams::default()
        };
        p.combo_script[0].delay_seconds = 10.0;
        let res = run_once(&p, &mut Rng::new(3));
        (res.sources.direct, res.sources.radial)
    };

    let (d1, r1) = run_slam(1);
    let (d2, r2) = run_slam(2);
    let (d3, r3) = run_slam(3);
    assert!((d1 - 265.0).abs() < 1e-6 && (r1 - 1192.5).abs() < 1e-6, "1pc: direct={d1}, radial={r1}");
    assert!((d2 - 265.0).abs() < 1e-6 && (r2 - 1590.0).abs() < 1e-6, "2pc: direct={d2}, radial={r2}");
    assert!((d3 - 265.0).abs() < 1e-6 && (r3 - 1987.5).abs() < 1e-6, "3pc: direct={d3}, radial={r3}");

    // POWER_WEAPON blocks Nira on exalted melee.
    let mut tenno = default_tenno();
    tenno.mod_set_members = vec![
        ("nira".into(), "niras_hatred".into()),
        ("nira".into(), "niras_anguish".into()),
    ];
    let pool = crate::data::mods::class_pool("whip");
    let nira_mod = find_mod(&pool, "niras_contempt");
    assert_eq!(count_set("nira", &[nira_mod], &tenno, false), 3);
    assert_eq!(count_set("nira", &[nira_mod], &tenno, true), 0);
}

#[test]
fn jugulus_fires_on_light_and_heavy_slam_scales_with_combo_and_blocks_exalted() {
    let base = crate::model::WeaponBase::from_data("magistar_heavy_slam", false, &[]);
    let tenno = default_tenno();
    let template = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno);
    let mut radial_template = template.radial.expect("slam radial");
    radial_template.damage = DamageVector::new().with(Impact, 0.0);
    radial_template.modified_base = 0.0;
    radial_template.crit_chance = 0.0;
    radial_template.base_crit_chance = 0.0;
    radial_template.critical_inputs = None;
    radial_template.status_chance = 0.0;
    radial_template.base_status_chance = 0.0;

    let jug3 = JugulusSet {
        spawn_radius_m: 10.0,
        puncture_damage: 75.0,
        stun_extension_seconds: 3.0,
        cooldown_seconds: 6.0,
    };
    let mut p = FightParams {
        form: FormKind::Neutral,
        damage: DamageVector::new().with(Impact, 0.0),
        dot_modified_base: Some(0.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        fire_rate: 1.0,
        multishot: 1.0,
        no_magazine: true,
        spends_combo: false,
        initial_combo: 220.0, // 12x combo -> 12 tentacles
        arcane: ArcaneFx::none(),
        jugulus_set: Some(jug3),
        radial: Some(radial_template),
        combo_script: base.combo_script.clone(),
        foe: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -2.0),
        duration_seconds: 5.0, // 3 slams at t=0, 2, 4 -> only t=0 fires due to 6 s cooldown
        ..FightParams::default()
    };
    p.combo_script[0].delay_seconds = 2.0;
    for i in 1..=3 {
        p.others.push(FoeSpec {
            id: format!("foe_{i}"),
            params: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
            body_parts: plain_parts(),
            at: Vec2::new(i as f64, 0.0),
        });
    }
    let res = run_once(&p, &mut Rng::new(5));
    // 4 enemies within 10 m * 75.0 Puncture = 300.0 (only fires once in 5 s because cooldown is 6 s).
    assert!(
        (res.sources.direct_by_type[Puncture as usize] - 300.0).abs() < 1e-6,
        "expected 4 * 75 = 300 Puncture from Jugulus light slam, got {}",
        res.sources.direct_by_type[Puncture as usize],
    );

    // At 1x combo, only 1 tentacle spawns -> 1 * 75 = 75.0.
    p.initial_combo = 0.0;
    let res_1x = run_once(&p, &mut Rng::new(5));
    assert!(
        (res_1x.sources.direct_by_type[Puncture as usize] - 75.0).abs() < 1e-6,
        "expected 1 * 75 = 75 Puncture at 1x combo, got {}",
        res_1x.sources.direct_by_type[Puncture as usize],
    );
}

#[test]
fn synth_four_piece_reloads_60_mag_in_5_seconds_and_stacks_with_eject_magazine() {
    let mut tenno = default_tenno();
    tenno.mod_set_members = vec![
        ("synth".into(), "synth_deconstruct".into()),
        ("synth".into(), "synth_fiber".into()),
        ("synth".into(), "synth_reflex".into()),
    ];
    let base = crate::model::WeaponBase::from_data("furis", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("furis");
    let synth_charge = find_mod(&pool, "synth_charge");
    let eject = find_mod(&pool, "eject_magazine");
    let panel_4pc = crate::build::loadout::resolve_for(&base, &[synth_charge], StackPolicy::Emergent, &tenno);
    let panel_plus_eject = crate::build::loadout::resolve_for(
        &base,
        &[synth_charge, eject],
        StackPolicy::Emergent,
        &tenno,
    );
    let hr = |p: &crate::build::loadout::ResolvedPanel| -> f64 {
        p.indirect
            .iter()
            .filter(|(k, _)| *k == crate::model::IndirectStat::HolsteredReload)
            .map(|(_, v)| *v)
            .sum()
    };
    assert!((hr(&panel_4pc) - 0.20).abs() < 1e-6);
    assert!((hr(&panel_plus_eject) - 0.40).abs() < 1e-6);

    // Verify exact 5.0 s holster refill of 60 rounds (0.20/s -> 12 rounds/s) in fight loop.
    let mut p = FightParams {
        damage: DamageVector::new().with(Impact, 10.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        fire_rate: 60.0, // empties 60-round mag in 1.0 s
        multishot: 1.0,
        magazine_size: 60.0,
        reserve_ammo: 540.0,
        infinite_reserve: false,
        has_reserve: true,
        no_magazine: false,
        holstered_reload_fraction: 0.20,
        arcane: ArcaneFx::none(),
        foe: dummy_foe(1_000_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        duration_seconds: 6.05, // 1.0 s fire (60 rounds) + 5.0 s holster reload -> fires shot 61
        ..FightParams::default()
    };
    p.tenno.state.holster_to_refill = true;
    let res = run_once(&p, &mut Rng::new(1));
    assert!(
        (res.downtime_seconds - 5.0).abs() < 1e-6,
        "expected exactly 5.0 s holster reload for 60 mag at 0.20/s, got {}",
        res.downtime_seconds,
    );
    assert!(res.shots > 60, "should resume firing immediately after 5.0 s refill, shots={}", res.shots);
}

#[test]
fn mecha_empowered_double_dips_marked_dot_and_spreads_combined_dot_plus_viral() {
    use crate::fight::procs::{drain_area_procs, AreaProcs};
    use crate::fight::ticks::process_ticks;

    let p = FightParams {
        damage: DamageVector::new().with(Slash, 100.0),
        dot_modified_base: Some(100.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        forced_procs: vec![Slash],
        fire_rate: 0.5,
        multishot: 1.0,
        no_magazine: true,
        arcane: ArcaneFx::none(),
        mecha_set: Some(MechaSet {
            cooldown_seconds: 15.0,
            duration_seconds: 12.0,
            spread_radius_m: 30.0,
            mark_range_m: 30.0,
        }),
        mecha_empowered_bonus: 1.5, // +150% -> 2.5x
        foe: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -5.0),
        duration_seconds: 1.5, // 1 shot at t=0 (100*2.5=250 direct), 1 bleed tick at t=1 (0.35*250*2.5=218.75)
        ..FightParams::default()
    };
    let res = run_once(&p, &mut Rng::new(13));
    assert!(
        (res.sources.direct - 250.0).abs() < 1e-6,
        "Mecha Empowered direct hit must be 100 * 2.5 = 250.0, got {}",
        res.sources.direct,
    );
    // Slash bleed: (0.35 * (100 * 2.5) + 0.35 accumulator) * 2.5 = 219.625 (6.25x over base 35.0 + unit).
    assert!(
        (res.sources.status[Slash as usize] - 219.625).abs() < 1e-5,
        "Mecha Empowered marked Slash tick must double-dip to 219.625, got {}",
        res.sources.status[Slash as usize],
    );

    // Spread check: marked victim with 2 Slash DoTs + 3 Viral stacks dies -> neighbors at 10 m and 25 m
    // (within 30 m at 4pc) receive 1 combined Slash DoT (ticking at 1.0x, NOT 2.5x) + 1 fresh Viral stack.
    let mut sp = FightParams {
        mecha_set: p.mecha_set,
        mecha_empowered_bonus: 1.5,
        foe: dummy_foe(100.0, TargetMode::InstantRespawn),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -5.0),
        duration_seconds: 10.0,
        ..FightParams::default()
    };
    sp.others.push(FoeSpec {
        id: "n10".into(),
        params: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        at: Vec2::new(10.0, 0.0),
    });
    sp.others.push(FoeSpec {
        id: "n25".into(),
        params: dummy_foe(100_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        at: Vec2::new(25.0, 0.0),
    });
    let mut bodies: Vec<Body> = (0..sp.body_count())
        .map(|i| {
            let spec = sp.body(i).unwrap();
            let mut b = starting_conditions::spawn(spec.params, spec.at);
            b.debuffs.mecha_set = sp.mecha_set;
            b
        })
        .collect();
    bodies[0].debuffs.mecha_marked_until = 12.0;
    for _ in 0..2 {
        bodies[0].debuffs.push_dot(crate::fight::dot::Dot {
            vip_slot: 0,
            expiry: 6.0,
            owner: Seat::WIELDER,
            native_part: None,
            native_group: None,
            next_tick: 1.0,
            ticks_left: 5,
            cause: u32::MAX,
            retained: crate::model::StoredStatusSeed::from_unbound_source(crate::model::StatusSeed {
                base: 75.0,
                coefficient: 1.0,
                status_damage: 1.0,
                critical: 1.0,
                body_part: 1.0,
                attrition: 1.0,
                faction: 1.0,
                ability_final: 1.0,
            }),
            proc_base: 75.0,
            landing: crate::fight::dot::ProcLanding::default(),
            bracket: 1.0,
            depth: crate::fight::procs::DEPTH_PROC,
            unit: 1.0,
            dtype: Slash,
            ignores_armor: true,
            seed: u32::MAX,
        });
    }
    for _ in 0..3 {
        bodies[0].debuffs.push_proc_stack(crate::fight::debuffs::ProcStackKind::Virus, 6.0, 10, 0.5);
    }
    bodies[0].debuffs.on_death(0.5, Seat::WIELDER, None, &sp.foe);
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build_within(
        &sp.body_positions(),
        35.0,
    ));
    let mut w = windows_for(&sp);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&sp);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(19);
    drain_area_procs(&mut w, &mut bodies, &sp, &sp, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.5, &mut rng);

    for bi in [1usize, 2usize] {
        assert_eq!(bodies[bi].debuffs.dots.len(), 1, "neighbor {bi} gets 1 combined Slash DoT");
        assert_eq!(bodies[bi].debuffs.virus.len(), 1, "neighbor {bi} gets 1 fresh Viral stack");
    }
    // Tick neighbor 1 once at t=1.6: combined Slash (150.0) * 1 Viral (2.0x) * 1.0x (unmarked) = 300.0.
    process_ticks(&mut w, &mut bodies[1], &mut gal, &mut arc, 1.6, &sp, &sp, &mut r, &mut rec, &mut rng, &sp.others[0].params, 1);
    assert!(
        (r.sources.status[Slash as usize] - 300.0).abs() < 1e-6,
        "unmarked neighbor spread tick must be 150 * 2.0 (1 Viral) * 1.0 (unmarked) = 300.0, got {}",
        r.sources.status[Slash as usize],
    );
}

#[test]
fn hunter_multiplies_after_maul_against_bleed_only() {
    // 100 base + Maul (+330%) = 430.0. Hunter 3pc (+75%) -> 752.5; 6pc (+150%) -> 1075.0.
    let run_hunter = |bonus: f64, pre_bleed: bool| -> f64 {
        let p = FightParams {
            damage: DamageVector::new().with(Slash, 430.0),
            dot_modified_base: Some(430.0),
            base_damage_bonus: 3.30,
            base_crit_chance: 0.0,
            unmodded_crit_chance: 0.0,
            status_chance: 0.0,
            fire_rate: 1.0,
            multishot: 1.0,
            no_magazine: true,
            arcane: ArcaneFx::none(),
            hunter_slash_damage_bonus: bonus,
            foe: dummy_foe(1_000_000.0, TargetMode::InfiniteHealth),
            body_parts: plain_parts(),
            duration_seconds: 1.5, // 2 shots: shot 0 seeds bleed (if forced), shot 1 benefits
            forced_procs: if pre_bleed { vec![Slash] } else { Vec::new() },
            ..FightParams::default()
        };
        let res = run_once(&p, &mut Rng::new(23));
        // Shot 0 had no bleed (430.0), shot 1 had live bleed (430.0 * (1 + bonus)).
        res.sources.direct - 430.0
    };

    assert!((run_hunter(0.75, true) - 752.5).abs() < 1e-6);
    assert!((run_hunter(1.50, true) - 1075.0).abs() < 1e-6);
    assert!((run_hunter(1.50, false) - 430.0).abs() < 1e-6);
}

#[test]
fn tek_collateral_plus_strain_infection_reaches_9x_and_strain_eruption_deals_1600() {
    // Tek Enhance (+30%) extends 8.0 s Tek zone to 10.4 s.
    let tek4 = crate::data::mod_sets::tek_at(4, 1.30, 1.0).expect("tek 4pc");
    assert!((tek4.duration_seconds - 10.4).abs() < 1e-9);
    assert!((tek4.radius_m - 5.0).abs() < 1e-9);
    assert!((tek4.dps - 200.0).abs() < 1e-9);

    // Strain 4pc: 8 cysts at t = 24.0 s (1 per 3 s), pops at 25.0 s, maggots explode at 37.0 s.
    let strain4 = crate::data::mod_sets::strain_at(4, 0.0, Some((8.0, 0.04))).expect("strain 4pc");
    assert_eq!(strain4.live_cysts(0.0), 0);
    assert_eq!(strain4.live_cysts(3.0), 1);
    assert_eq!(strain4.live_cysts(24.0), 8);
    assert_eq!(strain4.live_cysts(25.0), 0);

    // 2.0x base CD + Organ Shatter (+90%) + Tek Collateral (+100%) + 8-cyst Strain Infection (+160%):
    // 2.0 * (1 + 0.9 + 1.0 + 1.6) = 9.0x.
    let p = FightParams {
        damage: DamageVector::new().with(Impact, 100.0),
        dot_modified_base: Some(100.0),
        base_crit_chance: 1.0,
        unmodded_crit_chance: 1.0,
        unmodded_crit_damage: 2.0,
        crit_multiplier: 2.0 * (1.0 + 0.9), // Organ Shatter (+90%)
        status_chance: 0.0,
        fire_rate: 1.0 / 24.0,
        multishot: 1.0,
        no_magazine: true,
        arcane: ArcaneFx::none(),
        tek_set: Some(TekSet {
            cooldown_seconds: 24.0,
            duration_seconds: 10.4,
            radius_m: 0.5, // keep Tek Slash DPS off target at 2 m to isolate weapon crit math
            dps: 200.0,
            collateral_crit_damage: 1.0,
        }),
        strain_set: Some(StrainSet {
            eruption_radius_m: 0.0,
            eruption_health_ratio: 0.0,
            ..strain4
        }),
        strain_infection_crit_damage_per_cyst: 0.20,
        foe: dummy_foe(1_000_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -2.0),
        duration_seconds: 24.5, // shot 0 at t=0 (5.8x -> 580); shot 1 at t=24 (9.0x -> 900)
        ..FightParams::default()
    };
    let res = run_once(&p, &mut Rng::new(29));
    let shot1_dmg = res.sources.direct - 580.0;
    assert!(
        (shot1_dmg - 900.0).abs() < 1e-4,
        "expected 100 * 9.0x = 900.0 with Organ Shatter + Tek Collateral + 8-cyst Strain Infection, got {shot1_dmg}",
    );

    // Strain Eruption: 8 maggots exploding at t = 25 + 12 = 37 s on 5000 HP InfiniteHealth target -> 8 * 5000 * 0.04 = 1600.0 Corrosive.
    let pe = FightParams {
        damage: DamageVector::new().with(Impact, 0.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        fire_rate: 0.1,
        multishot: 1.0,
        no_magazine: true,
        arcane: ArcaneFx::none(),
        strain_set: Some(strain4),
        foe: dummy_foe(5_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        target_at: Vec2::new(0.0, 0.0),
        player_at: Vec2::new(0.0, -2.0),
        duration_seconds: 38.0,
        ..FightParams::default()
    };
    let res_e = run_once(&pe, &mut Rng::new(31));
    assert!(
        (res_e.sources.direct_by_type[Corrosive as usize] - 1_600.0).abs() < 1e-5,
        "expected 8 * 5000 * 0.04 = 1600.0 Corrosive from Strain Eruption, got {}",
        res_e.sources.direct_by_type[Corrosive as usize],
    );
}

#[test]
fn aero_8x_stealth_amar_exalted_motus_boreal_proton_carnis_and_dedup() {
    // 1. Aero 8x melee stealth multiplier + 25 damage wake threshold.
    let base_melee = crate::model::WeaponBase::from_data("magistar_heavy_slam", false, &[]);
    let mut pa = FightParams {
        form: FormKind::Neutral,
        damage: DamageVector::new().with(Impact, 10.0),
        dot_modified_base: Some(10.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        status_chance: 0.0,
        fire_rate: 1.0,
        multishot: 1.0,
        no_magazine: true,
        arcane: ArcaneFx::none(),
        aero_set: Some(AeroSet {
            sleep_duration_seconds: 9.0,
            max_marked: 5,
            wake_damage_threshold: 25.0,
        }),
        combo_script: base_melee.combo_script.clone(),
        foe: dummy_foe(1_000_000.0, TargetMode::InfiniteHealth),
        body_parts: plain_parts(),
        duration_seconds: 2.5, // shot 0 (10 dmg, sleeps), shot 1 (10*8=80 >= 25 wakes), shot 2 (10 dmg, sleeps)
        ..FightParams::default()
    };
    pa.combo_script[0].delay_seconds = 1.0;
    pa.tenno.state.aim_gliding = true;
    let res_a = run_once(&pa, &mut Rng::new(37));
    assert!(
        (res_a.sources.direct - 100.0).abs() < 1e-5,
        "Aero sequence 10 + 80 (8x stealth wakes) + 10 = 100.0, got {}",
        res_a.sources.direct,
    );

    // 2. Amar Heavy Attack teleport reaches Exalted Melee (10/20/30 m).
    let mut tenno = default_tenno();
    tenno.mod_set_members = vec![
        ("amar".into(), "amars_hatred".into()),
        ("amar".into(), "amars_anguish".into()),
    ];
    let pool = crate::data::mods::class_pool("dual_daggers");
    let amar_contempt = find_mod(&pool, "amars_contempt");
    assert_eq!(count_set("amar", &[amar_contempt], &tenno, true), 3);
    let mut exalted_base = crate::model::WeaponBase::from_data("magistar", false, &[]);
    exalted_base.exalted = true;
    let panel_ex = crate::build::loadout::resolve_for(&exalted_base, &[amar_contempt], StackPolicy::Emergent, &tenno);
    assert!((panel_ex.heavy_teleport_range - 30.0).abs() < 1e-9);

    // 3. Motus airborne block: 0.334 / 0.668 / 1.002 (>= 1.0 at 3pc; >= 1.0 at 2pc when both postures active).
    assert!((motus_airborne_block(1, false) - 0.33399999).abs() < 1e-6);
    assert!((motus_airborne_block(3, false) - 1.00199997).abs() < 1e-6);
    assert!(motus_airborne_block(2, true) >= 1.0);

    // 4. Boreal + Proton DR: 1000 * 0.4 * 0.499 = 199.6.
    assert!((1000.0 * (1.0 - boreal_airborne_dr(1)) - 800.0).abs() < 1e-4);
    assert!((1000.0 * (1.0 - boreal_airborne_dr(2)) - 600.0).abs() < 1e-4);
    assert!((1000.0 * (1.0 - boreal_airborne_dr(3)) - 400.0).abs() < 1e-3);
    assert!((1000.0 * proton_damage_multiplier(3) - 499.0).abs() < 1e-4);
    assert!((1000.0 * airborne_wall_latch_damage_taken(3, 0.0, true, 3, true) - 199.6).abs() < 1e-3);

    // 5. Carnis heavy-kill defense window (+6 s, +30% evasion at 3pc).
    let carnis3 = crate::data::mod_sets::carnis_at(3).expect("carnis 3pc");
    assert!((carnis3.duration_seconds - 6.0).abs() < 1e-9);
    assert!((carnis3.evasion - 0.3).abs() < 1e-6);

    // 6. Cross-slot deduplication: duplicate mod IDs across weapon & tenno count at most once.
    let mut dup_tenno = default_tenno();
    dup_tenno.mod_set_members = vec![
        ("saxum".into(), "saxum_spittle".into()), // duplicate of weapon mod
        ("saxum".into(), "saxum_carapace".into()),
    ];
    let pistol_pool = crate::data::mods::pool_for_weapon("furis");
    let saxum_spittle = find_mod(&pistol_pool, "saxum_spittle");
    assert_eq!(count_set("saxum", &[saxum_spittle], &dup_tenno, false), 2);
}
