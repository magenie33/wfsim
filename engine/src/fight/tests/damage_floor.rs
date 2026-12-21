use super::*;

/// One impact hit of `amount` a second for ten seconds, crit and status off.
fn tiny(amount: f64, foe: Foe) -> FightParams {
    FightParams {
        damage: DamageVector::new().with(DamageType::Impact, amount),
        crit_multiplier: 1.0,
        base_crit_chance: 0.0,
        arcane: ArcaneFx::none(),
        body_parts: mono_body(1.0),
        foe,
        ..no_status()
    }
}

#[test]
fn sub_half_and_negative_hits_do_no_damage() {
    for amount in [0.3, -18., 40.] {
        for og in [0., 1000.] {
            let s = monte_carlo(&tiny(amount, frail_target(TargetMode::InfiniteHealth, 0., og)), 3, 7);
            assert_eq!(s.mean_effective_damage, amount.max(0.).round() * s.mean_shots);
        }
    }
}

#[test]
fn the_floor_never_breaks_an_immunity() {
    let mut foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    foe.type_mods.faction = crate::data::factions::Column::from_multipliers(&[(DamageType::Impact, 0.0)]);
    let s = monte_carlo(&tiny(40.0, foe), 3, 7);
    assert_eq!(s.mean_effective_damage, 0.0);
}

// U45-FLOOR-ROUNDING-DOT-BATCH-01, PoolScale and SubtractPools.
fn pools(armor: f64, og: f64, shield: f64, gate: bool) -> (Foe, TargetState, Mitigation) {
    let mut foe = frail_target(TargetMode::InstantRespawn, armor, og);
    foe.base_health = 500.;
    foe.base_shield = shield;
    foe.shield_gating_enabled = gate;
    foe.type_mods.faction = crate::data::factions::Column::from_multipliers(&[(DamageType::Puncture, 1.5)]);
    let state = TargetState::spawn(&foe, crate::rules::space::Vec2::ORIGIN);
    (foe, state, DebuffState::default().mitigation(0., 1., 0., 0.))
}

#[test]
fn pool_scale_armor_sweep_and_channel_guard() {
    use DamageType::*;
    let hit = |v: DamageVector, armor, multiplier| {
        let (foe, mut st, mut mit) = pools(armor, 0., 0., false);
        mit.virus_amp = multiplier;
        st.apply(v.total(), TypeShares::of(&v), false, 0., &foe, false, &mit, 1., None).health
    };
    let rifle = DamageVector::new().with(Impact, 4.5).with(Puncture, 4.5).with(Slash, 9.);
    for (armor, viral, expected) in [
        (0., 1., 20.), (300., 1., 14.), (937., 1., 10.), (2700., 1., 3.), (2700., 2., 4.),
    ] {
        assert_eq!(hit(rifle, armor, viral), expected);
    }
    for (types, amount, expected) in [
        (&[Impact][..], 5., 1.), (&[Impact, Puncture], 2.5, 2.),
        (&[Impact, Puncture, Slash], 55. / 32., 3.),
        (&[Impact, Puncture, Slash, Cold, Heat], 0.9375, 5.),
        (&[Impact], 0.4, 0.), (&[Impact], 0.6, 1.), (&[Cinematic], 5., 5.), (&[True], 0.4, 0.),
    ] {
        let v = types.iter().fold(DamageVector::new(), |v, &ty| v.with(ty, amount));
        assert_eq!(hit(v, 2700., 1.), expected);
    }
    for armor in [0., 2700.] {
        assert_eq!(hit(DamageVector::new().with(Impact, 4.), armor, 0.1), 0.);
    }
    assert_eq!(armor_channel(0.9375, 0.9, Impact).1, 0.9375);
    assert_eq!(armor_channel(1.40625, 0.9, Puncture).1, 1.);
}

#[test]
fn toxin_and_gated_slash_reach_armor_separately() {
    let v = DamageVector::new().with(DamageType::Slash, 40.).with(DamageType::Toxin, 20.);
    for (armor, bypass, gated) in [(300., 14., 15.), (2700., 2., 3.)] {
        let (foe, mut st, mit) = pools(armor, 0., 120., true);
        let apply = |st: &mut TargetState| st.apply(60., TypeShares::of(&v), false, 0., &foe, false, &mit, 1., None);
        assert_eq!(apply(&mut st).health, bypass);
        assert_eq!(st.shield, 80.);
        st.shield = 0.;
        st.gate_until = 0.1;
        assert_eq!(apply(&mut st).health, gated);
    }
}

#[test]
fn all_pools_round_each_packet_without_carry_or_healing() {
    for (og, sh) in [(0., 0.), (0., 120.), (100., 120.)] {
        for (amount, loss) in [
            (-18., 0.), (0.125, 0.), (0.3, 0.), (0.49, 0.), (0.5, 1.), (0.99, 1.), (1.49, 1.), (1.5, 2.),
        ] {
            let (foe, mut st, mit) = pools(0., og, sh, false);
            for _ in 0..10 {
                let s = st.apply(amount, TypeShares::single(DamageType::Impact), false, 0., &foe, false, &mit, 1., None);
                assert_eq!(s.contacted_damage(), loss);
            }
            assert_eq!(st.health + st.shield + st.overguard, 500. + og + sh - 10. * loss);
        }
    }
}

#[test]
fn spillover_uses_the_integer_remainder() {
    for (amount, og, sh, gate, hp) in [
        (0.4, 0., 0., false, 0.), (0.5, 0., 0., false, 1.),
        (0.4, 0., 1., false, 0.), (0.5, 0., 1., false, 0.),
        (120.4, 0., 120., false, 0.), (120.6, 0., 120., false, 1.),
        (120.4, 0., 120., true, 0.), (120.6, 0., 120., true, 0.),
        (220.4, 100., 120., false, 0.), (220.6, 100., 120., false, 1.),
    ] {
        let (foe, mut st, mit) = pools(0., og, sh, gate);
        st.health = if sh == 0. { 1. } else { 100. };
        let s = st.apply(amount, TypeShares::single(DamageType::Impact), false, 0., &foe, false, &mit, 1., None);
        assert_eq!(s.health, hp);
        assert_eq!(st.shield, if amount < 0.5 { sh } else { 0. });
        assert_eq!(st.overguard, 0.);
        assert_eq!(s.killed, sh == 0. && hp == 1.);
    }
}

#[test]
fn zero_loss_rolls_weapon_status_and_skips_conditional_extra_hit() {
    use crate::data::abilities::{resolve, AbilityPick, Caster};
    for (amount, procs) in [(0.3, 1), (1., 2)] {
        let mut p = tiny(amount, Foe::training_dummy());
        p.abilities = resolve(&[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }],
            &Caster::default(), "", "primary");
        p.status_chance = 1.;
        p.base_status_chance = 1.;
        p.duration_seconds = 0.1;
        let mut rec = crate::record::Record::window(0., 1., 100, 0);
        let r = run_once_traced(&p, &mut Rng::new(10), None, &mut rec);
        if amount < 0.5 {
            assert!(rec.events().iter().any(|e| matches!(&e.kind,
                crate::record::Kind::Damage(d) if d.effective == 0. && d.origin == crate::record::Origin::Own)));
        }
        assert_eq!(r.procs, procs);
        assert_eq!(r.hits, procs);
    }
}

#[test]
fn negative_multiplier_requires_a_forced_proc_and_cannot_heal() {
    for forced in [false, true] {
        let mut p = tiny(-18., Foe::training_dummy());
        if forced { p.forced_procs = vec![DamageType::Impact]; }
        p.duration_seconds = 0.1;
        let r = run_once(&p, &mut Rng::new(3));
        assert_eq!(r.hits, u32::from(forced));
        assert_eq!(r.procs, u32::from(forced));
        assert_eq!(r.effective_damage(), 0.);
    }
}

#[test]
fn positive_sub_half_damage_notifies_the_recipient() {
    let mut rec = crate::record::Record::off();
    rec.damage_callbacks = Some(Vec::new());
    let (foe, mut st, mit) = pools(0., 0., 0., false);
    let hit = st.apply(0.4, TypeShares::single(DamageType::Impact), false, 0., &foe, false, &mit, 1., None);
    ledger::settle(&mut RunResult::default(), &mut rec, 0., Seat::WIELDER, 0, || DamageType::Impact,
        PopKind::Direct, None, hit, None, ledger::Clock::Hit, Default::default);
    let events = rec.damage_callbacks.unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].shield, events[0].health), (0., 0.));
}
