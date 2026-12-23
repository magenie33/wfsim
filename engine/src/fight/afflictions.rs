// SPDX-License-Identifier: AGPL-3.0-or-later
//! DuplicateStatus builds one damage packet from the mean stored base of each damaging family.
//! Source: https://wiki.warframe.com/w/Melee_Afflictions

use super::*;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Displacement {
    pub(super) knockdown: bool,
    pub(super) lifted: bool,
    pub(super) ragdoll: bool,
}

#[wfsim_gas_macro::metered]
impl Displacement {
    pub(super) fn accepted(
        self,
        body: &Body,
        scene: Option<&crate::scene::Scene>,
        index: usize,
        t: f64,
    ) -> bool {
        body.state.overguard <= 0.0
            && body.debuffs.knockdown.is_none_or(|end| end <= t)
            && (self.ragdoll
                || (self.knockdown && scene.is_none_or(|s| s.can_apply_knockdown(index)))
                || (self.lifted && scene.is_none_or(|s| s.can_apply_lifted(index))))
    }
}

#[wfsim_gas_macro::metered]
fn source_vector(debuffs: &DebuffState, t: f64) -> DamageVector {
    let mut vector = DamageVector::new();
    let mut counts = [0u32; DamageType::ALL.len()];
    for dot in debuffs.dots.iter().filter(|d| d.ticks_left > 0) {
        vector.add(dot.dtype, dot.proc_base);
        counts[dot.dtype as usize] += 1;
    }
    for ty in [
        DamageType::Slash,
        DamageType::Toxin,
        DamageType::Gas,
        DamageType::Electricity,
    ] {
        let count = counts[ty as usize];
        if count > 1 {
            let sum = vector.get(ty);
            vector.add(ty, sum / f64::from(count) - sum);
        }
    }
    if let Some(h) = &debuffs.heat {
        if h.expiry > t && h.stacks > 0 {
            vector.add(DamageType::Heat, h.proc_base / f64::from(h.stacks));
        }
    }
    vector
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn duplicate_status(
    owner: Seat,
    index: usize,
    body: &mut Body,
    foe: &Foe,
    params: &FightParams,
    active: &FightParams,
    t: f64,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    rng: &mut Rng,
    status_damage_live: f64,
) -> bool {
    let vector = source_vector(&body.debuffs, t);
    let base = vector.total();
    if base <= 0.0 {
        return false;
    }
    let mut procs = Vec::new();
    for ty in status::ORDINARY_DAMAGE_TYPES {
        if has_status(&body.debuffs, ty) {
            procs.extend(std::iter::repeat_n(ty, params.arcane.displacement_stacks));
        }
    }
    let mit = body.debuffs.mitigation(
        t,
        params.status_duration_multiplier,
        params.armor_strip_per_puncture,
        params.squad.enemy_armor_multiplier,
    );
    let raw = base * params.faction_at_time_for(t, foe);
    let mut breakdown = watching(rec);
    let settled = body.state.apply(
        raw,
        TypeShares::of(&vector),
        false,
        t,
        foe,
        false,
        &mit,
        WeaponDamageRules { owner, ..params.weapon_damage_rules() },
        breakdown.as_mut(),
    );
    r.sources.arcane_on_status += settled.effective;
    ledger::settle(
        r,
        rec,
        t,
        owner,
        index,
        || vector.dominant(),
        PopKind::Direct,
        breakdown.as_ref(),
        settled,
        Some(&body.debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin: crate::record::Origin::Arcane,
            base,
            ..Instance::default()
        },
    );
    if settled.killed {
        body.fallen = true;
        r.note_kills(1, t, params.drop_is_in_reach(body.state.at));
        gal.bump_on_kill(params, t);
        arc.body_kill(owner, params, active, t, index, body.state.at, &body.debuffs);
        body.debuffs.on_death(t, owner, params.acid_shells, foe);
        return true;
    }
    if let Some(pool) = settled.broken {
        if push_break_proc(
            &mut body.debuffs,
            owner,
            params,
            t,
            pool,
            active,
            foe,
            &mut body.state,
            gal,
            arc,
            r,
            rec,
            rng,
            status_damage_live,
            index,
        ) {
            body.fallen = true;
            return true;
        }
    }
    let generation = body.state.generation;
    settle_procs(
        &procs,
        owner,
        t,
        index,
        InstanceScale { extra_proc_seconds: 0.0,
            native_source: None,
            native_part: None,
            mb_live: base,
            crit_multiplier: 1.0,
            part_factor: 1.0,
            landing: ProcLanding::default(),
            attrition: 1.0,
            xh_bracket: 1.0,
            status_damage_live,
        },
        &mut body.debuffs,
        gal,
        arc,
        &mut body.state,
        params,
        active,
        &mit,
        r,
        rec,
        rng,
        foe,
        DEPTH_PROC,
    );
    body.fallen |= body.state.generation != generation;
    body.fallen
}
