// SPDX-License-Identifier: AGPL-3.0-or-later
//! 3D Void Bullet Attractor (`RadiantBulletAttractor`) and Scourge
//! (`TnPriestSpearBulletAttractor`) lifecycle, part anchoring, trace reissue,
//! continuous-beam chaining, projectile steering/contact memory, and opt-outs.
use super::*;
use crate::arena::Arena;
use crate::build::loadout::resolve;
use crate::data::abilities::{resolve as resolve_abilities, AbilityPick, Caster};
use crate::data::arcanes::ArcaneFx;
use crate::model::{StackPolicy, WeaponBase};
use crate::record::{Kind, Origin};
use crate::rules::space::{Vec2, CONTACT_RANGE_M};
use crate::scene::{ActiveAttractor, AttractorPart, Scene};
use std::sync::Arc;

fn scene_grid(rows: usize, weakpoint_aim: f64) -> Arc<Scene> {
    let input = serde_json::from_value(crate::scene::fixture::scene(1, rows, false, false, false))
        .unwrap();
    Arc::new(
        Scene::new(input, rows * rows)
            .unwrap()
            .with_shooting_policy(Some(weakpoint_aim), 0.0),
    )
}

fn scene_single_at_z(z_m: f64, weakpoint_aim: f64) -> Arc<Scene> {
    let mut input: crate::model::Scene3d =
        serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap();
    input.placement = crate::model::Placement::Supplied;
    input.enemies[0].world.0[11] = z_m;
    Arc::new(
        Scene::new(input, 1)
            .unwrap()
            .with_shooting_policy(Some(weakpoint_aim), 0.0),
    )
}

pub(super) fn xatas_whisper_abilities() -> Vec<crate::data::abilities::ActiveAbility> {
    resolve_abilities(
        &[AbilityPick {
            id: "xatas_whisper",
            duration_seconds: None,
            element: None,
            strength: None,
        }],
        &Caster {
            strength: 1.0,
            ..Default::default()
        },
        "",
        "primary",
    )
}

#[test]
fn ballistics_attractor_flags_loaded_from_data() {
    for immune_id in [
        "kunai_incarnon",
        "mk1_kunai_incarnon",
        "grimoire_active",
        "syam_heavy",
    ] {
        let base = WeaponBase::from_data(immune_id, false, &[]);
        let b = base
            .ballistics
            .unwrap_or_else(|| panic!("{immune_id} missing ballistics profile"));
        assert!(b.attractor_immune, "{immune_id} must opt out of attraction");
    }
    for (id, instant, wave, clear) in [
        ("nataruk", true, false, false),
        ("nataruk_full_draw", true, true, false),
        ("nataruk_perfect", true, true, false),
        ("felarx", false, false, false),
        ("felarx_incarnon", true, true, false),
        ("tenet_arca_plasmor", false, true, true),
        ("arca_plasmor", false, true, false),
    ] {
        let base = WeaponBase::from_data(id, false, &[]);
        let b = base
            .ballistics
            .unwrap_or_else(|| panic!("{id} missing ballistics profile"));
        assert!(!b.attractor_immune, "{id} must be attractable");
        assert_eq!(b.instant_turn, instant, "{id} instant_turn mismatch");
        assert_eq!(b.is_wave_projectile, wave, "{id} is_wave_projectile mismatch");
        assert_eq!(
            b.clear_hit_entities_on_contact, clear,
            "{id} clear_hit_entities_on_contact mismatch"
        );
    }
}

#[test]
fn radiant_attractor_lifecycle_first_spawn_vs_refresh_preserves_part() {
    let mut d = super::debuffs::DebuffState::default();
    // First spawn on Torso locks Torso.
    d.apply_radiant_attractor(1.0, 4.0, AttractorPart::Torso);
    assert_eq!(d.radiant_attractor_until, Some(4.0));
    assert_eq!(d.radiant_attractor_part, AttractorPart::Torso);
    // Refresh while active preserves Torso and takes max(old, incoming).
    d.apply_radiant_attractor(2.0, 5.5, AttractorPart::Head);
    assert_eq!(d.radiant_attractor_until, Some(5.5));
    assert_eq!(d.radiant_attractor_part, AttractorPart::Torso);
    // Shorter incoming duration never shortens active timer.
    d.apply_radiant_attractor(2.5, 4.5, AttractorPart::AnyPart);
    assert_eq!(d.radiant_attractor_until, Some(5.5));
    assert_eq!(d.radiant_attractor_part, AttractorPart::Torso);
    // After expiry, a new spawn sets the new AutoTargetPart.
    d.apply_radiant_attractor(6.0, 9.0, AttractorPart::Head);
    assert_eq!(d.radiant_attractor_until, Some(9.0));
    assert_eq!(d.radiant_attractor_part, AttractorPart::Head);
}

#[test]
fn point_attraction_spawns_head_bubble_and_redirects_pellets_to_head() {
    let pool = crate::data::mods::pool_for_weapon("boar_prime");
    let pa = pool.iter().find(|m| m.id == "point_attraction").unwrap();
    let boar = WeaponBase::from_data("boar_prime", false, &[]);
    let chipflip = crate::data::arcanes::for_slot("primary", "shotgun_chipflip")
        .expect("shotgun_chipflip")
        .fx(5, StackPolicy::Emergent, &[], crate::data::tenno::default_tenno());

    let run_boar = |mods: &[&crate::model::ModDef]| {
        let panel = resolve(&boar, mods, StackPolicy::Emergent);
        let mut arena = Arena::training(2.0);
        arena.target_at = Vec2::new(0.0, CONTACT_RANGE_M + 10.0);
        let mut p = FightParams::from_panel(&panel, &arena, &chipflip);
        p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
        p.scene_3d = Some(scene_single_at_z(12.0, 1.0));
        let rec = record(&p, 7, 0.0, 2.0, 100_000, 0);
        let (mut head_hits, mut body_hits) = (0u32, 0u32);
        for ev in rec.events() {
            if let Kind::Damage(d) = &ev.kind {
                if d.origin == Origin::Own && !d.radial {
                    if d.head {
                        head_hits += 1;
                    } else {
                        body_hits += 1;
                    }
                }
            }
        }
        (head_hits, body_hits)
    };

    let (base_head, base_body) = run_boar(&[]);
    let (pa_head, pa_body) = run_boar(&[pa]);
    // Without Point Attraction, wide shotgun spread misses many pellets; with Point Attraction,
    // Avatar::DamageDD backfills the HEAD bone token from SetHitPart(1), spawning a 2 m HEAD
    // bubble that pulls subsequent pellets into the head.
    assert!(
        pa_head > base_head,
        "Point Attraction HEAD bubble must redirect spread pellets into head (base head={base_head}, pa head={pa_head})"
    );
    assert!(
        pa_head + pa_body > base_head + base_body,
        "Point Attraction must convert spread misses into hits (base={}, pa={})",
        base_head + base_body,
        pa_head + pa_body,
    );
}

#[test]
fn point_attraction_replaces_shorter_torso_bubble_with_head_and_preserves_longer() {
    let mut d = super::debuffs::DebuffState::default();
    let mut foe = crate::target::Foe::training_dummy();

    // Existing shorter Torso bubble (remaining 1.0 s < 2.0 s) is removed and replaced with Head.
    d.attractor.push(2.0);
    d.apply_radiant_attractor(0.0, 2.0, AttractorPart::Torso);
    assert!(d.point_attraction(&foe, 1.0, 2.0));
    assert_eq!(d.radiant_attractor_until, Some(3.0));
    assert_eq!(d.radiant_attractor_part, AttractorPart::Head);

    // Existing longer Torso bubble (remaining 2.5 s >= 2.0 s) is preserved unchanged.
    let mut d_long = super::debuffs::DebuffState::default();
    d_long.attractor.push(3.5);
    d_long.apply_radiant_attractor(0.0, 3.5, AttractorPart::Torso);
    assert!(!d_long.point_attraction(&foe, 1.0, 2.0));
    assert_eq!(d_long.radiant_attractor_until, Some(3.5));
    assert_eq!(d_long.radiant_attractor_part, AttractorPart::Torso);

    // Targets with suppress_void_attractor reject Point Attraction.
    foe.suppress_void_attractor = true;
    let mut d_sup = super::debuffs::DebuffState::default();
    assert!(!d_sup.point_attraction(&foe, 1.0, 2.0));
    assert_eq!(d_sup.radiant_attractor_until, None);
}

#[test]
fn attractor_points_anchor_bone_for_head_torso_and_root_vs_bounds_mid_for_any_part_or_missing_head() {
    let scene = scene_single_at_z(10.0, 1.0);
    let (head_sphere, head_aim) = scene.attractor_points(0, AttractorPart::Head).unwrap();
    let (torso_sphere, torso_aim) = scene.attractor_points(0, AttractorPart::Torso).unwrap();
    let (any_sphere, any_aim) = scene.attractor_points(0, AttractorPart::AnyPart).unwrap();

    assert_eq!(head_sphere, head_aim, "HEAD bone attaches sphere and aim to head proxy");
    assert_eq!(torso_sphere, torso_aim, "TORSO bone attaches sphere and aim to torso proxy");
    assert!(head_aim.0[1] > torso_aim.0[1], "head must sit above torso");
    assert!(
        any_sphere.0[1].abs() < 1e-6 && any_aim.0[1] > any_sphere.0[1] + 0.5,
        "ANY_PART attaches capture sphere to victim root (y={}) and aims at bounds midpoint (y={})",
        any_sphere.0[1],
        any_aim.0[1],
    );

    // Victim without a HEAD hit proxy leaves contact token 0: falls back to root sphere + bounds_mid aim.
    let mut headless_input: crate::model::Scene3d =
        serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap();
    headless_input.placement = crate::model::Placement::Supplied;
    headless_input.enemies[0].world.0[11] = 10.0;
    headless_input.enemies[0].proxies.retain(|p| p.part != 1);
    headless_input.head_proxy = headless_input.body_proxy;
    let headless_scene = Scene::new(headless_input, 1).unwrap();
    let (hl_sphere, hl_aim) = headless_scene.attractor_points(0, AttractorPart::Head).unwrap();
    let (hl_any_sphere, hl_any_aim) = headless_scene.attractor_points(0, AttractorPart::AnyPart).unwrap();
    assert_eq!(hl_sphere, hl_any_sphere, "missing HEAD proxy attaches sphere to victim root");
    assert_eq!(hl_aim, hl_any_aim, "missing HEAD proxy falls back aim to bounds midpoint");
}

#[test]
fn point_attraction_applies_across_hp_shields_and_overguard() {
    let pool = crate::data::mods::pool_for_weapon("boar_prime");
    let pa = pool.iter().find(|m| m.id == "point_attraction").unwrap();
    let boar = WeaponBase::from_data("boar_prime", false, &[]);
    let panel = resolve(&boar, &[pa], StackPolicy::Emergent);
    let void_idx = super::debuffs::DEBUFF_ROSTER
        .iter()
        .position(|(id, _)| *id == "attractor")
        .expect("attractor debuff row");

    for (label, shield, overguard) in [
        ("hp_only", 0.0, 0.0),
        ("shielded", 50_000.0, 0.0),
        ("overguarded", 0.0, 50_000.0),
    ] {
        let mut arena = Arena::training(0.5);
        arena.target_at = Vec2::new(0.0, CONTACT_RANGE_M + 10.0);
        let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, shield);
        p.foe.base_overguard = overguard;
        p.scene_3d = Some(scene_single_at_z(10.0, 1.0));
        let rep = crate::fight::replay(&p, 19, 25);
        let saw_void = rep.frames.iter().any(|f| f.debuffs[0][void_idx] > 0);
        assert!(saw_void, "Point Attraction must apply Void status on {label}");
    }
}

#[test]
fn xatas_whisper_head_vs_body_void_proc_anchors_part_in_3d() {
    let braton = WeaponBase::from_data("braton_prime", false, &[]);
    let panel = resolve(&braton, &[], StackPolicy::Emergent);
    let run_xata = |wp_aim: f64| {
        let mut arena = Arena::training(2.0);
        arena.target_at = Vec2::new(0.0, CONTACT_RANGE_M + 10.0);
        let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
        p.status_chance = 1.0;
        p.fire_rate = 5.0;
        p.abilities = xatas_whisper_abilities();
        p.scene_3d = Some(scene_grid(1, wp_aim));
        let rec = record(&p, 11, 0.0, 2.0, 100_000, 0);
        let (mut head_hits, mut body_hits) = (0u32, 0u32);
        for ev in rec.events() {
            if let Kind::Damage(d) = &ev.kind {
                if d.origin == Origin::Own && !d.radial {
                    if d.head {
                        head_hits += 1;
                    } else {
                        body_hits += 1;
                    }
                }
            }
        }
        (head_hits, body_hits)
    };

    // Aiming at head: first Void proc anchors AutoTargetPart::Head, keeping subsequent hits on head.
    let (h_head, h_body) = run_xata(1.0);
    assert!(h_head > h_body, "headshot Void proc must anchor HEAD (head={h_head}, body={h_body})");

    // Aiming at torso: first Void proc anchors AutoTargetPart::Torso, keeping subsequent hits on torso.
    let (b_head, b_body) = run_xata(0.0);
    assert!(b_body > b_head, "torso Void proc must anchor TORSO (head={b_head}, body={b_body})");
}

#[test]
fn projectile_attractor_wave_suppression_bounce_clear_and_opt_out() {
    let scene = scene_single_at_z(10.0, 0.0);
    let eligible = [true];
    let bubble = [ActiveAttractor {
        body: 0,
        radius_m: 2.0,
        strength: 1.0,
        part: AttractorPart::Torso,
        enforce_min_speed: false,
        lifespan_remaining: 0.0,
    }];

    // 1. Nataruk Perfect (InstantTurn=true, is_wave_projectile=true, clear_hit=false):
    //    off-axis shot captured by 2 m Void bubble hits body 0 ONCE (duplicate loop passes suppressed by +0x18b0).
    let nataruk = WeaponBase::from_data("nataruk_perfect", false, &[]);
    let mut nat_flight = scene.trace_for_form(
        None, false, 8.0, 0.0, Some(80.0), None, 0.0, true, false, 0.2,
        nataruk.ballistics.and_then(|b| b.wave_resize), 300.0, &eligible, None,
    );
    assert!(nat_flight.impacts.is_empty(), "off-axis 8 deg shot at 10 m misses without bubble");
    let nat_origin = nat_flight.muzzle;
    let captured = scene.apply_attractors(
        &mut nat_flight, nat_origin, Some(80.0), 0.2, 300.0, 0.0, true,
        &eligible, nataruk.ballistics, None, &bubble,
    );
    assert!(captured, "Nataruk must be captured by 2 m Void bubble");
    let body0_hits = nat_flight.impacts.iter().filter(|h| h.body == 0).count();
    assert_eq!(body0_hits, 1, "WaveProjectile +0x18b0 must suppress repeat hits on body 0");

    // 2. Kunai Incarnon (attractor_immune=true): identical off-axis shot ignores the 2 m Void bubble.
    let kunai = WeaponBase::from_data("kunai_incarnon", false, &[]);
    let mut kunai_flight = scene.trace_for_form(
        None, false, 8.0, 0.0, Some(80.0), None, 0.0, false, false, 0.0,
        None, 300.0, &eligible, None,
    );
    let kunai_origin = kunai_flight.muzzle;
    let captured_kunai = scene.apply_attractors(
        &mut kunai_flight, kunai_origin, Some(80.0), 0.0, 300.0, 0.0, false,
        &eligible, kunai.ballistics, None, &bubble,
    );
    assert!(!captured_kunai, "CanBeAttracted=0 weapon must opt out of attraction");
    assert!(kunai_flight.impacts.is_empty(), "opt-out shot must remain unsteered");

    // 3. Tenet Arca Plasmor (clear_hit_entities_on_contact=true, max_bounces=4):
    //    captured by Void bubble and strikes target.
    let tap = WeaponBase::from_data("tenet_arca_plasmor", false, &[]);
    let mut tap_flight = scene.trace_for_form(
        None, true, 0.0, 0.0, Some(100.0), None, 0.0, true, false, 0.4,
        tap.ballistics.and_then(|b| b.wave_resize), 60.0, &eligible, None,
    );
    let tap_origin = tap_flight.muzzle;
    let captured_tap = scene.apply_attractors(
        &mut tap_flight, tap_origin, Some(100.0), 0.4, 60.0, 0.0, true,
        &eligible, tap.ballistics, None, &bubble,
    );
    assert!(captured_tap, "Tenet Arca Plasmor must be captured by Void bubble");
    assert!(!tap_flight.impacts.is_empty(), "Tenet Arca Plasmor must strike body 0 inside bubble");
}

#[test]
fn torid_incarnon_beam_captured_by_void_bubble_seeds_chains() {
    let torid = WeaponBase::from_data("torid_incarnon", false, &[]);
    let panel = resolve(&torid, &[], StackPolicy::Emergent);
    let mut arena = Arena::training(1.5);
    arena.target_at = Vec2::new(0.0, CONTACT_RANGE_M + 10.0);
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    for idx in 1..4 {
        p.others.push(crate::formation::FoeSpec {
            id: format!("chain_neighbor_{idx}"),
            params: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
            at: Vec2::new(2.0 * idx as f64, CONTACT_RANGE_M + 10.0),
            body_parts: crate::target::BodyPart::humanoid(),
        });
    }
    p.status_chance = 1.0;
    p.abilities = xatas_whisper_abilities();
    p.scene_3d = Some(scene_grid(2, 0.0));
    let rec = record(&p, 5, 0.0, 1.5, 100_000, 0);
    let body0_hits = rec
        .events()
        .iter()
        .filter(|e| e.subject == Some(0) && matches!(&e.kind, Kind::Damage(d) if d.origin == Origin::Own))
        .count();
    let chain_hits = rec
        .events()
        .iter()
        .filter(|e| {
            e.subject.is_some_and(|s| s != 0)
                && matches!(&e.kind, Kind::Damage(d) if matches!(d.origin, Origin::Chain | Origin::Own))
        })
        .count();
    assert!(body0_hits > 0, "Torid Incarnon beam must hit primary target under Void bubble");
    assert!(chain_hits > 0, "Torid Incarnon Avatar hit under Void bubble must seed chain to neighbors");
}
