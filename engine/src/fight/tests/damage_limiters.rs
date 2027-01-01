// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::data::enemies::{
    AttenuationSpec, ExcessDamperSpec, FilteredTierCurve, FixedAttenuation,
};
use crate::fight::target_state::HitKind::*;

#[test]
fn conditional_and_demolisher_controls() {
    let curve = FilteredTierCurve {
        hit_types: (1 << Melee as u32) | (1 << Radial as u32),
        tiers: vec![
            (1000., 0.),
            (2500., 0.2),
            (5000., 0.3),
            (10000., 0.6),
            (20000., 0.8),
            (40000., 0.9),
        ],
        ..Default::default()
    };
    let charger = [curve.clone()];
    let escort = [
        FilteredTierCurve {
            tiers: vec![(1000., 0.), (4000., 0.5), (10000., 0.8), (15000., 0.9)],
            ..curve
        },
        FilteredTierCurve {
            use_as_default: true,
            tiers: vec![(400., 0.), (600., 0.5), (1000., 1.)],
            ..Default::default()
        },
    ];
    for (amount, expected, polyp) in [
        (20000., 7950., 4700.),
        (60000., 11950.0009765625, 8700.0009765625),
        (100000., 15950.001953125, 12700.001953125),
    ] {
        for kind in [Melee, Radial] {
            assert_eq!(attenuation::filtered(&charger, kind, 0, amount), expected);
            assert_eq!(attenuation::filtered(&escort, kind, 0, amount), polyp);
        }
        for kind in [Trace, Projectile, Dot, Script] {
            assert_eq!(attenuation::filtered(&charger, kind, 0, amount), amount);
            assert_eq!(attenuation::filtered(&escort, kind, 0, amount), 500.);
        }
    }
}

#[test]
fn stage_one_and_two_packet_replays() {
    let foe = Foe {
        base_health: 120000.,
        level: 30,
        base_level: 30,
        attenuation: Some(AttenuationSpec::Fixed {
            fixed_post_crit: FixedAttenuation {
                peak_floor: 15000.,
                peak_fraction: 0.2,
                peak_high: Some(0.05),
                dps_floor: 50000.,
                dps_low: 0.4,
                dps_high: 0.2,
                upper_level: 50,
                recovery_seconds: 2.,
                native_pellet_factor: 1.,
            },
        }),
        excess_damper: Some(ExcessDamperSpec {
            threshold: 500.,
            scale: 0.1,
            window_seconds: 0.25,
        }),
        ..frail_target(TargetMode::InstantRespawn, 0., 0.)
    };
    let mut state = TargetState::spawn(&foe, crate::rules::space::Vec2::new(0., 0.));
    let mit = DebuffState::default().mitigation(0., 1., 0., 1.);
    for (t, expected) in [(0., 1026.), (0.1, 507.), (0.25, 507.), (0.251, 1026.)] {
        let hit = state.apply(
            25000.,
            TypeShares::single(DamageType::Impact),
            false,
            t,
            &foe,
            false,
            &mit,
            WeaponDamageRules {
                rate: 2.,
                ..1.0.into()
            },
            None,
        );
        assert_eq!(hit.health, expected);
    }
}

#[test]
fn segments_stop_hits_and_ticks_and_reset_at_respawn() {
    for n in [2, 3] {
        let foe = Foe {
            base_health: 600.,
            health_segments: Some(n),
            ..frail_target(TargetMode::InstantRespawn, 0., 0.)
        };
        let mut state = TargetState::spawn(&foe, crate::rules::space::Vec2::new(0., 0.));
        let mit = DebuffState::default().mitigation(0., 1., 0., 1.);
        for i in 1..=n + 1 {
            let hit = state.apply(
                900.,
                TypeShares::single(DamageType::Impact),
                false,
                0.,
                &foe,
                false,
                &mit,
                WeaponDamageRules {
                    kind: if i % 2 == 0 { Dot } else { Trace },
                    ..1.0.into()
                },
                None,
            );
            assert_eq!((hit.health, hit.killed), (600. / f64::from(n), i == n));
        }
    }
}

#[test]
fn independent_part_brackets() {
    let mut params = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 100.),
        duration_seconds: 0.01,
        crit_multiplier: 2.,
        ..flat_base()
    };
    let damage = |p: &FightParams| run_once(p, &mut Rng::new(1)).sources.direct;
    let base = damage(&params);
    assert!(base > 0.);
    params.body_parts[0].fixed_damage_multiplier = 0.1;
    assert_eq!(damage(&params), base * 0.1);
    params.body_parts[0].flat_crit_chance = 1.;
    assert_eq!(damage(&params), base * 0.2);
    params.body_parts[0].crit_tier_bonus = 1;
    assert_eq!(damage(&params), base * 0.3);
    let part = &mut params.body_parts[0];
    part.multiplier = 1.5;
    part.melee_multiplier = Some(0.1);
    assert_eq!(part.location_multiplier(false), 1.5);
    assert_eq!(part.location_multiplier(true), 0.1);
}

#[test]
fn sweep_proxy_selects_local_modifiers() {
    let mut p = flat_base();
    p.form = crate::model::FormKind::Neutral;
    p.foe.proxy_body_parts = vec![Some("bulb".into())];
    p.body_parts.push(BodyPart {
        name: "bulb".into(),
        melee_multiplier: Some(0.1),
        multiplier: 1.5,
        fixed_damage_multiplier: 0.5,
        flat_crit_chance: 1.,
        crit_tier_bonus: 1,
        ..Default::default()
    });
    let hit = crate::rules::geometry::MeleeSweepHit {
        body: 1,
        proxy: 0,
        part: 0,
        point: crate::rules::geometry::Vec3([0.; 3]),
        distance: 1.,
        time_norm: 0.,
        step_order: 0,
    };
    let part = crate::scene::sweep_part(&p.foe, &p.body_parts, &hit, false);
    assert_eq!(
        p.part_value_at(part, &p, 0., 0.) * part.fixed_damage_multiplier,
        0.05
    );
    assert_eq!(part.flat_crit_chance, 1.);
    assert_eq!(part.crit_tier_bonus, 1);
}

#[test]
fn filter_order_part_and_ability_override() {
    let curves = [FilteredTierCurve {
        hit_part: Some(1),
        hit_types: 1 << Trace as u32,
        apply_to_abilities: true,
        tiers: vec![(400., 0.), (600., 1.)],
        ..Default::default()
    }];
    assert_eq!(attenuation::filtered(&curves, Trace, 1, 1000.), 400.);
    assert_eq!(attenuation::filtered(&curves, Trace, 0, 1000.), 1000.);
    assert_eq!(attenuation::filtered(&curves, Script, 0, 1000.), 400.);
}
