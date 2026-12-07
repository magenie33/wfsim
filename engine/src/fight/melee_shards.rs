// SPDX-License-Identifier: AGPL-3.0-or-later
//! VoidScytheIncarnon attaches one shard per victim and echoes on existing attachments.
//! Source: https://wiki.warframe.com/w/Thalys

use super::*;
use crate::rules::geometry::{rotation, Affine, Shape, Vec3};

#[derive(Debug)]
pub(super) struct AttachedProxy {
    owner: Seat,
    born: f64,
    index: usize,
    expires: f64,
    inverse: Affine,
    half: [f64; 3],
    chance: f64,
}

#[wfsim_gas_macro::metered]
impl AttachedProxy {
    pub(super) fn bonus(&self, at: f64, index: usize, point: Vec3, approach: Option<Vec3>) -> f64 {
        if at >= self.expires {
            return 0.0;
        }
        if self.index == index {
            return self.chance;
        }
        let end = self.inverse.point(point);
        let inside = end.0.iter().zip(self.half).all(|(v, h)| v.abs() <= h);
        let crossed = approach.is_some_and(|start| {
            let origin = self.inverse.point(start);
            let delta = end.minus(origin);
            Shape::Box {
                half_extents: self.half,
            }
            .intersect(origin, delta)
            .is_some_and(|d| (0.0..=1.0).contains(&d))
        });
        if inside || crossed {
            self.chance
        } else {
            0.0
        }
    }
}

#[derive(Default)]
pub(super) struct ProxySceneCache {
    keys: Vec<(usize, Seat, u64)>,
    scene: Option<std::sync::Arc<crate::scene::Scene>>,
}

#[wfsim_gas_macro::metered]
impl ProxySceneCache {
    pub(super) fn for_shot(
        &mut self,
        scene: &crate::scene::Scene,
        bodies: &[Body],
        at: f64,
    ) -> Option<std::sync::Arc<crate::scene::Scene>> {
        let keys = bodies.iter().enumerate().flat_map(|(i, b)| {
            b.debuffs
                .shard_proxies
                .iter()
                .filter(move |p| p.expires > at)
                .map(move |p| (i, p.owner, p.born.to_bits()))
        });
        if self.keys.iter().copied().ne(keys.clone()) {
            self.keys.clear();
            self.keys.extend(keys);
            self.scene = overlay(scene, bodies, at);
        }
        self.scene.clone()
    }
}

#[wfsim_gas_macro::metered]
fn overlay(
    scene: &crate::scene::Scene,
    bodies: &[Body],
    at: f64,
) -> Option<std::sync::Arc<crate::scene::Scene>> {
    let proxies = bodies.iter().enumerate().flat_map(|(index, b)| {
        b.debuffs
            .shard_proxies
            .iter()
            .filter(move |p| p.expires > at)
            .filter_map(move |p| {
                Some((
                    index,
                    crate::rules::geometry::Proxy {
                        cache_index: p.index,
                        bone_token: 0,
                        part: 6,
                        shape: Shape::Box {
                            half_extents: p.half,
                        },
                        world: p.inverse.inverse()?,
                        ray_enabled: true,
                    },
                ))
            })
    });
    scene
        .with_attached_proxies(proxies)
        .map(std::sync::Arc::new)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn install(
    owner: Seat,
    active: &FightParams,
    body: &mut Body,
    index: usize,
    host_proxy: usize,
    scene: &crate::scene::Scene,
    at: f64,
    rng: &mut Rng,
) {
    if let Some(existing) = body
        .debuffs
        .shard_proxies
        .iter_mut()
        .find(|p| p.owner == owner && p.expires > at)
    {
        if let Some((duration, _)) = active.melee_perks.shard_weakspot {
            existing.expires = at + duration;
        }
        return;
    }
    let Some(frame) = scene.attachment_frame(index, host_proxy) else {
        return;
    };
    let Some(cache) = scene.input().enemies[index]
        .proxies
        .iter()
        .map(|p| p.cache_index)
        .max()
        .and_then(|n| n.checked_add(owner.0 + 1))
    else {
        return;
    };
    attach_proxy(owner, active, body, frame, cache, at, rng);
}

#[wfsim_gas_macro::metered]
fn pose(angles: [f32; 3], offset: [f64; 3]) -> Affine {
    let basis = rotation::euler_to_basis(angles);
    Affine(std::array::from_fn(|i| {
        if i % 4 == 3 {
            offset[i / 4]
        } else {
            f64::from(basis[4 * (i % 4) + i / 4])
        }
    }))
}

#[wfsim_gas_macro::metered]
pub(super) fn attach_proxy(
    owner: Seat,
    active: &FightParams,
    body: &mut Body,
    frame: Affine,
    index: usize,
    at: f64,
    rng: &mut Rng,
) {
    let (Some(spec), Some((duration, _))) = (
        active.melee_perks.shard_proxy,
        active.melee_perks.shard_weakspot,
    ) else {
        return;
    };
    let live = &mut body.debuffs.shard_proxies;
    live.retain(|s| s.expires > at);
    if let Some(s) = live.iter_mut().find(|s| s.owner == owner) {
        s.expires = at + duration;
        return;
    }
    let angles = spec
        .rotation_limits
        .map(|limit| limit * (2.0 * rng.unit() - 1.0));
    let world = frame
        .compose(pose(angles, spec.attachment_offset))
        .compose(pose(
            rotation::quaternion_to_euler(spec.local_rotation),
            spec.offset,
        ));
    if let Some(inverse) = world.inverse() {
        live.push(AttachedProxy {
            owner,
            born: at,
            index,
            expires: at + duration,
            inverse,
            half: spec.dimensions.map(|v| v * 0.5),
            chance: spec.crit_chance,
        });
    }
}

#[derive(Debug)]
pub(super) struct Shard {
    body: usize,
    generation: u32,
    expires: f64,
    growth: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ShardHit {
    pub(super) owner: Seat,
    pub(super) at: f64,
    body: usize,
    generation: u32,
    damage: DamageVector,
    base: f64,
    impale_seconds: f64,
    radius: f64,
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shard_contact(
        &mut self,
        owner: Seat,
        active: &FightParams,
        body: usize,
        generation: u32,
        heavy: bool,
        at: f64,
    ) {
        let perks = active.melee_perks;
        let Some((share, lifetime)) = perks.shard_echo else {
            return;
        };
        self.shards
            .retain(|s| s.expires > at && (s.body != body || s.generation == generation));
        let mut factor = share;
        let mut lifetime = lifetime;
        if let Some((duration, damage_mult)) = perks.shard_weakspot {
            lifetime = duration;
            factor *= damage_mult;
        }
        let packet = |target, gen, mult, radius, impale| ShardHit {
            owner,
            at,
            body: target,
            generation: gen,
            damage: active.damage.scale(factor * mult),
            base: active
                .dot_modified_base
                .unwrap_or_else(|| active.damage.total())
                * factor
                * mult,
            impale_seconds: impale,
            radius,
        };
        if let Some(i) = self.shards.iter().position(|s| s.body == body) {
            self.shards[i].expires = at + lifetime;
            if let Some((radius, mult, _)) = perks.shard_blast.filter(|_| heavy) {
                self.shards.remove(i);
                self.shard_hits
                    .push(packet(body, generation, mult, radius, 0.0));
            }
            return;
        }
        self.shards.retain_mut(|s| {
            s.growth += 1;
            let eruption = perks.shard_growth.filter(|(cap, _, _)| s.growth >= *cap);
            let (mult, impale) =
                eruption.map_or((1.0, 0.0), |(_, mult, duration)| (mult, duration));
            self.shard_hits
                .push(packet(s.body, s.generation, mult, 0.0, impale));
            eruption.is_none()
        });
        self.shards.push(Shard {
            body,
            generation,
            expires: at + lifetime,
            growth: 0,
        });
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn resolve_shard(
    hit: ShardHit,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let Some(origin) = bodies
        .get(hit.body)
        .filter(|b| b.state.generation == hit.generation)
        .map(|b| b.state.at)
    else {
        return;
    };
    let source = turn.params;
    let part = crate::build::loadout::ResolvedLingering {
        damage: hit.damage,
        modified_base: hit.base,
        crit_damage: 1.0,
        ..Default::default()
    };
    for (i, body) in bodies.iter_mut().enumerate() {
        let Some(spec) = source.body(i) else { continue };
        if i != hit.body
            && (hit.radius <= 0.0
                || source
                    .melee_area_distance(hit.body, i, origin.distance(body.state.at), hit.radius)
                    .is_none())
        {
            continue;
        }
        if body.state.phase != Phase::Physical || body.state.last_death_at == Some(hit.at) {
            continue;
        }
        let killed = field_tick(
            turn.w,
            hit.owner,
            &part,
            1.0,
            hit.at,
            turn.ctx,
            body,
            i,
            turn.gal,
            turn.arc,
            source,
            turn.active,
            r,
            rec,
            turn.d,
            spec.params,
            crate::record::Origin::ExtraHit,
            None,
            hit.radius > 0.0,
        );
        if i == hit.body && hit.radius == 0.0 && source.melee_perks.combo_on_shard > 0.0 {
            turn.arc
                .extra_combo(hit.owner, hit.at, source.melee_perks.combo_on_shard);
        }
        if killed {
            body.debuffs
                .on_death(hit.at, hit.owner, source.acid_shells, spec.params);
        } else if hit.impale_seconds > 0.0 && body.state.overguard <= 0.0 {
            body.debuffs.impaled_until = hit.at + hit.impale_seconds;
        }
        if i != hit.body && hit.radius > 0.0 {
            if let Some((_, _, delay)) = source.melee_perks.shard_blast {
                if let Some(j) = turn.arc.shards.iter().position(|s| {
                    s.body == i && s.generation == body.state.generation && s.expires > hit.at
                }) {
                    let chained = turn.arc.shards.remove(j);
                    turn.arc.shard_hits.push(ShardHit {
                        at: hit.at + delay,
                        body: i,
                        generation: chained.generation,
                        ..hit
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod proxy_tests {
    use super::*;

    #[test]
    fn an_attached_box_is_a_separate_contact_and_expires() {
        let proxy = AttachedProxy {
            owner: Seat(0),
            index: 88,
            expires: 4.0,
            born: 0.0,
            inverse: Affine::IDENTITY,
            half: [0.075, 0.32, 0.1],
            chance: 1.0,
        };
        let start = Vec3([0.0, 0.0, -1.0]);
        assert_eq!(proxy.bonus(2.0, 1, Vec3([0.0, 0.0, 0.5]), Some(start)), 1.0);
        assert_eq!(proxy.bonus(2.0, 1, Vec3([1.0, 0.0, 0.0]), None), 0.0);
        assert_eq!(proxy.bonus(4.0, 88, Vec3([0.0; 3]), None), 0.0);
    }
}
