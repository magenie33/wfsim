// SPDX-License-Identifier: AGPL-3.0-or-later
//! Regression tests for Larkspur / Larkspur Prime auto-lock beams & terminal
//! WaveProjectile, Melee Influence Blast sourceProcType order rule, Shotgun
//! Chipflip lethal pass, Athodai Prime Pistoleer exclusion, and Ruvox Evo 4B.

use super::*;
use crate::model::{Placement, Scene3d, StackPolicy, WeaponBase};
use crate::rules::damage::DamageType::{Blast, Electricity, Viral};
use crate::rules::space::Vec2;
use crate::scene::Scene;

pub(super) fn line_scene(xs_zs: &[(f64, f64)], wall_z: Option<f64>) -> Scene {
    let mut input: Scene3d =
        serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap();
    input.placement = Placement::Supplied;
    input.projectile_wall_half_extents_m = wall_z.map(|wz| [wz, wz]);
    let template = input.enemies[0].clone();
    input.enemies.clear();
    for &(x, z) in xs_zs {
        let mut e = template.clone();
        e.world.0[3] = x;
        e.world.0[11] = z;
        input.enemies.push(e);
    }
    Scene::new(input, xs_zs.len())
        .expect("valid line scene")
        .with_shooting_policy(Some(1.0), 0.0)
}

#[test]
fn larkspur_prime_locks_torso_without_pierce_inside_30m_and_unlocks_beyond_30m() {
    let base = WeaponBase::from_data("larkspur_prime", false, &[]);
    let tenno = crate::data::tenno::default_tenno().clone();
    let panel = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno);
    let lock = panel.lock_on.expect("Larkspur Prime carries beam_auto_lock");
    assert!(lock.beam_auto_lock);
    assert!((lock.range_m - 30.0).abs() < 1e-9);
    assert!((panel.range_m - 50.0).abs() < 1e-9);

    let run_pair = |z0: f64, z1: f64| {
        let scene = line_scene(&[(0.0, z0), (0.0, z1)], None);
        let mut p = FightParams {
            damage: DamageVector::new().with(DamageType::Radiation, 100.0),
            dot_modified_base: Some(100.0),
            continuous: true,
            fire_rate: 10.0,
            multishot: 1.0,
            base_multishot: 1.0,
            magazine_size: 100.0,
            no_magazine: true,
            base_crit_chance: 0.0,
            unmodded_crit_chance: 0.0,
            status_chance: 0.0,
            range_m: 50.0,
            punch_through_m: 3.0, // Sabot Rounds (+3.0 m)
            lock_on: Some(lock),
            beam: None, // isolate direct + punch-through without chain hops
            arcane: ArcaneFx::none(),
            foe: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            player_at: Vec2::new(0.0, 0.0),
            target_at: Vec2::new(0.0, z0),
            duration_seconds: 0.25,
            scene_3d: Some(std::sync::Arc::new(scene)),
            ..FightParams::default()
        };
        p.others.push(crate::formation::FoeSpec {
            id: "behind".into(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: Vec2::new(0.0, z1),
        });
        run_once(&p, &mut Rng::new(11))
    };

    // Inside LockOnDistanceOverride (10 m <= 30 m): FireLocked hardcodes TORSO (0 headshots)
    // and suppresses punch-through (0 damage to enemy 1 at 12 m).
    let locked = run_pair(10.0, 12.0);
    assert_eq!(locked.headshots, 0, "locked beam must hit TORSO (0 headshots)");
    assert!(locked.taken.by_body().0[0] > 0.0);
    assert_eq!(locked.taken.by_body().0[1], 0.0, "locked beam must have 0 punch-through");

    // Beyond LockOnDistanceOverride (35 m > 30 m, <= 50 m): unlocked beam restores headshots
    // and full Sabot Rounds punch-through to enemy 1 at 37 m.
    let unlocked = run_pair(35.0, 37.0);
    assert!(unlocked.headshots > 0, "unlocked beam beyond 30 m must headshot");
    assert!(unlocked.taken.by_body().0[0] > 0.0);
    assert!(unlocked.taken.by_body().0[1] > 0.0, "unlocked beam must pierce to enemy at 37 m");
}

#[test]
fn larkspur_prime_charged_pierces_5_enemy_line_and_detonates_once_at_wall() {
    let base = WeaponBase::from_data("larkspur_prime_charged", false, &[]);
    let tenno = crate::data::tenno::default_tenno().clone();
    let panel = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno);
    // Client PrimeLarkspurHeavyProjectile inherits 0.38 direct / 0.34 radial status chance.
    assert!(crate::rules::upgrades::near_f32(panel.status_chance, 0.38));
    let rad = panel.radial.expect("charged radial");
    assert!(crate::rules::upgrades::near_f32(rad.status_chance, 0.34));
    assert_eq!(rad.blast_kind, crate::model::BlastKind::Terminal);
    assert!(panel.lock_on.is_none());

    let zs = [(0.0, 10.0), (0.0, 12.0), (0.0, 14.0), (0.0, 16.0), (0.0, 18.0)];
    let scene = line_scene(&zs, Some(30.0));
    let mut p = FightParams::from_panel(
        &panel,
        &crate::arena::Arena::training(0.55),
        &ArcaneFx::none(),
    );
    p.base_crit_chance = 0.0;
    p.unmodded_crit_chance = 0.0;
    p.status_chance = 0.0;
    p.charge_seconds = Some(0.5);
    p.duration_seconds = 0.9; // 1 charged shot at t=0.5, wall arrival at t=0.8 (30m / 100mps)
    p.foe = Foe::training_dummy();
    p.body_parts = BodyPart::humanoid();
    p.player_at = Vec2::new(0.0, 0.0);
    p.target_at = Vec2::new(0.0, 10.0);
    p.others.clear();
    for &(x, z) in zs.iter().skip(1) {
        p.others.push(crate::formation::FoeSpec {
            id: format!("e_{z}"),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: Vec2::new(x, z),
        });
    }
    p.scene_3d = Some(std::sync::Arc::new(scene));

    let res = run_once(&p, &mut Rng::new(13));
    let by_body = res.taken.by_body().0;
    for (i, &dmg) in by_body[..zs.len()].iter().enumerate() {
        assert!(dmg > 0.0, "enemy {i} in 5-enemy line must take direct WaveProjectile hit");
    }
    // Wall is at z=30 m; farthest enemy is at z=18 m (12 m > 9.6 m radius) -> 0 radial hits.
    assert_eq!(
        res.sources.radial, 0.0,
        "WaveProjectile must detonate at wall z=30 m, not enemy 0 (radial={})",
        res.sources.radial,
    );

    // Move wall to z=22 m (4 m past enemy 4 at z=18 m, 12 m past enemy 0 at z=10 m):
    // terminal detonation fires once at wall z=22 m, hitting enemy 4 (within 9.6 m) but not enemy 0.
    p.scene_3d = Some(std::sync::Arc::new(line_scene(&zs, Some(22.0))));
    let res_close = run_once(&p, &mut Rng::new(13));
    assert!(
        res_close.sources.radial > 0.0,
        "WaveProjectile must detonate at wall z=22 m and hit nearby enemies",
    );
    let close_by_body = res_close.taken.by_body().0;
    assert!(
        close_by_body[4] > close_by_body[0],
        "enemy 4 near wall z=22 m must take direct + radial, enemy 0 at z=10 m direct only",
    );
}

#[test]
fn melee_influence_rejects_blast_unless_later_proc_overwrites_source_proc_type() {
    let run_case = |carried: &[(DamageType, f64)]| -> (usize, usize) {
        let mut p = FightParams {
            foe: Foe::training_dummy(),
            target_at: Vec2::new(0.0, 0.0),
            player_at: Vec2::new(0.0, -2.0),
            ..FightParams::default()
        };
        p.others.push(crate::formation::FoeSpec {
            id: "near".into(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: Vec2::new(5.0, 0.0),
        });
        let body_at = p.body_positions();
        let mut bodies: Vec<Body> = (0..p.body_count())
            .map(|i| {
                let spec = p.body(i).unwrap();
                starting_conditions::spawn(spec.params, spec.at)
            })
            .collect();
        let mut gal = GalStacks::default();
        let mut arc = ArcRuntime::init(&p);
        let mut r = RunResult::default();
        let mut rec = crate::record::Record::off();
        let mut d = crate::rules::rng::Draws::new(17);
        let scale = crate::fight::InstanceScale {
            mb_live: 100.0,
            crit_multiplier: 1.0,
            part_factor: 1.0,
            landing: super::dot::ProcLanding::default(),
            attrition: 1.0,
            xh_bracket: 1.0,
            status_damage_live: 0.0,
            extra_proc_seconds: 0.0,
            native_source: None,
            native_part: None,
        };
        super::spread::spread_from_influence(
            Seat::WIELDER,
            &body_at,
            &mut bodies,
            &p,
            &p,
            0,
            carried,
            scale,
            20.0,
            &mut gal,
            &mut arc,
            &mut r,
            &mut rec,
            &mut d,
            1.0,
        );
        let elec = bodies[1]
            .debuffs
            .dots
            .iter()
            .filter(|dot| dot.dtype == Electricity)
            .count();
        let blast = bodies[1].debuffs.blast.len();
        (elec, blast)
    };

    // Electricity (7) + Blast (5) only -> final sourceProcType = 5 -> Blast rejected (0 stacks).
    let (elec_only, blast_blocked) = run_case(&[(Electricity, 100.0), (Blast, 100.0)]);
    assert_eq!(elec_only, 1);
    assert_eq!(blast_blocked, 0, "Blast must not spread when no later status overwrites sourceProcType");

    // Electricity (7) + Blast (5) + Viral (11) -> final sourceProcType = 11 -> Blast spreads!
    let (elec_with_v, blast_with_v) = run_case(&[(Electricity, 100.0), (Blast, 100.0), (Viral, 100.0)]);
    assert_eq!(elec_with_v, 1);
    assert_eq!(blast_with_v, 1, "Blast must spread when Viral (listed after Blast) overwrites sourceProcType");
}

#[test]
fn chipflip_lethal_subthreshold_hit_athodai_prime_pistoleer_and_ruvox_evo4b() {
    // 1. Shotgun Chipflip: lethal sub-threshold hit (IsDeathInjury) passes Stage 1 immediately.
    let mut p = FightParams::default();
    p.arcane.chipflip_threshold = 3;
    p.arcane.chipflip_bonus = 1.5;
    p.arcane.chipflip_duration = 5.0;
    let mut rt = ArcRuntime::init(&p);
    rt.note_chipflip_pellet(&p, 1, (0, 0), false, false, 0.5, 1);
    assert_eq!(rt.chipflip_passes, 0);
    rt.note_chipflip_pellet(&p, 2, (0, 1), false, true, 0.6, 1);
    assert_eq!(rt.chipflip_passes, 1, "lethal hit below threshold must pass Stage 1 via IsDeathInjury");

    // 2. Athodai Prime is excluded from Arcane Pistoleer (OnPistolWeakPointKillNoJetPistolCondition).
    let tenno = crate::data::tenno::default_tenno().clone();
    let athodai_prime = WeaponBase::from_data("athodai_prime", false, &[]);
    let panel_ap = crate::build::loadout::resolve_for(&athodai_prime, &[], StackPolicy::Emergent, &tenno);
    assert!(!panel_ap.triggers_pistol_ammo, "Athodai Prime must not trigger Arcane Pistoleer");

    // 3. Ruvox Evo 4B (Vulnerability Serum) passes SKILL_ABILITY_UNLOCK (425) -> 0% vulnerability.
    let ruvox = WeaponBase::from_data("ruvox", true, &["ruvox_evo1_incarnon_form", "ruvox_vulnerability_serum"]);
    assert_eq!(ruvox.melee_perks.impale_vulnerability, 0.0);
}

#[test]
fn influence_uses_victim_centers_and_null_proxy_gate() {
    use super::spread::{influence_in_range, spread_from_influence};
    use DamageType::Toxin;
    assert!(influence_in_range([2., 0., 0.], [14., 16., 0.], 20.));
    assert!(!influence_in_range([2., 0., 0.], [14., 16.01, 0.], 20.));

    let positions = [(2., 0.), (14., 0.), (18., 0.), (22., 0.), (22.1, 0.), (26., 0.)];
    for (t, faction, carried, expected) in [
        (0.05, 1.0, vec![(Electricity, 1000.)], 0.),
        (0.05, 1.0, vec![(Toxin, 1000.)], 1000.),
        (0.11, 1.0, vec![(Electricity, 1000.)], 1000.),
        (0.11, 1.55, vec![(Electricity, 387.5), (Blast, 387.5)], 1202.),
    ] {
        let foe = shielded_target(0., 1e9);
        let p = FightParams {
            target_at: Vec2::new(2., 0.),
            faction_multiplier: faction,
            scene_3d: Some(std::sync::Arc::new(line_scene(&positions, None))),
            others: positions[1..].iter().enumerate().map(|(i, &(x, z))| crate::formation::FoeSpec {
                id: i.to_string(), params: foe.clone(), body_parts: BodyPart::humanoid(), at: Vec2::new(x, z),
            }).collect(),
            foe, ..FightParams::default()
        };
        let at = p.body_positions();
        let mut bodies: Vec<_> = at.iter().map(|&pos| {
            let mut b = starting_conditions::spawn(&p.foe, pos);
            b.state.gate_until = 0.1;
            b
        }).collect();
        let scale = InstanceScale {
            mb_live: 1000., crit_multiplier: 1., part_factor: 1., landing: super::dot::ProcLanding::default(),
            attrition: 1., xh_bracket: 1., status_damage_live: 0., extra_proc_seconds: 0.,
            native_source: None, native_part: None,
        };
        let mut r = RunResult::default();
        spread_from_influence(Seat::WIELDER, &at, &mut bodies, &p, &p, 0, &carried, scale, 20.,
            &mut GalStacks::default(), &mut ArcRuntime::init(&p), &mut r, &mut crate::record::Record::off(),
            &mut crate::rules::rng::Draws::new(17), t);
        assert!((r.sources.extra_hit - expected * 3.).abs() < 1e-6, "got {}", r.sources.extra_hit);
        for (i, body) in bodies.iter().enumerate() {
            assert_eq!(body.debuffs.dots.len(), usize::from((1..=3).contains(&i)), "body {i}");
            if let Some(dot) = body.debuffs.dots.first() {
                let live = |faction| dot.live(&super::dot::Source { element: 0., faction });
                assert!((live(faction) / live(1.) - faction.powi(3)).abs() < 1e-6);
            }
        }
    }
}
