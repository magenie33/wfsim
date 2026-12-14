// SPDX-License-Identifier: AGPL-3.0-or-later
//! Status detonation after a heavy hit has applied its own procs.

use super::*;

#[wfsim_gas_macro::metered]
impl DebuffState {
    pub(super) fn take_status_damage(&mut self, params: &FightParams, w: &CardWindows, now: f64) -> DamageVector {
        let mut damage = DamageVector::new();
        let mut groups: Vec<(DamageType, f64)> = Vec::new();
        let landings = self.proc_landings;
        self.retain_dots(|d| {
            if !matches!(d.dtype, DamageType::Slash | DamageType::Toxin | DamageType::Electricity | DamageType::Gas) {
                return true;
            }
            let source = dot::Source::at(params, d.dtype, now, w);
            let kind = if d.ignores_armor { DamageType::Cinematic } else { d.dtype };
            let landing = match d.dtype {
                DamageType::Electricity => landings[0].factor,
                DamageType::Gas => landings[1].factor,
                _ => 1.0,
            };
            let mut total = d.live(&source) * f64::from(d.ticks_left) * landing;
            for tick in 0..d.ticks_left {
                let at = d.next_tick + f64::from(tick);
                if !consolidated(d.dtype) || !groups.iter().any(|&(ty, t)| ty == d.dtype && (t - at).abs() < 1e-9) {
                    total += d.accumulator_unit(&source) * landing;
                    if consolidated(d.dtype) { groups.push((d.dtype, at)); }
                }
            }
            damage.add(kind, total);
            false
        });
        self.clear_vip_slots();
        self.dots_due = Some(self.dots.iter().map(|d| d.next_tick).fold(f64::INFINITY, f64::min));
        if let Some(h) = &self.heat {
            let ticks = |expiry: f64| ((expiry - h.next_tick).floor() + 1.0).max(0.0);
            if h.recent.iter().any(|entry| entry.origin.source.is_some()) {
                let mut groups = Vec::new();
                for entry in &h.recent {
                    let Some(source) = entry.origin.source else { continue };
                    let (element, faction) = source.live(params, &params.foe, now, w);
                    let bracket = entry.origin.bracket + element;
                    let count = ticks(entry.expiry);
                    damage.add(DamageType::Heat, count * entry.value * bracket * faction_at(source.faction, entry.origin.depth.saturating_sub(1)) * faction);
                    if groups.contains(&source.group) { continue; }
                    groups.push(source.group);
                    let until = h.recent.iter().filter(|e| e.origin.source.is_some_and(|s| s.group == source.group))
                        .map(|e| e.expiry).fold(entry.expiry, f64::max);
                    damage.add(DamageType::Heat, ticks(until) * entry.origin.unit * bracket * faction);
                }
            } else {
                let seed = if h.recent.is_empty() {
                    h.value * ticks(h.expiry)
                } else {
                    h.recent.iter().map(|entry| entry.value * ticks(entry.expiry)).sum()
                };
                let bracket = h.bracket + params.element_at(DamageType::Heat, now, w);
                let faction = params.faction_at_time(now);
                damage.add(DamageType::Heat, bracket * (seed * faction_at(faction, h.depth) + ticks(h.expiry) * h.unit * faction));
            }
            let strip = self.heat_ramp_up(now, params.status_duration_multiplier);
            self.heat_decay = Some((now, strip));
            self.heat = None;
            self.heat_gen = self.heat_gen.wrapping_add(1);
        }
        damage
    }
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn detonate_heavy_status(
    owner: Seat,
    body_index: usize,
    body: &mut Body,
    foe: &Foe,
    params: &FightParams,
    active: &FightParams,
    w: &CardWindows,
    heavy: bool,
    t: f64,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
) -> bool {
    if !heavy || !active.heavy_status.is_some_and(|s| s.detonate) || body.fallen { return false; }
    let mit = body.debuffs.mitigation(t, params.status_duration_multiplier, params.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
    let damage = body.debuffs.take_status_damage(params, w, t);
    let raw = damage.total();
    if raw <= 0.0 { return false; }
    let shares = TypeShares::of(&damage);
    let mut breakdown = watching(rec);
    let mut effective_types = DamageVector::new();
    let settled = body.state.apply_with_types(raw, shares, false, t, foe, false, &mit,
        WeaponDamageRules { owner, ..params.weapon_damage_rules() }, breakdown.as_mut(), &mut effective_types);
    let killed = settled.killed;
    let broke = settled.broken;
    for ty in DamageType::ALL {
        if damage.get(ty) > 0.0 {
            let source = if ty == DamageType::Cinematic { DamageType::Slash } else { ty };
            r.sources.add_status(source, effective_types.get(ty));
        }
    }
    ledger::settle(r, rec, t, owner, body_index, || shares.dominant(), PopKind::Status,
        breakdown.as_ref(), settled, Some(&body.debuffs), ledger::Clock::Dot,
        || Instance { origin: crate::record::Origin::Status, base: raw, ..Instance::default() });
    r.dot_ticks += 1;
    r.note_kills(u32::from(killed), t, params.drop_is_in_reach(body.state.at));
    if let Some(pool) = broke.filter(|_| !killed) {
        if push_break_proc(&mut body.debuffs, owner, params, t, pool, active, foe,
            &mut body.state, gal, arc, r, rec, rng, 0.0, body_index) {
            body.fallen = true;
            return true;
        }
    }
    if killed {
        body.fallen = true;
        gal.bump_on_kill(params, t);
        arc.body_kill(owner, params, active, t, body_index, body.state.at);
        arc.heavy_kill(active, t);
        body.debuffs.on_death(t, owner, params.acid_shells, foe);
    }
    killed
}

/// ObexIncarnon copies the finisher packet to a no-falloff radial and excludes its victim.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn finisher_radial(owner: Seat, from: usize, raw: f64, radius: f64, params: &FightParams,
    active: &FightParams, at: f64, bodies: &mut [Body], r: &mut RunResult, rec: &mut crate::record::Record,
    gal: &mut GalStacks, arc: &mut ArcRuntime, rng: &mut Rng) {
    let origin = bodies[from].state.at;
    for (i, body) in bodies.iter_mut().enumerate() {
        if i == from || body.fallen || body.state.phase != Phase::Physical { continue; }
        let Some(spec) = params.body(i) else { continue };
        if params.melee_area_distance(from, i, origin.distance(spec.at), radius).is_none() { continue; }
        let mit = body.debuffs.mitigation(at, params.status_duration_multiplier,
            active.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
        let mut bd = watching(rec);
        let dmg = body.state.apply(raw, TypeShares::single(DamageType::True), false, at, spec.params,
            true, &mit, WeaponDamageRules { owner, ..params.weapon_damage_rules() }, bd.as_mut());
        r.sources.radial += dmg.effective;
        r.sources.radial_by_type[DamageType::True as usize] += dmg.effective;
        ledger::settle(r, rec, at, owner, i, || DamageType::True, PopKind::BlastArea, bd.as_ref(), dmg,
            Some(&body.debuffs), ledger::Clock::Hit,
            || Instance { origin: crate::record::Origin::Splash, base: raw, ..Instance::default() });
        if dmg.killed {
            r.note_kills(1, at, params.drop_is_in_reach(spec.at));
            gal.bump_on_kill(params, at);
            arc.body_kill(owner, params, active, at, i, spec.at);
            body.debuffs.on_death(at, owner, params.acid_shells, spec.params);
            body.fallen = true;
        } else if let Some(pool) = dmg.broken {
            body.fallen |= push_break_proc(&mut body.debuffs, owner, params, at, pool, active, spec.params,
                &mut body.state, gal, arc, r, rec, rng, 0.0, i);
        }
    }
}

/// Devastating Mercy knocks down surviving enemies within `radius` of a ground-finished target.
#[wfsim_gas_macro::metered]
pub(super) fn finisher_knockdown(
    from: usize,
    radius: f64,
    params: &FightParams,
    at: f64,
    bodies: &mut [Body],
) {
    let scene_cc = params.scene_3d.as_deref();
    let origin_2d = bodies[from].state.at;
    let origin_3d = scene_cc.map(|scene| super::displacement::live_aabb_center(&bodies[from], scene, from, at));
    let until = at + super::debuffs::proc_duration(KNOCKDOWN_SECONDS, params.status_duration_multiplier);
    for (i, body) in bodies.iter_mut().enumerate() {
        if i == from || body.fallen || body.state.phase != Phase::Physical {
            continue;
        }
        if body.state.overguard > 0.0 || body.debuffs.frozen_until.is_some_and(|e| e > at) {
            continue;
        }
        if scene_cc.is_some_and(|s| !s.can_apply_knockdown(i)) {
            continue;
        }
        let in_range = if let (Some(scene), Some(origin_3d)) = (scene_cc, origin_3d) {
            crate::rules::space::within(
                super::displacement::radial_distance(body, scene, i, origin_3d, at),
                radius,
            )
        } else {
            params.melee_area_distance(from, i, origin_2d.distance(body.state.at), radius).is_some()
        };
        if !in_range {
            continue;
        }
        body.debuffs.knockdown = Some(body.debuffs.knockdown.map_or(until, |e| e.max(until)));
        if scene_cc.is_some() {
            body.debuffs.lifted = None;
            body.debuffs.last_interrupt = Some(at);
        }
    }
}
