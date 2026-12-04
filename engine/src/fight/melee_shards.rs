// SPDX-License-Identifier: AGPL-3.0-or-later
//! VoidScytheIncarnon attaches one shard per victim and echoes on existing attachments.
//! Source: https://wiki.warframe.com/w/Thalys

use super::*;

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
                .on_death(hit.owner, source.acid_shells, spec.params);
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
