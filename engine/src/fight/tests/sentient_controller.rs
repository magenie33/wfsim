// SPDX-License-Identifier: AGPL-3.0-or-later
//! TAU-HOKRA-01 controls 2–7.
use super::*;

fn fixture() -> (Foe, TargetState) {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    let mut foe = spec.target_params(1, false, false, TargetMode::InstantRespawn).unwrap();
    foe.base_health = 100_000.;
    foe.base_shield = 0.;
    foe.base_armor = 0.;
    foe.shield_recharge = None;
    let body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    (foe, body)
}

fn hit(body: &mut TargetState, foe: &Foe, ty: DamageType, amount: f64, reset: bool) -> Settled {
    let mit = DebuffState::default().mitigation(0., 1., 0., 0.);
    body.apply(amount, TypeShares::single(ty), false, 0., foe, false, &mit,
        WeaponDamageRules { resets_sentient_adaptation: reset, ..1.0.into() }, None)
}

#[test]
fn gates_limit_one_packet_and_respawn_restores_all_four() {
    let (foe, mut body) = fixture();
    for remaining in [89999., 74999., 64999., 44999.] {
        let result = hit(&mut body, &foe, DamageType::Heat, 1e8, false);
        assert!(!result.killed);
        assert_eq!(body.health, remaining);
    }
    assert!(hit(&mut body, &foe, DamageType::Heat, 1e8, false).killed);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 1000.);
    hit(&mut body, &foe, DamageType::Heat, 1e8, false);
    assert_eq!(body.health, 89999.);
}

#[test]
fn strict_threshold_and_reset_preserve_gate_progress() {
    let (foe, mut body) = fixture();
    body.health = 20_000.;
    body.max_health = 20_000.;
    for expected in [1000., 1000., 1., 50., 50., 50., 50., 50., 50., 50.] {
        assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, expected);
    }
    hit(&mut body, &foe, DamageType::Void, 1e6, true);
    assert_eq!(body.health, 14999.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 1000.);
    hit(&mut body, &foe, DamageType::Heat, 1000., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 50.);
}

#[test]
fn native_ties_shield_exemption_and_channel_accounting() {
    let (foe, mut body) = fixture();
    let vector = DamageVector::new().with(DamageType::Heat, 400.).with(DamageType::Cold, 300.)
        .with(DamageType::Electricity, 300.);
    let shares = TypeShares::of(&vector);
    let mit = DebuffState::default().mitigation(0., 1., 0., 0.);
    body.shield = 1300.;
    body.max_shield = 1300.;
    assert_eq!(body.apply(1000., shares, false, 0., &foe, false, &mit, 1., None).effective, 1300.);
    body.health = 90000.;
    hit(&mut body, &foe, DamageType::Impact, 1., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Cold, 1000., false).health, 75.);
    assert_eq!(hit(&mut body, &foe, DamageType::Electricity, 1000., false).health, 1500.);
    body.shield = 650.;
    let mut types = DamageVector::new();
    let mut record = Breakdown::default();
    let result = body.apply_with_types(1000., shares, false, 0., &foe, false, &mit, 1., Some(&mut record), &mut types);
    assert_eq!(result.health, 436.);
    assert_eq!(result.effective, 1086.);
    assert_eq!(body.gate_until, 0.);
    assert!((types.total() - result.effective).abs() < 1e-8);
    assert_eq!(record.portions().iter().map(|p| p.effective).sum::<f64>(), result.effective);
}

#[test]
fn persistent_resistance_exempts_finishers_and_melee_is_player_only() {
    let (mut foe, mut body) = fixture();
    assert_eq!(foe.melee_damage_multiplier(true), 1.);
    foe.persistent_spawn_squad = Some(1);
    assert_eq!(foe.melee_damage_multiplier(true), 0.5);
    assert_eq!(foe.melee_damage_multiplier(false), 1.);
    body.shield = 1000.;
    body.max_shield = 1000.;
    body.scaled_armor = 2700.;
    assert_eq!(hit(&mut body, &foe, DamageType::True, 350., false).health, 350.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).effective, 250.);
    assert_eq!(body.shield, 750.);
    assert_eq!(hit(&mut body, &foe, DamageType::Toxin, 8000., false).health, 100.);
    body.shield = 0.;
    assert_eq!(hit(&mut body, &foe, DamageType::Cinematic, 1000., false).health, 250.);
}

#[test]
fn void_extra_hit_resets_without_an_attractor_and_corrosion_adds_to_vip_limit() {
    let (foe, mut body) = fixture();
    let mut p = FightParams {
        abilities: super::void_attractor::xatas_whisper_abilities(),
        foe,
        ..flat_base()
    };
    p.squad.stack_cap_bonus.push(("corrosion".into(), 2.));
    let mut debuffs = DebuffState::default();
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut result = RunResult::default();
    let mut record = crate::record::Record::window(0., 1., 100, 0);
    let mut rng = Rng::new(37);
    let mit = debuffs.mitigation(0., 1., 0., 0.);
    hit(&mut body, &p.foe, DamageType::Heat, 1e6, false);
    assert_eq!(hit(&mut body, &p.foe, DamageType::Heat, 1000., false).health, 50.);
    p.base_status_chance = 0.;
    fire_extra_hits(Seat::WIELDER, 100., 1., 1., 1., ExtraHitTrigger::Direct, false, false, 1.,
        0., 0, &p.foe, false, &mut debuffs, &mut gal, &mut arc, &mut body, &p, &p, &mit,
        &mut result, &mut record, &mut rng);
    assert_eq!(result.procs, 0);
    assert_eq!(hit(&mut body, &p.foe, DamageType::Heat, 1000., false).health, 50.);
    p.base_status_chance = 1.;
    fire_extra_hits(Seat::WIELDER, 1e6, 1., 1., 1., ExtraHitTrigger::Direct, false, false, 1.,
        0., 0, &p.foe, false, &mut debuffs, &mut gal, &mut arc, &mut body, &p, &p, &mit,
        &mut result, &mut record, &mut rng);
    assert_eq!(body.health, 74999.);
    assert_eq!(result.procs, 1);
    assert!(debuffs.attractor.is_empty());
    assert_eq!(hit(&mut body, &p.foe, DamageType::Heat, 1000., false).health, 1000.);
    let scale = InstanceScale {
        extra_proc_seconds: 0., native_source: None, native_part: None, mb_live: 100.,
        crit_multiplier: 1., part_factor: 1., landing: ProcLanding::default(),
        attrition: 1., xh_bracket: 1., status_damage_live: 0.,
    };
    settle_procs(&[DamageType::Corrosive; 10], Seat::WIELDER, 0., 0, scale, &mut debuffs, &mut gal,
        &mut arc, &mut body, &p, &p, &mit, &mut result, &mut record, &mut rng, &p.foe, DEPTH_PROC);
    assert_eq!(debuffs.corrosion.len(), 6);
}

#[test]
fn named_proxy_critical_modifiers_distinguish_face_body_and_weakpoint() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    let parts = spec.aim_parts(&[("body", 0.), ("face", 0.), ("weakpoint", 1.)]).unwrap();
    let (foe, _) = fixture();
    let part = |i| foe.body_part_for_proxy(i, &parts).unwrap();
    assert_eq!(part(0).flat_crit_chance, 1.);
    assert!(part(0).is_weak_point && !part(0).is_head && part(0).radial_preserves_crit);
    assert_eq!(part(0).critical_damage(1., 2.), 4.);
    assert!(part(1).is_head && !part(1).radial_preserves_crit);
    assert_eq!(part(1).critical_damage(3., 2.), 4.);
    assert_eq!(part(2).critical_damage(1., 2.), 2.);
    assert!(foe.body_part_for_proxy(usize::MAX, &parts).is_none());
}

#[test]
fn direct_and_radial_packets_use_their_own_location_crit_rules() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    for (name, direct, radial) in [("weakpoint", 700., 2100.), ("face", 1200., 600.), ("body", 200., 600.)] {
        let (foe, _) = fixture();
        let p = FightParams {
            foe,
            damage: DamageVector::new().with(DamageType::Impact, 100.),
            dot_modified_base: Some(100.),
            body_parts: spec.aim_parts(&[(name, 1.)]).unwrap(),
            duration_seconds: 0.01,
            base_crit_chance: 1.,
            unmodded_crit_chance: 1.,
            crit_multiplier: 2.,
            radial: Some(radial_of(0., 1.)),
            ..flat_base()
        };
        let result = run_once(&p, &mut Rng::new(37));
        assert_eq!(result.sources.direct, direct, "{name}");
        assert_eq!(result.sources.radial, radial, "{name}");
    }
}

#[test]
fn a_duplicate_keeps_its_slot_and_reuses_history_until_a_new_type_wins() {
    let (foe, mut body) = fixture();
    hit(&mut body, &foe, DamageType::Heat, 1e6, false);
    hit(&mut body, &foe, DamageType::Heat, 1e6, false);
    hit(&mut body, &foe, DamageType::Impact, 2e4, false);
    assert_eq!(body.health, 64999.);
    assert_eq!(hit(&mut body, &foe, DamageType::Impact, 1000., false).health, 1000.);
    hit(&mut body, &foe, DamageType::Slash, 1e6, false);
    assert_eq!(hit(&mut body, &foe, DamageType::Slash, 1000., false).health, 100.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 100.);
}

#[test]
fn control_1_spawn_stats_squad_hp_shields_and_corrosive_armor_table() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    let rows: &[(u32, bool, f64, [f64; 4], f64)] = &[
        (70, false, 724_150., [543_113., 905_188., 1_448_300., 2_172_450.], 59_567.),
        (95, false, 1_050_622., [787_967., 1_313_278., 2_101_244., 3_151_866.], 86_279.),
        (100, false, 1_077_940., [808_455., 1_347_425., 2_155_880., 3_233_820.], 89_629.),
        (150, true, 3_300_385., [2_475_288., 4_125_480., 6_600_770., 9_901_156.], 302_905.),
        (170, true, 3_513_290., [2_634_968., 4_391_613., 7_026_580., 10_539_870.], 332_481.),
        (195, true, 3_762_405., [2_821_803., 4_703_005., 7_524_810., 11_287_216.], 368_249.),
        (200, true, 3_810_260., [2_857_693., 4_762_825., 7_620_520., 11_430_780.], 375_260.),
        (300, true, 4_664_860., [3_498_645., 5_831_075., 9_329_720., 13_994_580.], 507_706.),
        (9999, true, 26_856_250., [20_142_188., 33_570_316., 53_712_500., 80_568_752.], 7_003_374.),
    ];
    for &(level, sp, route_b_hp, squad_hps, shield) in rows {
        let mut route_b = spec.target_params(level, sp, false, TargetMode::InstantRespawn).unwrap();
        route_b.persistent_spawn_squad = None;
        assert!((route_b.max_health() - route_b_hp).abs() / route_b_hp < 1e-4, "Route B Lv {level} SP={sp}: got {}", route_b.max_health());
        assert_eq!(route_b.max_shield(), shield, "Shield Lv {level} SP={sp}");
        assert_eq!(route_b.armor(), 2700., "Armor Lv {level} SP={sp}");
        for (i, &want) in squad_hps.iter().enumerate() {
            let mut route_a = spec.target_params_in_squad(level, sp, false, TargetMode::InstantRespawn, (i + 1) as u32).unwrap();
            route_a.persistent_spawn_squad = Some((i + 1) as u32);
            assert!((route_a.max_health() - want).abs() / want < 1e-5,
                "Route A Lv {level} SP={sp} {}p: got {} want {want}", i + 1, route_a.max_health());
            assert_eq!(route_a.armor(), 2700.);
        }
    }
    let mit_for = |stacks: usize| {
        let mut d = DebuffState::default();
        for _ in 0..stacks {
            d.push_proc_stack(super::super::debuffs::ProcStackKind::Corrosion, 10., 14, 0.);
        }
        (2700. * d.mitigation(0., 1., 0., 0.).armor_multiplier).round()
    };
    assert_eq!(mit_for(0), 2700.);
    assert_eq!(mit_for(4), 1512.);
    assert_eq!(mit_for(6), 1188.);
    assert_eq!(mit_for(8), 864.);
    assert_eq!(mit_for(14), 0.);
}

#[test]
fn control_2_attenuation_absence_at_20hz_across_armor_states() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_sten").unwrap();
    for (sp, expected_2700, expected_1512, expected_0) in [
        (false, 5000., 16325., 50000.),
        (true, 1250., 4081., 12500.),
    ] {
        let foe = spec.target_params(300, sp, false, TargetMode::InstantRespawn).unwrap();
        let mut body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        body.shield = 0.;
        let mit = DebuffState::default().mitigation(0., 1., 0., 0.);
        let mut first = 0.;
        let mut last = 0.;
        for i in 0..20 {
            let s = body.apply(50_000., TypeShares::single(DamageType::Puncture), false, i as f64 * 0.05, &foe, false, &mit, 1., None);
            if i == 0 { first = s.health; }
            if i == 19 { last = s.health; }
        }
        assert_eq!(first, expected_2700);
        assert_eq!(last, first);
        let mut mit4 = DebuffState::default().mitigation(0., 1., 0., 0.);
        mit4.armor_multiplier = 0.56;
        assert_eq!(body.apply(50_000., TypeShares::single(DamageType::Puncture), false, 1., &foe, false, &mit4, 1., None).health, expected_1512);
        let mut mit0 = DebuffState::default().mitigation(0., 1., 0., 0.);
        mit0.armor_multiplier = 0.;
        assert_eq!(body.apply(50_000., TypeShares::single(DamageType::Puncture), false, 1.05, &foe, false, &mit0, 1., None).health, expected_0);
    }
}

#[test]
fn control_3_four_threshold_progression_and_fifth_type_exhaustion() {
    let (foe, mut body) = fixture();
    let packet = DamageVector::new().with(DamageType::Heat, 400.).with(DamageType::Cold, 300.).with(DamageType::Electricity, 300.);
    let shares = TypeShares::of(&packet);
    let mit = DebuffState::default().mitigation(0., 1., 0., 0.);
    body.shield = 1300.;
    body.max_shield = 1300.;
    assert_eq!(body.apply(1000., shares, false, 0., &foe, false, &mit, 1., None).effective, 1300.);
    body.health = 90000.;
    hit(&mut body, &foe, DamageType::Impact, 1., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Cold, 1000., false).health, 75.);
    assert_eq!(hit(&mut body, &foe, DamageType::Electricity, 1000., false).health, 1500.);
    body.health = 75000.;
    hit(&mut body, &foe, DamageType::Electricity, 1., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Electricity, 1000., false).health, 75.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 400. * 2.5);
    body.health = 65000.;
    hit(&mut body, &foe, DamageType::Heat, 1., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 100.);
    assert_eq!(hit(&mut body, &foe, DamageType::Cold, 1000., false).health, 75.);
    body.health = 45000.;
    hit(&mut body, &foe, DamageType::Slash, 1000., false);
    assert_eq!(hit(&mut body, &foe, DamageType::Slash, 1000., false).health, 100.);
    assert_eq!(hit(&mut body, &foe, DamageType::Impact, 2000., false).health, 2000.);
    assert_eq!(hit(&mut body, &foe, DamageType::Impact, 2000., false).health, 2000.);
    assert_eq!(hit(&mut body, &foe, DamageType::Cold, 1000., false).health, 75.);
}

#[test]
fn control_4_dot_single_dip_and_control_5_rearming_and_paracesis() {
    let (mut foe, _) = fixture();
    // Control 4: adapted Heat/Toxin/Electricity/Slash DoT single-dip vs Route B and Route A.
    for (persistent, heat_tick, tox_tick, elec_tick, bleed_tick) in [
        (None, 25., 13., 38., 350.),
        (Some(1), 6., 3., 9., 350.),
    ] {
        foe.persistent_spawn_squad = persistent;
        let mut body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        hit(&mut body, &foe, DamageType::Heat, 1e6, false);
        assert_eq!(hit(&mut body, &foe, DamageType::Heat, 500., false).health, heat_tick);
        body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        hit(&mut body, &foe, DamageType::Toxin, 1e6, false);
        assert_eq!(hit(&mut body, &foe, DamageType::Toxin, 500., false).health, tox_tick);
        body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
        hit(&mut body, &foe, DamageType::Electricity, 1e6, false);
        assert_eq!(hit(&mut body, &foe, DamageType::Electricity, 500., false).health, elec_tick);
        assert_eq!(hit(&mut body, &foe, DamageType::True, 350., false).health, bleed_tick);
    }
    // Control 5: clear at 50% HP keeps threshold_index=3; heal to 70% does not refire; <45% adapts slot 0 (95%).
    foe.persistent_spawn_squad = None;
    let mut body = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    for ty in [DamageType::Heat, DamageType::Cold, DamageType::Electricity] {
        hit(&mut body, &foe, ty, 1e6, false);
    }
    body.health = 50_000.;
    hit(&mut body, &foe, DamageType::Void, 1., true);
    body.health = 70_000.;
    hit(&mut body, &foe, DamageType::Heat, 10_000., false);
    assert_eq!(body.health, 60_000.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 1000.);
    hit(&mut body, &foe, DamageType::Heat, 20_000., false);
    assert_eq!(body.health, 44_999.);
    assert_eq!(hit(&mut body, &foe, DamageType::Heat, 1000., false).health, 50.);

    // Paracesis R40 carries Sentient + TauSentient +60% and resets adaptation.
    let base = crate::model::WeaponBase::from_data("paracesis", false, &[]);
    let resolved = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::BaseOnly);
    assert!(base.bespoke.as_ref().is_some_and(|b| b.resets_sentient_adaptation));
    let tau = resolved.faction_damage.iter().find(|(f, _)| *f == crate::model::Faction::TauSentient).map(|(_, v)| *v).unwrap_or(0.);
    let sent = resolved.faction_damage.iter().find(|(f, _)| *f == crate::model::Faction::Sentient).map(|(_, v)| *v).unwrap_or(0.);
    assert!((tau - 0.6).abs() < 1e-6 && (sent - 0.6).abs() < 1e-6);
}

#[test]
fn control_6_tausentient_mods_vip_viral_heat_fifo_and_cold_caps() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    let route_a = spec.target_params(170, true, false, TargetMode::InstantRespawn).unwrap();
    let route_b = spec.target_params(70, false, false, TargetMode::InstantRespawn).unwrap();
    assert!(route_a.status_immunities.contains(&DamageType::Viral));
    assert!(!route_b.status_immunities.contains(&DamageType::Viral));

    // Sacrificial solo (+33% = 1.33x) and 2/2 set (+41.25% each = 1.825x combined) match TauSentient.
    let mods = crate::data::mods::pool_for_weapon("skana");
    let sp = mods.iter().find(|m| m.id == "sacrificial_pressure").unwrap();
    let ss = mods.iter().find(|m| m.id == "sacrificial_steel").unwrap();
    let skana = crate::model::WeaponBase::from_data("skana", false, &[]);
    let r1 = crate::build::loadout::resolve(&skana, &[sp], crate::model::StackPolicy::BaseOnly);
    let tau1 = r1.faction_damage.iter().filter(|(f, _)| *f == crate::model::Faction::TauSentient).map(|(_, v)| *v).sum::<f64>();
    assert!((1. + tau1 - 1.33).abs() < 1e-4, "solo={}", 1. + tau1);
    let r2 = crate::build::loadout::resolve(&skana, &[sp, ss], crate::model::StackPolicy::BaseOnly);
    let tau2 = r2.faction_damage.iter().filter(|(f, _)| *f == crate::model::Faction::TauSentient).map(|(_, v)| *v).sum::<f64>();
    assert!((1. + tau2 - 1.825).abs() < 1e-4, "set={}", 1. + tau2);

    // VIP Heat 4-stack FIFO: [100, 200, 300, 400] + 50 -> [200, 300, 400, 50] = 950.
    let mut debuffs = DebuffState::default();
    let origin = dot::HeatOrigin {
        bracket: 1., depth: 0, unit: 0.5, proc_base: 1., source: None,
    };
    for &c in &[100., 200., 300., 400., 50.] {
        debuffs.apply_heat(0., c, 6., Some(4), origin);
    }
    let h = debuffs.heat.as_ref().unwrap();
    assert_eq!(h.stacks, 4);
    assert_eq!(h.value, 950.);

    // VIP Cold 4-stack crit damage +0.10..+0.25 and never freezes.
    let mut cold = DebuffState::default();
    for want in [0.10, 0.15, 0.20, 0.25, 0.25] {
        cold.apply_cold_proc(0., 1., false, route_b.stack_caps, route_b.cannot_be_frozen);
        assert!((cold.cold_cd_bonus(0.) - want).abs() < 1e-9);
        assert!(cold.frozen_until.is_none());
    }
}

#[test]
fn control_7_weakpoint_face_and_body_crit_matrix() {
    let spec = crate::data::enemies::all().into_iter().find(|e| e.id == "hokra_zef").unwrap();
    let eval_part = |part_name: &str, cc: f64, cd: f64, hs_bonus: f64, wp_dmg: f64, wp_cc: f64| {
        let mut foe = spec.target_params(1, false, false, TargetMode::InfiniteHealth).unwrap();
        foe.base_shield = 0.;
        foe.base_armor = 0.;
        foe.shield_recharge = None;
        foe.sentient_adaptation = None;
        let parts = spec.aim_parts(&[(part_name, 1.)]).unwrap();
        let p = FightParams {
            foe,
            damage: DamageVector::new().with(DamageType::Impact, 100.),
            dot_modified_base: Some(100.),
            body_parts: parts,
            duration_seconds: 0.01,
            base_crit_chance: cc,
            unmodded_crit_chance: cc,
            crit_multiplier: cd,
            headshot_damage_bonus: hs_bonus,
            weakpoint_damage: wp_dmg,
            weakpoint_crit_chance_relative: wp_cc,
            ..flat_base()
        };
        let mut total = 0.;
        let n = 4000;
        for seed in 1..=n {
            total += run_once(&p, &mut Rng::new(seed)).sources.direct;
        }
        total / n as f64
    };
    // Deterministic 100% CC cases (exact)
    assert!((eval_part("weakpoint", 1.0, 2.0, 0.0, 0.0, 0.0) - 700.).abs() < 1e-6);
    assert!((eval_part("face", 1.0, 2.0, 0.0, 0.0, 0.0) - 1200.).abs() < 1e-6);
    assert!((eval_part("body", 1.0, 2.0, 0.0, 0.0, 0.0) - 200.).abs() < 1e-6);
    // Deadhead +30% + Target Acquired +60% headshot multiplier (HEAD only, exact at 100% CC)
    assert!((eval_part("weakpoint", 1.0, 2.0, 0.9, 0.0, 0.0) - 700.).abs() < 1e-6);
    assert!((eval_part("face", 1.0, 2.0, 0.9, 0.0, 0.0) - 2280.).abs() < 1e-6);
    assert!((eval_part("body", 1.0, 2.0, 0.9, 0.0, 0.0) - 200.).abs() < 1e-6);
    // Stochastic 20% CC / 2x CD means within Monte Carlo tolerance
    assert!((eval_part("weakpoint", 0.2, 2.0, 0.0, 0.0, 0.0) - 460.).abs() < 15.);
    assert!((eval_part("face", 0.2, 2.0, 0.0, 0.0, 0.0) - 480.).abs() < 20.);
    assert!((eval_part("body", 0.2, 2.0, 0.0, 0.0, 0.0) - 120.).abs() < 8.);
    // Primary Acuity (+349.8% weakpoint dmg & CC; weakpoint uses 1.0x rate, head obeys measured M123 1.5x rate).
    assert!((eval_part("weakpoint", 0.2, 2.0, 0.0, 3.498, 3.498) - 3013.12).abs() < 80.);
    assert!((eval_part("face", 0.2, 2.0, 0.0, 3.498, 3.498) - 3051.39).abs() < 100.);
    assert!((eval_part("body", 0.2, 2.0, 0.0, 3.498, 3.498) - 120.).abs() < 8.);
}
