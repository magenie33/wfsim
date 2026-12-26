// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::rules::rng::Rng;
use crate::scene::{fixture, BodyHit};

fn scene() -> Arc<Scene> {
    let input = serde_json::from_value(fixture::scene(0, 5, false, false, false)).unwrap();
    Arc::new(Scene::new(input, 25).unwrap())
}

fn hits(s: &Scene, ray: Ray, mask: Option<Candidates<'_>>, present: u64) -> Vec<(usize, usize, u8, u64, u64)> {
    let mut out = Vec::new();
    Scene::visit_screened(&s.bodies, &s.bounds, Some(&s.soa), ray, mask,
        |i| (present >> i) & 1 != 0, |BodyHit { body, proxy, part, enter, exit }| {
            out.push((body, proxy, part, enter.to_bits(), exit.to_bits()));
        });
    out
}

#[test]
fn angular_lookup_preserves_original_entries_exits_and_actor_order() {
    let s = scene();
    let mut state = None;
    let screen = RayScreen::bind(&mut state, &s).unwrap();
    let mut rng = Rng::new(0x8392_8ec9);
    let mut all = 0;
    let mut kept = 0;
    for (shift, width) in [(0., 0.3), (0.1, 0.), (-3., 1.), (0., 8.)] {
        let origin = s.muzzle().along(Vec3([1., 0., 0.]), shift);
        for n in 0..4000 {
            let body = &s.bodies[n % s.body_count()];
            let aim = &body.proxies[(n / s.body_count()) % body.proxies.len()];
            let mut component = || (rng.next_f64() - 0.5) * if n % 2 == 0 { 0.8 } else { 8. };
            let line = Vec3([component(), component(), component()]);
            let direction = if n % 5 == 0 {
                aim.proxy.world.direction(Vec3([component() * 1e-8, 1., 0.]))
            } else { aim.center.minus(origin).along(line, 1.) };
            let Some(direction) = direction.normalized() else { continue; };
            let ray = Ray::plain(origin, direction, [1., 5., 23., 100.][n % 4], width);
            let present = if n % 3 == 0 { 0x1ba59a } else { u64::MAX };
            let expected = hits(&s, ray, None, present);
            let head = n % 4 != 0;
            let candidates = screen.candidates(&s, ray, head);
            if width == 0.3 {
                if let Some(c) = &candidates {
                    all += s.soa.proxy_min_x.len();
                    kept += (0..s.body_count()).map(|i| c.slots(i).count_ones() as usize).sum::<usize>();
                }
            }
            assert_eq!(expected, hits(&s, ray, candidates, present), "ray {n}, width {width}");
        }
    }
    assert!(all > 100_000 && kept < all / 2, "{kept}/{all}");
    eprintln!("projected proxy candidates: {kept}/{all}");
}

#[test]
fn angular_masks_keep_tangencies_near_axial_and_fallback_slots() {
    let upstream = scene();
    let mut input = upstream.input().clone();
    input.placement = crate::model::Placement::Supplied;
    for (i, b) in input.enemies.iter_mut().enumerate() {
        let scale = if i == 0 { 0.125 } else if i % 2 == 0 { 0.5 } else { 2.0 };
        b.controller.scale = scale as f32;
        b.world = crate::rules::geometry::Affine([scale, scale * 0.00006, 0., 0., 0., scale, 0., 0., 0., 0., scale, 5.]);
    }
    let s = Arc::new(Scene::new(input, 25).unwrap());
    let mut holder = None;
    let table = RayScreen::bind(&mut holder, &s).unwrap();
    for b in &s.bodies[..3] {
        for p in b.proxies.iter() {
            let (radius, half) = p.proxy.shape.radius_and_half_height();
            for x in [radius.next_down(), radius, radius.next_up(), radius + 0.019, radius + 0.021] {
                let origin = p.proxy.world.point(Vec3([x, half, -20.]));
                for d in [Vec3([0., 0., 1.]), Vec3([1e-161, 1., 0.]), Vec3([0., -1., 0.026]), Vec3([0.024, 1., 0.]), Vec3([-1., 0., -0.])] {
                    let direction = p.proxy.world.direction(d).normalized().unwrap();
                    let ray = Ray::plain(origin, direction, 100., 0.);
                    let mask = table.candidates(&s, ray, false);
                    assert_eq!(hits(&s, ray, None, u64::MAX), hits(&s, ray, mask, u64::MAX));
                }
            }
        }
    }
    for (point, width) in [(Vec3([300., 0., 0.]), 0.), (s.muzzle(), -1.), (s.muzzle(), f64::INFINITY)] {
        let ray = Ray::plain(point, Vec3([0., 0., 1.]), 100., width);
        assert!(table.candidates(&s, ray, false).is_none());
    }
}

#[test]
fn axial_exception_preserves_a_reference_subnormal_root_outside_the_box() {
    use crate::rules::geometry::Affine;
    let shape = Shape::Capsule { radius: 0.01, height: 2. };
    let origin = Vec3([0., 0., 0.2]);
    let direction = Vec3([2.3e-162, 1., 0.]);
    let (enter, _) = shape.interval(origin, direction).unwrap();
    assert_eq!(enter, 0.);

    let mut input = scene().input().clone();
    input.placement = crate::model::Placement::Supplied;
    let b = &mut input.enemies[0];
    b.world = Affine::IDENTITY;
    b.controller.scale = 1.;
    let p = &mut b.proxies[0];
    p.world = Affine::IDENTITY;
    p.shape = shape;
    p.ray_enabled = true;
    let s = Scene::new(input, 25).unwrap();
    assert!(s.bodies[0].radial_bounds.is_some());
    let ray = Ray::plain(origin, direction, 1., 0.);
    let screen = Screen::build(&s, ray);
    let c = screen.candidates(ray, s.body_count()).unwrap();
    assert_eq!(c.x[0] & c.y[0] & 1, 0, "ordinary bounds reject this direction");
    assert_ne!(c.slots(0) & 1, 0, "the exceptional direction retains the slot");
}
