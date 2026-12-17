//! THE OKINA'S SPECTRAL DAGGERS — `notes: okina_spectral_dagger`.
//!
//! An ENTITY, like an orb: made by a kill, it orbits the wielder, seeks a body
//! and strikes it on a clock of its own, so the swing loop never waits for it.
//! What it deals is settled through [`field_tick_seeded`], the one function
//! every timed damage instance in this engine shares.
use super::*;
use crate::rules::math::Portable;

/// ONE DAGGER between the kill that made it and the body it strikes.
#[derive(Debug, Clone, Copy)]
pub(super) struct DaggerState {
    pub(super) owner: Seat,
    pub(super) part: SpectralDaggerParams,
    pub(super) body: Option<usize>,
    pub(super) strikes_at: f64,
}

///Delayed Toxin corpse burst queued by Spinnerex when a marked enemy dies with active Toxin stacks.
#[derive(Debug, Clone, Copy)]
pub(super) struct ToxinBurstState {
    pub(super) owner: Seat,
    pub(super) body_idx: usize,
    pub(super) center: crate::rules::space::Vec2,
    pub(super) part: crate::build::loadout::ResolvedLingering,
    pub(super) strikes_at: f64,
}

#[wfsim_gas_macro::metered]
fn pick_dagger_target(
    owner: Seat,
    params: &FightParams,
    seek_range_m: f64,
    bodies: &[Body],
    live: &[Entity],
) -> Option<(usize, f64)> {
    let cos_half = 35.0_f64.to_radians().cos_portable();
    let inv_cone = 1.0 / (1.0 - cos_half).max(1e-9);
    let mut best: Option<(usize, f64, f64)> = None;
    if let Some(scene) = &params.scene_3d {
        let player = scene.player_origin();
        let (fx, fz) = scene.player_forward_xz();
        let f_len = Portable::hypot_portable(fx, fz);
        let (ax, az) = if f_len > 1e-9 { (fx / f_len, fz / f_len) } else { (0.0, 1.0) };
        let cone_x = player.0[0] - 2.0 * ax;
        let cone_z = player.0[2] - 2.0 * az;
        for &(b, d, _) in scene.melee_gap_entries() {
            if d > seek_range_m || bodies.get(b).is_some_and(|foe| foe.state.phase != Phase::Physical) {
                continue;
            }
            let root = scene.root(b);
            let (dx, dz) = (root.0[0] - cone_x, root.0[2] - cone_z);
            let len = Portable::hypot_portable(dx, dz);
            let dot = if len > 1e-9 { (dx * ax + dz * az) / len } else { 1.0 };
            if dot < cos_half {
                continue;
            }
            let cone_score = ((dot - cos_half) * inv_cone) * 0.9;
            let dist_score = (1.0 - (9.0 - d).abs() / 9.0).max(0.0);
            let unique = !live.iter().any(|e| matches!(e, Entity::Dagger(dg) if dg.owner == owner && dg.body == Some(b)));
            let score = dist_score + cone_score + if unique { 1.25 } else { 0.0 };
            if best.is_none_or(|cur| score > cur.2 || ((score - cur.2).abs() <= 1e-12 && b < cur.0)) {
                best = Some((b, d, score));
            }
        }
        return best.map(|(b, d, _)| (b, d));
    }

    let aim = params.aim_point();
    let (adx, ady) = (aim.x - params.player_at.x, aim.y - params.player_at.y);
    let alen = Portable::hypot_portable(adx, ady);
    let (ax, ay) = if alen > 1e-9 { (adx / alen, ady / alen) } else { (0.0, 1.0) };
    let (cone_x, cone_y) = (params.player_at.x - 2.0 * ax, params.player_at.y - 2.0 * ay);
    for (b, &at) in params.body_positions().iter().enumerate() {
        if bodies.get(b).is_some_and(|foe| foe.state.phase != Phase::Physical) {
            continue;
        }
        let d = crate::rules::space::gap(params.player_at, at);
        if d > seek_range_m {
            continue;
        }
        let (dx, dy) = (at.x - cone_x, at.y - cone_y);
        let len = Portable::hypot_portable(dx, dy);
        let dot = if len > 1e-9 { (dx * ax + dy * ay) / len } else { 1.0 };
        if dot < cos_half {
            continue;
        }
        let cone_score = ((dot - cos_half) * inv_cone) * 0.9;
        let dist_score = (1.0 - (9.0 - d).abs() / 9.0).max(0.0);
        let unique = !live.iter().any(|e| matches!(e, Entity::Dagger(dg) if dg.owner == owner && dg.body == Some(b)));
        let score = dist_score + cone_score + if unique { 1.25 } else { 0.0 };
        if best.is_none_or(|cur| score > cur.2 || ((score - cur.2).abs() <= 1e-12 && b < cur.0)) {
            best = Some((b, d, score));
        }
    }
    best.map(|(b, d, _)| (b, d))
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn make_daggers(
    owner: Seat,
    params: &FightParams,
    active: &FightParams,
    t: f64,
    r: &mut RunResult,
    kill_mark: &mut u32,
    last_spawn_at: &mut f64,
    bodies: &[Body],
    live: &mut Vec<Entity>,
) {
    let fresh = r.kills.saturating_sub(*kill_mark);
    *kill_mark = r.kills;
    let clock = r.kill_clock;
    let timed = r.kill_clock_len;
    r.kill_clock_len = 0;
    let Some(g) = active.spectral_dagger else { return };
    let alive = live.iter().filter(|e| matches!(e, Entity::Dagger(dg) if dg.owner == owner)).count() as u32;
    let n = fresh.min(g.rules.max_alive.saturating_sub(alive));
    if n == 0 {
        return;
    }
    let births = clock[..timed].iter().map(|&at| at.min(t)).chain(std::iter::repeat(t));
    for raw_born in births.take(n as usize) {
        let born = raw_born.max(*last_spawn_at + g.rules.spawn_stagger_seconds);
        *last_spawn_at = born;
        let target = pick_dagger_target(owner, params, g.rules.seek_range_m, bodies, live);
        live.push(Entity::Dagger(DaggerState {
            owner,
            part: g,
            body: target.map(|(b, _)| b),
            strikes_at: target.map_or(
                born + g.rules.max_orbit_seconds,
                |(_, d)| born + g.rules.orbit_seconds + d / g.speed_mps.max(1e-9),
            ),
        }));
    }
}

#[wfsim_gas_macro::metered]
pub(super) fn make_toxin_bursts(
    owner: Seat,
    params: &FightParams,
    active: &FightParams,
    t: f64,
    d: &mut crate::rules::rng::Draws,
    bodies: &mut [Body],
    live: &mut Vec<Entity>,
) {
    if !PendingEvents::take_toxin(bodies) { return; }
    let tdb = params
        .bespoke
        .as_deref()
        .and_then(|b| b.toxin_death_burst)
        .or_else(|| active.bespoke.as_deref().and_then(|b| b.toxin_death_burst));
    let part = params.toxin_death_burst_part;
    for (b, body) in bodies.iter_mut().enumerate() {
        if body.debuffs.pending_toxin_bursts.is_empty() {
            continue;
        }
        let mut remaining = Vec::new();
        for (mark_owner, marked_at, toxin_stacks) in std::mem::take(&mut body.debuffs.pending_toxin_bursts) {
            if mark_owner != owner {
                remaining.push((mark_owner, marked_at, toxin_stacks));
                continue;
            }
            let (Some(spec), Some(burst_part)) = (tdb, part) else {
                continue;
            };
            if t - marked_at <= spec.mark_window_seconds + 1e-9 {
                let chance = (spec.chance_per_toxin_stack * f64::from(toxin_stacks)).min(1.0);
                if d.extra.chance(chance) {
                    let center = params.body(b).map_or(params.target_at, |s| s.at);
                    live.push(Entity::ToxinBurst(ToxinBurstState {
                        owner,
                        body_idx: b,
                        center,
                        part: burst_part,
                        strikes_at: t + spec.delay_seconds,
                    }));
                }
            }
        }
        if !remaining.is_empty() { body.debuffs.mark_toxin_pending(); }
        body.debuffs.pending_toxin_bursts = remaining;
    }
}
