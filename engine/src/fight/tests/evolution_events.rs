// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::data::{abilities::{AbilityPick, Caster}, apl::{Action, Apl, Rule, When}, casting, tenno::IncomingHit};
use crate::model::{CastArcanes, StackPolicy, WeaponBase};

fn perk(id: &str, evo: &str) -> FightParams {
    let base = WeaponBase::from_data(id, true, &[evo]);
    let panel = crate::build::loadout::resolve(&base, &[], StackPolicy::Emergent);
    let mut p = flat_base();
    p.bespoke = panel.bespoke;
    p.tenno.shield = 100.;
    p.tenno.overguard = 0.;
    p.tenno.armor = 0.;
    p.duration_seconds = 4.;
    p
}

fn hit(at: f64, damage: f64) -> IncomingHit {
    IncomingHit { at, damage, damage_types: None, projectile: false, blocking: false,
        ally_distance_m: None, source_body: None, windup_seconds: 0. }
}

fn run(p: &FightParams) -> RunResult {
    run_once(p, &mut Rng::new(7))
}

#[test]
fn incoming_breaks_only_fire_on_pool_transitions() {
    let mut p = perk("lex", "lex_hoplite_virtue");
    let bare = run(&p).sources.direct;
    p.tenno.incoming_hits.push(hit(0., 99.));
    assert_eq!(run(&p).sources.direct, bare);
    p.tenno.incoming_hits.push(hit(0.1, 1.));
    assert!(run(&p).sources.direct > bare);
    let mut arc = ArcRuntime::init(&p);
    arc.incoming_damage(&p, 1., 100.);
    arc.incoming_damage(&p, 5., 1.);
    assert!(arc.evolution_damage(&p, 8.99) > 0.);
    assert_eq!(arc.evolution_damage(&p, 9.), 0.);
    let mut p = perk("cestra", "cestra_steadfast_grit");
    p.tenno.overguard = 5.;
    let mut arc = ArcRuntime::init(&p);
    arc.incoming_damage(&p, 1., 5.);
    assert_eq!(arc.evolution.crit(&p, 6.), 3.);
    assert_eq!(arc.evolution.crit(&p, 7.), 1.);
    arc.incoming_damage(&p, 8., 100.);
    assert_eq!(arc.evolution.crit(&p, 8.), 3.);
}

#[test]
fn finite_ammo_counts_live_neighbours_and_packs() {
    let mut p = flat_base();
    p.others = a_bouncing_projectile_in_a_crowd(5, 0.).others;
    for other in &mut p.others { other.at = p.player_at; }
    p.target_at = p.player_at;
    p.bespoke = perk("bronco", "bronco_enough_for_everyone").bespoke;
    p.ricochet = None;
    p.infinite_reserve = false;
    p.ammo_efficiency_applies = true;
    p.ammo_cost = 1.;
    p.duration_seconds = 1.;
    let efficient = run(&p);
    assert!(efficient.shots > 0);
    assert_eq!(efficient.ammo_spent, f64::from(efficient.shots) / 4.);
    let (mut fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    fight.bodies[1].fallen = true;
    me.arc.evolution.sample_crowd(&p, &fight.bodies);
    assert_eq!(me.arc.evolution.efficiency, 0.);

    let mut p = perk("praedos", "praedos_universal_readiness");
    p.infinite_reserve = false;
    p.combo_frozen = false;
    p.combo_duration_seconds = 5.;
    p.foe.can_be_eximus = true;
    p.foe.eximus = true;
    let mut rec = crate::record::Record::off();
    let (mut fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &rec, &None);
    fight.r.kills_in_reach = 2;
    let mut t = 2.;
    settle_what_is_in_the_air(&mut turn!(me, &p, &mut me.d), &mut rec, &mut t, &mut fight.entities,
        &mut me.meter, &mut me.ammo, &mut fight.bodies, &mut fight.r, &mut me.strip_kills_seen);
    let packs = me.arc.evolution.pickups;
    assert!((2..=4).contains(&packs));
    me.arc.evolution.credit_combo(&p, &mut me.melee, t);
    me.arc.evolution.credit_combo(&p, &mut me.melee, 3.);
    assert_eq!(me.melee.combo_points, 5. * f64::from(packs));
    assert_eq!(me.melee.combo_expiry, 7.);
}

#[test]
fn kill_roll_refills_only_missing_normal_reserve() {
    let mut p = perk("onos", "onos_hunters_rearmament");
    p.infinite_reserve = false;
    p.reserve_ammo = 50.;
    p.scene_3d = Some(std::sync::Arc::new(super::larkspur_and_tau4504::line_scene(&[(0.,5.),(2.,5.)], None)));
    p.others.push(crate::formation::FoeSpec {
        id: "other".into(), params: p.foe.clone(), body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(2., 5.),
    });
    assert_eq!(p.bespoke.as_ref().unwrap().reserve_on_kill, Some((0.1, 10.)));
    p.bespoke.as_mut().unwrap().reserve_on_kill = Some((1., 10.));
    let (mut fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    me.ammo.reserve = 34.;
    let mag = me.ammo.loaded;
    let transformed = perk("onos_incarnon", "onos_hunters_rearmament");
    for (body, active, expected) in [(0, &p, 44.), (1, &transformed, 50.)] {
        me.arc.evolution_kill(&p, active, 0., &fight.bodies[body].debuffs);
        me.arc.evolution.credit_reserve(&p, &mut me.ammo, &mut me.d.extra, &mut fight.r);
        assert_eq!(me.ammo.reserve, expected);
        assert_eq!(me.ammo.loaded, mag);
    }
    assert!(WeaponBase::from_data("onos_incarnon", true, &["onos_hunters_rearmament"])
        .bespoke.is_some_and(|b| b.reserve_on_kill == Some((0.1, 10.))));
}

fn roar(duration: f64) -> std::sync::Arc<casting::FrameSpec> {
    let picks = [AbilityPick { id: "roar", duration_seconds: Some(30.), element: None, strength: None }];
    let caster = Caster { strength: 1., duration, ..Default::default() };
    let assumed = crate::data::abilities::resolve(&picks, &caster, "", "secondary");
    let apl = Apl(vec![Rule { action: Action::Cast { ability: "roar".into() }, when: When::Always }]);
    casting::spec(&apl, &caster, &picks, &assumed, "", None, "", "secondary", &CastArcanes::NONE).into()
}

#[test]
fn opening_cast_spends_energy_and_recasts_refresh_four_stacks() {
    let mut p = perk("bronco", "bronco_infused_shots");
    p.frame = Some(roar(1.));
    let boosted = run(&p).sources.direct;
    let mut control = p.clone();
    control.bespoke.as_mut().unwrap().energy_damage = None;
    assert!(boosted > run(&control).sources.direct);
    let spec = roar(0.05);
    let mut frame = casting::FrameRuntime::new(spec.clone(), std::sync::Mutex::new(spec.opening()).into());
    let mut arc = ArcRuntime::init(&p);
    let unit = 10. * p.bespoke.as_ref().unwrap().flat_damage_scale;
    for (at, stacks) in [(0., 1.), (2., 3.), (4., 4.), (6., 4.)] {
        frame.act_all(at, 0);
        arc.evolution.collect_casts(&p, &mut frame);
        assert!((arc.evolution_damage(&p, at) - unit * stacks).abs() < 1e-8);
    }
    assert_eq!(arc.evolution_damage(&p, 15.), unit * 4.);
    assert!((arc.evolution_damage(&p, 16.) - unit * 3.).abs() < 1e-8);
    assert_eq!(arc.evolution_damage(&p, 46.), 0.);

    let p = perk("gammacor", "gammacor_infused_shots");
    let mut arc = ArcRuntime::init(&p);
    let spec = roar(0.05);
    let mut frame = casting::FrameRuntime::new(spec.clone(), std::sync::Mutex::new(spec.opening()).into());
    for at in [0., 2.] {
        frame.act_all(at, 0);
        arc.evolution.collect_casts(&p, &mut frame);
    }
    let unit = 5. * p.bespoke.as_ref().unwrap().flat_damage_scale;
    assert!((arc.evolution_damage(&p, 10.) - unit * 2.).abs() < 1e-8);
    assert_eq!(arc.evolution_damage(&p, 12.), 0.);
}

#[test]
fn hit_strength_is_ranked_capped_and_consumed_by_one_cast() {
    let base = WeaponBase::from_data("velox", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("velox");
    let max = pool.iter().find(|m| m.id == "velox_conclusion").unwrap();
    let low = crate::data::mods::at_rank("velox_conclusion@0").unwrap();
    for (card, bonus) in [(max, 0.6), (&low, 0.1)] {
        let mut p = flat_base();
        p.bespoke = crate::build::loadout::resolve(&base, &[card], StackPolicy::Emergent).bespoke;
        let mut arc = ArcRuntime::init(&p);
        let spec = roar(0.05);
        let live = std::sync::Arc::new(std::sync::Mutex::new(spec.opening()));
        let mut frame = casting::FrameRuntime::new(spec, live.clone());
        for _ in 0..110 { arc.evolution.weapon_hit(&p); }
        for (at, extra) in [(0., bonus), (2., 0.)] {
            arc.evolution.prepare_cast(&p, &mut frame);
            frame.act_all(at, 0);
            arc.evolution.collect_casts(&p, &mut frame);
            let snapshot = live.lock().unwrap().last().unwrap().snapshot_strength;
            assert!((snapshot - 1. - extra).abs() < 1e-8);
        }
        p.frame = Some(roar(0.15));
        p.fire_rate = 10.;
        p.magazine_size = 200.;
        p.duration_seconds = 12.;
        let boosted = run(&p).sources.direct;
        p.bespoke = None;
        let control = run(&p);
        assert!(boosted > control.sources.direct, "{bonus}: {boosted} vs {} in {} shots", control.sources.direct, control.shots);
    }
}

#[test]
fn toxin_kill_regen_reads_stacks_before_respawn() {
    use crate::target::{StartingConditions, StartingStatus};
    let mut p = perk("dual_ichor", "dual_ichor_poison_parasite");
    p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
    p.tenno.incoming_hits.push(hit(0., 200.));
    for stacks in [2, 3] {
        p.foe.starting_conditions = Some(Box::new(StartingConditions {
            armor_strip_pct: 0., shield_strip_pct: 0., fixed_types: None, extra_types: 0,
            statuses: [("toxin".into(), StartingStatus { stacks, seconds: 8., damage_per_tick: 0., slow_pct: 0. })].into(),
        }));
        assert_eq!(run(&p).incoming.melee_health_restored > 0., stacks == 3);
    }
}

#[test]
fn a_bleed_kill_shields_the_wielder_against_a_later_hit() {
    let mut p = perk("soma", "soma_fortifying_bloodshed");
    p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
    p.foe.base_health = 88.;
    p.fire_rate = 0.5;
    p.forced_procs = vec![DamageType::Slash];
    p.tenno.incoming_hits.push(hit(2.5, 180.));
    let protected = run(&p);
    assert!(protected.kills > 0);
    assert_eq!(protected.incoming.health_damage, 0.);
    p.bespoke = None;
    assert_eq!(run(&p).incoming.health_damage, 80.);
}

#[test]
fn shield_break_block_window_and_incarnon_finisher_reduction_expire() {
    let p = perk("ack_and_brunt", "ack_and_brunt_shieldmaidens_rush");
    let mut arc = ArcRuntime::init(&p);
    arc.incoming_damage(&p, 1., 100.);
    assert_eq!(arc.evolution.block_combo(&p, 11.), 3.);
    assert_eq!(arc.evolution.block_combo(&p, 12.), 0.);
    let mut p = perk("innodem", "innodem_evo1_incarnon_form");
    p.tenno.shield = 0.;
    let (_, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    me.incarnon.in_base_form = false;
    me.incarnon.incarnon_until = 12.;
    for _ in 0..5 { me.arc.evolution.finisher(&p, &me.incarnon, 1.); }
    assert!((me.arc.incoming_damage(&p, 10., 10.) - 6.561).abs() < 1e-6);
    assert_eq!(me.arc.incoming_damage(&p, 12., 10.), 10.);
}
