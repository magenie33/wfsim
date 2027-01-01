// SPDX-License-Identifier: AGPL-3.0-or-later
//! Stug's attached entities: independent tick and expiry clocks (M127).
use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct BlobContact {
    pub(super) body: usize,
    /// The arena distinguishes body parts, not patches within one part.
    pub(super) spot: usize,
    pub(super) head: bool,
    pub(super) weakpoint: bool,
    pub(super) critical_head: bool,
    pub(super) base_form: bool,
    pub(super) generation: u32,
    pub(super) head_bracket: f64,
    pub(super) center: Option<crate::rules::geometry::Vec3>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct BlobPile {
    pub(super) owner: Seat,
    pub(super) contact: BlobContact,
    pub(super) part: crate::build::loadout::ResolvedBlob,
    pub(super) stacks: u32,
    pub(super) next_tick: f64,
    pub(super) fuse_at: f64,
}

pub(super) struct BlobEvents<'a> {
    pub(super) stacks: &'a mut [LiveStacks],
    pub(super) weakpoint_pile: &'a mut LiveStacks,
    pub(super) rec_index: &'a [Option<usize>],
    pub(super) bar: &'a mut BuffBar,
    pub(super) enervate: &'a mut Option<SecondaryEnervate>,
}

/// Initialization bypasses the stack callback; only a growing merge detonates
/// early. A blob born full waits for expiry even after further merges (M109).
#[wfsim_gas_macro::metered]
pub(super) fn embed_blob(
    entities: &mut Vec<Entity>,
    part: crate::build::loadout::ResolvedBlob,
    owner: Seat,
    contact: BlobContact,
    stacks: u32,
    t: f64,
) -> Option<BlobPile> {
    let found = entities.iter().position(|e| matches!(e, Entity::Pile(p)
        if p.owner == owner && p.contact.body == contact.body
            && p.contact.spot == contact.spot && p.contact.base_form == contact.base_form
            && p.contact.generation == contact.generation));
    let Some(i) = found else {
        entities.push(Entity::Pile(BlobPile {
            owner, contact, part, stacks: stacks.min(part.cap),
            next_tick: t, fuse_at: t + part.lifespan_seconds,
        }));
        return None;
    };
    let Entity::Pile(pile) = &mut entities[i] else { unreachable!() };
    pile.fuse_at = t + part.lifespan_seconds;
    let next = pile.stacks.saturating_add(stacks).min(part.cap);
    if next <= pile.stacks { return None; }
    pile.stacks = next;
    if next < part.cap { return None; }
    let Entity::Pile(done) = entities.remove(i) else { unreachable!() };
    Some(done)
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn tick_blob(
    w: &mut CardWindows, pile: BlobPile, at: f64, gal: &mut GalStacks,
    arc: &mut ArcRuntime, params: &FightParams, active: &FightParams,
    ctx: &FieldCtx, r: &mut RunResult, rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws, bodies: &mut [Body],
    events: &mut BlobEvents,
) {
    settle_blob(w, pile, false, at, gal, arc, params, active, ctx, r, rec, d, bodies, events);
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn detonate_blob(
    entities: &mut Vec<Entity>,
    w: &mut CardWindows, pile: BlobPile, at: f64, gal: &mut GalStacks,
    arc: &mut ArcRuntime, params: &FightParams, active: &FightParams,
    ctx: &FieldCtx, r: &mut RunResult, rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws, bodies: &mut [Body], incarnon: &mut IncarnonState,
    events: &mut BlobEvents,
) {
    // A live enemy attachment grants one charge, never one per stack/victim.
    let charges = pile.contact.base_form && incarnon.in_base_form
        && bodies.get(pile.contact.body).is_some_and(|b|
            b.state.generation == pile.contact.generation && !b.fallen);
    settle_blob(w, pile, true, at, gal, arc, params, active, ctx, r, rec, d, bodies, events);
    if charges { incarnon.charges += 1; }
    let source = if params.cycle.is_some() && !pile.contact.base_form { params } else { active };
    if !pile.contact.base_form {
        if let Some(rule) = source.bespoke.as_ref().and_then(|b| b.blob_children) {
            if let (Some(scene), Some(center)) = (&params.scene_3d, pile.contact.center) {
                BlobFragment::launch(entities, scene, pile, center, at, rule, bodies, d, rec);
            }
        }
    }
}

/// Attached ticks never take the head bracket. A head's explosion carries its
/// additive bracket to every victim, without their body-part multipliers (M127).
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
fn settle_blob(
    w: &mut CardWindows, pile: BlobPile, explosion: bool, at: f64, gal: &mut GalStacks,
    arc: &mut ArcRuntime, params: &FightParams, active: &FightParams,
    ctx: &FieldCtx, r: &mut RunResult, rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws, bodies: &mut [Body],
    events: &mut BlobEvents,
) {
    let active = match &params.cycle {
        Some(cy) if pile.contact.base_form => &cy.base_form,
        Some(_) => params,
        None => active,
    };
    let host = pile.contact.body;
    let Some(host_spec) = params.body(host) else { return };
    process_ticks(w, &mut bodies[host], gal, arc, at + 1e-9, params, active, r, rec,
        &mut d.status, host_spec.params, host);
    let part = if explosion { &pile.part.explosion } else { &pile.part.hit };
    let mut area = lingering_of(part, None);
    let scale = pile.part.stack_scale(pile.stacks, explosion);
    area.damage = area.damage.scale(scale);
    area.modified_base *= scale;
    if explosion { area.radius_m = pile.part.radius_at(pile.stacks); }
    let body_at = params.body_positions();
    let Some(&centre) = body_at.get(pile.contact.body) else { return };
    let head = if explosion && pile.contact.head { pile.contact.head_bracket } else { 1.0 };
    let mut ctx = *ctx;
    // Every entity event reads the live ramp; the firing snapshot predates
    // intervening ticks and explosions, especially during reloads.
    ctx.flat_crit = events.bar.total_contributions().flat_crit_chance
        + crate::data::abilities::flat_crit_at(&params.abilities_now(), at);
    ctx.direct_hit = explosion && pile.part.explosion_direct_events;
    ctx.weakpoint_direct = ctx.direct_hit && pile.contact.weakpoint;
    ctx.critical_head_direct = ctx.direct_hit && pile.contact.critical_head;
    let (mut hit, mut big_crit) = (false, false);
    for (b, &pos) in body_at.iter().enumerate() {
        let (Some(spec), Some(here)) = (params.body(b), bodies.get_mut(b)) else { continue };
        let distance = if let (Some(point), Some(scene)) = (pile.contact.center, &params.scene_3d) {
            if here.state.phase != Phase::Physical { continue; }
            let distance = scene.distance_to_body(point, b);
            if distance > area.radius_m + 1e-9 { continue; }
            distance
        } else {
            let distance = pos.distance(centre);
            if !crate::rules::space::caught_by_blast(distance, area.radius_m) { continue; }
            crate::rules::space::blast_reach(distance)
        };
        let falloff = area.falloff_at(distance);
        let outcome = field_tick_seeded(w, pile.owner, &area, falloff * head, at, &ctx, here, b,
            gal, arc, params, active, r, rec, d, spec.params,
            crate::record::Origin::Blob, None, explosion, None);
        let killed = outcome.killed;
        hit = true;
        big_crit |= outcome.crit_tier >= 2;
        if explosion && pile.part.explosion_direct_events {
            let e = &mut *events;
            weakpoint_contact(active, arc, w, e.stacks, e.weakpoint_pile, e.rec_index, rec,
                at, d, pile.contact.weakpoint, false, spec.params.eximus);
            bump_buffs!(active, e.stacks, e.rec_index, rec, crate::model::BuffTrigger::DirectHit, at, d.extra);
            if pile.contact.weakpoint {
                if b == 0 {
                    r.weakpoint_hits += 1;
                    r.headshots += u32::from(pile.contact.head);
                } else {
                    r.headshots_on_others += 1;
                }
                if killed { weakpoint_kill(params, arc, w, at); }
            }
        }
        if killed {
            bodies[b].debuffs.on_death(at, pile.owner,
                if b == 0 { params.acid_shells } else { None }, spec.params);
        }
    }
    // AoE gains once. Any big crit qualifies the shared reset gate, so a
    // non-big first victim cannot hide a later victim's big crit.
    if hit {
        if let Some(en) = events.enervate.as_mut() {
            en.on_event(&Event::Hit(Hit { big_crit, ..Hit::default() }), at, events.bar);
        }
    }
}

/// A surface or expiry explosion. Avatar crossings have zero attack and embed damage.
/// Exactly one terminal packet per live projectile accounts for the global cap.
#[derive(Clone, Copy, Debug)]
pub(super) struct BlobFragment {
    pub(super) owner: Seat,
    pub(super) at: f64,
    pub(super) center: crate::rules::geometry::Vec3,
    pub(super) terminal: bool,
}

#[wfsim_gas_macro::metered]
impl BlobFragment {
    /// Child script PROTO 5 scales the available slots before applying the minimum.
    pub(super) fn count(rule: crate::model::BlobChildren, stacks: u32, max_stacks: u32, live: usize) -> usize {
        let cap = rule.launch_cap.min(rule.cap.saturating_sub(live));
        if cap < 2 { return cap; }
        let max_stacks = max_stacks.max(1);
        (cap * stacks.min(max_stacks) as usize / max_stacks as usize).max(2)
    }

    #[allow(clippy::too_many_arguments)]
    fn launch(
        entities: &mut Vec<Entity>, scene: &crate::scene::Scene, pile: BlobPile,
        center: crate::rules::geometry::Vec3, at: f64, rule: crate::model::BlobChildren,
        bodies: &[Body], d: &mut crate::rules::rng::Draws, rec: &mut crate::record::Record,
    ) {
        use crate::rules::{geometry::Vec3, math::Portable};
        let live = entities.iter().filter(|e| matches!(e, Entity::Fragment(f) if f.terminal)).count();
        let count = Self::count(rule, pile.stacks, pile.part.cap, live);
        let owner = pile.owner;
        let model = crate::model::ReboundBlast {
            reflections: rule.impacts.saturating_sub(1), lifetime_seconds: rule.lifetime,
            restitution: rule.restitution.into(), start_life_on_impact: false,
        };
        let profile = crate::model::BallisticsRuntime {
            gravity_multiplier: rule.gravity, restitution_normal: rule.restitution,
            restitution_tangent: rule.restitution, free_avatar_pierce: true,
            ..Default::default()
        };
        let eligible: Vec<_> = bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
        for i in 0..count {
            let mut path = scene.launch_flight(false, 0., 0., &eligible, None);
            let sample = |[a,b]: [f64;2], u: f64| a + (b-a)*u;
            let pitch = sample(rule.pitch_deg, d.blast_dir.next_f64()).to_radians();
            let (up, flat) = pitch.sin_cos_portable();
            let (x,z) = (std::f64::consts::TAU * d.blast_dir.next_f64()).sin_cos_portable();
            let speed = sample(rule.speed, d.blast_dir.next_f64());
            path.entity = Some("blob_fragment");
            path.muzzle = center;
            path.direction = Vec3([flat*x, up, flat*z]);
            scene.trace_ballistic_bursts(&mut path, model, &profile, speed, 0., None, None, true, &eligible, &[]);
            for (j, det) in path.detonations.iter().enumerate() {
                entities.push(Entity::Fragment(Self {
                    owner, at: at + det.seconds, center: det.point,
                    terminal: j + 1 == path.detonations.len(),
                }));
            }
            rec.trace_spatial(at, None, i as u32, path);
        }
    }

    pub(super) fn settle(self, turn: &mut Turn, r: &mut RunResult, rec: &mut crate::record::Record, bodies: &mut [Body]) {
        let params = turn.params;
        let Some((scene, blob)) = params.scene_3d.as_ref().zip(params.blob) else { return };
        let Some(rule) = params.bespoke.as_ref().and_then(|b| b.blob_children) else { return };
        let scale = if self.terminal { rule.terminal_multiplier } else { 1. };
        let mut part = lingering_of(&blob.explosion, None);
        part.damage = part.damage.scale(scale);
        part.modified_base *= scale;
        part.radius_m = rule.radius;
        let mut ctx = *turn.ctx;
        ctx.direct_hit = false;
        ctx.flat_crit = turn.bar.total_contributions().flat_crit_chance
            + crate::data::abilities::flat_crit_at(&params.abilities_now(), self.at);
        let (mut hit, mut big_crit) = (false, false);
        for (b, body) in bodies.iter_mut().enumerate() {
            if body.state.phase != Phase::Physical { continue; }
            let Some(spec) = params.body(b) else { continue };
            let off = super::displacement::live_offset(body, self.at);
            let pose = super::displacement::active_pose(body, self.at);
            let falloff = part.falloff_at(scene.distance_if_near_posed(self.center, b, off, pose, part.radius_m));
            if falloff <= 0. { continue; }
            process_ticks(turn.w, body, turn.gal, turn.arc, self.at + 1e-9, params, params, r, rec,
                &mut turn.d.status, spec.params, b);
            if body.state.phase != Phase::Physical { continue; }
            let outcome = field_tick_seeded(turn.w, self.owner, &part, falloff, self.at, &ctx,
                body, b, turn.gal, turn.arc, params, params, r, rec, turn.d, spec.params,
                crate::record::Origin::Blob, None, true, None);
            hit = true;
            big_crit |= outcome.crit_tier >= 2;
            if outcome.killed {
                body.debuffs.on_death(self.at, self.owner, params.acid_shells, spec.params);
            }
        }
        if hit {
            if let Some(en) = turn.enervate.as_mut() {
                en.on_event(&Event::Hit(Hit { big_crit, ..Hit::default() }), self.at, turn.bar);
            }
        }
    }
}
