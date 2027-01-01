// SPDX-License-Identifier: AGPL-3.0-or-later
//! ENTITIES — what an attack or an event puts into the fight to act on a clock
//! of its own: a Torid's cloud, a Stug's blob pile, a Grimoire's orb, an
//! Okina's spectral dagger, a Catabolyst's reload volley, a Vectis Incarnon's
//! embedded orb.
//!
//! ONE LIST AND ONE ORDER. Whatever is due first acts first, whichever kind it
//! is, because each event changes what the next one sees — its procs, its kill,
//! the pile it leaves. What every one of them DEALS is settled by
//! [`field_tick`], the one function a timed damage instance goes through.
//!
//! What differs is how each one exists — stuck in a body, flying, orbiting the
//! wielder — and what it does when its time comes, which is its kind's own
//! step below. docs/MECHANICS.md §"Entities".
use super::*;

/// ONE ENTITY. Each carries the seat that made it: it outlives the pull, and
/// what it deals is booked to, and sized by, whoever left it.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy)]
pub(super) enum Entity {
    Cloud(FieldState),
    Pile(BlobPile),
    Fragment(BlobFragment),
    Orb(OrbState),
    Attractor(AttractorField),
    Dagger(DaggerState),
    ToxinBurst(ToxinBurstState),
    Volley(Volley),
    ReloadGrenade(ReloadGrenadeImpact),
    MutationCheck(MutationCheck),
    ReloadCold(ReloadCold),
    ColdTrail(ColdTrailTick),
    Mite(MiteTick),
    ArcTrap(super::ground_grenades::ArcTrap),
    Recall(ReturnHit),
    HealthOrb {
        owner: Seat,
        at: f64,
        index: usize,
        health: f64,
    },
    Corpse(super::displacement::CorpseHit),
    HeavyShock(heavy_shock::HeavyShock),
    ShardHit(melee_shards::ShardHit),
    Rapier(rapiers::RapierImpact),
    Embed(EmbedState),
    EmbedSpores(EmbedSporeState),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct AttractorField {
    pub(super) owner: Seat,
    pub(super) at: crate::rules::geometry::Vec3,
    pub(super) pulse: f64,
    pub(super) expires: f64,
    pub(super) debuff_seconds: f64,
}

/// A RELOAD'S THROW, due at the instant it left the hand (`fight::grenades`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Volley {
    pub(super) owner: Seat,
    pub(super) at: f64,
    /// The big throw follows a reload from empty; any other throws the partial.
    pub(super) from_empty: bool,
}

/// AN ORB EMBEDDED IN A BODY — see [`crate::data::weapons::EmbedSpec`].
#[derive(Debug, Clone, Copy)]
pub(super) struct EmbedState {
    pub(super) generation: u32,
    pub(super) owner: Seat,
    pub(super) part: crate::build::loadout::ResolvedEmbed,
    /// The body it is stuck in.
    pub(super) body: usize,
    /// WHAT THE SHOT CARRIED, to every hit of the orb: Plentiful Mayhem, the
    /// chamber's first round, the shot combo counter. Measured for the last two
    /// (M117): a first round's orb reads 835 on all three of its hits.
    pub(super) carried: f64,
    /// The additive headshot bracket as of the shot, which the explosion takes
    /// (M117: x1.6 with the scope, x1.9 with Deadhead, x1 from the hip).
    pub(super) head_bracket: f64,
    /// The status types on the target before the round's own procs, which its
    /// first hit counts and its later hits do not (M118).
    pub(super) types_before: u32,
    pub(super) next_hit: f64,
    pub(super) hits_left: u32,
    /// When a head's orb explodes; `None` for one in a body.
    pub(super) explodes_at: Option<f64>,
    pub(super) spawned_at: f64,
}

/// Homing spores released when an embedded projectile detonates.
#[derive(Debug, Clone, Copy)]
pub(super) struct EmbedSporeState {
    pub(super) owner: Seat,
    pub(super) part: crate::build::loadout::ResolvedEmbedSpores,
    pub(super) origin: interactive_orbs::OrbCentre,
    pub(super) body: usize,
    pub(super) at: f64,
    pub(super) carried: f64,
}

#[wfsim_gas_macro::metered]
impl EmbedState {
    /// LEFT BY A PROJECTILE LANDING at `t`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        owner: Seat,
        part: crate::build::loadout::ResolvedEmbed,
        body: usize,
        t: f64,
        head: bool,
        generation: u32,
        carried: f64,
        head_bracket: f64,
        types_before: u32,
    ) -> Self {
        let head_explodes = head && part.hover_seconds.is_none() && part.head_explosion_hits > 0;
        let has_hit = part.hit.modified_base > 0.0;
        let hits_left = if !has_hit {
            0
        } else if head_explodes {
            1
        } else {
            1 + part.body_more_hits
        };
        let explodes_at = part
            .hover_seconds
            .map(|seconds| t + seconds)
            .or_else(|| head_explodes.then_some(t + part.head_after_seconds));
        Self {
            owner,
            part,
            body,
            carried,
            head_bracket,
            types_before,
            generation,
            next_hit: t + part.hover_seconds.map_or(0.0, |_| part.body_every_seconds),
            hits_left,
            explodes_at,
            spawned_at: t,
        }
    }

    fn due(&self) -> Option<f64> {
        let hit = (self.hits_left > 0).then_some(self.next_hit);
        match (hit, self.explodes_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

#[wfsim_gas_macro::metered]
impl Entity {
    pub(super) fn owner(&self) -> Seat {
        match self {
            Entity::Cloud(f) => f.owner,
            Entity::Pile(p) => p.owner,
            Entity::Fragment(p) => p.owner,
            Entity::Orb(o) => o.owner,
            Entity::Attractor(f) => f.owner,
            Entity::Dagger(g) => g.owner,
            Entity::ToxinBurst(b) => b.owner,
            Entity::Volley(v) => v.owner,
            Entity::ReloadGrenade(g) => g.owner,
            Entity::MutationCheck(c) => c.owner,
            Entity::ReloadCold(v) => v.owner,
            Entity::ColdTrail(v) => v.owner,
            Entity::Mite(v) => v.owner,
            Entity::Recall(v) => v.owner,
            Entity::ArcTrap(v) => v.owner,
            Entity::HealthOrb { owner, .. } => *owner,
            Entity::Corpse(v) => v.owner,
            Entity::Rapier(h) => h.owner,
            Entity::ShardHit(h) => h.owner,
            Entity::HeavyShock(s) => s.owner,
            Entity::Embed(e) => e.owner,
            Entity::EmbedSpores(s) => s.owner,
        }
    }

    /// WHEN IT NEXT ACTS, or `None` once it has nothing left to do. A dagger
    /// with nobody to seek is due at infinity: it holds its place and never
    /// strikes.
    pub(super) fn due(&self) -> Option<f64> {
        match self {
            Entity::Cloud(f) => (f.ticks_left > 0).then_some(f.next_tick),
            Entity::Fragment(p) => Some(p.at),
            Entity::Pile(p) => Some(p.next_tick.min(p.fuse_at)),
            Entity::Orb(o) => {
                let strike_due = o.strikes_left > 0 && o.next_strike <= o.fuse_at;
                Some(if strike_due { o.next_strike } else { o.fuse_at })
            }
            Entity::Attractor(f) => (f.pulse < f.expires).then_some(f.pulse),
            Entity::Dagger(g) => Some(g.strikes_at),
            Entity::ToxinBurst(b) => Some(b.strikes_at),
            Entity::Volley(v) => Some(v.at),
            Entity::ReloadGrenade(g) => Some(g.at),
            Entity::MutationCheck(c) => Some(c.at),
            Entity::ReloadCold(v) => Some(v.at),
            Entity::ColdTrail(v) => Some(v.at),
            Entity::Mite(v) => Some(v.at),
            Entity::Recall(v) => Some(v.at),
            Entity::ArcTrap(v) => Some(v.at),
            Entity::HealthOrb { at, .. } => Some(*at),
            Entity::Corpse(v) => Some(v.at),
            Entity::Rapier(h) => Some(h.at),
            Entity::ShardHit(h) => Some(h.at),
            Entity::HeavyShock(s) => Some(s.at),
            Entity::Embed(e) => e.due(),
            Entity::EmbedSpores(s) => Some(s.at),
        }
    }
}

/// WHOSE ENTITIES ARE BEING SETTLED, and the state of theirs an entity reads
/// and moves.
pub(super) struct Turn<'a> {
    /// See `process_ticks` — an entity reads its maker's live windows.
    pub(super) w: &'a mut CardWindows,
    pub(super) aimed_body: usize,
    pub(super) bespoke: &'a mut BespokeState,
    pub(super) buff_stacks: &'a mut [LiveStacks],
    pub(super) weakpoint_pile: &'a mut LiveStacks,
    pub(super) rec_buff_index: &'a [Option<usize>],
    pub(super) seat: Seat,
    pub(super) params: &'a FightParams,
    /// The form firing now: a pile and a volley read it.
    pub(super) active: &'a FightParams,
    /// The form whose panel carries the timed parts (`Fixed::field_active`):
    /// a cloud, an orb and an embedded orb outlive a transmute and read it.
    pub(super) field_active: &'a FightParams,
    pub(super) ctx: &'a FieldCtx,
    pub(super) gal: &'a mut GalStacks,
    pub(super) arc: &'a mut ArcRuntime,
    pub(super) d: &'a mut crate::rules::rng::Draws,
    pub(super) kill_mark: &'a mut u32,
    pub(super) influence_until: &'a mut f64,
    pub(super) incarnon: &'a mut IncarnonState,
    pub(super) bar: &'a mut BuffBar,
    pub(super) enervate: &'a mut Option<SecondaryEnervate>,
}

/// A [`Turn`] for combatant `$me`, firing `$active`, rolling off `$d` — its
/// disjoint fields borrowed one by one, so the rest of the combatant stays free.
macro_rules! turn {
    ($me:expr, $active:expr, $d:expr) => {
        Turn {
            w: &mut $me.windows,
            aimed_body: $me.aimed_body,
            bespoke: &mut $me.bespoke,
            buff_stacks: &mut $me.buff_stacks,
            weakpoint_pile: &mut $me.weakpoint_pile,
            rec_buff_index: &$me.fixed.rec_buff_index,
            seat: $me.seat,
            params: $me.params,
            active: $active,
            field_active: $me.fixed.field_active,
            ctx: &$me.field_ctx,
            gal: &mut $me.gal,
            arc: &mut $me.arc,
            d: $d,
            kill_mark: &mut $me.dagger_kill_mark,
            influence_until: &mut $me.influence_until,
            incarnon: &mut $me.incarnon,
            bar: &mut $me.bar,
            enervate: &mut $me.enervate,
        }
    };
}
pub(super) use turn;

enum Flow {
    Go,
    /// The aimed body died to a cloud or an orb, which ends this walk — the
    /// next one picks up from the body standing back up.
    Stop,
}

/// SETTLE EVERY EVENT OF `turn.seat`'s ENTITIES DUE STRICTLY BEFORE `until`,
/// earliest first, ties in the order they were made.
#[wfsim_gas_macro::metered]
pub(super) fn process_entities(
    entities: &mut Vec<Entity>,
    until: f64,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    if entities.is_empty() {
        return;
    }
    loop {
        for e in entities.iter_mut() {
            if let Entity::Embed(em) = e {
                if em.owner == turn.seat
                    && em.part.detonate_on_host_death
                    && bodies.get(em.body).is_some_and(|b| b.state.generation != em.generation)
                {
                    if let Some(exp) = em.explodes_at.as_mut() {
                        *exp = (*exp).min((until - 1e-6).max(em.spawned_at));
                    }
                }
            }
        }
        let mut best: Option<(usize, f64)> = None;
        for (i, e) in entities.iter().enumerate() {
            if e.owner() != turn.seat {
                continue;
            }
            if let Some(at) = e.due() {
                if at < until {
                    let take = match best {
                        None => true,
                        Some((_, bt)) => at.total_cmp(&bt).is_lt(),
                    };
                    if take {
                        best = Some((i, at));
                    }
                }
            }
        }
        let Some((i, at)) = best else {
            break;
        };
        let flow = match entities[i] {
            Entity::Cloud(_) => cloud_tick(entities, i, at, turn, r, rec, bodies),
            Entity::Fragment(hit) => {
                entities.remove(i);
                hit.settle(turn, r, rec, bodies);
                Flow::Go
            }
            Entity::Pile(_) => {
                let Entity::Pile(pile) = entities[i] else { unreachable!() };
                if pile.fuse_at <= pile.next_tick + 1e-9 {
                    entities.remove(i);
                    detonate_blob(
                        entities, turn.w, pile, at, turn.gal, turn.arc, turn.params, turn.active, turn.ctx, r, rec,
                        turn.d, bodies, turn.incarnon, &mut BlobEvents {
                            stacks: turn.buff_stacks, weakpoint_pile: turn.weakpoint_pile,
                            rec_index: turn.rec_buff_index,
                            bar: turn.bar, enervate: turn.enervate,
                        },
                    );
                } else {
                    if let Entity::Pile(p) = &mut entities[i] { p.next_tick += 1.0; }
                    tick_blob(turn.w, pile, at, turn.gal, turn.arc, turn.params, turn.active,
                        turn.ctx, r, rec, turn.d, bodies, &mut BlobEvents {
                            stacks: turn.buff_stacks, weakpoint_pile: turn.weakpoint_pile,
                            rec_index: turn.rec_buff_index, bar: turn.bar, enervate: turn.enervate,
                        });
                }
                Flow::Go
            }
            Entity::Orb(_) => orb_event(entities, i, at, turn, r, rec, bodies),
            Entity::Attractor(mut f) => {
                if let Some(scene) = &turn.params.scene_3d {
                    let until_attr = at + f.debuff_seconds;
                    for (body, actor) in bodies.iter_mut().enumerate() {
                        if actor.state.phase == Phase::Physical && scene.distance_to_body(f.at, body) <= 14. {
                            DebuffState::push_capped(&mut actor.debuffs.attractor, until_attr, 1, at);
                            actor.debuffs.head_attractor_until = Some(
                                actor.debuffs.head_attractor_until.map_or(until_attr, |u| u.max(until_attr)),
                            );
                        }
                    }
                }
                f.pulse += 5.;
                entities[i] = Entity::Attractor(f);
                Flow::Go
            }
            Entity::Dagger(_) => {
                let Entity::Dagger(dagger) = entities.remove(i) else { unreachable!() };
                dagger_strike(dagger, turn, r, rec, bodies);
                Flow::Go
            }
            Entity::ToxinBurst(_) => {
                let Entity::ToxinBurst(burst) = entities.remove(i) else { unreachable!() };
                toxin_burst_strike(burst, turn, r, rec, bodies);
                Flow::Go
            }
            Entity::Volley(_) => {
                let Entity::Volley(v) = entities.remove(i) else { unreachable!() };
                // THE FORM THAT THROWS IT, which a reload of the base form did
                // even if the fight has since transmuted.
                let active = match &turn.params.cycle {
                    Some(cy) if turn.active.reload_grenade.is_none() => &cy.base_form,
                    _ => turn.active,
                };
                launch_reload_grenades(
                    v.owner, v.at, v.from_empty, turn.aimed_body, turn.params, active, rec, turn.d, bodies,
                    entities,
                );
                Flow::Go
            }
            Entity::ReloadGrenade(_) => {
                let Entity::ReloadGrenade(impact) = entities.remove(i) else { unreachable!() };
                let active = match &turn.params.cycle {
                    Some(cy) if turn.active.reload_grenade.is_none() => &cy.base_form,
                    _ => turn.active,
                };
                if let (Some(scene), Some(point), Some(g), Some(impulse)) = (
                    turn.params.scene_3d.as_ref(), impact.center_3d, &active.reload_grenade, active.radial_impulse,
                ) {
                    let throw = if impact.from_empty { g.from_empty } else { g.partial };
                    displacement::eval_player_self_stagger_parts(turn.arc, turn.bespoke, turn.d, active,
                        scene.player_origin(), point, throw.blast.radius_m, &impulse.self_tiers, impact.at);
                }
                impact_reload_grenade(
                    impact, turn.w, turn.ctx, turn.gal, turn.arc, turn.params, active, r, rec,
                    turn.d, bodies, entities,
                );
                Flow::Go
            }
            Entity::Recall(hit) => {
                entities.remove(i);
                settle_reload_return(hit, turn, r, rec, bodies);
                Flow::Go
            }
            Entity::MutationCheck(_) => {
                let Entity::MutationCheck(check) = entities.remove(i) else { unreachable!() };
                turn.gal.mutation.settle_check(check.loss);
                Flow::Go
            }
            Entity::Rapier(_) => {
                let Entity::Rapier(hit) = entities.remove(i) else { unreachable!() };
                rapiers::land(hit, turn, bodies, r, rec);
                Flow::Go
            }
            Entity::ShardHit(_) => {
                let Entity::ShardHit(hit) = entities.remove(i) else { unreachable!() };
                melee_shards::resolve_shard(hit, turn, r, rec, bodies);
                Flow::Go
            }
            Entity::HeavyShock(_) => {
                let Entity::HeavyShock(shock) = entities.remove(i) else { unreachable!() };
                heavy_shock::heavy_shock(shock, turn, bodies, r, rec);
                Flow::Go
            }
            Entity::Corpse(_) => {
                let Entity::Corpse(hit) = entities.remove(i) else {
                    unreachable!()
                };
                super::displacement::corpse_hit(hit, turn, bodies, r, rec);
                Flow::Go
            }
            Entity::HealthOrb { index, at, health, .. } => {
                entities.remove(i);
                if !turn.arc.picked_health_orbs.contains(&index) {
                    let wielder = turn.arc.wielder_at(&turn.params.tenno, at);
                    if health > 0. && wielder.missing_health() > 0. {
                        r.incoming.orb_health += wielder.heal(health, &mut r.incoming);
                        turn.arc.picked_health_orbs.insert(index);
                    }
                }
                Flow::Go
            }
            Entity::ArcTrap(mut trap) => {
                super::ground_grenades::shock(trap, turn, bodies, r, rec);
                trap.at += 1. / 60.;
                if trap.at < trap.end {
                    entities[i] = Entity::ArcTrap(trap);
                } else {
                    entities.remove(i);
                }
                Flow::Go
            }
            Entity::Mite(_) => {
                let Entity::Mite(mut tick) = entities.remove(i) else {
                    unreachable!()
                };
                if bodies[tick.body].state.generation == tick.generation {
                    mite_tick(tick, turn, r, rec, bodies);
                    tick.remaining -= 1;
                    tick.at += 1.;
                    if tick.remaining > 0 {
                        entities.push(Entity::Mite(tick));
                    }
                }
                Flow::Go
            }
            Entity::ColdTrail(_) => {
                let Entity::ColdTrail(mut tick) = entities.remove(i) else { unreachable!() };
                cold_trail_tick(tick, turn, r, rec, bodies);
                tick.left -= 1;
                tick.at += tick.interval_seconds;
                if tick.left > 0 { entities.push(Entity::ColdTrail(tick)); }
                Flow::Go
            }
            Entity::ReloadCold(_) => {
                let Entity::ReloadCold(wave) = entities.remove(i) else { unreachable!() };
                reload_cold_wave(wave, turn, r, rec, bodies);
                Flow::Go
            }
            Entity::Embed(_) => embed_event(entities, i, at, turn, r, rec, bodies),
            Entity::EmbedSpores(_) => {
                let Entity::EmbedSpores(sp) = entities.remove(i) else { unreachable!() };
                embed_spores_event(sp, at, turn, r, rec, bodies);
                Flow::Go
            }
        };
        if let Flow::Stop = flow {
            return;
        }
    }
    entities.retain(|e| e.due().is_some());
}

/// ONE TICK OF A CLOUD — on the body it is stuck to, and on every other body
/// standing in it. MECHANICS §7 "Lingering damage FIELDS".
#[wfsim_gas_macro::metered]
fn cloud_tick(
    entities: &mut [Entity],
    i: usize,
    at: f64,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) -> Flow {
    let (params, active) = (turn.params, turn.field_active);
    // Status events strictly before this tick land first.
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let Entity::Cloud(f) = &mut entities[i] else { unreachable!() };
    if f.attraction.is_some() && f.expires_at.is_some_and(|end| at >= end) {
        f.ticks_left = 0;
        return Flow::Go;
    }
    if !modular::advance_bolt(f, params, bodies, at, &mut turn.d.extra) { return Flow::Go; }
    if let modular::Attack::Pod { end } = f.attack {
        if at < end && modular::candidates(params, bodies, f.center.unwrap(), at, f.part.radius_m).next().is_none() {
            f.next_tick = (at + params.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds)).min(end);
            return Flow::Go;
        }
    }
    let (mut part, damage_multiplier, owner) = (f.part, f.damage_multiplier, f.owner);
    let speed = if part.melee_scaling.is_some_and(|s| s.tick_rate_from_attack_speed) {
        cadence_rate(params, active, at, turn.bar, turn.buff_stacks, turn.w) / active.fire_rate.max(1e-9)
    } else { 1.0 };
    let fixed_ms = params.multishot / params.base_multishot.max(1.);
    let mut ms = || fixed_ms
        + params.multishot_stack.as_ref().map_or(0., |s| s.per_stack * turn.gal.multishot.current(at, s.duration) as f64)
        + turn.arc.total(&params.arcane.buffs, ArcGrant::Multishot, at);
    if let modular::Attack::Oversphere { source, beams } = f.attack {
        // One volley per sphere. Reacquire for each beam at the same timestamp.
        if beams > 0 {
            let bonus = crate::data::abilities::multishot_for_weapon_at(&params.abilities_now(), at, params.summoned_by);
            let count = beams as f64 * (ms() + bonus).max(0.);
            f.ticks_left = count.floor() as u32 + u32::from(turn.d.extra.chance(count.fract()));
            f.attack = modular::Attack::Oversphere { source, beams: 0 };
            if f.ticks_left == 0 { return Flow::Go; }
        }
    } else if let Some(clock) = &mut f.disc {
        f.next_tick = clock.advance(at, part.tick_rate);
        f.ticks_left -= 1;
    } else {
        f.next_tick += 1.0 / (part.tick_rate * speed).max(1e-9);
    }
    if let Some(end) = f.expires_at {
        if f.next_tick >= end - 1e-9 { f.ticks_left = 0; }
    } else {
        f.ticks_left -= 1;
    }
    if let Some(clock) = f.disc {
        return if super::carriers::volley(f, clock, at, turn, bodies, r, rec) { Flow::Stop } else { Flow::Go };
    }
    if part.melee_scaling.is_some_and(|s| s.radius_from_melee_range) {
        part.radius_m += buff_total(active, crate::model::BuffGrant::MeleeRange, turn.buff_stacks, at);
    }
    let receives_co = |body, generation| f.part.takes_condition_overload
        && f.co_host.is_none_or(|host| host == (body, generation));
    if let Some(center) = f.center.filter(|_| f.evolution || params.scene_3d.is_some()) {
        let center = f.corpse_motion.map_or(center, |motion| motion.center(center, at));
        let mut ctx = *turn.ctx;
        ctx.attack = f.attack;
        let mut head_chance = None;
        if let modular::Attack::Oversphere { source, .. } = f.attack {
            let Some(target) = modular::seek(params, bodies, source, center, at, part.radius_m) else {
                f.ticks_left = 0;
                return Flow::Go;
            };
            f.attached_host = Some((target, bodies[target].state.generation));
        }
        if f.attack == modular::Attack::Residual && part.damage.get(DamageType::Electricity) > 0. {
            let Some(i) = modular::shock_target(params, bodies, center, at, part.radius_m) else { return Flow::Go };
            f.attached_host = Some((i, bodies[i].state.generation));
        }
        if let modular::Attack::Seeker { head, .. } = f.attack {
            let target = f.attached_host.unwrap().0;
            let Some(&(rule, _)) = params.seeker.as_deref() else { return Flow::Go };
            let ms = if active.locks("multishot") { fixed_ms } else { ms() };
            let bonus = params.base_damage_bonus + ctx.base_damage_add_mods
                + turn.arc.total(&params.arcane.buffs, ArcGrant::BaseDamage, at);
            part.modified_base = modular::seeker_damage(rule, bonus, ms, &mut turn.d.extra);
            part.damage = part.damage.scale(part.modified_base);
            part.status_chance = params.status_chance;
            part.radius_m = 1.;
            f.attached_host = Some((target, bodies[target].state.generation));
            head_chance = head.then_some(1.);
            ctx.direct_hit = true;
            ctx.crit_chance_relative_mods *= 2.;
            ctx.crit_damage_relative_mods *= 2.;
        }
        let mut aimed_died = false;
        let base_scene = params.scene_3d.as_deref();
        let max_r = f.attraction.map_or(part.radius_m, |a| a.radius_m);
        for (b, foe) in bodies.iter_mut().enumerate() {
            let Some(spec) = params.body(b) else { continue };
            if foe.state.phase != Phase::Physical { continue; }
            if f.evolution && foe.state.last_death_at == Some(at) { continue; }
            if f.attached_host.is_some_and(|host| host != (b, foe.state.generation)) { continue; }
            if f.glass_recipient.is_some_and(|(host, only)| (b == host) != only) { continue; }
            let off = base_scene.map(|_| super::displacement::live_offset(foe, at));
            let pose = base_scene.map(|_| super::displacement::active_pose(foe, at));
            let gap = if f.attached_host.is_some() {
                0.
            } else if let (Some(scene), Some(off), Some(pose)) = (base_scene, off, pose) {
                scene.distance_if_near_posed(center, b, off, pose, max_r)
            } else {
                crate::rules::space::blast_reach(
                    crate::rules::space::Vec2::new(center.0[0], center.0[2]).distance(spec.at),
                )
            };
            if let Some((rule, scene)) = f.attraction.zip(base_scene) {
                if gap > rule.radius_m {
                    continue;
                }
                super::displacement::attract(foe, scene, b, center, rule.pull_mps, at);
                if rule.pulse_seconds.is_some() { continue; }
            }
            if matches!(f.attack, modular::Attack::Pod { .. }) && base_scene.is_some_and(|s| s.obstructed(center, s.body_aabb_center(b))) {
                continue;
            }
            let share = if f.attack == modular::Attack::Discharge {
                (1. - (gap / part.radius_m).clamp(0., 1.)).sqrt()
            } else if f.attraction.is_some() {
                1.
            } else {
                part.falloff_at(gap)
            };
            if share <= 0. || gap > max_r {
                continue;
            }
            if let modular::Attack::Suspend(seconds) = f.attack {
                if foe.state.overguard <= 0. && base_scene.is_none_or(|s| s.can_apply_lifted(b)) {
                    foe.debuffs.suspended_until = foe.debuffs.suspended_until.max(at + f64::from(seconds));
                }
            }
            if f.attack == modular::Attack::SlideOrb {
                let contact = f.ticks_left == 8;
                if foe.fallen || (contact && gap > active.range_m) { continue; }
                if contact && foe.state.overguard <= 0. && base_scene.is_none_or(|s| s.can_apply_knockdown(b)) {
                    foe.debuffs.apply_knockdown(
                        at,
                        base_scene.and_then(|s| s.pose_idx(b)),
                        params.status_duration_multiplier,
                    );
                }
                if !spec.params.status_immunities.contains(&DamageType::Tau) {
                    let cap = spec.params.stack_caps.as_ref().map_or(TEN_STACK_CAP, |c| TEN_STACK_CAP.min(c.general));
                    if cap > 0 {
                        let count = if contact { 3 } else { 2 };
                        for _ in 0..count {
                            foe.debuffs.push_proc_stack(super::debuffs::ProcStackKind::Tau, at + TAU_DURATION, cap, at);
                        }
                        r.procs += count;
                    }
                }
                continue;
            }
            if f.attack == modular::Attack::Contagion && f.attached_host.is_none()
                && foe.state.overguard <= 0. && base_scene.is_none_or(|s| s.can_apply_knockdown(b)) {
                foe.debuffs.apply_knockdown(
                    at,
                    base_scene.and_then(|s| s.pose_idx(b)),
                    params.status_duration_multiplier,
                );
            }
            part.takes_condition_overload = receives_co(b, foe.state.generation);
            let tick_ctx = if !ctx.direct_hit && head_chance.is_none() && f.attack != modular::Attack::Force {
                if let (Some(scene), Some(off), Some(pose)) = (base_scene, off, pose) {
                    let (radial_head, radial_weakpoint, radial_non_head) =
                        radial_part_flags_posed(scene, params, center, b, off, pose);
                    FieldCtx {
                        radial_head,
                        radial_weakpoint,
                        radial_non_head,
                        ..ctx
                    }
                } else {
                    ctx
                }
            } else {
                ctx
            };
            let killed = field_tick(
                turn.w, owner, &part, damage_multiplier * share, at, &tick_ctx, foe, b,
                turn.gal, turn.arc, params, active, r, rec, turn.d, spec.params,
                match f.attack {
                    modular::Attack::Ordinary => crate::record::Origin::Field,
                    modular::Attack::Oversphere { .. } => crate::record::Origin::Orb,
                    _ => crate::record::Origin::Arcane,
                },
                head_chance, matches!(f.attack, modular::Attack::Force | modular::Attack::Discharge),
            );
            if killed {
                foe.debuffs.on_death(at, owner, params.acid_shells, spec.params);
                aimed_died |= b == 0;
            }
        }
        return if aimed_died { Flow::Stop } else { Flow::Go };
    }
    part.takes_condition_overload = receives_co(0, bodies[0].state.generation);
    let killed = field_tick(
        turn.w, owner, &part, damage_multiplier, at, turn.ctx, &mut bodies[0], 0, turn.gal, turn.arc,
        params, active, r, rec, turn.d, &params.foe, crate::record::Origin::Field, None, false,
    );
    // …AND EVERY OTHER BODY STANDING IN IT. The cloud is stuck to the body it
    // was left on, so that is its centre, and the three blast rules decide the
    // rest: any body touching it burns, at its own falloff distance measured to
    // its own nearest point (`engine::space`).
    //
    // A KILL HERE DOES NOT CLEAR THE CLOUD: the clouds belong to the body they
    // are stuck to, so only THAT one dying takes them with it.
    for (b, foe) in bodies.iter_mut().enumerate().skip(1) {
        let Some(spec) = params.body(b) else { continue };
        let dist = spec.at.distance(params.target_at);
        if !crate::rules::space::caught_by_blast(dist, part.radius_m) {
            continue;
        }
        part.takes_condition_overload = receives_co(b, foe.state.generation);
        field_tick(
            turn.w, owner, &part,
            damage_multiplier * part.falloff_at(crate::rules::space::blast_reach(dist)),
            at, turn.ctx, foe, b, turn.gal, turn.arc, params, active, r, rec, turn.d, spec.params,
            crate::record::Origin::Field, None, false,
        );
    }
    if killed {
        // A CLOUD IS A PLACE, AND IT OUTLIVES WHAT IT STUCK TO. VERBATIM (the
        // weapon's page): "Torid projectiles can also attach to corpses and will
        // remain at their position even if they disintegrate" — and the
        // respawned individual stands where the dead one did, so the cloud is
        // on it.
        bodies[0].debuffs.on_death(at, owner, params.acid_shells, &params.foe);
        return Flow::Stop;
    }
    Flow::Go
}

/// AN ORB'S NEXT EVENT: a strike on one body inside its reach, or — the last
/// event of its life — the detonation (`fight::orbs`).
///
/// A TICK WITH NOBODY IN REACH STRIKES NOBODY AND IS SPENT, which is what makes
/// the measured count fall out of the geometry rather than being written down
/// (MEASUREMENTS M63).
#[wfsim_gas_macro::metered]
fn orb_event(
    entities: &mut Vec<Entity>,
    i: usize,
    at: f64,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) -> Flow {
    let (params, active) = (turn.params, turn.field_active);
    let body_at = params.body_positions();
    let eligible = params.scene_3d.as_ref().map(|_| {
        bodies.iter().map(|body| body.state.phase == Phase::Physical).collect::<Vec<_>>()
    });
    let spatial = params.scene_3d.as_deref().zip(eligible.as_deref());
    // Status events strictly before this one land first, exactly as they do
    // before a cloud's tick.
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let orb = {
        let Entity::Orb(o) = &mut entities[i] else { unreachable!() };
        if let Some((scene, eligible)) = spatial.filter(|_| !o.spatial_ready) {
            let total: f64 = params.body_parts.iter().map(|p| p.aim_weight).sum();
            let head: f64 = params.body_parts.iter().filter(|p| p.is_head).map(|p| p.aim_weight).sum();
            let aim_head = turn.d.aim.next_f64() < head / total.max(1e-20);
            let origin = scene.fire_origins(&mut crate::scene::FireState::default(), active.form, &[1])
                .and_then(|v| v[0]);
            let mut ray = scene.trace(aim_head, 0., 0., None, None, 0., false, false, 0., 0., eligible, origin);
            o.at = ray.muzzle;
            o.dir = ray.direction.normalized().unwrap_or(o.dir);
            o.spatial_ready = true;
            ray.entity = Some("orb");
            rec.trace_spatial(o.at_time, None, 0, ray);
        }
        o.advance(at, &body_at, spatial);
        *o
    };
    let is_strike = orb.strikes_left > 0 && orb.next_strike <= orb.fuse_at;
    if !is_strike {
        entities.remove(i);
        orb_detonation(
            turn.w, &orb, at, turn.ctx, turn.gal, turn.arc, params, active, r, rec, turn.d, bodies,
            &body_at,
        );
        return Flow::Go;
    }
    if let Entity::Orb(o) = &mut entities[i] {
        o.next_strike += orb.part.strike_interval_seconds;
        o.strikes_left -= 1;
    }

    // WHO IS IN REACH. Any part of a body touching is enough — the rule every
    // sphere in this engine uses.
    let in_reach: Vec<usize> = (0..body_at.len())
        .filter(|&b| {
            if let Some((scene, eligible)) = spatial {
                eligible[b] && scene.distance_to_body(orb.at, b) <= orb.part.strike_radius_m
            } else {
                let [x, _, z] = orb.at.0;
                let distance = body_at[b].distance(crate::rules::space::Vec2::new(x, z));
                crate::rules::space::caught_by_blast(distance, orb.part.strike_radius_m)
            }
        })
        .collect();
    if in_reach.is_empty() {
        return Flow::Go;
    }
    // ONE OF THEM, AT RANDOM. The page says the orb picks and does not say how;
    // a uniform draw is the only reading that invents no preference.
    let pick = ((turn.d.spine.next_f64() * in_reach.len() as f64) as usize).min(in_reach.len() - 1);
    let seed = in_reach[pick];

    // …AND THE CHAIN OFF IT. `chain_bodies` is the TOTAL a strike reaches, the
    // struck body included, with multishot already inside it — *"Number of
    // chains is affected by Multishot"*. NO DRAW: the count is exact (M63).
    let reached = orb.part.chain_bodies.max(1) as usize;
    let mut path = vec![seed];
    if reached > 1 {
        let mut rest: Vec<usize> = in_reach.into_iter().filter(|&b| b != seed).collect();
        // Nearest first from wherever the path has got to, ties by index — the
        // same walk `rules::chain::Layout` does, and nobody twice.
        while path.len() < reached {
            let from = *path.last().expect("seeded");
            let Some((k, _)) = rest
                .iter()
                .enumerate()
                .map(|(k, &b)| {
                    let distance = spatial.map_or_else(|| body_at[from].distance(body_at[b]),
                        |(scene, _)| scene.root(from).minus(scene.root(b)).length());
                    (k, distance)
                })
                .filter(|(_, dist)| *dist <= orb.part.chain_range_m + 1e-9)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                break;
            };
            path.push(rest.remove(k));
        }
    }

    let mut aimed_died = false;
    let mut share = 1.0;
    for (hop, &b) in path.iter().enumerate() {
        if hop > 0 {
            share *= orb.part.chain_damage_per_hop;
        }
        let killed = orb_strike(
            turn.w, &orb, share, at, turn.ctx, b, turn.gal, turn.arc, params, active, r, rec, turn.d,
            bodies,
        );
        aimed_died |= killed && b == 0;
    }
    if aimed_died {
        bodies[0].debuffs.on_death(at, orb.owner, params.acid_shells, &params.foe);
        return Flow::Stop;
    }
    Flow::Go
}

/// A DAGGER STRIKES ITS BODY — a direct hit, which rolls its own crit and
/// status, takes Condition Overload and forces ten Cold stacks — and then
/// EXPLODES there, reaching every body inside its sphere with a forced Cold of
/// its own and no Condition Overload (`fight::daggers`).
///
/// …AND MELEE INFLUENCE (W`Okina_Incarnon_Genesis`): *"Dagger direct hits and
/// AoEs can activate Melee Influence's buff, but only statuses procced from the
/// dagger AoE will be spread by the effect"*, and *"Forced cold procs will not
/// be spread"*. The window is the wielder's own (`influence_until`), the one
/// the swings read and open.
#[wfsim_gas_macro::metered]
fn dagger_strike(
    dagger: DaggerState,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let Some(b) = dagger.body else { return };
    let (params, active) = (turn.params, turn.params);
    let at = dagger.strikes_at;
    let body_at = params.body_positions();
    let influence = params.arcane.influence_chance > 0.0;
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let kills_before = r.kills;
    r.kill_clock_paused = true;
    let (w, ctx) = (&*turn.w, turn.ctx);
    // WHAT THE HIT LEFT FOR INFLUENCE, and whether it killed — a body the hit
    // killed seeds nothing (*"hits that one-hit-kill enemies cannot trigger nor
    // benefit"*).
    let hit = |k: usize,
                   part: &crate::build::loadout::ResolvedLingering,
                   falloff: f64,
                   is_blast: bool,
                   bodies: &mut [Body],
                   r: &mut RunResult,
                   rec: &mut crate::record::Record,
                   gal: &mut GalStacks,
                   arc: &mut ArcRuntime,
                   d: &mut crate::rules::rng::Draws|
     -> Option<InfluenceSeed> {
        let (Some(spec), Some(here)) = (params.body(k), bodies.get_mut(k)) else { return None };
        let mut seed = InfluenceSeed::default();
        let killed = field_tick_seeded(
            w, dagger.owner, part, falloff, at, ctx, here, k, gal, arc, params, active, r, rec, d,
            spec.params, crate::record::Origin::SpectralDagger, None, is_blast,
            influence.then_some(&mut seed),
        ).killed;
        // THE BODY THAT STANDS BACK UP IS A NEW INDIVIDUAL, so the pile the
        // last one wore goes with it — before the explosion lands, so the Cold
        // the explosion forces lands on the one standing there.
        if killed {
            if k == 0 {
                bodies[0].debuffs.on_death(at, dagger.owner, params.acid_shells, &params.foe);
            } else {
                bodies[k].debuffs.on_death(at, dagger.owner, None, spec.params);
            }
            return None;
        }
        Some(seed)
    };
    let mut electricity = hit(b, &dagger.part.strike, 1.0, false, bodies, r, rec, turn.gal, turn.arc, turn.d)
        .is_some_and(|s| s.electricity);
    let centre = body_at[b];
    let mut blast_seeds: Vec<(usize, InfluenceSeed)> = Vec::new();
    for (k, &pos) in body_at.iter().enumerate() {
        let dist = pos.distance(centre);
        if !crate::rules::space::caught_by_blast(dist, dagger.part.blast.radius_m) {
            continue;
        }
        let falloff = dagger.part.blast.falloff_at(crate::rules::space::blast_reach(dist));
        if let Some(seed) = hit(k, &dagger.part.blast, falloff, true, bodies, r, rec, turn.gal, turn.arc, turn.d) {
            electricity |= seed.electricity;
            blast_seeds.push((k, seed));
        }
    }
    if influence {
        // THE SPREAD READS THE WINDOW THIS DAGGER FOUND OPEN, and the roll that
        // opens it comes after — the order a swing keeps.
        if at < *turn.influence_until {
            for (k, seed) in &blast_seeds {
                let Some(scale) = seed.scale else { continue };
                spread_from_influence(
                    dagger.owner, &body_at, bodies, params, active, *k, &seed.carried, scale,
                    params.arcane.influence_radius_m, turn.gal, turn.arc, r, rec, turn.d, at,
                );
            }
        } else if electricity && turn.d.extra.chance(params.arcane.influence_chance) {
            *turn.influence_until = at + params.arcane.influence_seconds;
        }
    }
    r.kill_clock_paused = false;
    // …AND WHAT IT KILLED MAKES NO DAGGER of its own.
    *turn.kill_mark += r.kills - kills_before;
}

#[wfsim_gas_macro::metered]
fn embed_center(params: &FightParams, bodies: &[Body], b: usize, at: f64) -> interactive_orbs::OrbCentre {
    use interactive_orbs::OrbCentre;
    let body = &bodies[b];
    match &params.scene_3d {
        Some(scene) => OrbCentre::Spatial(scene.body_aabb_center_posed(b,
            displacement::live_offset(body, at), displacement::active_pose(body, at))),
        None => OrbCentre::Planar(params.body(b).expect("embed host").at),
    }
}

#[wfsim_gas_macro::metered]
fn embed_reach(params: &FightParams, body: &Body, b: usize, at: f64, center: interactive_orbs::OrbCentre,
    radius: f64, ctx: &mut FieldCtx) -> Option<f64> {
    use interactive_orbs::OrbCentre;
    match center {
        OrbCentre::Spatial(point) => {
            if body.fallen || body.state.phase != Phase::Physical { return None; }
            let scene = params.scene_3d.as_ref()?;
            let off = displacement::live_offset(body, at);
            let pose = displacement::active_pose(body, at);
            let gap = scene.distance_if_near_radial_body_posed(point, b, off, pose, radius);
            if gap > radius { return None; }
            (ctx.radial_head, ctx.radial_weakpoint, ctx.radial_non_head) =
                radial_part_flags_posed(scene, params, point, b, off, pose);
            Some(gap)
        }
        OrbCentre::Planar(point) => {
            let dist = params.body(b)?.at.distance(point);
            crate::rules::space::caught_by_blast(dist, radius).then(|| crate::rules::space::blast_reach(dist))
        }
    }
}

/// AN EMBEDDED ORB'S NEXT EVENT: a hit, or — in a head — the explosion.
///
/// Every part is Area of Effect damage: no body part, no crit-headshot rule, and
/// none of Cold's crit damage or Puncture's crit chance (M117). What the orb
/// hits is the body it is stuck in and anyone else inside its radius, each at
/// its own falloff from that body.
#[wfsim_gas_macro::metered]
fn embed_event(
    entities: &mut Vec<Entity>,
    i: usize,
    at: f64,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) -> Flow {
    let (params, active) = (turn.params, turn.field_active);
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let Entity::Embed(e) = &mut entities[i] else { unreachable!() };
    if e.part.hover_seconds.is_some() && bodies[e.body].state.generation != e.generation {
        e.hits_left = 0;
        if e.explodes_at.is_some_and(|expiry| expiry > at) { return Flow::Go; }
    }
    let is_hit = e.hits_left > 0 && e.explodes_at.is_none_or(|x| e.next_hit <= x);
    if is_hit && e.part.hit.radius_m <= 0.0 && bodies[e.body].state.generation != e.generation {
        entities.remove(i);
        return Flow::Go;
    }
    // THE FIRST HIT is the one that lands with the round: none spent yet.
    let first = is_hit && e.hits_left == if e.explodes_at.is_some() { 1 } else { 1 + e.part.body_more_hits };
    let orb = *e;
    let centre = embed_center(params, bodies, orb.body, at);
    let (part, hits, multiplier) = if is_hit {
        e.hits_left -= 1;
        e.next_hit += orb.part.body_every_seconds;
        if e.due().is_none() {
            entities.remove(i);
        }
        // ITS HITS TAKE THE WEAPON'S CO TERM ON THE ROUND'S BASE, and the
        // compression beside it; the explosion takes neither (M118): 788 =
        // 596.25 x 1.12 + 150 x 0.8, a 10391 headshot explosion beside a status.
        let mut hit = lingering_of(&orb.part.hit, orb.part.hit_takes_co.then_some(active.co_behavior));
        if orb.part.hit_takes_co {
            hit.co_base = Some(active.co_base.against(orb.part.hit.co_base.of()).borrowed_for(crate::model::CoStage::Field));
            hit.co_status_types = first.then_some(orb.types_before);
            hit.takes_compression = true;
        }
        (hit, 1, orb.carried)
    } else {
        entities.remove(i);
        if let Some(sp) = orb.part.spores {
            entities.push(Entity::EmbedSpores(EmbedSporeState {
                owner: orb.owner,
                part: sp,
                origin: centre,
                body: orb.body,
                at: at + sp.flight_seconds,
                carried: orb.carried,
            }));
        }
        let head_mult = if orb.part.head_explosion_uses_head_bracket { orb.head_bracket } else { 1.0 };
        (lingering_of(&orb.part.explosion, None), orb.part.head_explosion_hits, orb.carried * head_mult)
    };
    let single_stuck = is_hit && (orb.part.hover_seconds.is_some() || part.radius_m <= 0.0);
    let mut ctx = *turn.ctx;
    ctx.flat_crit = turn.bar.total_contributions().flat_crit_chance
        + crate::data::abilities::flat_crit_at(&params.abilities_now(), at)
        + buff_total(active, crate::model::BuffGrant::FlatCritChance, turn.buff_stacks, at);
    // TWO HITS OF THE EXPLOSION ARE TWO INSTANCES, each its own crit and its own
    // forced Cold (M117: 5195 beside 1484 off one headshot).
    for _ in 0..hits {
        let (mut landed_any, mut big_crit) = (false, false);
        for (b, here) in bodies.iter_mut().enumerate() {
            if single_stuck && b != orb.body { continue; }
            let Some(spec) = params.body(b) else { continue };
            let falloff = if single_stuck { 1.0 } else {
                let Some(gap) = embed_reach(params, here, b, at, centre, part.radius_m, &mut ctx) else { continue };
                part.falloff_at(gap)
            };
            let outcome = field_tick_seeded(
                turn.w, orb.owner, &part, multiplier * falloff, at, &ctx, here, b, turn.gal,
                turn.arc, params, active, r, rec, turn.d, spec.params, crate::record::Origin::Embed,
                None, !single_stuck, None,
            );
            landed_any = true;
            big_crit |= outcome.crit_tier >= 2;
            // THE BODY THAT STANDS BACK UP IS A NEW INDIVIDUAL.
            if outcome.killed {
                if b == 0 {
                    here.debuffs.on_death(at, orb.owner, params.acid_shells, &params.foe);
                } else {
                    here.debuffs.on_death(at, orb.owner, None, spec.params);
                }
            }
        }
        if landed_any {
            if let Some(en) = turn.enervate.as_mut() {
                en.on_event(&Event::Hit(Hit { big_crit, ..Hit::default() }), at, turn.bar);
            }
        }
    }
    Flow::Go
}

#[wfsim_gas_macro::metered]
fn embed_spores_event(
    spores: EmbedSporeState,
    at: f64,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let (params, active) = (turn.params, turn.field_active);
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let part = lingering_of(&spores.part.blast, None);
    for idx in 0..spores.part.count as usize {
        // Homing range from the burst position. Earlier spores may have killed a mark.
        let candidates: Vec<_> = bodies.iter().enumerate()
            .filter(|(_, here)| !here.fallen && here.state.phase == Phase::Physical && here.state.health > 0.)
            .filter_map(|(b, _)| spores.origin.within_distance(embed_center(params, bodies, b, at), 20.).then_some(b))
            .collect();
        let target_body = if candidates.is_empty() {
            if params.scene_3d.is_some() { break; }
            spores.body
        } else {
            candidates[idx % candidates.len()]
        };
        let epicentre = embed_center(params, bodies, target_body, at);
        let mut ctx = *turn.ctx;
        ctx.compounds_crit = spores.part.compounds_crit;
        ctx.flat_crit = turn.bar.total_contributions().flat_crit_chance
            + crate::data::abilities::flat_crit_at(&params.abilities_now(), at)
            + buff_total(active, crate::model::BuffGrant::FlatCritChance, turn.buff_stacks, at);
        let (mut landed_any, mut big_crit) = (false, false);
        for (b, here) in bodies.iter_mut().enumerate() {
            let Some(gap) = embed_reach(params, here, b, at, epicentre, part.radius_m, &mut ctx) else { continue };
            let Some(spec) = params.body(b) else { continue };
            let falloff = part.falloff_at(gap);
            let outcome = field_tick_seeded(
                turn.w, spores.owner, &part, spores.carried * falloff, at, &ctx, here, b, turn.gal,
                turn.arc, params, active, r, rec, turn.d, spec.params, crate::record::Origin::Embed,
                None, true, None,
            );
            landed_any = true;
            big_crit |= outcome.crit_tier >= 2;
            if outcome.killed {
                if b == 0 {
                    here.debuffs.on_death(at, spores.owner, params.acid_shells, &params.foe);
                } else {
                    here.debuffs.on_death(at, spores.owner, None, spec.params);
                }
            }
        }
        if landed_any {
            if let Some(en) = turn.enervate.as_mut() {
                en.on_event(&Event::Hit(Hit { big_crit, ..Hit::default() }), at, turn.bar);
            }
        }
    }
}

#[wfsim_gas_macro::metered]
fn toxin_burst_strike(
    burst: ToxinBurstState,
    turn: &mut Turn,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    bodies: &mut [Body],
) {
    let (params, active) = (turn.params, turn.params);
    let at = burst.strikes_at;
    process_ticks(
        turn.w, &mut bodies[0], turn.gal, turn.arc, at + 1e-9, params, active, r, rec,
        &mut turn.d.status, &params.foe, 0,
    );
    let zero_ctx = FieldCtx {
                attack: modular::Attack::Ordinary,
        direct_hit: false,
        weakpoint_direct: false,
        critical_head_direct: false,
        radial_head: false,
        radial_weakpoint: false,
        radial_non_head: false,
        flat_crit: 0.0,
        crit_chance_relative_mods: 0.0,
        crit_damage_relative_mods: 0.0,
        base_damage_add_mods: 0.0,
        head_factor: 1.0,
        head_landing: 1.0,
        compounds_crit: false,
    };
    let scene_center = params.scene_3d.as_ref().and_then(|s| {
        (burst.body_idx < s.body_count()).then(|| s.root(burst.body_idx))
    });
    for (k, foe) in bodies.iter_mut().enumerate() {
        let Some(spec) = params.body(k) else { continue };
        if foe.state.phase != Phase::Physical {
            continue;
        }
        let in_reach = match (&params.scene_3d, scene_center) {
            (Some(scene), Some(c)) => scene.distance_to_body(c, k) <= burst.part.radius_m,
            _ => crate::rules::space::caught_by_blast(spec.at.distance(burst.center), burst.part.radius_m),
        };
        if !in_reach {
            continue;
        }
        let killed = field_tick(
            turn.w, burst.owner, &burst.part, 1.0, at, &zero_ctx, foe, k,
            turn.gal, turn.arc, params, active, r, rec, turn.d, spec.params,
            crate::record::Origin::Field, None, true,
        );
        if killed {
            foe.debuffs.on_death(at, burst.owner, if k == 0 { params.acid_shells } else { None }, spec.params);
        }
    }
}

