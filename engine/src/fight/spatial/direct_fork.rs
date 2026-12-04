// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{beam::ForkedDirect, FightParams};
use crate::{
    model::BeamSpreadMode,
    scene::{DirectBeam, RayScreen},
};

#[wfsim_gas_macro::metered]
pub(super) fn supports(
    active: &FightParams,
    mode: Option<BeamSpreadMode>,
    cone: Option<f64>,
    pinpoint: bool,
    tendrils: u32,
    recording: bool,
    head_attractors: &[bool],
) -> bool {
    let stochastic = match mode {
        None => !pinpoint,
        Some(BeamSpreadMode::ChildQuat { .. } | BeamSpreadMode::Smoothed { .. }) => {
            cone.is_some_and(|cone| cone > 0.)
        }
        Some(BeamSpreadMode::Fan { .. }) => false,
    };
    stochastic
        && !recording
        && active.infinite_body_punch_through
        && active.homing.is_none()
        && !active.projectile_reverse_query
        && active.ballistics.is_none_or(|b| b.wave_resize.is_none())
        && !head_attractors.iter().any(|&active| active)
        && !active
            .beam
            .is_some_and(|b| b.chain_hops > 0 || b.damage_radius_m > 0. || b.beams_count > 1)
        && (tendrils == 0 || active.tendril_max == 0)
}

pub(super) struct DirectFork<'a> {
    beam: DirectBeam<'a>,
    slots: Vec<Option<usize>>,
    retained: [u64; 2],
    direct: Vec<ForkedDirect>,
}

#[wfsim_gas_macro::metered]
impl<'a> DirectFork<'a> {
    pub(super) fn new(beam: DirectBeam<'a>, bodies: usize) -> Self {
        Self { beam, slots: vec![None; bodies], retained: [0; 2], direct: Vec::new() }
    }

    pub(super) fn push_ray(&mut self, deviation: f64, phase: f64, screen: Option<&mut RayScreen>) {
        let mut ray = self.beam.ray(deviation, phase, screen);
        ray.contacts(self.retained, |body, part, contact| {
            if let Some(slot) = self.slots[body] {
                let direct = &mut self.direct[slot];
                direct.tags += 1;
                if direct.impact.part != 1 && part == 1 {
                    direct.impact = contact.unwrap().impact();
                    if body < 64 { self.retained[1] |= 1 << body; }
                }
            } else {
                self.slots[body] = Some(self.direct.len());
                self.direct.push(ForkedDirect { impact: contact.unwrap().impact(), tags: 1, seed: None });
                if body < 64 {
                    self.retained[0] |= 1 << body;
                    if part == 1 { self.retained[1] |= 1 << body; }
                }
            }
        });
    }

    pub(super) fn into_direct(self) -> Vec<ForkedDirect> { self.direct }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::spatial::beam::{forked_seeds, RadiusCache},
        model::{Placement, Scene3d},
        rules::geometry::{Affine, Proxy, Shape},
        scene::{fixture, Impact, Scene},
    };
    use std::sync::Arc;

    fn fixture_scene() -> Scene {
        let mut input: Scene3d =
            serde_json::from_value(fixture::scene(1, 3, false, false, false)).unwrap();
        input.placement = Placement::Supplied;
        input.head_proxy = 1;
        input.body_proxy = 0;
        let mut origin = Affine::IDENTITY;
        origin.0[7] = 1.5;
        input.player.bones[input.player.muzzle.bone] = origin;
        input.player.bones[input.camera.bone] = origin;
        input.player.muzzle.local = Affine::IDENTITY;
        input.camera.local = Affine::IDENTITY;

        let sphere = |slot: usize, part, x, z, radius| {
            let mut world = origin;
            world.0[3] = x;
            world.0[11] = z;
            Proxy {
                cache_index: slot,
                bone_token: slot as u32,
                part,
                world,
                shape: Shape::Sphere { radius },
                ray_enabled: true,
            }
        };
        let proxies = [
            vec![
                sphere(0, 0, 0., 8., 0.38),
                sphere(1, 1, 0.9, 8., 0.24),
                sphere(2, 1, 0., 8., 0.38),
                sphere(3, 0, 0.98, 8.7, 0.2),
            ],
            vec![sphere(0, 0, 0., 4., 0.65)],
            vec![sphere(0, 0, 0., 4., 0.65)],
            vec![sphere(0, 1, 0.9, 8., 0.16)],
            vec![sphere(0, 0, 0., 2., 0.25)],
            vec![sphere(0, 0, 4., 7., 0.25)],
            vec![sphere(0, 0, -4., 7., 0.25)],
            vec![sphere(0, 0, 5., 7., 0.25)],
            vec![sphere(0, 0, -5., 7., 0.25)],
        ];
        for (enemy, proxies) in input.enemies.iter_mut().zip(proxies) {
            enemy.world = Affine::IDENTITY;
            enemy.controller.scale = 1.;
            enemy.proxies = proxies;
            enemy.radial_proxy = None;
        }
        Scene::new(input, 9)
            .unwrap()
            .with_shooting_policy(Some(0.), 0.)
    }

    fn assert_impact(actual: Impact, expected: Impact) {
        assert_eq!(
            (actual.body, actual.proxy, actual.part),
            (expected.body, expected.proxy, expected.part)
        );
        assert_eq!(
            actual.point.0.map(f64::to_bits),
            expected.point.0.map(f64::to_bits)
        );
        assert_eq!(
            actual.exit.0.map(f64::to_bits),
            expected.exit.0.map(f64::to_bits)
        );
        assert_eq!(actual.seconds.to_bits(), expected.seconds.to_bits());
        assert_eq!(actual.travel.to_bits(), expected.travel.to_bits());
        assert_eq!(actual.material.to_bits(), expected.material.to_bits());
        assert_eq!(actual.remaining.to_bits(), expected.remaining.to_bits());
        assert_eq!(
            actual.radial_distance.to_bits(),
            expected.radial_distance.to_bits()
        );
        assert_eq!(actual.radial, expected.radial);
    }

    #[test]
    fn direct_fork_preserves_discovery_order_and_first_head_impact() {
        let scene = Arc::new(fixture_scene());
        let eligible = [true, true, true, true, false, true, true, true, true];
        let active = FightParams {
            infinite_body_punch_through: true,
            ..FightParams::default()
        };
        let form = active.form.id();
        let head_dev = libm::atan(0.9 / 8.).to_degrees();
        let rays = [
            (0., 0.),
            (25., 0.),
            (head_dev, 0.),
            (0., 0.),
            (head_dev + 0.5, 0.),
        ];
        for (screened, budget) in [(false, 20.), (true, 20.), (false, 0.), (true, 0.)] {
            let mut old_screen = None;
            let mut new_screen = None;
            let beam =
                DirectBeam::new(&scene, &eligible, form, false, None, Some(8.), 15., 0., budget);
            let mut direct = DirectFork::new(beam, eligible.len());
            let mut paths = Vec::new();
            for (dev, phase) in rays {
                paths.push(
                    scene.trace_for_form_screened(
                        Some(form),
                        false,
                        dev,
                        phase,
                        Some(8.),
                        None,
                        budget,
                        true,
                        false,
                        0.,
                        None,
                        15.,
                        &eligible,
                        None,
                        screened
                            .then(|| RayScreen::bind(&mut old_screen, &scene))
                            .flatten(),
                    ),
                );
                direct.push_ray(
                    dev,
                    phase,
                    screened
                        .then(|| RayScreen::bind(&mut new_screen, &scene))
                        .flatten(),
                );
            }
            assert!(paths[1].impacts.is_empty());
            assert_eq!(
                paths[0].impacts.last().map(|i| (i.body, i.proxy, i.part)),
                Some((0, 0, 0))
            );
            let replacement = *paths[2].impacts.iter().find(|i| i.body == 0).unwrap();
            assert_eq!((replacement.proxy, replacement.part), (1, 1));
            assert!(replacement.material > 0.8);
            if budget > 0. {
                assert!(replacement.remaining < budget as f32 - replacement.material as f32);
            } else {
                assert_eq!(replacement.remaining.to_bits(), 0);
            }

            let expected = forked_seeds(
                &scene,
                &mut paths,
                &active,
                &eligible,
                &eligible,
                0,
                &mut RadiusCache::default(),
            );
            let actual = direct.into_direct();
            let recipients: Vec<_> = actual
                .iter()
                .map(|entry| (entry.impact.body, entry.tags, entry.impact.part))
                .collect();
            assert_eq!(recipients, [(1, 4, 0), (2, 4, 0), (0, 4, 1), (3, 2, 1)]);
            assert_impact(actual[2].impact, replacement);
            for (actual, expected) in actual.iter().zip(expected.direct) {
                assert_eq!(actual.tags, expected.tags);
                assert!(actual.seed.is_none());
                assert_impact(actual.impact, expected.impact);
            }
        }
    }

    #[test]
    fn direct_fork_matches_flights_across_aim_regimes_and_segment_modes() {
        let active = FightParams {
            infinite_body_punch_through: true,
            ..FightParams::default()
        };
        let form = active.form.id();
        for regime in [0, 1] {
            let scene =
                fixture_scene().with_aim_regimes(1 - regime, [(form.to_owned(), regime)].into());
            for (speed, range, width) in [
                (Some(1e6), 1e7, 0.25),
                (Some(3.), 15., 0.25),
                (None, 8.25, -0.05),
            ] {
                for head in [false, true] {
                    let eligible = [false, true, true, true, true, true, true, true, true];
                    let beam = DirectBeam::new(
                        &scene, &eligible, form, head, None, speed, range, width, 10.,
                    );
                    let mut direct = DirectFork::new(beam, eligible.len());
                    let mut paths = Vec::new();
                    for ray in 0..64 {
                        let dev = f64::from(ray % 16) * 1.75;
                        let phase = f64::from(ray) * (1. / 64.);
                        paths.push(scene.trace_for_form(
                            Some(form),
                            head,
                            dev,
                            phase,
                            speed,
                            None,
                            10.,
                            true,
                            false,
                            width,
                            None,
                            range,
                            &eligible,
                            None,
                        ));
                        direct.push_ray(dev, phase, None);
                    }
                    let expected = forked_seeds(
                        &scene,
                        &mut paths,
                        &active,
                        &eligible,
                        &eligible,
                        0,
                        &mut RadiusCache::default(),
                    );
                    let actual = direct.into_direct();
                    assert_eq!(actual.len(), expected.direct.len());
                    for (actual, expected) in actual.iter().zip(expected.direct) {
                        assert_eq!(actual.tags, expected.tags);
                        assert_impact(actual.impact, expected.impact);
                    }
                }
            }
        }
    }

    #[test]
    fn direct_fork_requires_stochastic_unrecorded_infinite_body_pass() {
        let mut active = FightParams {
            infinite_body_punch_through: true,
            ..FightParams::default()
        };
        let mode = BeamSpreadMode::Smoothed {
            smooth_time: 0.1,
            horizontal_ratio: 0.5,
        };
        assert!(supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            0,
            false,
            &[false]
        ));
        assert!(supports(&active, None, None, false, 0, false, &[false]));
        assert!(!supports(
            &active,
            Some(mode),
            Some(0.),
            false,
            0,
            false,
            &[false]
        ));
        assert!(!supports(&active, None, None, true, 0, false, &[false]));
        assert!(!supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            0,
            true,
            &[false]
        ));
        assert!(!supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            0,
            false,
            &[true]
        ));
        active.tendril_max = 1;
        assert!(!supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            1,
            false,
            &[false]
        ));
        active.projectile_reverse_query = true;
        assert!(!supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            0,
            false,
            &[false]
        ));
        active.projectile_reverse_query = false;
        active.infinite_body_punch_through = false;
        assert!(!supports(
            &active,
            Some(mode),
            Some(1.),
            false,
            0,
            false,
            &[false]
        ));
    }
}
