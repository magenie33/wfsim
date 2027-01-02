// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::{geometry::Vec3, space::Vec2};

#[wfsim_gas_macro::metered]
fn kitgun(mods: &[&str], pax: &str, voltage: bool) -> FightParams {
    let id = "rattleguts_secondary";
    let base = WeaponBase::from_data(id, false, &[]);
    let pool = crate::data::mods::pool_for_weapon(id);
    let cards: Vec<_> = mods
        .iter()
        .map(|id| pool.iter().find(|m| m.id == *id).unwrap())
        .collect();
    let panel = crate::build::loadout::resolve(&base, &cards, StackPolicy::Emergent);
    let mut fx = ArcaneFx::none();
    if !pax.is_empty() {
        let a = crate::data::arcanes::for_slot("kitgun", pax).unwrap();
        fx = a.fx(
            a.max_rank,
            StackPolicy::Emergent,
            &["modular"],
            crate::data::tenno::default_tenno(),
        );
    }
    if voltage {
        fx = ArcaneFx::merged(&[fx, arc_stacked("conjunction_voltage")]);
    }
    FightParams::from_panel(&panel, &crate::arena::Arena::training(30.), &fx)
}

#[test]
fn charge_voltage_scales_only_delay() {
    let p = kitgun(&[], "pax_charge", true);
    let mut arc = ArcRuntime::init(&p);
    let battery = p.battery.unwrap();
    let refill = p.magazine_size / battery.regen_per_second;
    for (at, bonus) in [(1., 0.6), (13., 0.)] {
        let span =
            reload::live_reload_time_for_capacity(&p, &p, &mut arc, 0., at, true, p.magazine_size);
        let delay = battery.delay_empty_seconds / (1. + p.reload_bonus + 0.5 + bonus);
        assert!(
            (span - delay - refill).abs() < 1e-8,
            "{span} {delay} {refill}"
        );
    }
}

#[test]
fn charge_does_not_trigger_pressurized_magazine() {
    let shots = |pax, mods: &[&str]| {
        let mut p = kitgun(mods, pax, false);
        p.magazine_size = 12.;
        let r = run_once(&p, &mut Rng::new(7));
        assert!(r.shots > 24);
        r.shots
    };
    let card = &["pressurized_magazine"][..];
    assert!(shots("", card) > shots("", &[]));
    assert_eq!(shots("pax_charge", card), shots("pax_charge", &[]));
}

#[wfsim_gas_macro::metered]
fn seeker(mods: &[&str], voltage: bool) -> FightParams {
    let mut p = kitgun(mods, "pax_seeker", voltage);
    p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
    p.body_parts = all_head();
    p.damage = DamageVector::new().with(DamageType::Impact, 10000.);
    p.fire_rate = 1.;
    p.duration_seconds = 0.95;
    p.respawn_cooldown_seconds = 5.;
    p.others.push(crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: Vec2::new(3., 0.),
    });
    p
}

#[test]
fn seeker_respects_acuity_lock_on_voltage() {
    let field = |mods: &[&str], voltage| {
        let p = seeker(mods, voltage);
        assert_eq!(p.locks("multishot"), !mods.is_empty());
        run_once(&p, &mut Rng::new(42)).sources.field
    };
    let card = &["pistol_acuity"][..];
    assert!(field(card, false) > 0.);
    assert_eq!(field(card, true), field(card, false));
    assert!(field(&[], true) > field(&[], false));

    // Exercise the impact guard independently of panel filtering.
    let mut live = seeker(card, false);
    live.arcane = ArcaneFx::merged(&[live.arcane, arc_stacked("conjunction_voltage")]);
    let mut arc = ArcRuntime::init(&live);
    assert!(arc.total(&live.arcane.buffs, ArcGrant::Multishot, 0.5) > 1.);
    assert_eq!(
        run_once(&live, &mut Rng::new(42)).sources.field,
        field(card, false)
    );
}

#[test]
fn unguided_bolt_intersects_displaced_prone_proxies_only() {
    let mut p = seeker(&[], false);
    let scene = super::larkspur_and_tau4504::line_scene(&[(0., 10.), (3., 10.)], None);
    let offset = Vec3([4., 0., 0.]);
    let origin = |shift, pose| scene.body_part_origin_posed(1, 1, shift, pose);
    let points = [
        origin(Vec3([0.; 3]), 0),
        origin(offset, 0),
        origin(offset, 2),
    ];
    p.scene_3d = Some(std::sync::Arc::new(scene));
    let mut rng = Rng::new(9);
    let (mut fight, _) = open(
        &p,
        Seat::WIELDER,
        &mut rng,
        &crate::record::Record::off(),
        &None,
    );
    let b = &mut fight.bodies[1];
    b.state.overguard = 0.;
    b.debuffs.displacement = Some(displacement::Motion::stationary(offset, 0.));
    b.debuffs.frozen_until = Some(1.);
    b.debuffs.frozen_pose = 2;
    let generation = b.state.generation;
    let mut arc = ArcRuntime::init(&p);
    arc.weapon_kill(Seat::WIELDER, &p, 0., 0, p.target_at, Vec3([0.; 3]), true);
    for (i, point) in points.into_iter().enumerate() {
        let mut bolt = arc.pending_fields[0];
        bolt.attached_host = Some((1, generation));
        bolt.center = Some(point);
        bolt.expires_at = Some(2.);
        let hit = modular::advance_bolt(&mut bolt, &p, &fight.bodies, 0.05, &mut rng);
        assert_eq!(hit, i == 2, "{point:?}");
    }
}
