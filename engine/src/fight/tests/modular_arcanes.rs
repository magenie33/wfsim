// SPDX-License-Identifier: AGPL-3.0-or-later
use super::phase2_guns_orbs::build_weapon_fight;
use super::*;
use crate::rules::space::Vec2;

fn ranked(id: &str, rank: u32) -> ArcaneFx {
    crate::data::arcanes::secondary(id).unwrap().fx(
        rank,
        crate::model::StackPolicy::Emergent,
        &["modular", "zaw"],
        crate::data::tenno::default_tenno(),
    )
}

fn shot(id: &str, rank: u32, neighbours: &[f64]) -> FightParams {
    FightParams {
        arcane: ranked(id, rank),
        body_parts: all_head(),
        damage: DamageVector::new().with(DamageType::Impact, 100.),
        foe: frail_target(TargetMode::InstantRespawn, 0., 0.),
        fire_rate: 1.,
        duration_seconds: 0.5,
        others: neighbours
            .iter()
            .map(|&x| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: Vec2::new(x, 0.),
            })
            .collect(),
        ..flat_base()
    }
}

#[test]
fn brave_groups_rate_and_caps_duration_on_direct_heavy_kills() {
    for rank in 0..4 {
        let mut p = shot("exodia_brave", rank, &[]);
        p.tenno.energy = 100.;
        p.tenno.state.energy_pct = 0.;
        let mut live = ArcRuntime::init(&p);
        let debuffs = crate::fight::debuffs::DebuffState::default();
        live.body_kill(Seat(0), &p, &p, 0., 0, p.target_at, &debuffs);
        assert_eq!(live.wielder_at(&p.tenno, 1.).energy_fraction(), 0.);
        for t in [1., 2., 3., 4.] {
            live.heavy_kill(&p, t);
        }
        let expected = 15. * 1.25 * (rank + 1) as f64 / 100.;
        assert_eq!(live.wielder_at(&p.tenno, 9.).energy_fraction(), expected);
        live.heavy_kill(&p, 10.);
        assert!(live.wielder_at(&p.tenno, 12.).energy_fraction() > expected);
    }
}

#[test]
fn brave_pays_only_for_direct_heavy_kills_and_respects_capacity() {
    let mut p = shot("exodia_brave", 3, &[]);
    p.tenno.energy = 100.;
    p.tenno.state.energy_pct = 0.;
    let run = |p: &FightParams| run_once(p, &mut Rng::new(42)).incoming.brave_energy;
    assert_eq!(run(&p), 0.);
    p.spends_combo = true;
    assert_eq!(run(&p), 2.5);
    p.tenno.state.energy_pct = 0.99;
    assert_eq!(run(&p), 1.);
}

#[test]
fn force_rolls_per_status_and_falls_off_from_the_player() {
    let mut p = shot("exodia_force", 0, &[]);
    p.foe = Foe::training_dummy();
    p.status_chance = 1.;
    let single = |p: &FightParams, seed| run_once(p, &mut Rng::new(seed)).sources.radial;
    let count = (1..=200).filter(|&seed| single(&p, seed) > 0.).count();
    assert!((70..130).contains(&count), "{count}");
    let seed = (1..=200).find(|&seed| single(&p, seed) > 0.).unwrap();
    let base = single(&p, seed);
    assert!((base - 50.).abs() < 0.01, "{base}");
    p.arcane = ranked("exodia_force", 3);
    assert_eq!(single(&p, seed), base * 4.);
    p.others = shot("exodia_force", 3, &[3., 9.]).others;
    let crowd = single(&p, seed);
    assert!(crowd > base * 5.9 && crowd < base * 6.5, "{crowd}");
    p.status_chance = 0.;
    assert_eq!(single(&p, seed), 0.);
}

#[test]
fn residual_ranked_damage_and_clocks_are_independent_of_the_gun() {
    for (id, element, start, interval, status) in [
        ("residual_boils", DamageType::Heat, 20., 3., 0.2),
        ("residual_malodor", DamageType::Cold, 40., 1., 0.2),
        ("residual_shock", DamageType::Electricity, 50., 2., 0.2),
        ("residual_viremia", DamageType::Toxin, 10., 1., 0.),
    ] {
        for rank in 0..4 {
            let mut p = shot(id, rank, &[1., 15.]);
            let f = p.arcane.residual.unwrap();
            let n = (rank + 1) as f64;
            assert_eq!(f.element, element);
            assert_eq!(
                f.damage,
                if element == DamageType::Cold {
                    start
                } else {
                    n * start
                }
            );
            assert_eq!((f.duration, f.interval, f.status), (3. * n, interval, status));
            let hit = |p: &FightParams, seed| run_once(p, &mut Rng::new(seed));
            if matches!(element, DamageType::Heat | DamageType::Electricity) {
                p.duration_seconds = interval + 0.01;
                p.fire_rate = 0.1;
                p.respawn_cooldown_seconds = 10.;
            }
            let seed = (1..=100).find(|&seed| hit(&p, seed).sources.field > 0.).unwrap();
            let first = hit(&p, seed);
            assert_eq!(first.field_ticks, 1);
            assert!(first.sources.field <= f.damage + 0.01);
            p.arcane.added_elements.push((DamageType::Radiation, 2.));
            assert_eq!(hit(&p, seed).sources.field, first.sources.field);
            p.others.clear();
            assert_eq!(hit(&p, seed).sources.field, 0.);
        }
    }
}

#[test]
fn residual_cap_is_shared_until_expiry() {
    let p = shot("residual_shock", 3, &[]);
    let mut live = ArcRuntime::init(&p);
    live.residual_kill(Seat(0), &p, 0., 0, p.target_at, crate::rules::geometry::Vec3([0.; 3]));
    let mut field = live.pending_fields[0];
    let mut slots = [0.; 2];
    let mut rng = Rng::new(123);
    for owner in 0..2 {
        field.owner = Seat(owner);
        assert!((0..100).any(|_| modular::admit(&mut slots, &field, &mut rng)));
    }
    field.next_tick = 11.99;
    assert!(!(0..100).any(|_| modular::admit(&mut slots, &field, &mut rng)));
    field.next_tick = 12.;
    assert!((0..100).any(|_| modular::admit(&mut slots, &field, &mut rng)));
}

#[test]
fn seeker_uses_chamber_before_grip_and_doubles_mod_crit() {
    let p = build_weapon_fight(
        "tombfinger_secondary",
        &["pistol_gambit", "target_cracker", "heated_charge"],
        &[],
        1.,
    );
    let &(rule, part) = p.seeker.as_deref().unwrap();
    assert_eq!(rule.scaled, 86.);
    let mut rng = Rng::new(123);
    let rolls: Vec<_> = (0..100)
        .map(|_| modular::seeker_damage(rule, 1., 2.5, &mut rng) - rule.grip)
        .collect();
    assert!(rolls.contains(&344.) && rolls.contains(&516.));
    assert!(rolls.iter().all(|x| [344., 516.].contains(x)));
    assert_eq!(part.damage.get(DamageType::Slash), 0.5);
    assert_eq!(part.damage.get(DamageType::Puncture), 0.5);
    assert!((part.damage.get(DamageType::Heat) - 0.9).abs() < 1e-6);
    let crit = part.critical_inputs.unwrap();
    assert!((crit.chance(0., 0.) - p.unmodded_crit_chance * 3.4).abs() < 0.01);
    assert!((crit.damage(1., 0., 0.) - p.unmodded_crit_damage * 2.2).abs() < 0.01);
    let c = build_weapon_fight("catchmoon_primary", &[], &[], 1.);
    assert!(!c.seeker.unwrap().0.head);
    for id in ["rattleguts_secondary", "gaze_secondary"] {
        let g = build_weapon_fight(id, &[], &[], 1.);
        assert_eq!(g.seeker.unwrap().0.scaled, g.damage.total() * 2.);
    }
}

#[test]
fn seeker_requires_head_and_another_live_target_and_forces_impact_per_bolt() {
    for rank in 0..4 {
        let mut p = shot("pax_seeker", rank, &[]);
        p.seeker = build_weapon_fight("gaze_secondary", &[], &[], 1.).seeker;
        let run = |p: &FightParams| run_once(p, &mut Rng::new(42));
        assert_eq!(run(&p).sources.field, 0.);
        p.others = shot("pax_seeker", rank, &[21.]).others;
        assert_eq!(run(&p).sources.field, 0.);
        p.others = shot("pax_seeker", rank, &[2., 4.]).others;
        p.duration_seconds = 0.99;
        let crowd = run(&p);
        assert!(crowd.sources.field > 0.);
        assert_eq!(crowd.procs, rank + 1);
        p.body_parts = mono_body(1.);
        assert_eq!(run(&p).sources.field, 0.);
    }
}

#[test]
fn only_head_landed_electricity_and_gas_ticks_release_bolts() {
    for ty in [
        DamageType::Gas,
        DamageType::Electricity,
        DamageType::Slash,
        DamageType::Toxin,
    ] {
        for head in [false, true] {
            let (mut p, mut body, mut gal, mut live, mut r, mut rec) =
                super::m100_latest_proc_part::applications(ty, &[(head, false)], true, false);
            p.arcane = ArcaneFx::merged(&[p.arcane, ranked("pax_seeker", 3)]);
            p.seeker = build_weapon_fight("gaze_secondary", &[], &[], 1.).seeker;
            process_ticks(
                &mut windows_for(&p),
                &mut body,
                &mut gal,
                &mut live,
                1.01,
                &p,
                &p,
                &mut r,
                &mut rec,
                &mut Rng::new(1),
                &p.foe,
                0,
            );
            assert_eq!(r.kills, 1);
            let eligible = head && matches!(ty, DamageType::Gas | DamageType::Electricity);
            assert_eq!(
                live.pending_fields.len(),
                if eligible { 4 } else { 0 },
                "{ty:?}, head={head}"
            );
        }
    }
}

#[test]
fn seeker_reaches_a_neighbour_on_a_lethal_tick_between_shots() {
    let mut p = shot("pax_seeker", 0, &[8.]);
    p.seeker = build_weapon_fight("gaze_secondary", &[], &[], 1.).seeker;
    p.foe.base_health = 175.;
    p.damage = DamageVector::new().with(DamageType::Electricity, 100.);
    p.dot_modified_base = Some(100.);
    p.status_chance = 1.;
    p.fire_rate = 0.25;
    assert_eq!(run_once(&p, &mut Rng::new(42)).kills, 0);
    p.duration_seconds = 2.5;
    let r = run_once(&p, &mut Rng::new(42));
    assert_eq!(r.kills, 1);
    assert!(r.sources.field > 0.);
}

#[test]
fn seeker_uses_posed_distance_and_reacquires_after_death() {
    let mut p = shot("pax_seeker", 3, &[1., 3.]);
    let mut bodies: Vec<_> = [0., 1., 3.]
        .iter()
        .map(|&x| Body {
            state: TargetState::spawn(&p.foe, Vec2::new(x, 0.)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        })
        .collect();
    let center = crate::rules::geometry::Vec3([0.; 3]);
    assert_eq!(modular::seek(&p, &bodies, 0, center, 0., 20.), Some(1));
    let scene = super::larkspur_and_tau4504::line_scene(&[(0., 5.), (0., 15.), (3., 5.)], None);
    let center = scene.root(0);
    p.scene_3d = Some(std::sync::Arc::new(scene));
    assert_eq!(modular::seek(&p, &bodies, 0, center, 0., 20.), Some(2));
    bodies[2].state.last_death_at = Some(0.);
    assert_eq!(modular::seek(&p, &bodies, 0, center, 0., 20.), Some(1));
}

#[test]
fn air_projectile_needs_glide_and_powers_up_beyond_thirty_metres() {
    let mut p = build_weapon_fight("skana", &[], &[], 5.);
    p.player_at = Vec2::new(0., 0.);
    let damage = |p: &FightParams| raw_packets(p, 7, crate::record::Origin::Arcane);
    p.arcane = ranked("exodia_contagion", 3);
    p.tenno.state.airborne = true;
    assert_eq!(damage(&p), 0.);
    p.tenno.state.aim_gliding = true;
    p.target_at = Vec2::new(30., 0.);
    let base = damage(&p);
    assert!(base > 0.);
    p.target_at = Vec2::new(30.0001, 0.);
    for rank in 0..4 {
        p.arcane = ranked("exodia_contagion", rank);
        assert!((damage(&p) / base - (2. + f64::from(rank))).abs() < 0.001);
    }
}

#[test]
fn slam_wave_uses_travel_time_width_and_ranked_suspension() {
    let mut p = build_weapon_fight("skana_heavy_slam", &[], &[], 6.);
    p.player_at = Vec2::new(0., 0.);
    p.target_at = Vec2::new(25.6, 0.);
    p.arcane = ranked("exodia_epidemic", 3);
    let damage = |p: &FightParams| raw_packets(p, 7, crate::record::Origin::Arcane);
    assert_eq!(damage(&p), 0.);
    p.tenno.state.airborne = true;
    assert!(damage(&p) >= 72.);
    p.others = shot("exodia_epidemic", 0, &[10., 26.]).others;
    p.others[0].at.y = 2.;
    for rank in 0..4 {
        p.arcane = ranked("exodia_epidemic", rank);
        let (fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
        me.arc.melee_specials(&p, &fight.bodies, &p.combo_script[0], 1., 0.);
        let events = me.arc.pending_fields;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].attack, modular::Attack::Suspend((rank + 1) as u8));
        assert_eq!(events[0].part.damage.total(), 10.);
        assert_eq!(events[1].part.damage.total(), 72.);
        assert_eq!(events[0].next_tick, 0.64);
    }
}

#[test]
fn slide_orbs_share_three_slots_and_reopen_on_expiry() {
    let p = build_weapon_fight("dabormu_slide", &[], &[], 5.);
    let (fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    for at in [0., 1., 2., 3., 4.] {
        me.arc.melee_specials(&p, &fight.bodies, &p.combo_script[0], 1., at);
    }
    let orbs = me.arc.pending_fields;
    assert_eq!(orbs.len(), 4);
    assert_eq!(orbs[3].next_tick, 4.);
    assert_eq!(orbs[0].ticks_left, 9);
    assert_eq!(orbs[0].part.tick_rate, 2.);
}

#[test]
fn crowded_neutral_opens_opt_in_finishers_and_counts_live_targets() {
    let mut p = build_weapon_fight("rain_and_shine", &[], &[], 20.);
    p.others = shot("exodia_force", 0, &[2., 4.]).others;
    p.player_at = Vec2::new(0., 0.);
    p.target_at = Vec2::new(0., 1.);
    let (mut fight, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    me.arc.evolution.sample_crowd(&p, &fight.bodies);
    assert_eq!(me.arc.evolution.finisher_damage, 1.5);
    assert_eq!(me.arc.evolution.prompt_chance, 0.2);
    fight.bodies[2].fallen = true;
    me.arc.evolution.sample_crowd(&p, &fight.bodies);
    assert_eq!(me.arc.evolution.finisher_damage, 0.);
    assert_eq!(me.arc.evolution.prompt_chance, 0.);
    let finishers = |p: &FightParams| run_once(p, &mut Rng::new(17)).sources.direct_by_type[DamageType::True as usize];
    assert_eq!(finishers(&p), 0.);
    p.tenno.state.ground_finishers = true;
    assert!(finishers(&p) > 0.);
    let dagger = build_weapon_fight("ceramic_dagger", &["covert_lethality"], &[], 3.);
    assert_eq!(dagger.ground_finisher_damage, 1.);
}

#[test]
fn slide_applies_tau_on_contact_and_beams_respect_immunity() {
    let mut p = build_weapon_fight("dabormu_slide", &[], &[], 5.);
    p.target_at = p.player_at;
    p.status_chance = 0.;
    p.base_status_chance = 0.;
    let count = |p: &FightParams| run_once(p, &mut Rng::new(9)).procs;
    let applied = count(&p);
    p.foe.status_immunities.push(DamageType::Tau);
    assert!(applied >= count(&p) + 5);
}

fn crowd(p: &mut FightParams, points: &[(f64, f64)]) {
    p.body_parts = BodyPart::humanoid();
    p.foe = Foe::training_dummy();
    p.target_at = Vec2::new(points[0].0, points[0].1);
    p.player_at = Vec2::new(0., 0.);
    p.others = points.iter().skip(1).map(|&(x,z)| crate::formation::FoeSpec {
        id: String::new(), params: p.foe.clone(), body_parts: p.body_parts.clone(), at: Vec2::new(x,z),
    }).collect();
    p.scene_3d = Some(std::sync::Arc::new(
        super::larkspur_and_tau4504::line_scene(points, None).with_shooting_policy(Some(0.), 0.)
    ));
}

#[test]
fn locked_children_spend_the_first_tick_and_share_the_next_five_ways() {
    let mut p = build_weapon_fight("vermisplicer_secondary", &[], &[], 0.04);
    crowd(&mut p, &[(0.,5.),(1.,5.),(-1.,5.),(2.,5.),(-2.,5.),(3.,5.)]);
    let first = run_once(&p, &mut Rng::new(7));
    assert_eq!(first.sources.direct, 0.);
    assert!(first.ammo_spent > 0.);
    p.duration_seconds = 0.15;
    let result = run_once(&p, &mut Rng::new(7));
    let taken = result.taken.by_body().0;
    assert!(taken[..5].iter().all(|&n| n > 0.), "{taken:?}");
    assert_eq!(taken[5], 0.);
    assert_eq!(result.headshots, 0);
}

#[test]
fn reverse_blast_keeps_the_direct_hit_and_rejects_the_far_side() {
    let mut p = build_weapon_fight("tombfinger_secondary", &[], &[], 0.2);
    p.spread = None;
    crowd(&mut p, &[(0.,5.),(-1.1,4.4),(-1.1,5.6)]);
    let r = run_once(&p, &mut Rng::new(13));
    let damage = r.taken.by_body().0;
    assert!(damage[0] > 0. && damage[1] > 0., "{:?}", &damage[..3]);
    assert_eq!(damage[2], 0.);
}

#[test]
fn scripted_strike_skips_first_candidate_and_cysts_expire_at_field_end() {
    let mut p = shot("residual_boils", 3, &[]);
    crowd(&mut p, &[(0.,5.),(3.,5.),(1.,5.)]);
    let (g, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    let center = p.scene_3d.as_ref().unwrap().root(0);
    assert_eq!(modular::shock_target(&p, &g.bodies, center, 0., 10.), Some(2));
    assert_eq!(modular::shock_target(&p, &g.bodies, center, 0., 0.5), Some(0));
    me.arc.residual_kill(Seat(0), &p, 0., 0, p.target_at, crate::rules::geometry::Vec3([0.; 3]));
    let mut entities = Vec::new();
    modular::enqueue(me.arc.pending_fields[0], &mut entities, &mut me.d.extra);
    assert_eq!(entities.len(), 4);
    for (i,e) in entities.iter().enumerate() {
        let Entity::Cloud(f) = e else { panic!() };
        assert_eq!(f.next_tick, 3. * (i + 1) as f64);
        assert!(f.center.unwrap().minus(center).length() <= 9.);
        assert_eq!(f.attack, modular::Attack::Pod { end: 12. });
    }
}

#[test]
fn bolts_choose_live_targets_in_roster_order_and_travel_before_damage() {
    let mut p = shot("pax_seeker", 3, &[]);
    p.seeker = build_weapon_fight("gaze_secondary", &[], &[], 1.).seeker;
    crowd(&mut p, &[(0.,5.),(6.,5.),(2.,5.),(30.,5.)]);
    let (g, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
    me.arc.weapon_kill(Seat(0), &p, 0., 0, p.target_at, crate::rules::geometry::Vec3([0.; 3]), true);
    assert_eq!(me.arc.pending_fields.len(), 4);
    for (i, f) in me.arc.pending_fields.iter_mut().enumerate() {
        assert!(!modular::advance_bolt(f, &p, &g.bodies, 0., &mut me.d.extra));
        assert_eq!(f.attached_host.unwrap().0, 1 + i % 2);
        assert!((1.3..=2.7).contains(&f.expires_at.unwrap()));
        let mut hit = false;
        for _ in 0..300 {
            let now = f.next_tick;
            hit = modular::advance_bolt(f, &p, &g.bodies, now, &mut me.d.extra);
            if hit || f.ticks_left == 0 { break; }
        }
        assert!(hit && f.next_tick >= 0.2);
    }
}

#[test]
fn bank_consumes_only_at_cap_and_radius_tracks_mods() {
    for (mods, radius) in [
        (vec!["vile_discharge"], 5.),
        (vec!["vile_discharge","fulmination"], 6.2),
        (vec!["vile_discharge","primed_fulmination"], 7.2),
    ] {
        let mut p = build_weapon_fight("embolist", &mods, &[], 1.);
        crowd(&mut p, &[(0.,5.),(2.5,5.),(12.,5.)]);
        let (g, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(7), &crate::record::Record::off(), &None);
        me.arc.bank_damage(&p, 29999.);
        assert_eq!(me.arc.discharge(&p, &g.bodies, 0, 0.), None);
        me.arc.bank_damage(&p, 123.);
        assert_eq!(me.arc.discharge(&p, &g.bodies, 0, 0.), Some(0.4));
        assert_eq!(me.arc.banked_damage, 0.);
        let sac = me.arc.pending_fields[0];
        assert!((sac.part.radius_m - radius).abs() < 1e-5);
        assert_eq!(sac.part.damage.get(DamageType::Toxin), 30000.);
        assert_eq!(sac.part.crit_chance, 0.);
    }
}

#[test]
fn discharge_cycle_pays_recovery_and_lands_a_single_radial_packet_per_recipient() {
    let mut p = build_weapon_fight("embolist", &["vile_discharge"], &[], 0.6);
    crowd(&mut p, &[(0.,5.),(2.5,5.),(12.,5.)]);
    p.damage = DamageVector::new().with(DamageType::Toxin, 200000.);
    let r = run_once(&p, &mut Rng::new(17));
    assert!(r.sources.radial > 30000., "{:?}", r.sources);
    assert!(r.shots < 5);
    assert_eq!(r.taken.by_body().0[2], 0.);
}

#[test]
fn primary_kitguns_client_assembly_seeker_battery_and_residual_offset_hold() {
    use crate::data::weapons::{assembly, base_panel, base_panel_assembled, kitguns};
    // 1. All 30 primary (chamber x grip) unmodded Pax Seeker bolt values (Q95).
    let expected = [
        ("catchmoon_primary", "catchmoon", [("brash", 110.), ("palmaris", 116.), ("shrewd", 122.), ("steadyslam", 175.), ("tremor", 216.)]),
        ("tombfinger_primary", "tombfinger", [("brash", 96.), ("palmaris", 101.), ("shrewd", 106.), ("steadyslam", 145.), ("tremor", 174.)]),
        ("rattleguts_primary", "rattleguts", [("brash", 32.), ("palmaris", 35.), ("shrewd", 35.), ("steadyslam", 65.), ("tremor", 92.)]),
        ("gaze_primary", "gaze", [("brash", 54.), ("palmaris", 57.), ("shrewd", 60.), ("steadyslam", 72.), ("tremor", 78.)]),
        ("sporelacer_primary", "sporelacer", [("brash", 21.), ("palmaris", 27.), ("shrewd", 33.), ("steadyslam", 86.), ("tremor", 127.)]),
        ("vermisplicer_primary", "vermisplicer", [("brash", 62.), ("palmaris", 65.), ("shrewd", 68.), ("steadyslam", 80.), ("tremor", 86.)]),
    ];
    let mut rng = Rng::new(7);
    for (weapon_id, chamber, rows) in expected {
        for (grip, want) in rows {
            let asm = assembly::Assembly::Kitgun(kitguns::Assembly {
                chamber: chamber.into(),
                grip: grip.into(),
                loader: "splat".into(),
            });
            let base = base_panel_assembled(weapon_id, false, Some(&asm));
            let rule = base.seeker.expect("primary kitgun has Pax Seeker rule");
            let got = modular::seeker_damage(rule, 0., 1., &mut rng);
            assert!((got - want).abs() < 1e-9, "{weapon_id}/{grip}: got {got}, want {want}");
        }
    }
    // 2. Primary grip recoil values match client WEAPON_RECOIL upgrades.
    for (grip, want) in [("brash", -0.2), ("palmaris", -0.2), ("shrewd", 0.0), ("steadyslam", 0.1), ("tremor", 0.2)] {
        assert!((kitguns::grip(grip).unwrap().recoil - want).abs() < 1e-9, "{grip}");
    }
    // 3. Pax Charge battery recharge rates match client barrel overrides and base classes.
    for (chamber, want) in [
        ("catchmoon_primary", 5.),
        ("sporelacer_primary", 25.),
        ("vermisplicer_primary", 25.),
        ("gaze_primary", 50.),
        ("rattleguts_primary", 50.),
        ("tombfinger_primary", 50.),
    ] {
        assert_eq!(kitguns::chamber(chamber).unwrap().recharge_per_second, Some(want), "{chamber}");
    }
    // 4. Catchmoon & Sporelacer direct-hit falloff clamps at 10.0 pre-mod on Brash; Catchmoon ignores headshot bonus.
    for (weapon_id, chamber) in [("catchmoon_primary", "catchmoon"), ("sporelacer_primary", "sporelacer")] {
        let asm = assembly::Assembly::Kitgun(kitguns::Assembly {
            chamber: chamber.into(),
            grip: "brash".into(),
            loader: "splat".into(),
        });
        let base = base_panel_assembled(weapon_id, false, Some(&asm));
        let min_dmg = base.base_vector.total() * (1.0 - base.falloff.unwrap().reduction);
        assert!((min_dmg - 10.0).abs() < 1e-6, "{weapon_id} brash min_dmg={min_dmg}");
        assert!(base.ignore_headshot_bonus, "{weapon_id} must ignore headshot bonus");
    }
    assert!(base_panel("catchmoon_secondary", false).ignore_headshot_bonus);
    // 5. Tombfinger primary charged (90 m/s) vs quick (180 m/s) speeds.
    let tf_charged = base_panel("tombfinger_primary", false);
    let tf_quick = base_panel("tombfinger_primary_quick", false);
    assert_eq!(tf_charged.projectile_speed_mps, Some(90.));
    assert_eq!(tf_quick.projectile_speed_mps, Some(180.));
    assert_eq!(tf_charged.ballistics.unwrap().initial_speed_mps, 90.);
    assert_eq!(tf_quick.ballistics.unwrap().initial_speed_mps, 180.);
    // 6. Residual zone spawns at victim's live displaced 3D coordinates.
    let mut p = shot("residual_shock", 3, &[]);
    crowd(&mut p, &[(0., 5.), (8., 5.)]);
    let offset = crate::rules::geometry::Vec3([3.5, 0., -2.0]);
    let root = p.scene_3d.as_ref().unwrap().root(0);
    let mut arc = ArcRuntime::init(&p);
    arc.residual_kill(Seat(0), &p, 0., 0, p.target_at, offset);
    let center = arc.pending_fields[0].center.unwrap();
    assert!(center.minus(root.along(offset, 1.)).length() < 1e-9, "{center:?} vs {:?}", root.along(offset, 1.));
}
