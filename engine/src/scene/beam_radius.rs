// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{radial_bounds::RadialBounds, Scene, Vec3};

pub(crate) struct BeamRadiusQuery<'a> {
    scene: &'a Scene,
    point: Vec3,
    radius: f64,
    bounds: Option<RadialBounds>,
}

#[wfsim_gas_macro::metered]
impl Scene {
    pub(crate) fn beam_radius_query(&self, point: Vec3, radius: f64) -> BeamRadiusQuery<'_> {
        BeamRadiusQuery {
            scene: self,
            point,
            radius,
            bounds: RadialBounds::query(point, radius),
        }
    }
}

#[wfsim_gas_macro::metered]
impl BeamRadiusQuery<'_> {
    pub(crate) fn contains(&self, index: usize) -> bool {
        let body = &self.scene.bodies[index];
        if self
            .bounds
            .zip(body.radial_bounds)
            .is_some_and(|(query, bounds)| !query.overlaps(bounds))
        {
            return false;
        }
        // An empty set of proxies has distance +infinity, which an infinite radius includes.
        if self.radius == f64::INFINITY {
            return true;
        }
        body.proxies.iter().any(|p| p.proxy.ray_enabled && p.collider.distance(self.point) <= self.radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Placement, Scene3d};
    use crate::rules::geometry::Affine;
    use crate::scene::fixture;

    #[test]
    fn beam_radius_matches_exact_body_predicate() {
        let mut input: Scene3d =
            serde_json::from_value(fixture::scene(1, 3, false, false, false)).unwrap();
        input.placement = Placement::Supplied;
        for (i, b) in input.enemies.iter_mut().take(2).enumerate() {
            let scale = if i == 0 { 0.125 } else { 1. };
            b.controller.scale = scale as f32;
            b.world = Affine([
                scale,
                scale * 0.00006,
                0.,
                i as f64 * 3.,
                0.,
                scale,
                0.,
                0.,
                0.,
                0.,
                scale,
                4.,
            ]);
        }
        let mut scene = Scene::new(input, 9).unwrap();
        assert!(scene.bodies[0].radial_bounds.is_none());
        assert!(scene.bodies[1].radial_bounds.is_some());
        for proxy in std::sync::Arc::make_mut(&mut std::sync::Arc::make_mut(&mut scene.bodies)[2].proxies) {
            proxy.proxy.ray_enabled = false;
        }
        let bodies_mut = std::sync::Arc::make_mut(&mut scene.bodies);
        bodies_mut[2].radial_bounds = RadialBounds::prepare(&bodies_mut[2].proxies);
        assert_eq!(
            scene.distance_to_body(scene.beam_center(2), 2),
            f64::INFINITY
        );

        for point in [
            scene.beam_center(0),
            scene.beam_center(1),
            Vec3([4000., 0., 4000.]),
            Vec3([5000., 0., 5000.]),
            Vec3([f64::NAN, 0., 0.]),
            Vec3([f64::INFINITY, 0., 0.]),
        ] {
            for body in 0..scene.body_count() {
                let distance = scene.distance_to_body(point, body);
                for radius in [
                    -1.,
                    -0.,
                    0.,
                    distance.next_down(),
                    distance,
                    distance.next_up(),
                    2.3,
                    4096.,
                    5000.,
                    f64::INFINITY,
                    f64::NAN,
                ] {
                    assert_eq!(
                        scene.beam_radius_query(point, radius).contains(body),
                        distance <= radius,
                        "point={point:?}, radius={radius}, body={body}, distance={distance}"
                    );
                }
            }
        }
    }
}
