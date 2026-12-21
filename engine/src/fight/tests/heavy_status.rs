use super::*;

fn stored_dot(dtype: DamageType, ticks_left: u32, frozen: f64) -> Dot {
    Dot {
        vip_slot: 0, expiry: f64::INFINITY, proc_base: 0.0, native_part: None,
        native_group: None,
        owner: Seat::WIELDER, cause: u32::MAX, seed: u32::MAX,
        next_tick: 1.0, ticks_left, retained: crate::model::StoredStatusSeed::supplied(frozen), landing: ProcLanding::default(), bracket: 1.0,
        depth: DEPTH_PROC, unit: 0.0,
        dtype, ignores_armor: dtype == DamageType::Slash,
    }
}

#[test]
fn cashout_takes_only_pending_ticks_and_removes_them() {
    let p = FightParams::default();
    let mut db = DebuffState::default();
    db.push_dot(stored_dot(DamageType::Slash, 3, 10.0));
    db.push_dot(stored_dot(DamageType::Toxin, 2, 20.0));
    db.push_dot(stored_dot(DamageType::Electricity, 4, 30.0));
    db.push_dot(stored_dot(DamageType::Gas, 1, 40.0));
    db.heat = Some(HeatEntity { proc_base: 0.0, born: 0.0, expiry: 6.0, next_tick: 4.0,
        value: 50.0, bracket: 1.0, depth: DEPTH_PROC, unit: 0.0, recent: Vec::new(), stacks: 1 });
    let w = windows_for(&p);
    let got = db.take_status_damage(&p, &w, 0.0);
    assert_eq!(got.get(DamageType::Cinematic), 30.0);
    assert_eq!(got.get(DamageType::Toxin), 40.0);
    assert_eq!(got.get(DamageType::Electricity), 120.0);
    assert_eq!(got.get(DamageType::Gas), 40.0);
    assert_eq!(got.get(DamageType::Heat), 150.0);
    assert!(db.dots.is_empty() && db.heat.is_none());
    assert_eq!(db.take_status_damage(&p, &w, 0.0).total(), 0.0);
}

#[test]
fn consolidated_cashout_counts_one_accumulator_per_future_tick() {
    let p = FightParams::default();
    let mut db = DebuffState::default();
    let mut first = stored_dot(DamageType::Electricity, 2, 10.0);
    first.unit = 0.5;
    let mut last = stored_dot(DamageType::Electricity, 4, 20.0);
    last.unit = 0.5;
    db.push_dot(first);
    db.push_dot(last);
    assert_eq!(db.take_status_damage(&p, &windows_for(&p), 0.0).total(), 102.0);
}

#[test]
fn mixed_status_cashout_uses_the_latest_landing_for_every_pending_tick() {
    let p = FightParams::default();
    for dtype in [DamageType::Electricity, DamageType::Gas] {
        for last_head in [false, true] {
            let mut db = DebuffState::default();
            for (ticks, seed, head) in [(2, 10.0, !last_head), (4, 20.0, last_head)] {
                let mut d = stored_dot(dtype, ticks, seed);
                d.unit = 0.5;
                d.landing = ProcLanding { factor: if head { 1.8 } else { 1.0 }, head, weak_point: head };
                db.push_dot(d);
            }
            let expected = 102.0 * if last_head { 1.8 } else { 1.0 };
            assert!((db.take_status_damage(&p, &windows_for(&p), 0.0).total() - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn cinematic_fraction_of_one_cashout_bypasses_armour() {
    let mut p = FightParams::default();
    p.foe.base_armor = 2700.0;
    p.foe.base_health = 10000.0;
    p.foe.base_shield = 0.0;
    let mut target = TargetState::spawn(&p.foe, p.target_at);
    let mitigation = DebuffState::default().mitigation(0.0, 1.0, 0.0, 0.0);
    let damage = DamageVector::new().with(DamageType::Cinematic, 100.0).with(DamageType::Heat, 100.0);
    let mut by_type = DamageVector::new();
    let got = target.apply_with_types(200.0, TypeShares::of(&damage), false, 0.0, &p.foe,
        false, &mitigation, 1.0, None, &mut by_type);
    let expected = 110.;
    let heat = f64::from(100_f32 * (1. - 0.9_f32));
    assert!((got.effective - expected).abs() < 1e-8, "{} != {expected}", got.effective);
    assert!((by_type.get(DamageType::Cinematic) - expected * 100. / (100. + heat)).abs() < 1e-8);
    assert!((by_type.get(DamageType::Heat) - expected * heat / (100. + heat)).abs() < 1e-8);
    assert!((by_type.total() - got.effective).abs() < 1e-8);
}

#[test]
fn typed_cashout_accounting_preserves_pool_and_attenuation_totals() {
    for (overguard, shield, capped) in [(0.0, 0.0, false), (0.0, 100.0, false), (50.0, 100.0, false), (50.0, 100.0, true)] {
        let mut p = FightParams::default();
        p.foe.base_armor = 2700.0;
        p.foe.base_health = 1000.0;
        p.foe.base_overguard = overguard;
        p.foe.base_shield = shield;
        if capped { p.foe.attenuation = Some(crate::target::Attenuation::Budget { instance_fraction: 0.1, dps_fraction: 1.0 }); }
        let mut plain = TargetState::spawn(&p.foe, p.target_at);
        let mut typed = plain.clone();
        let mitigation = DebuffState::default().mitigation(0.0, 1.0, 0.0, 0.0);
        let damage = DamageVector::new().with(DamageType::Cinematic, 100.0).with(DamageType::Heat, 100.0).with(DamageType::Toxin, 100.0);
        let expected = plain.apply(300.0, TypeShares::of(&damage), false, 0.0, &p.foe, false, &mitigation, 1.0, None);
        let mut by_type = DamageVector::new();
        let got = typed.apply_with_types(300.0, TypeShares::of(&damage), false, 0.0, &p.foe, false, &mitigation, 1.0, None, &mut by_type);
        assert_eq!(got.effective, expected.effective);
        assert!((by_type.total() - got.effective).abs() < 1e-8, "{overguard}/{shield}/{capped}: {} != {}", by_type.total(), got.effective);
    }
}

#[test]
fn heavy_kill_duration_grant_refreshes_and_expires() {
    let p = FightParams { heavy_status: Some(crate::model::HeavyStatusSpec {
        detonate: true, duration_bonus: 0.3, duration_seconds: 30.0, initial_active: false,
    }), ..FightParams::default() };
    let mut arc = ArcRuntime::init(&p);
    assert_eq!(arc.status_duration(&p, 0.0), 1.0);
    arc.heavy_kill(&p, 2.0);
    assert_eq!(arc.status_duration(&p, 2.0), 1.3);
    arc.heavy_kill(&p, 20.0);
    assert_eq!(arc.status_duration(&p, 40.0), 1.3);
    assert_eq!(arc.status_duration(&p, 50.0), 1.0);
}

#[test]
fn heavy_duration_card_config_replay_and_denial_agree() {
    let mut p = FightParams { heavy_status: Some(crate::model::HeavyStatusSpec {
        detonate: true, duration_bonus: 0.3, duration_seconds: 30.0, initial_active: false,
    }), ..FightParams::default() };
    let mut config = BuffConfig::new();
    config.insert("heavy_status_duration".to_string(), (1, true));
    p.apply_buff_config(&config);
    assert_eq!(ArcRuntime::init(&p).status_duration(&p, 1000.0), 1.3);
    let rep = replay(&p, 5, 3);
    let index = rep.buffs_of(0).iter().position(|b| b.id == "heavy_status_duration").unwrap();
    assert_eq!(rep.frames[0].stacks_of(0)[index], 1);
    p.deny_buff_triggers(&["melee_kill".to_string()]);
    assert!(!p.buff_roster().iter().any(|b| b.id == "heavy_status_duration"));
    assert_eq!(ArcRuntime::init(&p).status_duration(&p, 0.0), 1.0);
    assert!(p.heavy_status.unwrap().detonate);
}

#[test]
fn harmony_heavy_cashes_its_own_proc_before_the_next_attack() {
    let base = crate::model::WeaponBase::from_data("harmony_heavy", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let arena = crate::arena::Arena::training(0.9);
    let mut p = FightParams::for_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none(), || panel.clone());
    p.base_crit_chance = 0.0;
    if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_chance(p.base_crit_chance, p.unmodded_crit_chance); }
    p.status_chance = 0.0;
    p.target_at = p.player_at;
    p.combo_script.iter_mut().for_each(|h| { h.windup_seconds = 0.0; h.hit_delay_seconds = Some(0.0); });
    let with = run_once(&p, &mut Rng::new(7));
    p.target_at = crate::rules::space::Vec2::new(0.0, 1.0);
    p.others = (1..=2).map(|i| crate::formation::FoeSpec {
        id: format!("other{i}"), params: Foe::training_dummy(), body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(f64::from(i) * 0.3, 1.0),
    }).collect();
    let crowd = run_once(&p, &mut Rng::new(7));
    assert!(crowd.dot_ticks > with.dot_ticks, "follow-through bodies must detonate their own procs");
    p.others.clear();
    p.heavy_status = None;
    let without = run_once(&p, &mut Rng::new(7));
    assert!(with.total_damage() > without.total_damage(), "cashout={}, plain={}", with.total_damage(), without.total_damage());
}

#[test]
fn ledger_specialization_preserves_all_four_paths() {
    for (og, shield, capped) in [
        (0.0, 0.0, false),
        (0.0, 100.0, false),
        (50.0, 100.0, false),
        (50.0, 100.0, true),
    ] {
        let mut p = FightParams::default();
        p.foe.base_health = 1000.0;
        p.foe.base_armor = 2700.0;
        p.foe.base_overguard = og;
        p.foe.base_shield = shield;

        if capped {
            p.foe.attenuation =
                Some(crate::target::Attenuation::Budget {
                    instance_fraction: 0.1,
                    dps_fraction: 1.0,
                });
        }

        let damage = DamageVector::new()
            .with(DamageType::Heat, 100.0)
            .with(DamageType::Toxin, 100.0)
            .with(DamageType::Cinematic, 100.0);

        let mit = DebuffState::default()
            .mitigation(0.0, 1.0, 0.0, 0.0);

        let mut a = TargetState::spawn(&p.foe, p.target_at);
        let mut b = a.clone();
        let mut c = a.clone();
        let mut d = a.clone();

        let mut lb = Breakdown::default();
        let mut ld = Breakdown::default();
        let mut vc = DamageVector::new();
        let mut vd = DamageVector::new();

        for raw in [
            -1.0_f64, 0.0, 0.5, 1.0,
            100.0_f64.next_down(),
            100.0,
            100.0_f64.next_up(),
            300.0, 10000.0,
        ] {
            let sa = a.apply(
                raw, TypeShares::of(&damage), false, 0.0,
                &p.foe, false, &mit, 1.0, None,
            );
            let sb = b.apply(
                raw, TypeShares::of(&damage), false, 0.0,
                &p.foe, false, &mit, 1.0, Some(&mut lb),
            );
            let sc = c.apply_with_types(
                raw, TypeShares::of(&damage), false, 0.0,
                &p.foe, false, &mit, 1.0, None, &mut vc,
            );
            let sd = d.apply_with_types(
                raw, TypeShares::of(&damage), false, 0.0,
                &p.foe, false, &mit, 1.0,
                Some(&mut ld), &mut vd,
            );

            for s in [sb, sc, sd] {
                assert_eq!(sa, s);
                assert_eq!(
                    [
                        sa.raw, sa.effective, sa.health,
                        sa.overkill, sa.spilled,
                        sa.virus_stack_health,
                        sa.armor_left_health,
                    ].map(f64::to_bits),
                    [
                        s.raw, s.effective, s.health,
                        s.overkill, s.spilled,
                        s.virus_stack_health,
                        s.armor_left_health,
                    ].map(f64::to_bits),
                );
            }

            for other in [&b, &c, &d] {
                assert_eq!(
                    [
                        a.overguard, a.shield, a.health,
                        a.gate_until, a.scaled_armor,
                        a.atten_window_damage,
                    ].map(f64::to_bits),
                    [
                        other.overguard, other.shield,
                        other.health, other.gate_until,
                        other.scaled_armor,
                        other.atten_window_damage,
                    ].map(f64::to_bits),
                );
                assert_eq!(a.generation, other.generation);
            }

            assert_eq!(lb, ld);

            for ty in DamageType::ALL {
                assert_eq!(
                    vc.get(ty).to_bits(),
                    vd.get(ty).to_bits(),
                    "type={ty:?} raw={raw}",
                );
            }
        }
    }
}
