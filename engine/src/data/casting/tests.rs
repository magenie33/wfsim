use super::*;
use crate::data::apl::{Rule, When};

const SLING: f64 = TRANSFERENCE_SECONDS + CHAINED_SLING_SECONDS;
const SLING_TRIP: Action = Action::Operator {
    sling: true,
    ability: false,
    ability2: false,
    slam: false,
    finisher: false,
    tauron: false,
};

fn rule(action: Action, when: When) -> Rule {
    Rule { action, when }
}
fn cast(id: &str) -> Action {
    Action::Cast { ability: id.into() }
}

/// A frame at `strength` and `duration`, Warcry picked, in `school`, fighting
/// with a `slot` weapon that `summoned_by` summons.
#[allow(clippy::too_many_arguments)]
fn frame(apl: Vec<Rule>, strength: f64, duration: f64, school: &str, summoned_by: Option<&str>, slot: &'static str, arcanes: CastArcanes, augments: &[&str]) -> Arc<FrameSpec> {
    let picks = [AbilityPick { id: "warcry", duration_seconds: Some(20.0), element: None, strength: None }];
    let caster = Caster { strength, duration, augments, ..Default::default() };
    let assumed = abilities::resolve(&picks, &caster, "claws", slot);
    Arc::new(spec(&Apl(apl), &caster, &picks, &assumed, school, summoned_by, "claws", slot, &arcanes))
}

/// THE FRAME'S TURNS OVER `seconds`, one every `step` — the shot loop's
/// cadence — with `kills(t)` made by then. The windows and the busy time.
fn drive(spec: &Arc<FrameSpec>, seconds: f64, step: f64, kills: impl Fn(f64) -> u32) -> (Vec<ActiveAbility>, f64, FrameRuntime) {
    let live = Arc::new(Mutex::new(spec.opening()));
    let mut rt = FrameRuntime::new(spec.clone(), live.clone());
    let (mut t, mut busy) = (0.0, 0.0);
    while t < seconds {
        let after = rt.act_all(t, kills(t));
        busy += after - t;
        t = after + step;
    }
    let windows = live.lock().expect("one thread").clone();
    (windows, busy, rt)
}

fn casts(w: &[ActiveAbility]) -> Vec<&ActiveAbility> {
    w.iter().filter(|a| a.id == "warcry" && a.starts_at_seconds.is_finite()).collect()
}

fn fire_rate(a: &ActiveAbility) -> f64 {
    a.effects
        .iter()
        .find_map(|e| match e {
            abilities::AbilityEffect::FireRate(v) => Some(*v),
            _ => None,
        })
        .expect("warcry grants attack speed")
}

/// **A CAST LASTS THE CARD'S DURATION TIMES THE FRAME'S** — 20 s at 150% is
/// 30 s, whatever the pick typed — and IS RECAST ONLY ONCE IT IS DOWN.
#[test]
fn a_cast_lasts_the_builds_duration_and_is_recast_when_down() {
    let f = frame(vec![rule(cast("warcry"), When::Always)], 1.0, 1.5, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let (w, busy, _) = drive(&f, 100.0, 0.1, |_| 0);
    let c = casts(&w);
    assert!((c[0].ends_at_seconds - c[0].starts_at_seconds - 30.0).abs() < 1e-9, "{:?}", c[0]);
    for pair in c.windows(2) {
        assert!(pair[1].starts_at_seconds >= pair[0].ends_at_seconds - 1e-9, "not before it lapsed: {pair:?}");
        assert!(pair[1].starts_at_seconds - pair[0].ends_at_seconds < 0.2, "at the first turn after: {pair:?}");
    }
    assert!(busy > 0.0, "each cast rooted the frame");
}

/// **A MELEE KILL LENGTHENS THE WINDOW, AND THE RECAST WAITS FOR IT** — Eternal
/// War moves the lapse, so the next cast is later than the bare window, and
/// never past double the window.
#[test]
fn eternal_war_moves_the_recast() {
    let rules = || vec![rule(cast("warcry"), When::Always)];
    let bare = frame(rules(), 1.0, 1.0, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let grown = frame(rules(), 1.0, 1.0, "vazarin", None, "melee", CastArcanes::NONE, &["eternal_war"]);
    let one_a_second = |t: f64| t as u32;
    let (b, _, _) = drive(&bare, 60.0, 0.1, one_a_second);
    let (g, _, _) = drive(&grown, 60.0, 0.1, one_a_second);
    let (b, g) = (casts(&b), casts(&g));
    assert!(g[1].starts_at_seconds > b[1].starts_at_seconds + 5.0, "{} vs {}", g[1].starts_at_seconds, b[1].starts_at_seconds);
    assert!(g[0].ends_at_seconds <= g[0].starts_at_seconds + 40.0 + 1e-9, "capped at double: {:?}", g[0]);
    // …and a gun's kills are not melee kills.
    let gun = frame(rules(), 1.0, 1.0, "vazarin", None, "primary", CastArcanes::NONE, &["eternal_war"]);
    let (p, _, _) = drive(&gun, 60.0, 0.1, one_a_second);
    assert!((casts(&p)[1].starts_at_seconds - b[1].starts_at_seconds).abs() < 1e-9);
}

/// **A CAST SNAPSHOTS THE STRENGTH OF ITS INSTANT** (M105): cast inside Sling
/// Strength's window, Warcry keeps the +40% after the window lapses.
#[test]
fn a_cast_keeps_the_strength_it_was_cast_at() {
    let f = frame(
        vec![rule(SLING_TRIP, When::Once), rule(cast("warcry"), When::Always)],
        1.0, 1.0, "madurai", None, "melee", CastArcanes::NONE, &[],
    );
    let (w, _, _) = drive(&f, 25.0, 0.1, |_| 0);
    let first = casts(&w)[0];
    assert!((first.starts_at_seconds - SLING).abs() < 1e-9, "after the trip");
    assert!((first.snapshot_strength - 1.4).abs() < 1e-9);
    let plain = frame(vec![rule(cast("warcry"), When::Always)], 1.0, 1.0, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let (p, _, _) = drive(&plain, 5.0, 0.1, |_| 0);
    assert!((fire_rate(first) - fire_rate(casts(&p)[0]) * 1.4).abs() < 1e-9);
    assert!(first.live_at(SLING + 19.9), "the sling lapsed at {}, the snapshot did not", SLING + 20.0);
}

/// **AN EXALTED WEAPON IS THE STRENGTH ITS SUMMONING READ** — and a sling after
/// the summon earns the claws nothing; one the list never casts was out before
/// the fight, at the frame's own.
#[test]
fn the_summon_snapshots_the_strength_of_its_cast() {
    let at = |rules: Vec<Rule>| frame(rules, 2.0, 1.0, "madurai", Some("hysteria"), "melee", CastArcanes::NONE, &[]).summon();
    let (sling, hysteria) = (rule(SLING_TRIP, When::Once), rule(cast("hysteria"), When::Always));
    let before = at(vec![sling.clone(), hysteria.clone()]);
    assert_eq!(before.at_seconds, SLING);
    assert!((before.strength - 2.4).abs() < 1e-9);
    assert!((at(vec![hysteria, sling]).strength - 2.0).abs() < 1e-9);
    assert_eq!(at(vec![]), Summon { at_seconds: f64::NEG_INFINITY, strength: 2.0 });
}

/// **RECAST FOR STRENGTH, BUT ONLY WITH EVERY STACK IN** — Molt Augmented
/// climbing kill by kill does not recast Warcry at one stack; at the cap it
/// recasts once for the higher snapshot, and not again.
#[test]
fn strength_gain_waits_for_full_stacks() {
    let molt = CastArcanes { per_kill: Some((0.0024, 250, 0)), ..CastArcanes::NONE };
    let f = frame(vec![rule(cast("warcry"), When::StrengthGain)], 1.0, 10.0, "vazarin", None, "melee", molt, &[]);
    // 5 kills a second: full at 50 s, inside the first 200 s window.
    let (w, _, _) = drive(&f, 100.0, 0.1, |t| (t * 5.0) as u32);
    let c = casts(&w);
    assert_eq!(c.len(), 2, "one at the buzzer, one at the cap: {:?}", c.iter().map(|a| a.starts_at_seconds).collect::<Vec<_>>());
    assert!((c[1].starts_at_seconds - 50.0).abs() < 0.2);
    assert!((c[1].snapshot_strength - 1.6).abs() < 1e-9);
    assert!(c[0].ends_at_seconds <= c[1].starts_at_seconds + 1e-9, "the recast replaced the running one");
    // …and a frame with no stacking source never recasts early.
    let plain = frame(vec![rule(cast("warcry"), When::StrengthGain)], 1.0, 10.0, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let (p, _, _) = drive(&plain, 100.0, 0.1, |t| (t * 5.0) as u32);
    assert_eq!(casts(&p).len(), 1);
}

/// **MOLT AUGMENTED'S KILLS REACH THE NEXT SNAPSHOT** — the fight adds a stack
/// a kill on top of the ones it opened with.
#[test]
fn molt_augmented_kills_reach_the_next_cast() {
    let molt = CastArcanes { per_kill: Some((0.0024, 250, 50)), ..CastArcanes::NONE };
    let f = frame(vec![rule(cast("warcry"), When::Always)], 1.12, 1.0, "vazarin", None, "melee", molt, &[]);
    let (w, _, rt) = drive(&f, 25.0, 0.1, |t| if t >= 10.0 { 100 } else { 0 });
    let c = casts(&w);
    assert!((c[0].snapshot_strength - 1.12).abs() < 1e-9);
    assert!((c[1].snapshot_strength - 1.36).abs() < 1e-9, "{}", c[1].snapshot_strength);
    assert!((rt.strength_now(0.0, 1000) - 1.6).abs() < 1e-9, "capped at 250 stacks");
}

/// **MOLT VIGOR IS SPENT BY THE NEXT CAST, AND ONLY AN OPERATOR ABILITY ARMS
/// IT** — a sling alone does not (W`Molt_Vigor`).
#[test]
fn molt_vigor_is_armed_by_an_operator_ability_and_spent_once() {
    let vigor = CastArcanes { after_operator_ability: 0.45, ..CastArcanes::NONE };
    let at = |trip: Action| {
        frame(vec![rule(trip, When::Once), rule(cast("hysteria"), When::Always)], 1.0, 1.0, "madurai", Some("hysteria"), "melee", vigor.clone(), &[])
            .summon()
            .strength
    };
    assert!(
        (at(Action::Operator { sling: false, ability: true, ability2: false, slam: false, finisher: false, tauron: false }) - 1.45).abs()
            < 1e-9
    );
    assert!(
        (at(Action::Operator { sling: true, ability: true, ability2: false, slam: false, finisher: false, tauron: false }) - 1.85).abs()
            < 1e-9,
        "both, one trip"
    );
    assert!((at(SLING_TRIP) - 1.4).abs() < 1e-9, "a sling arms nothing");
}

/// **POWER RAMP: EACH CAST ARMS THE NEXT, AND A REPEAT DROPS IT TO ZERO AND
/// ARMS NOTHING** (M105).
#[test]
fn power_ramp_stacks_across_casts_and_a_repeat_empties_it() {
    let ramp = CastArcanes { per_cast_stack: Some((0.09, 4)), ..CastArcanes::NONE };
    let at = |rules: Vec<Rule>| frame(rules, 1.0, 1.0, "vazarin", Some("hysteria"), "melee", ramp.clone(), &[]).summon().strength;
    let (wc, hy) = (rule(cast("warcry"), When::Once), rule(cast("hysteria"), When::Always));
    assert!((at(vec![wc.clone(), hy.clone()]) - 1.09).abs() < 1e-9);
    assert!((at(vec![wc.clone(), wc, hy]) - 1.0).abs() < 1e-9);
}

/// A TRIP THAT EARNS NOTHING STILL COSTS ITS TIME, once.
#[test]
fn a_trip_that_earns_nothing_costs_its_time_once() {
    let f = frame(vec![rule(SLING_TRIP, When::Always)], 1.0, 1.0, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let (_, busy, _) = drive(&f, 60.0, 0.1, |_| 0);
    assert!((busy - SLING).abs() < 1e-9);
}

/// AN ABILITY THE LIST NEVER NAMES IS ASSUMED UP, untouched, and costs nothing.
#[test]
fn an_ability_the_list_never_names_is_assumed_up() {
    let f = frame(vec![], 1.0, 1.0, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    assert!(!f.needed());
    assert_eq!(f.opening(), f.assumed);
}

/// `remains<N` RE-DOES IT N SECONDS EARLY, so a sling's window never lapses —
/// and the overlap is a refresh, not a second +40%.
#[test]
fn a_lead_keeps_the_window_up_and_a_refresh_does_not_stack() {
    let f = frame(
        vec![rule(SLING_TRIP, When::BuffRemainsUnder { ability: "sling_strength".into(), seconds: SLING + 0.2 })],
        1.0, 1.0, "madurai", None, "melee", CastArcanes::NONE, &[],
    );
    let (_, _, rt) = drive(&f, 60.0, 0.1, |_| 0);
    for t in [SLING + 0.05, 25.0, 45.0, 59.0] {
        assert!((rt.strength_now(t, 0) - 1.4).abs() < 1e-9, "at {t}: {}", rt.strength_now(t, 0));
    }
}

/// **EVERY CAST IS COUNTED ONCE FOR THE FIGHT** — what an "On Ability Cast"
/// pile is paid from (`BuffTrigger::AbilityCast`). Warcry at 30 s over 100 s
/// is four casts, and asking again before another is zero.
#[test]
fn the_fight_is_told_each_cast_once() {
    let f = frame(vec![rule(cast("warcry"), When::Always)], 1.0, 1.5, "vazarin", None, "melee", CastArcanes::NONE, &[]);
    let (w, _, mut rt) = drive(&f, 100.0, 0.1, |_| 0);
    assert_eq!(rt.take_casts() as usize, casts(&w).len());
    assert_eq!(casts(&w).len(), 4);
    assert_eq!(rt.take_casts(), 0, "a cast is paid once");
}

fn op(sling: bool, ability: bool, ability2: bool, slam: bool, finisher: bool, tauron: bool) -> Action {
    Action::Operator { sling, ability, ability2, slam, finisher, tauron }
}

#[test]
fn madurai_power_transfer_void_strike_cooldown_and_void_fuel() {
    let f = frame(
        vec![rule(op(false, true, false, false, false, false), When::Always)],
        1.0,
        1.0,
        "madurai",
        None,
        "primary",
        CastArcanes::NONE,
        &[],
    );
    let (w, _, rt) = drive(&f, 50.0, 0.25, |_| 0);
    let vs: Vec<&ActiveAbility> = w.iter().filter(|a| a.id == "void_strike").collect();
    assert_eq!(vs.len(), 2, "Void Strike fires at t=0 and again after its 40 s cooldown");
    assert!(
        vs[1].starts_at_seconds - vs[0].starts_at_seconds >= 39.5,
        "40 s cooldown enforced: {:?} -> {:?}",
        vs[0].starts_at_seconds,
        vs[1].starts_at_seconds
    );
    let t_live = vs[0].starts_at_seconds + 1.0;
    assert!((abilities::base_damage_at(&w, t_live) - 10.0).abs() < 1e-9);
    assert!((abilities::additive_ammo_efficiency_at(&w, t_live) - 0.40).abs() < 1e-9);
    assert!((abilities::base_damage_at(&w, vs[0].ends_at_seconds + 0.5)).abs() < 1e-9);
    // Power Transfer grants +50% casting speed bonus for 20 s on return.
    assert!((rt.casting_speed_now(t_live) - 0.5).abs() < 1e-9);
}

#[test]
fn naramon_lethal_levitation_opening_slam_and_killers_rush() {
    let picks = [];
    let caster = Caster::default();
    let apl = Apl(vec![rule(op(false, false, true, true, true, false), When::Once)]);
    let sp = Arc::new(
        spec(&apl, &caster, &picks, &[], "naramon", None, "sword", "melee", &CastArcanes::NONE)
            .with_operator_context(None, 5),
    );
    let (w, _, _) = drive(&sp, 10.0, 0.25, |_| 0);
    let t = 2.0;
    assert!((abilities::base_damage_at(&w, t) - 2.0).abs() < 1e-9, "capped at 4 stacks = +200%");
    assert!((abilities::combo_count_chance_at(&w, t) - 1.0).abs() < 1e-9);
    assert!((abilities::modded_crit_at(&w, t) - 0.5).abs() < 1e-9);
}

#[test]
fn zenurik_hardened_wellspring_temporal_shot_and_sequential_spectral_pages() {
    let picks = [AbilityPick { id: "warcry", duration_seconds: Some(2.0), element: None, strength: None }];
    let caster = Caster { strength: 1.0, duration: 0.1, ..Default::default() };
    let assumed = abilities::resolve(&picks, &caster, "claws", "melee");
    let apl = Apl(vec![
        rule(op(false, true, true, false, false, true), When::Once),
        rule(cast("warcry"), When::Always),
    ]);
    let sp = Arc::new(spec(&apl, &caster, &picks, &assumed, "zenurik", None, "claws", "melee", &CastArcanes::NONE));
    let (w, _, _) = drive(&sp, 80.0, 0.2, |_| 0);
    let t_live = tauron_strike_seconds("zenurik") + 0.5;
    assert!((abilities::marked_headshot_at(&w, t_live) - 2.0).abs() < 1e-9);

    let c = casts(&w);
    assert!(c.len() >= 5, "expected at least 5 casts to exhaust 4 Spectral Pages: got {}", c.len());
    // Casts 1..=4 each consume ONE page (+50% Strength, +50% Duration, +50% Cast Speed),
    // never stacking multiple pages simultaneously. Cast 5 has no pages left.
    assert!((c[0].snapshot_strength - 1.70).abs() < 1e-9, "1.0 + 0.20 Wellspring + 0.50 page 1");
    assert!((c[1].snapshot_strength - 1.70).abs() < 1e-9, "page 2 does not stack with page 1");
    assert!((c[4].snapshot_strength - 1.0).abs() < 1e-9, "after 4 pages and Wellspring, back to 1.0: {}", c[4].snapshot_strength);
}

#[test]
fn zid_an_artifact_arcanes_fire_on_their_verified_triggers() {
    let run_arcane = |arcane: &str, slot: &'static str, action: Action, enemies: u32| {
        let apl = Apl(vec![rule(action, When::Once)]);
        let sp = Arc::new(
            spec(&apl, &Caster::default(), &[], &[], "madurai", None, "pistol", slot, &CastArcanes::NONE)
                .with_operator_context(Some(arcane), enemies),
        );
        drive(&sp, 15.0, 0.5, |_| 0)
    };

    // Zid-an Asheir: +6%/hit modded Status Chance up to +300% for 30 s.
    let (w_ash, _, _) = run_arcane("zid_an_asheir", "secondary", op(false, false, false, false, false, true), 10);
    assert!((abilities::modded_status_at(&w_ash, 6.0) - 0.60).abs() < 1e-9);

    // Zid-an Haras: +48% additive ammo efficiency starting 5 s AFTER Tauron Strike cast.
    let (w_har, _, _) = run_arcane("zid_an_haras", "primary", op(false, false, false, false, false, true), 1);
    assert_eq!(abilities::additive_ammo_efficiency_at(&w_har, 3.0), 0.0, "not active before 5 s delay");
    assert!((abilities::additive_ammo_efficiency_at(&w_har, 6.0) - 0.48).abs() < 1e-9);

    // Zid-an Osbok: Void Sling emits 30% current Overguard strip.
    let (_, _, mut rt_osb) = run_arcane("zid_an_osbok", "primary", op(true, false, false, false, false, false), 1);
    let ev_osb = rt_osb.take_operator_events();
    assert!(ev_osb.iter().any(|e| matches!(e, OperatorEvent::OverguardStrip { current_fraction } if (*current_fraction - 0.30).abs() < 1e-9)));

    // Zid-an Sek-eel: Tauron Strike emits 30 s Cloak.
    let (_, _, mut rt_sek) = run_arcane("zid_an_sek_eel", "melee", op(false, false, false, false, false, true), 1);
    let ev_sek = rt_sek.take_operator_events();
    assert!(ev_sek.iter().any(|e| matches!(e, OperatorEvent::Cloak { until } if *until > 30.0)));

    // Zid-an Uskos: uncombined Heat on Secondary only.
    let (w_usk_sec, _, _) = run_arcane("zid_an_uskos", "secondary", op(false, false, false, false, false, true), 10);
    assert!(
        w_usk_sec.iter().any(|a| a.id == "zid_an_uskos"
            && a.effects.iter().any(|e| matches!(e, abilities::AbilityEffect::AddElement(crate::rules::damage::DamageType::Heat, v, false) if (*v - 0.24).abs() < 1e-9))),
        "10 kills * 2.4% = +24% uncombined Heat on secondary"
    );
    let (w_usk_pri, _, _) = run_arcane("zid_an_uskos", "primary", op(false, false, false, false, false, true), 10);
    assert!(!w_usk_pri.iter().any(|a| a.id == "zid_an_uskos"), "primary receives no Uskos Heat");
}

#[test]
fn resupply_recast_waits_for_its_own_clock() {
    let picks = [AbilityPick { id: "resupply", duration_seconds: None, element: Some("heat"), strength: None }];
    let caster = Caster::default();
    let assumed = abilities::resolve(&picks, &caster, "rifle", "primary");
    let apl = Apl(vec![rule(cast("resupply"), When::Once), rule(cast("resupply"), When::Once)]);
    let spec = Arc::new(spec(&apl, &caster, &picks, &assumed, "", None, "rifle", "primary", &CastArcanes::default()));
    let mut rt = FrameRuntime::new(spec.clone(), Arc::new(Mutex::new(spec.opening())));
    assert!(rt.act(0.0, 0).is_some());
    assert!(rt.act(0.34, 0).is_none());
    assert!(rt.act(0.35, 0).is_some());
    assert_eq!(rt.take_casts(), 2);
}
