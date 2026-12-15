// SPDX-License-Identifier: AGPL-3.0-or-later

use super::super::ordinary;
use super::*;
use crate::rules::{damage::DamageType, rng::Rng};

#[test]
fn grouped_choices_and_rng_state_match_the_one_hit_sampler() {
    let mut dense = DamageVector::new();
    for (i, kind) in DamageType::ALL.into_iter().enumerate() {
        dense.set(kind, 3.0_f64.powi(i as i32 - 9));
    }
    let exceptional = DamageVector::new()
        .with(DamageType::Impact, -1.0)
        .with(DamageType::Slash, -0.0)
        .with(DamageType::Heat, f64::NAN)
        .with(DamageType::Cold, f64::from(f32::MAX))
        .with(DamageType::Toxin, f64::from(f32::MAX))
        .with(DamageType::Void, f64::NAN)
        .with(DamageType::Tau, f64::INFINITY);
    let all = SceneProcHandlers::all();
    let none = SceneProcHandlers {
        ordinary_mask: 0,
        void: false,
        tau: false,
        tau_impact: false,
        tau_puncture: false,
        tau_slash: false,
    };
    let mask_sequence = [
        all,
        all,
        SceneProcHandlers {
            ordinary_mask: all.ordinary_mask | (1 << 25),
            ..all
        },
        none,
        SceneProcHandlers { tau: true, ..none },
        SceneProcHandlers { void: true, ..none },
        SceneProcHandlers {
            ordinary_mask: 1 << 4,
            ..none
        },
        all,
    ];
    for vector in [dense, exceptional, DamageVector::new()] {
        let mut group = SceneProcDraw::new(&vector);
        let mut rng = Rng::new(7);
        let mut reference_rng = rng;
        let forced = [DamageType::True, DamageType::Gas];
        for i in 0..4_096 {
            let handlers = mask_sequence[i % mask_sequence.len()];
            let chances = [f32::NAN, -1.0, -0.0, 0.01, 0.5, 1.0, 1.4, 4.25];
            let chance = chances[(i / mask_sequence.len()) % chances.len()];
            let mut expected = forced.to_vec();
            ordinary::sample(
                chance,
                0,
                || scene_weights(&vector, handlers),
                || reference_rng.unit(),
                |choice| {
                    if let Some(id) = choice {
                        expected.push(match id {
                            30 => DamageType::Void,
                            31 => DamageType::Tau,
                            32 => DamageType::TauImpact,
                            33 => DamageType::TauPuncture,
                            34 => DamageType::TauSlash,
                            other => super::super::ORDINARY_DAMAGE_TYPES[other],
                        });
                    }
                },
            );
            let actual = group.hit_procs(&forced, f64::from(chance), handlers, &mut rng);
            assert_eq!(actual, expected, "iteration {i}");
            assert_eq!(rng.state(), reference_rng.state(), "iteration {i}");
        }
    }
}

#[test]
fn grouped_hit_procs_keep_forced_order_and_per_hit_saturation() {
    let vector = DamageVector::new()
        .with(DamageType::Heat, 1.0)
        .with(DamageType::Void, 1.0)
        .with(DamageType::Tau, 1.0);
    let all = SceneProcHandlers::all();
    let heat = SceneProcHandlers {
        void: false,
        tau: false,
        ..all
    };
    let void = SceneProcHandlers {
        ordinary_mask: 0,
        void: true,
        tau: false,
        tau_impact: false,
        tau_puncture: false,
        tau_slash: false,
    };
    let tau = SceneProcHandlers {
        ordinary_mask: 0,
        void: false,
        tau: true,
        tau_impact: false,
        tau_puncture: false,
        tau_slash: false,
    };
    let mut forced = vec![DamageType::True, DamageType::Gas];
    forced.extend(std::iter::repeat_n(DamageType::Heat, 254));
    forced.extend(std::iter::repeat_n(DamageType::Void, 255));
    forced.extend(std::iter::repeat_n(DamageType::Tau, 256));
    let mut group = SceneProcDraw::new(&vector);
    let mut rng = Rng::new(23);
    let mut reference_rng = rng;

    for (handlers, extra) in [
        (heat, Some(DamageType::Heat)),
        (heat, Some(DamageType::Heat)),
        (void, None),
        (tau, None),
    ] {
        let actual = group.procs_for_hit(&forced, 2.0, handlers, &mut rng);
        let expected =
            super::super::procs_for_hit(&forced, 2.0, &vector, handlers, &mut reference_rng);
        assert_eq!(actual, expected);
        assert_eq!(&actual[..forced.len()], &forced);
        assert_eq!(&actual[forced.len()..], extra.as_slice());
        assert_eq!(rng.state(), reference_rng.state());
    }
}

#[test]
fn chance_failure_leaves_the_cdf_lazy_and_boundaries_stay_inclusive() {
    let vector = DamageVector::new()
        .with(DamageType::Impact, 1.0)
        .with(DamageType::Heat, 1.0);
    let handlers = SceneProcHandlers::all();
    let mut group = SceneProcDraw::new(&vector);
    let mut rng = Rng::new(7);
    let mut reference_rng = rng;
    assert!(group.hit_procs(&[], 0.0, handlers, &mut rng).is_empty());
    assert_eq!(rng.state(), reference_rng.state());
    let failed_chance = f64::from(reference_rng.unit()) * 0.5;
    assert!(failed_chance > 0.0);
    assert!(group.hit_procs(&[], failed_chance, handlers, &mut rng).is_empty());
    assert_eq!(rng.state(), reference_rng.state());
    assert!(group.key.is_none());

    let mut draws = [0.5, 0.5, 0.0, f32::from_bits(0.5_f32.to_bits() + 1)].into_iter();
    let mut choices = Vec::new();
    group.sample(
        0.5,
        handlers,
        || draws.next().unwrap(),
        |choice| choices.push(choice),
    );
    assert_eq!(choices, [Some(0)]);
    let key = group.key;
    group.sample(
        0.25,
        SceneProcHandlers {
            void: false,
            ..handlers
        },
        || 0.5,
        |_| panic!("failed chance"),
    );
    assert_eq!(group.key, key);
    group.sample(
        1.0,
        handlers,
        || draws.next().unwrap(),
        |choice| choices.push(choice),
    );
    assert_eq!(choices, [Some(0), Some(3)]);
    assert_eq!(draws.next(), None);
}

#[test]
fn overflowed_total_preserves_multiply_and_first_infinite_prefix() {
    let vector = DamageVector::new()
        .with(DamageType::Impact, f64::from(f32::MAX))
        .with(DamageType::Heat, f64::from(f32::MAX))
        .with(DamageType::Tau, f64::INFINITY);
    let mut group = SceneProcDraw::new(&vector);
    let mut draws = [0.0, 0.0, 0.0, 0.5].into_iter();
    let mut choices = Vec::new();
    group.sample(
        2.0,
        SceneProcHandlers::all(),
        || draws.next().unwrap(),
        |choice| choices.push(choice),
    );
    assert_eq!(choices, [None, Some(3)]);
    assert_eq!(draws.next(), None);
}

#[test]
fn paired_rng_matches_two_scalar_draws_bitwise() {
    for seed in [
        0u64,
        1,
        7,
        u64::MAX,
        1u64 << 63,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
        0xdead_beef_cafe_babe,
    ] {
        let mut scalar = Rng::new(seed);
        let mut paired = scalar;

        for i in 0..4096 {
            scalar.unit();
            let expected = scalar.unit();
            let actual = paired.unit_pair();

            assert_eq!(
                actual.to_bits(),
                expected.to_bits(),
                "seed={seed:#x} i={i}"
            );
            assert_eq!(paired.state(), scalar.state());

            if i % 7 == 0 {
                assert_eq!(
                    paired.unit().to_bits(),
                    scalar.unit().to_bits()
                );
            }
        }
    }
}

#[test]
fn paired_proc_boundaries_match_scalar_stream() {
    let mixed = DamageVector::new()
        .with(DamageType::Impact, 1.0)
        .with(DamageType::Heat, 1e-12)
        .with(DamageType::Toxin, 1.0)
        .with(DamageType::Void, 2.0);

    let infinite = DamageVector::new()
        .with(DamageType::Heat, f64::from(f32::MAX))
        .with(DamageType::Cold, f64::from(f32::MAX));

    for vector in [mixed, infinite, DamageVector::new()] {
        let mut group = SceneProcDraw::new(&vector);
        let all = SceneProcHandlers::all();
        let mut reference = Rng::new(0x1234_5678);
        let mut actual = reference;

        for n in [0usize, 1, 253, 254, 255, 256] {
            let forced = vec![DamageType::Heat; n];

            for chance in [
                f32::NAN,
                -1.0,
                -0.0,
                0.0,
                f32::from_bits(1),
                0.5,
                1.0_f32.next_down(),
                1.0,
                1.0_f32.next_up(),
                2.0_f32.next_down(),
                2.0,
                2.0_f32.next_up(),
                3.75,
                254.0,
                255.0,
                255.25,
                256.0,
            ] {
                let expected = super::super::procs_for_hit(
                    &forced, chance.into(), &vector,
                    all, &mut reference,
                );
                let got = group.hit_procs(
                    &forced, chance.into(), all, &mut actual,
                );

                assert_eq!(got, expected, "n={n} chance={chance}");
                assert_eq!(
                    actual.state(),
                    reference.state(),
                    "n={n} chance={chance}"
                );
            }
        }
    }
}
