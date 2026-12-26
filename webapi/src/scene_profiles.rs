// SPDX-License-Identifier: AGPL-3.0-or-later
//! Resolve a source-default arena or explicit posed models for the shared fight.
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

use serde::Deserialize;
use serde_json::{Value, json};
use wfsim_engine::{
    data,
    model::{EnemyModel, EquippedFire, Mount, Placement, PlayerModel, Scene3d},
    rules::{
        geometry::{Affine, Vec3},
        math::Portable,
        space::Vec2,
    },
    scene::{FloorAim, Scene},
};

#[derive(Deserialize)]
struct StandingPlayer {
    player: PlayerModel,
    camera: Mount,
    reference_bone: usize,
}

#[derive(Deserialize)]
struct SourceEnemy {
    model: EnemyModel,
    head_proxy: usize,
    body_proxy: usize,
}

#[derive(Deserialize)]
struct CarrierProfile {
    owner_offset: [f64; 3],
    controller: wfsim_engine::model::Controller,
    muzzle_local: Affine,
    eye_y: f64,
}

#[derive(Deserialize)]
struct SourceProfiles {
    weapons: BTreeMap<String, EquippedFire>,
    enemies: BTreeMap<String, SourceEnemy>,
    #[serde(default)]
    warframes: BTreeMap<String, BTreeMap<usize, Affine>>,
    #[serde(default)]
    carriers: BTreeMap<String, CarrierProfile>,
}

fn extract_json_object_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle_a = format!("\"{key}\":{{");
    let pos = text
        .find(&format!("{{{needle_a}"))
        .map(|p| p + 1)
        .or_else(|| text.find(&format!(",{needle_a}")).map(|p| p + 1))?;
    let val_start = pos + key.len() + 3; // skip `"key":`
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (off, &b) in bytes[val_start..].iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[val_start..=val_start + off]);
                }
            }
            _ => {}
        }
    }
    None
}

fn catalog_mount(id: &str) -> Result<Option<EquippedFire>, String> {
    static CACHE: OnceLock<std::sync::Mutex<BTreeMap<String, Option<EquippedFire>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()));
    if let Some(found) = cache.lock().unwrap().get(id) {
        return Ok(found.clone());
    }
    let yaml = data::file("geometry/weapon-attachments.yaml")
        .ok_or("missing catalog attachment geometry")?;
    let parsed = match extract_json_object_after(yaml, id) {
        Some(slice) => Some(
            serde_json::from_str::<EquippedFire>(slice)
                .map_err(|e| format!("catalog attachment geometry ({id}): {e}"))?,
        ),
        None => None,
    };
    cache.lock().unwrap().insert(id.to_string(), parsed.clone());
    Ok(parsed)
}

fn catalog_mount_keys() -> Result<BTreeMap<String, serde::de::IgnoredAny>, String> {
    let yaml = data::file("geometry/weapon-attachments.yaml")
        .ok_or("missing catalog attachment geometry")?;
    serde_json::from_str(yaml).map_err(|e| format!("catalog attachment geometry: {e}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceRequest {
    preset: Preset,
    projectile_wall_half_extents_m: Option<[f64; 2]>,
    #[serde(default)]
    ballistic_target_velocities_mps: Vec<Vec3>,
    #[serde(default)]
    player_travel: Option<wfsim_engine::model::PlayerTravel>,
    #[serde(default)]
    recoil: Option<wfsim_engine::model::RecoilInput>,
    #[serde(default)]
    cover: Vec<wfsim_engine::model::SceneCover>,
    #[serde(default)]
    inkblot_hits: Vec<wfsim_engine::model::AbilityContact>,
    #[serde(default)]
    health_orbs: Vec<wfsim_engine::model::HealthOrb>,
    #[serde(default)]
    incoming_fire: Vec<wfsim_engine::model::IncomingRay>,
    #[serde(default)]
    reticle_updates: Vec<wfsim_engine::model::ReticleUpdate>,
    placement: Option<Placement>,
    #[serde(default)]
    enemy_model: Option<String>,
    #[serde(default)]
    enemy_yaw_deg: f64,
    carrier: Option<CarrierPose>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CarrierPose {
    player: PlayerModel,
    camera: Mount,
    reference_point: Vec3,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Preset {
    SourceDefault,
    SourceStandard,
}

fn profiles() -> Result<&'static SourceProfiles, String> {
    static SOURCE: OnceLock<Result<SourceProfiles, String>> = OnceLock::new();
    SOURCE
        .get_or_init(|| {
            let source = data::file("geometry/source-default.yaml")
                .ok_or("missing source-default geometry")?;
            serde_json::from_str(source).map_err(|e| format!("source-default geometry: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn standing_gun(id: &str) -> bool {
    data::weapons::spec(id)
        .is_some_and(|w| matches!(w.weapon_type.as_str(), "primary" | "secondary" | "archgun"))
}

fn standing_melee(id: &str) -> bool {
    data::weapons::spec(id)
        .is_some_and(|w| matches!(w.weapon_type.as_str(), "melee" | "beast_claws"))
}

pub(crate) fn source_default_choices() -> Value {
    let (Ok(source), Ok(mounts)) = (profiles(), catalog_mount_keys()) else {
        return Value::Null;
    };
    let weapons = crate::registry::weapons().iter().filter(|w| !w.sentinel);
    let guns = weapons.clone().filter(|w| standing_gun(&w.id));
    json!({
        "weapons": weapons.clone().filter(|w| standing_gun(&w.id) || standing_melee(&w.id)).map(|w| &w.id).collect::<Vec<_>>(),
        "melee_weapons": weapons.filter(|w| standing_melee(&w.id)).map(|w| &w.id).collect::<Vec<_>>(),
        "reference_weapons": guns.filter(|w| !source.weapons.contains_key(&w.id)
            && !mounts.contains_key(&w.id)).map(|w| &w.id).collect::<Vec<_>>(),
        "carrier_weapons": crate::registry::weapons().iter()
            .filter(|w| w.sentinel && (standing_gun(&w.id) || standing_melee(&w.id)))
            .map(|w| &w.id).collect::<Vec<_>>(),
        "enemies": source.enemies.keys().collect::<Vec<_>>(),
        "enemy_controller_radii_m": source.enemies.iter().map(|(id, enemy)| {
            let c = &enemy.model.controller;
            (id, c.radius * c.scale)
        }).collect::<BTreeMap<_, _>>(),
        "player_controller_skin_m": standing(Affine::IDENTITY, None, false, None).ok().map(|(player, _, _)| player.controller.skin),
        "player_controller_radius_m": standing(Affine::IDENTITY, None, false, None).ok().map(|(player, _, _)| {
            player.controller.radius * player.controller.scale
        }),
    })
}

// Standard gameplay scenes raise Excalibur's idle A-pose hand mounts (bones 17/48,
// pointing downward at hip height) to forward-facing shoulder height while keeping
// `source_default` and explicit scenes bit-identical to the SGEO-01 rig.
const STANDARD_LEFT_HAND: Affine = Affine([
    1., 0., 0., -0.18,
    0., 1., 0., 1.48,
    0., 0., 1., 0.35,
]);
const STANDARD_RIGHT_HAND: Affine = Affine([
    1., 0., 0., 0.18,
    0., 1., 0., 1.48,
    0., 0., 1., 0.35,
]);

fn standing(
    world: Affine,
    fire: Option<EquippedFire>,
    aim_pose: bool,
    warframe_id: Option<&str>,
) -> Result<(PlayerModel, Mount, Vec3), String> {
    standing_with_aim_ik(world, fire, aim_pose, warframe_id, None, true, false, 0.0)
}

#[allow(clippy::too_many_arguments)]
fn standing_with_aim_ik(
    world: Affine,
    fire: Option<EquippedFire>,
    aim_pose: bool,
    warframe_id: Option<&str>,
    weapon_id: Option<&str>,
    ads: bool,
    crouched: bool,
    pitch_deg: f64,
) -> Result<(PlayerModel, Mount, Vec3), String> {
    static SOURCE: OnceLock<Result<StandingPlayer, String>> = OnceLock::new();
    let source = SOURCE
        .get_or_init(|| {
            let yaml = data::file("geometry/excalibur-standing.yaml")
                .ok_or("missing Excalibur standing geometry")?;
            serde_norway::from_str(yaml).map_err(|e| format!("Excalibur standing geometry: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let mut player = source.player.clone();
    let mut hand_aim_override: Option<[f32; 3]> = None;
    if aim_pose {
        let meta = weapon_id.and_then(data::unified_3d::weapon_aim);
        if let Some(m) = meta {
            let stance_idx = match (crouched, ads) {
                (false, false) => 0,
                (false, true) => 1,
                (true, false) => 2,
                (true, true) => 3,
            };
            if let Some(grip_bones) = data::unified_3d::grip_pose_bones(m.grip, stance_idx) {
                for (bidx, bmat) in grip_bones {
                    if let Some(slot) = player.bones.get_mut(bidx) {
                        *slot = bmat;
                    }
                }
            }
            if !crouched {
                if let Some(ik) = data::unified_3d::aim_ik_pitch(m.grip, pitch_deg) {
                    if let Some(head_slot) = player.bones.get_mut(35) {
                        head_slot.0[3] = ik.head_pos[0];
                        head_slot.0[7] = ik.head_pos[1];
                        head_slot.0[11] = ik.head_pos[2];
                    }
                    if let Some(r_slot) = player.bones.get_mut(48) {
                        r_slot.0[3] = ik.r_weapon_pos[0];
                        r_slot.0[7] = ik.r_weapon_pos[1];
                        r_slot.0[11] = ik.r_weapon_pos[2];
                    }
                    if let Some(l_slot) = player.bones.get_mut(17) {
                        l_slot.0[3] = ik.l_weapon_pos[0];
                        l_slot.0[7] = ik.l_weapon_pos[1];
                        l_slot.0[11] = ik.l_weapon_pos[2];
                    }
                }
            }
            if m.hand_aim != 0 {
                hand_aim_override = Some(m.hand_offset);
            }
        } else {
            if let Some(left) = player.bones.get_mut(17) { *left = STANDARD_LEFT_HAND; }
            if let Some(right) = player.bones.get_mut(48) { *right = STANDARD_RIGHT_HAND; }
        }
    } else if let Some(id) = warframe_id {
        if let Ok(profiles) = profiles() {
            if let Some(overrides) = profiles.warframes.get(id) {
                for (&bone, &matrix) in overrides {
                    if let Some(slot) = player.bones.get_mut(bone) {
                        *slot = matrix;
                    }
                }
            }
        }
    }
    if crouched {
        player.controller.height = 1.05;
    }
    player.world = world;
    player.equipped_fire = fire;
    let reference_point = if let Some(off) = hand_aim_override {
        let r_hand = player.bones.get(48).copied().unwrap_or(Affine::IDENTITY);
        player
            .world
            .compose(r_hand)
            .point(Vec3([f64::from(off[0]), f64::from(off[1]), f64::from(off[2])]))
    } else {
        let reference = player
            .bones
            .get(source.reference_bone)
            .ok_or("missing standing aim reference")?;
        player.world.compose(*reference).point(Vec3([0.; 3]))
    };
    let mut camera = source.camera.clone();
    if crouched {
        camera.local.0[7] -= 0.45;
    }
    Ok((player, camera, reference_point))
}

fn pose_3d(at: Vec3, forward_x: f64, forward_z: f64, scale: f64) -> Affine {
    Affine([
        scale * forward_z,
        0.,
        scale * forward_x,
        at.0[0],
        0.,
        scale,
        0.,
        at.0[1],
        -scale * forward_x,
        0.,
        scale * forward_z,
        at.0[2],
    ])
}

fn pose(at: Vec2, forward_x: f64, forward_z: f64, scale: f64) -> Affine {
    pose_3d(Vec3([at.x, 0., at.y]), forward_x, forward_z, scale)
}

fn autonomous_carrier(
    profile: &CarrierProfile,
    owner_at: Vec2,
    forward_x: f64,
    forward_z: f64,
) -> (PlayerModel, Mount, Vec3) {
    let owner_world = pose(owner_at, forward_x, forward_z, 1.);
    let carrier_pos = owner_world.point(Vec3(profile.owner_offset));
    let scale = f64::from(profile.controller.scale);
    let world = pose_3d(carrier_pos, forward_x, forward_z, scale);
    let player = PlayerModel {
        world,
        controller: profile.controller,
        bones: vec![Affine::IDENTITY],
        muzzle: Mount { bone: 0, local: profile.muzzle_local },
        reload_throw_bone: None,
        equipped_fire: None,
    };
    let camera = Mount {
        bone: 0,
        local: Affine([1., 0., 0., 0., 0., 1., 0., profile.eye_y, 0., 0., 1., 0.]),
    };
    let muzzle_pos = world.compose(profile.muzzle_local).point(Vec3([0.; 3]));
    let reference_point = Vec3([carrier_pos.0[0], muzzle_pos.0[1], carrier_pos.0[2]]);
    (player, camera, reference_point)
}

pub(crate) fn companion_seat_scene(
    scene: &Scene,
    weapon_id: &str,
    owner_at: Vec2,
) -> Result<Arc<Scene>, String> {
    let source = profiles()?;
    let Some(profile) = source.carriers.get(weapon_id) else {
        return Ok(Arc::new(scene.reference_wielder().with_shooting_policy(Some(0.), 0.)));
    };
    let mut input = scene.input().clone();
    let target = scene.root(0);
    let dx = target.0[0] - owner_at.x;
    let dz = target.0[2] - owner_at.y;
    let heading = Vec3([dx, 0., dz]).normalized().unwrap_or(Vec3([0., 0., 1.]));
    let (player, camera, reference_point) =
        autonomous_carrier(profile, owner_at, heading.0[0], heading.0[2]);
    input.player = player;
    input.camera = camera;
    input.reference_point = reference_point;
    input.placement = Placement::Supplied;
    let count = input.enemies.len();
    let mut built = Scene::new_standing(input, count)?.with_shooting_policy(Some(0.), 0.);
    if scene.using_reference_fallback() {
        built = built.with_reference_fallback();
    }
    Ok(Arc::new(built))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn source_default<'a>(
    raw: &Value,
    weapon: &crate::registry::WeaponInfo,
    warframe_id: &str,
    player_at: Vec2,
    aimed: (&'a str, Vec2),
    formation: impl Iterator<Item = (&'a str, Vec2)>,
    aim_at: Option<Vec2>,
    ads: bool,
    crouched: bool,
) -> Result<Arc<Scene>, String> {
    let SourceRequest {
        preset,
        projectile_wall_half_extents_m,
        ballistic_target_velocities_mps,
        player_travel,
        recoil,
        cover,
        inkblot_hits,
        health_orbs,
        incoming_fire,
        reticle_updates,
        placement,
        enemy_model,
        enemy_yaw_deg,
        carrier,
    } = serde_json::from_value(raw.clone()).map_err(|e| format!("scene_3d: {e}"))?;
    if !enemy_yaw_deg.is_finite() {
        return Err("scene_3d enemy yaw must be finite".into());
    }
    let source = profiles()?;
    if !standing_gun(&weapon.id) && !standing_melee(&weapon.id) {
        return Err("scene_3d standing preset needs a supported weapon".into());
    }
    if weapon.sentinel && carrier.is_none() && !source.carriers.contains_key(&weapon.id) && !matches!(preset, Preset::SourceStandard) {
        return Err("scene_3d needs a posed companion carrier and its weapon mount".into());
    }
    if !weapon.sentinel && carrier.is_some() {
        return Err("scene_3d carrier is only available for companion weapons".into());
    }
    let fire = match source.weapons.get(&weapon.id) {
        Some(f) => Some(f.clone()),
        None => catalog_mount(&weapon.id)?,
    };
    let enemy_profile = |id: &str| {
        let lookup = enemy_model.as_deref().unwrap_or(id);
        source
            .enemies
            .get(lookup)
            .or_else(|| (lookup == "nullifier_crewman").then(|| source.enemies.get("crewman")).flatten())
            .or_else(|| {
                (enemy_model.is_none() && matches!(preset, Preset::SourceStandard))
                    .then(|| &source.enemies["corrupted_heavy_gunner"])
            })
            .ok_or_else(|| format!("scene_3d has no source-default enemy profile for {lookup}"))
    };
    let first = enemy_profile(aimed.0)?;
    let player_at = carrier.as_ref().map_or(player_at, |p| Vec2::new(p.player.world.0[3], p.player.world.0[11]));
    let direction = aim_at.filter(|at| at.distance(player_at) > 1e-9).unwrap_or(aimed.1);
    let dx = direction.x - player_at.x;
    let dz = direction.y - player_at.y;
    let heading = Vec3([dx, 0., dz])
        .normalized()
        .ok_or("scene_3d needs a target direction")?;
    let [x, _, z] = heading.0;
    let facing = Vec3([aimed.1.x - player_at.x, 0., aimed.1.y - player_at.y]).normalized().unwrap_or(heading);
    let [enemy_x, _, enemy_z] = facing.0;
    let default_placement = if weapon.sentinel && !matches!(preset, Preset::SourceStandard) {
        Placement::Supplied
    } else if matches!(preset, Preset::SourceStandard)
        && (standing_gun(&weapon.id) || (weapon.sentinel && source.carriers.contains_key(&weapon.id)))
    {
        Placement::CenterDistance { distance: 10. }
    } else {
        Placement::Contact
    };
    let resolved_placement = placement.unwrap_or(default_placement);
    let est_horiz_m = match resolved_placement {
        Placement::Contact => 0.7825,
        Placement::CenterDistance { distance } => distance.max(0.5),
        Placement::Supplied => (dx * dx + dz * dz).sqrt().max(0.5),
    };
    let target_head_y = first
        .model
        .proxies
        .iter()
        .find(|p| p.cache_index == first.head_proxy)
        .map_or(1.8, |p| p.world.0[7] * f64::from(first.model.controller.scale));
    let eye_y = if crouched { 1.0 } else { 1.6 };
    let pitch_deg = -((target_head_y - eye_y).atan2_portable(est_horiz_m)).to_degrees();
    let (player, camera, reference_point) = match carrier {
        Some(c) => (c.player, c.camera, c.reference_point),
        None if weapon.sentinel && source.carriers.contains_key(&weapon.id) => {
            autonomous_carrier(&source.carriers[&weapon.id], player_at, x, z)
        }
        None => standing_with_aim_ik(
            pose(player_at, x, z, 1.),
            fire,
            matches!(preset, Preset::SourceStandard),
            Some(warframe_id),
            Some(&weapon.id),
            ads,
            crouched,
            pitch_deg,
        )?,
    };
    let (sin, cos) = enemy_yaw_deg.to_radians().sin_cos_portable();
    let roster: Vec<_> = std::iter::once(aimed).chain(formation).collect();
    let floor_aim = aim_at.map(|at| {
        let actor = roster.iter().enumerate().min_by(|(_, a), (_, b)| {
            a.1.distance(at).total_cmp(&b.1.distance(at))
        }).map_or(0, |(i, _)| i);
        let profile = enemy_profile(roster[actor].0)?;
        let controller = profile.model.controller;
        let on_actor = roster[actor].1.distance(at) <= f64::from(controller.radius * controller.scale);
        Ok::<_, String>(FloorAim {
            actor,
            head_proxy: profile.head_proxy,
            body_proxy: profile.body_proxy,
            at: (!on_actor).then_some(at),
        })
    }).transpose()?;
    let enemies = roster.into_iter()
        .map(|(id, at)| {
            let mut model = enemy_profile(id)?.model.clone();
            model.enemy_id = Some(enemy_model.clone().unwrap_or_else(|| id.to_string()));
            model.world = pose(
                at,
                -enemy_x * cos - enemy_z * sin,
                enemy_x * sin - enemy_z * cos,
                f64::from(model.controller.scale),
            );
            Ok(model)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let count = enemies.len();
    Scene::new_standing_aimed(
        Scene3d {
            player,
            enemies,
            camera,
            reference_point,
            frame_seconds: 1. / 64.,
            guided_updates: Vec::new(),
            clear_homing_visibility: true,
            head_proxy: first.head_proxy,
            body_proxy: first.body_proxy,
            maximum_flight_seconds: 2.,
            projectile_wall_half_extents_m,
            ballistic_target_velocities_mps,
            player_travel,
            recoil,
            cover,
            inkblot_hits,
            health_orbs,
            incoming_fire,
            reticle_updates,
            placement: resolved_placement,
            preselected_target: None,
        },
        count,
        floor_aim,
    )
    .map(|scene| Arc::new(if matches!(preset, Preset::SourceStandard) {
        let mut s = scene.with_reference_fallback();
        if let Some(meta) = data::unified_3d::weapon_aim(&weapon.id) {
            let reg_map: BTreeMap<String, u8> = meta
                .regimes
                .iter()
                .map(|&(k, v)| (k.to_string(), v))
                .collect();
            s = s.with_aim_regimes(meta.regime_for("base"), reg_map);
        }
        s
    } else {
        scene
    }))
}

pub(crate) fn explicit(raw: &Value, count: usize, player_at: Vec2) -> Result<Arc<Scene>, String> {
    let mut input = raw.clone();
    let fields = input.as_object_mut().ok_or("scene_3d must be an object")?;
    let use_default = fields.get("player").is_none_or(|v| {
        v.as_object()
            .is_some_and(|player| player.keys().all(|key| key == "equipped_fire"))
    });
    if use_default {
        let equipment = fields
            .get("player")
            .and_then(|v| v.get("equipped_fire"))
            .map(|v| serde_json::from_value(v.clone()))
            .transpose()
            .map_err(|e| format!("scene_3d player equipment: {e}"))?
            .flatten();
        let (player, camera, reference_point) = standing(pose(player_at, 0., 1., 1.), equipment, false, None)?;
        fields.insert("player".into(), json!(player));
        fields.entry("camera").or_insert_with(|| json!(camera));
        fields
            .entry("reference_point")
            .or_insert_with(|| json!(reference_point));
    }
    let scene = serde_json::from_value(input).map_err(|e| format!("scene_3d: {e}"))?;
    Scene::new(scene, count).map(Arc::new)
}
