//! Posed training targets for mechanics tests. Build after setting up the roster.
use super::*;
use crate::model::{Controller, EnemyModel, Mount, Placement, PlayerModel, Scene3d};
use crate::rules::geometry::{Affine, Proxy, Shape, Vec3};
use std::sync::Arc;

fn translation(x: f64, y: f64, z: f64) -> Affine {
    let mut a = Affine::IDENTITY;
    a.0[3] = x;
    a.0[7] = y;
    a.0[11] = z;
    a
}

pub(crate) fn scene(p: &FightParams) -> Arc<crate::scene::Scene> {
    let mut positions = p.body_positions();
    let radius = crate::rules::space::BODY_RADIUS_M;
    let controller = Controller {
        height: 1.0,
        radius: radius as f32,
        skin: 0.,
        scale: 1.,
    };
    let at = p.player_at;
    let aim = p.aim_point();
    let dir = Vec3([aim.x - at.x, 0., aim.y - at.y])
        .normalized()
        .unwrap_or(Vec3([0., 0., 1.]));
    let head_only = p
        .body_parts
        .iter()
        .filter(|x| !x.is_head)
        .all(|x| x.aim_weight == 0.);
    let shoot_height = if head_only { 1.5 } else { 1.0 };
    let muzzle = Mount {
        bone: 0,
        local: translation(dir.0[0] * radius, shoot_height, dir.0[2] * radius),
    };
    if positions[0].distance(at) < 2.0 * radius {
        positions[0] = crate::rules::space::Vec2::new(
            at.x + dir.0[0] * 2.0 * radius,
            at.y + dir.0[2] * 2.0 * radius,
        );
    }
    let enemies = positions
        .iter()
        .enumerate()
        .map(|(i, pos)| {
            let model_id = p.body(i).map(|b| b.params.spec_id.clone());
            EnemyModel {
                enemy_id: model_id,
                world: translation(pos.x, 0., pos.y),
                controller,
                proxies: [(0, 1.0), (1, 1.5)]
                    .into_iter()
                    .map(|(part, y)| Proxy {
                        cache_index: part as usize,
                        bone_token: 0,
                        part,
                        world: translation(0., y, 0.),
                        shape: Shape::Sphere { radius },
                        ray_enabled: true,
                    })
                    .collect(),
                radial_proxy: None,
                steering_center: Vec3([0., 1., 0.]),
                candidate_anchor: Vec3([0., 1., 0.]),
            }
        })
        .collect();
    let input = Scene3d {
        player: PlayerModel {
            controller,
            world: translation(at.x, 0., at.y),
            bones: vec![Affine::IDENTITY],
            muzzle: muzzle.clone(),
            equipped_fire: None,
        },
        camera: muzzle,
        reference_point: Vec3([at.x, shoot_height, at.y]),
        enemies,
        frame_seconds: 1. / 60.,
        guided_updates: vec![],
        reticle_updates: vec![],
        clear_homing_visibility: true,
        cluster_cover: vec![],
        cluster_motion: Default::default(),
        head_proxy: 1,
        body_proxy: 0,
        maximum_flight_seconds: 10.,
        placement: Placement::Supplied,
        preselected_target: None,
    };
    let aim = p.aim_at.map(|point| crate::scene::FloorAim {
        actor: 0,
        head_proxy: 1,
        body_proxy: 0,
        at: Some(point),
    });
    Arc::new(crate::scene::Scene::new_standing_aimed(input, positions.len(), aim).unwrap())
}
pub(super) fn fixture(p: &FightParams) -> FightParams {
    let mut out = p.clone();
    fn bind(p: &mut FightParams, scene: &Arc<crate::scene::Scene>) {
        p.scene_3d = Arc::clone(scene);
        for child in p
            .melee_profiles
            .values_mut()
            .chain(p.melee_heavy.as_deref_mut())
            .chain(p.additional_projectile.as_deref_mut())
            .chain(p.toggle.as_mut().map(|toggle| toggle.other.as_mut()))
            .chain(p.cycle.as_mut().map(|cycle| cycle.base_form.as_mut()))
            .chain(p.also_acting.iter_mut())
        {
            bind(child, scene);
        }
    }
    bind(&mut out, &scene(p));
    out
}
pub(super) fn run(p: &FightParams, rng: &mut Rng) -> RunResult {
    super::super::run_once(&fixture(p), rng)
}
pub(super) fn record(
    p: &FightParams,
    seed: u64,
    from: f64,
    to: f64,
    limit: usize,
    skip: usize,
) -> crate::record::Record {
    super::super::record(&fixture(p), seed, from, to, limit, skip)
}
pub(super) fn replay(p: &FightParams, seed: u64, frames: usize) -> Replay {
    super::super::replay(&fixture(p), seed, frames)
}
pub(super) fn monte_carlo(p: &FightParams, runs: u32, seed: u64) -> Summary {
    super::super::monte_carlo(&fixture(p), runs, seed)
}
