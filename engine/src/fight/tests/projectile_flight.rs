//! A SHOT THAT FLIES ARRIVES `gap / speed` AFTER THE PULL (docs/MECHANICS.md
//! §"Projectile flight") — its damage, the buffs its hit triggers and the kill
//! it makes are all stamped at the landing, and the trigger does not wait for
//! it. A shot that does not fly lands inside its own pull, as it always did.
use super::*;
use crate::record::{Kind, Origin};
use crate::rules::space::{Vec2, CONTACT_RANGE_M};

/// `weapon` with `mods`, against a dummy standing `gap_m` from the muzzle.
fn fight(weapon: &str, mods: &[&str], gap_m: f64) -> FightParams {
    let base = crate::model::WeaponBase::from_data(weapon, true, &[]);
    let pool = crate::data::mods::pool_for_weapon(weapon);
    let refs: Vec<_> = mods
        .iter()
        .map(|id| pool.iter().find(|m| m.id == *id).expect("the mod fits"))
        .collect();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(3.0);
    arena.target_at = Vec2::new(0.0, CONTACT_RANGE_M + gap_m);
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    // NOTHING MISSES: a cone at range would drop pellets and with them the
    // one-hit-per-pull pairing these tests read.
    p.spread = None;
    p
}

/// The pulls, and the aimed body's direct hits, in time order.
fn timeline(p: &FightParams) -> (Vec<f64>, Vec<f64>) {
    let rec = record(p, 1, 0.0, p.duration_seconds, 100_000, 0);
    let (mut pulls, mut hits) = (Vec::new(), Vec::new());
    for e in rec.events() {
        match &e.kind {
            Kind::Strike { .. } => pulls.push(e.t),
            Kind::Damage(d) if d.origin == Origin::Own && !d.radial && e.subject == Some(0) => {
                hits.push(e.t)
            }
            _ => {}
        }
    }
    (pulls, hits)
}

fn assert_lands_after(p: &FightParams, flight: f64) {
    let (pulls, hits) = timeline(p);
    let arriving = pulls.iter().filter(|&&t| t + flight < p.duration_seconds).count();
    assert_eq!(hits.len(), arriving, "one hit per pull that arrives inside the fight");
    for (pull, hit) in pulls.iter().zip(&hits) {
        assert!((hit - pull - flight).abs() < 1e-9, "pulled {pull}, landed {hit}, flight {flight}");
    }
}

/// THE BOLTOR at 17 m: 85 m/s is 0.2 s in the air, and the pulls go on at the
/// weapon's own cadence meanwhile.
#[test]
fn a_projectile_lands_the_gap_over_its_speed_after_the_pull() {
    let p = fight("boltor", &[], 17.0);
    assert_eq!(p.projectile_speed_mps, Some(85.0));
    assert_lands_after(&p, 0.2);
    let (pulls, _) = timeline(&p);
    assert!((pulls[1] - pulls[0] - 1.0 / p.fire_rate).abs() < 1e-9, "the trigger does not wait");
}

/// …AND A PROJECTILE SPEED BONUS SHORTENS THE FLIGHT: Terminal Velocity's
/// +60% flies the same 17 m at 136 m/s.
#[test]
fn a_projectile_speed_bonus_pays_through_the_flight() {
    let p = fight("boltor", &["terminal_velocity"], 17.0);
    assert!((p.projectile_speed_mps.unwrap() - 85.0 * 1.6).abs() < 1e-9);
    assert_lands_after(&p, 17.0 / (85.0 * 1.6));
}

/// A HIT-SCAN WEAPON lands inside its own pull at any range, and a projectile
/// at contact has nothing to fly.
#[test]
fn hitscan_and_point_blank_land_at_the_pull() {
    let hitscan = fight("braton_prime", &[], 17.0);
    assert_eq!(hitscan.projectile_speed_mps, None);
    assert_lands_after(&hitscan, 0.0);
    assert_lands_after(&fight("boltor", &[], 0.0), 0.0);
}

#[test]
fn spatial_delayed_contacts_ignore_planar_aim_at_settlement() {
    let mut p = fight("boltor", &[], 5.0 - CONTACT_RANGE_M);
    let input = serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false))
        .unwrap();
    let scene = crate::scene::Scene::new(input, 1)
        .unwrap()
        .with_shooting_policy(Some(0.0), 0.0);
    p.scene_3d = Some(std::sync::Arc::new(scene));
    p.multishot = 3.0;
    p.status_chance = 1.0;
    let settle = |p: &FightParams| {
        let mut rec = crate::record::Record::window(0.0, p.duration_seconds, 10_000, 0);
        let mut rng = Rng::new(7);
        let result = run_once_traced(p, &mut rng, None, &mut rec);
        (result, rec, rng.state())
    };
    let (baseline, baseline_rec, baseline_rng) = settle(&p);
    assert!(baseline.procs > 0);
    let events = baseline_rec.events();
    assert!(events.iter().any(|event| {
        matches!(&event.kind, Kind::Damage(d) if d.origin == Origin::Own && !d.radial)
            && events.iter().any(|pull| {
                Some(pull.id) == event.cause
                    && matches!(pull.kind, Kind::Strike { .. })
                    && pull.t < event.t
            })
    }));

    // Change the planar aim while keeping the prepared spatial ray and contacts fixed.
    p.aim_at = Some(Vec2::new(6.0, 5.0));
    assert!(p.off_axis_deg() > 0.0);
    let (off_axis, off_axis_rec, off_axis_rng) = settle(&p);
    assert_eq!(off_axis_rec.events().len(), events.len());
    for (actual, expected) in off_axis_rec.events().iter().zip(events) {
        let (mut actual, mut expected) = (actual.clone(), expected.clone());
        if let (Kind::Damage(a), Kind::Damage(b)) = (&mut actual.kind, &mut expected.kind) {
            // Untracked status expiries are NaN. Compare their payloads bit for bit.
            let bits = |d: &mut crate::record::Damage| std::mem::take(&mut d.debuffs)
                .into_iter().map(|(n, t)| (n, t.to_bits())).collect::<Vec<_>>();
            assert_eq!(bits(a), bits(b));
        }
        assert_eq!(actual, expected);
    }
    assert_eq!(off_axis.pellets, baseline.pellets);
    assert_eq!(off_axis.procs, baseline.procs);
    assert_eq!(off_axis.effective_damage().to_bits(), baseline.effective_damage().to_bits());
    assert_eq!(off_axis_rng, baseline_rng);

    p.scene_3d = None;
    let (planar, _, _) = settle(&p);
    assert!(planar.shots > 0);
    assert_eq!(planar.effective_damage(), 0.0);
}

/// A HEADSHOT-TRIGGERED BUFF OPENS AT THE LANDING. A +100% fire-rate window on
/// a weak-point hit: at contact the second pull is already quick; at 42.5 m
/// (0.5 s of flight) every pull before the first round arrives keeps the base
/// cadence, and the first one after it takes the buff.
#[test]
fn a_headshot_buff_opens_when_the_round_arrives() {
    let with_window = |gap_m: f64| {
        let mut p = fight("boltor", &[], gap_m);
        p.body_parts = all_head();
        p.stacking_buffs = vec![crate::model::StackingBuff {
            id: "on_headshot_fire_rate",
            trigger: crate::model::BuffTrigger::Headshot,
            grant: crate::model::BuffGrant::FireRate,
            chance: 1.0,
            decay: crate::model::BuffDecay::LoseOneAndReset,
            per_stack: p.fire_rate,
            max_stacks: 1,
            duration: 100.0,
            initial_stacks: 0,
            stacks_per_trigger: 1,
            per_shell: false,
            per_landed_shot: false,
            cleared_by: crate::model::ClearedBy::Nothing,
            precombat: false,
        }];
        p
    };
    let p = with_window(0.0);
    let (slow, quick) = (1.0 / p.fire_rate, 0.5 / p.fire_rate);
    let (pulls, _) = timeline(&p);
    assert!((pulls[1] - pulls[0] - quick).abs() < 1e-9, "at contact: {pulls:?}");

    let (pulls, hits) = timeline(&with_window(42.5));
    assert!((hits[0] - 0.5).abs() < 1e-9, "the first round lands at 0.5 s: {hits:?}");
    for w in pulls.windows(2).take_while(|w| w[0] < hits[0]) {
        assert!((w[1] - w[0] - slow).abs() < 1e-9, "no window before the landing: {pulls:?}");
    }
    let first_after = pulls.iter().position(|&t| t >= hits[0]).expect("a pull after it");
    let gap = pulls[first_after + 1] - pulls[first_after];
    assert!((gap - quick).abs() < 1e-9, "the window is open from the landing on: {pulls:?}");
}

/// THE KILL TIME IS THE LANDING TIME: a one-hit target at 17 m dies 0.2 s
/// after the first pull, not at it.
#[test]
fn a_kill_is_made_when_the_round_arrives() {
    let mut p = fight("boltor", &[], 17.0);
    p.foe.mode = TargetMode::InstantRespawn;
    let at = run_once(&p, &mut Rng::new(1)).first_kill_at.expect("a kill");
    assert!((at - 0.2).abs() < 1e-9, "killed at {at}");
}

/// AN ON-KILL PUNCH THROUGH GRANT (Ripper Rounds' shape) REACHES THE ROUNDS
/// PULLED AFTER THE KILL LANDS. A frail target at 17 m (0.2 s of flight) with a
/// dummy 3 m behind it: a round pulled while the killing one flew leaves the
/// muzzle without the metres and stops in the target, and the first pull after
/// the kill lands is the first to reach the body behind.
#[test]
fn an_on_kill_punch_through_window_opens_at_the_landing() {
    let mut p = fight("boltor", &[], 17.0);
    assert_eq!(p.punch_through_m, 0.0);
    p.foe = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    p.body_parts = mono_body(1.0);
    p.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: mono_body(1.0),
        at: Vec2::new(p.target_at.x, p.target_at.y + 3.0),
    }];
    p.stacking_buffs = vec![crate::model::StackingBuff {
        id: "on_kill_punch_through",
        trigger: crate::model::BuffTrigger::Kill,
        grant: crate::model::BuffGrant::PunchThrough,
        chance: 1.0,
        decay: crate::model::BuffDecay::LoseOneAndReset,
        per_stack: 3.0,
        max_stacks: 1,
        duration: 7.0,
        initial_stacks: 0,
        stacks_per_trigger: 1,
        per_shell: false,
        per_landed_shot: false,
        cleared_by: crate::model::ClearedBy::Nothing,
        precombat: false,
    }];
    p.duration_seconds = 2.0;
    let rec = record(&p, Rng::new(1).state(), 0.0, p.duration_seconds, 100_000, 0);
    let kill = run_once(&p, &mut Rng::new(1)).first_kill_at.expect("the target dies");
    let (mut pulls, mut reached) = (Vec::new(), None);
    for e in rec.events() {
        match &e.kind {
            Kind::Strike { .. } => pulls.push(e.t),
            Kind::Damage(d) if d.origin == Origin::PunchThrough && e.subject == Some(1) => {
                reached.get_or_insert(e.t);
            }
            _ => {}
        }
    }
    let pulled_before = pulls.iter().filter(|&&t| t < kill && t > kill - 0.2).count();
    assert!(pulled_before > 0, "a round is pulled while the killing one flies: {kill} {pulls:?}");
    let first_after = pulls.iter().copied().find(|&t| t >= kill).expect("a pull after the kill");
    let reached = reached.expect("the window reaches the body behind");
    assert!(
        (reached - (first_after + 0.2)).abs() < 1e-9,
        "the first round through is the first pulled after the kill at {kill}:          landed {reached}, pulls {pulls:?}"
    );
}
