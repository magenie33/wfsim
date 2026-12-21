use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::space::Vec2;

fn magazine(rounds: f64) -> FightParams {
    let pool = crate::data::mods::class_pool("shotgun");
    let card = pool.iter().find(|m| m.id == "clip_delegation").unwrap();
    let base = WeaponBase::from_data("sobek", true, &[]);
    let panel = crate::build::loadout::resolve(&base, &[card], StackPolicy::AssumedMax);
    assert_eq!(panel.stacking_buffs.len(), 2);
    FightParams {
        stacking_buffs: panel.stacking_buffs,
        magazine_size: rounds,
        reserve_ammo: rounds,
        infinite_reserve: false,
        reload_seconds: 1.0,
        duration_seconds: 60.0,
        target_at: Vec2::new(0., 10.),
        body_parts: mono_body(1.0),
        ..no_status()
    }
}

fn after_reload(p: &FightParams, expected: u16) -> RunResult {
    let result = run_once(p, &mut Rng::new(123));
    assert_eq!(result.reloads, 1);
    let trace = replay(p, 123, 120);
    let index = trace.buffs_of(0).iter().position(|b| b.id == "clip_delegation").unwrap();
    assert_eq!(trace.frames.last().unwrap().stacks_of(0)[index], expected);
    result
}

#[test]
fn misses_clear_the_opening_bonus_even_when_shells_load() {
    let mut p = magazine(4.);
    p.range_m = 1.;
    let mut cfg = BuffConfig::new();
    cfg.insert("clip_delegation".into(), (15, false));
    p.apply_buff_config(&cfg);
    assert!(p.stacking_buffs.iter().all(|b| b.initial_stacks == 15));
    let result = after_reload(&p, 0);
    assert_eq!(result.shots, 8);
    assert_eq!(result.effective_damage(), 0.);
}

#[test]
fn twenty_pellets_passing_through_two_bodies_earn_one_stack() {
    let mut p = magazine(1.);
    p.multishot = 20.;
    p.base_multishot = 20.;
    p.punch_through_m = 5.;
    p.others.push(crate::formation::FoeSpec {
        id: "second".into(),
        params: Foe::training_dummy(),
        body_parts: mono_body(1.0),
        at: Vec2::new(0., 11.),
    });
    let result = after_reload(&p, 1);
    assert_eq!(result.shots, 2);
    assert!(result.taken.by_body().0[1] > 0.);
    // Each base pellet rolls its own fractional multishot on the second pull.
    assert!((40..=60).contains(&result.pellets));
}

#[test]
fn fifteen_landed_shots_spending_six_rounds_grant_fifteen_stacks() {
    let mut p = magazine(6.);
    p.ammo_efficiency_applies = true;
    p.arcane = ArcaneFx { ammo_efficiency: 0.6, ..ArcaneFx::none() };
    let result = after_reload(&p, 15);
    assert_eq!(result.shots, 30);
    assert!((result.ammo_spent - 12.).abs() < 1e-8);
}

#[test]
fn a_twenty_shot_magazine_caps_at_fifteen() {
    assert_eq!(after_reload(&magazine(20.), 15).shots, 40);
}

#[test]
fn a_second_refill_without_hits_clears_both_grants() {
    let p = magazine(20.);
    let (_, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(123), &crate::record::Record::off(), &None);
    me.ammo.landed_shots_this_magazine.extend(1..=15);
    for expected in [15, 0] {
        magazine_refilled(&p, &mut me.ammo, &mut RunResult::default(), &mut me.buff_stacks,
            &mut me.rs_armed, &mut me.opening_closed, true, Some(true));
        assert!(me.ammo.landed_shots_this_magazine.is_empty());
        assert!(me.buff_stacks.iter().all(|s| s.stacks == expected));
    }
}
