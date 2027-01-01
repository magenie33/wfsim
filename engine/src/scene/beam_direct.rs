// SPDX-License-Identifier: AGPL-3.0-or-later
use super::{ray_screen::Candidates, BodyHit, FireOrigin, Impact, Ray, RayScreen, Scene, Vec3};
use crate::rules::geometry::rotation;

pub(super) struct LaunchAimFrame {
    pub(super) muzzle: Vec3,
    pub(super) basis_origin: Vec3,
    pub(super) aim_target: Vec3,
    pub(super) anchor: Vec3,
    basis: [f32; 16],
}

#[wfsim_gas_macro::metered]
impl LaunchAimFrame {
    pub(super) fn direction(&self, deviation: f64, phase: f64) -> Vec3 {
        let (s, c) = libm::sincos(deviation.to_radians());
        let (sp, cp) = libm::sincos(phase * std::f64::consts::TAU);
        Vec3(std::array::from_fn(|i| {
            f64::from(self.basis[8 + i]) * c
                + f64::from(self.basis[i]) * s * cp
                + f64::from(self.basis[4 + i]) * s * sp
        }))
    }
}

#[wfsim_gas_macro::metered]
impl Scene {
    pub(super) fn launch_aim_frame(
        &self,
        head: bool,
        eligible: &[bool],
        fire_origin: Option<FireOrigin>,
        regime: u8,
    ) -> LaunchAimFrame {
        let reticle = &self.reticles[usize::from(head)];
        let aim = if self.weakpoint_aim.is_some() {
            &reticle.fallback
        } else {
            reticle
                .hits
                .iter()
                .find(|(body, _)| eligible.get(*body) == Some(&true))
                .map_or(&reticle.fallback, |(_, aim)| aim)
        };
        let muzzle = fire_origin.map_or(self.muzzle, |fire| fire.position);
        let basis_origin = Vec3([aim.basis[12], aim.basis[13], aim.basis[14]].map(f64::from));
        let aim_target = Vec3(aim.target.map(f64::from));
        let eye_forward = Vec3(std::array::from_fn(|i| f64::from(aim.basis[8 + i])));
        let [x, y, z] = muzzle.0.map(|v| v as f32);
        let to_target = aim_target.minus(Vec3([x, y, z].map(f64::from)));
        // EyeBasedAimSource without AlwaysUseAimEndPoint or OverrideLaunchDir launches
        // along D_cam while retaining P_muzzle for visual and close-contact AoE.
        let mut basis = if regime == 1 {
            aim.basis
        } else if to_target.dot(eye_forward) > 0.
            && to_target.dot(to_target) > f64::from(f32::MIN_POSITIVE)
        {
            rotation::look_at(
                [x, y, z, 1.],
                [aim.target[0], aim.target[1], aim.target[2], 1.],
                self.avatar_up,
            )
        } else {
            aim.basis
        };
        if self.recoil_pitch_deg != 0. {
            let (sine, cosine) = libm::sincosf(self.recoil_pitch_deg.to_radians() as f32);
            for axis in 0..3 {
                let (up, forward) = (basis[4 + axis], basis[8 + axis]);
                basis[4 + axis] = up * cosine - forward * sine;
                basis[8 + axis] = up * sine + forward * cosine;
            }
        }
        if self.recoil_yaw_deg != 0. {
            let (sine, cosine) = libm::sincosf(self.recoil_yaw_deg.to_radians() as f32);
            for axis in 0..3 {
                let (right, forward) = (basis[axis], basis[8 + axis]);
                basis[axis] = right * cosine - forward * sine;
                basis[8 + axis] = right * sine + forward * cosine;
            }
        }
        LaunchAimFrame {
            muzzle,
            basis_origin,
            aim_target,
            anchor: reticle.anchor,
            basis,
        }
    }

    /// True when the aimed ray deflected by `(pitch_deg, yaw_deg)` hits
    /// `bodies[target_idx]` first on `required_part` (`Some(0)` body, `Some(1)` head,
    /// `None` any proxy). Checking the nearest proxy rather than any proxy keeps
    /// recoil-up rays that strike the head before grazing the upper torso behind it
    /// from passing a body-aim gate.
    pub(crate) fn recoil_hits_aimed_part(
        &self,
        form_id: Option<&str>,
        target_idx: usize,
        head: bool,
        required_part: Option<u8>,
        (pitch_deg, yaw_deg): (f64, f64),
        eligible: &[bool],
    ) -> bool {
        let Some(body) = self.bodies.get(target_idx) else {
            return true;
        };
        let regime = self.active_aim_regime(form_id);
        let mut frame = self.launch_aim_frame(head, eligible, None, regime);
        if pitch_deg != 0. {
            let (sine, cosine) = libm::sincosf(pitch_deg.to_radians() as f32);
            for axis in 0..3 {
                let (up, forward) = (frame.basis[4 + axis], frame.basis[8 + axis]);
                frame.basis[4 + axis] = up * cosine - forward * sine;
                frame.basis[8 + axis] = up * sine + forward * cosine;
            }
        }
        if yaw_deg != 0. {
            let (sine, cosine) = libm::sincosf(yaw_deg.to_radians() as f32);
            for axis in 0..3 {
                let (right, forward) = (frame.basis[axis], frame.basis[8 + axis]);
                frame.basis[axis] = right * cosine - forward * sine;
                frame.basis[8 + axis] = right * sine + forward * cosine;
            }
        }
        let origin = if regime == 1 { frame.basis_origin } else { frame.muzzle };
        let line = Vec3([frame.basis[8], frame.basis[9], frame.basis[10]].map(f64::from));
        let Some(line) = line.normalized() else {
            return true;
        };
        let (mut enter, mut hit_part) = (f64::INFINITY, None);
        for p in body.proxies.iter() {
            if !p.proxy.ray_enabled {
                continue;
            }
            if let Some((a, _)) = p.proxy.shape.interval(
                p.collider.inverse.point(origin),
                p.collider.inverse.direction(line),
            ) {
                if a < enter {
                    enter = a;
                    hit_part = Some(p.proxy.part);
                }
            }
        }
        match (hit_part, required_part) {
            (Some(part), Some(1)) => part == 1,
            (Some(part), Some(0)) => part != 1,
            (Some(part), Some(want)) => part == want,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    pub(super) fn direct_crossing(
        body: usize,
        point: Vec3,
        exit: Vec3,
        maximum: f32,
        accumulated: &mut f32,
        every_body: bool,
    ) -> (f32, bool) {
        use crate::rules::geometry::penetration::{traverse, Budget, ReverseHit};
        let reference = body as u64 + 1;
        let crossing = traverse(
            point.0.map(|v| v as f32),
            reference,
            &[ReverseHit {
                reference,
                point: exit.0.map(|v| v as f32),
            }],
            Budget {
                maximum,
                accumulated: *accumulated,
                infinite: every_body,
            },
        );
        *accumulated = crossing.accumulated;
        ((maximum - *accumulated).max(0.), crossing.continues)
    }

    pub(super) fn direct_impact(
        &self,
        hit: BodyHit,
        point: Vec3,
        exit: Vec3,
        seconds: f64,
        remaining: f32,
    ) -> Impact {
        Impact {
            body: hit.body,
            proxy: self.bodies[hit.body].proxies[hit.proxy].proxy.cache_index,
            part: hit.part,
            point,
            exit,
            seconds,
            travel: hit.enter,
            material: exit.minus(point).length(),
            remaining,
            radial: false,
            radial_distance: 0.,
        }
    }
}


/// Aim inputs held constant during one tick of direct, independent beam rays.
pub(crate) struct DirectBeam<'a> {
    scene: &'a Scene,
    eligible: &'a [bool],
    frame: LaunchAimFrame,
    origin: Vec3,
    head: bool,
    speed: Option<f64>,
    reach: f64,
    radius: f64,
    maximum: f32,
    prefix: Vec<BodyHit>,
}

#[wfsim_gas_macro::metered]
impl<'a> DirectBeam<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        scene: &'a Scene,
        eligible: &'a [bool],
        form_id: &str,
        head: bool,
        fire_origin: Option<FireOrigin>,
        speed: Option<f64>,
        range: f64,
        width: f64,
        pierce: f64,
    ) -> Self {
        let regime = scene.active_aim_regime(Some(form_id));
        let frame = scene.launch_aim_frame(head, eligible, fire_origin, regime);
        let origin = if regime == 1 {
            frame.basis_origin
        } else {
            frame.muzzle
        };
        Self {
            scene,
            eligible,
            frame,
            origin,
            head,
            speed,
            reach: range.min(speed.unwrap_or(100_000.) * scene.input.maximum_flight_seconds),
            radius: width * 0.5,
            maximum: pierce.max(0.) as f32,
            prefix: Vec::new(),
        }
    }

    pub(crate) fn impact(&self, contact: DirectContact) -> Impact {
        let point = contact.ray.origin.along(contact.ray.direction, contact.hit.enter);
        let exit = contact.ray.origin.along(contact.ray.direction, contact.hit.exit);
        let seconds = self.speed.map_or(0., |v| contact.hit.enter / v);
        self.scene.direct_impact(contact.hit, point, exit, seconds, contact.remaining)
    }

    pub(crate) fn ray<'b, 'c>(
        &'b mut self,
        deviation: f64,
        phase: f64,
        screen: Option<&'c mut RayScreen>,
    ) -> DirectBeamRay<'b, 'a, 'c> {
        let direction = self
            .frame
            .direction(deviation, phase)
            .normalized()
            .unwrap_or(self.scene.reticles[usize::from(self.head)].direction);
        let ray = Ray::plain(self.origin, direction, self.reach, self.radius);
        let candidates = screen.and_then(|screen| screen.candidates(self.scene, ray, self.head));
        DirectBeamRay {
            beam: self,
            ray,
            candidates,
        }
    }
}

pub(crate) struct DirectBeamRay<'b, 'a, 'c> {
    beam: &'b mut DirectBeam<'a>,
    ray: Ray,
    candidates: Option<Candidates<'c>>,
}

#[derive(Clone, Copy)]
pub(crate) struct DirectContact {
    hit: BodyHit,
    ray: Ray,
    remaining: f32,
}

#[wfsim_gas_macro::metered]
impl DirectBeamRay<'_, '_, '_> {
    pub(crate) fn contacts(&mut self, mut deliver: impl FnMut(usize, DirectContact)) {
        let beam = &mut *self.beam;
        let ray = self.ray;
        let scene = beam.scene;
        let hits = &mut beam.prefix;
        hits.clear();
        let zero_budget = beam.maximum.to_bits() == 0;
        let eligible = |i: usize| beam.eligible.get(i) == Some(&true);
        Scene::visit_screened(&scene.bodies, &scene.bounds, Some(&scene.soa), ray,
            self.candidates.take(), eligible, |hit| hits.push(hit));
        hits.sort_unstable_by(BodyHit::cmp_entry);
        let mut accumulated = 0.0;
        for &hit in hits.iter() {
            // With infinite body pierce the nonnegative prefix leaves a +0 metre budget at +0.
            let remaining = if zero_budget { 0. } else {
                let from = ray.origin.along(ray.direction, hit.enter);
                let to = ray.origin.along(ray.direction, hit.exit);
                Scene::direct_crossing(hit.body, from, to, beam.maximum, &mut accumulated, true).0
            };
            deliver(hit.body, DirectContact { hit, ray, remaining });
        }
    }
}
