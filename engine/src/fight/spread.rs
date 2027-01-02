// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::rules::math::Portable;
use crate::rules::space::{caught_by_blast, detonation_point};
use crate::rules::status::{self, SceneProcDraw};
use std::cell::OnceCell;
use super::*;

type EchoRow = Box<[usize]>;

/// Static spread queries for one mode. Rows are filled only when used.
pub(super) struct SpreadGeometry<'a> {
    params: &'a FightParams,
    echo_rows: OnceCell<Vec<OnceCell<EchoRow>>>,
    tendril_candidates: OnceCell<Vec<u32>>,
}

#[wfsim_gas_macro::metered]
impl<'a> SpreadGeometry<'a> {
    pub(super) fn new(params: &'a FightParams) -> Self {
        Self {
            params,
            echo_rows: OnceCell::new(),
            tendril_candidates: OnceCell::new(),
        }
    }

    pub(super) fn echo_recipients(&self, origin: usize) -> &[usize] {
        let n = self.params.body_count();
        if n <= 1 || origin >= n {
            return &[];
        }
        let rows = self.echo_rows.get_or_init(|| vec![OnceCell::new(); n]);
        rows[origin].get_or_init(|| {
            let source = self.params.body(origin).expect("valid echo origin");
            let at = detonation_point(source.at, self.params.player_at);
            let radius = self.params.arcane.echo_radius_m;
            // Impact order is body index, even when nearer bodies come later.
            (0..n)
                .filter(|&b| b != origin)
                .filter_map(|b| {
                    let spec = self.params.body(b)?;
                    caught_by_blast(spec.at.distance(at), radius).then_some(b)
                })
                .collect()
        })
    }

    fn tendril_candidates(&self) -> &[u32] {
        let p = self.params;
        self.tendril_candidates.get_or_init(|| {
            crate::rules::chain::acquired(
                &p.body_positions(),
                p.player_at,
                p.aim_point(),
                p.tendril_acquire_deg,
                p.tendril_range_m,
            )
        })
    }
}

/// Pre-crit inputs for independent per-hop chain crit evaluation (`AddChainTarget` `0x5718a0`).
#[derive(Debug, Clone, Copy)]
pub(super) struct ChainCrit {
    pub(super) cc_without_weakened: f64,
    pub(super) cd_without_cold: f64,
    pub(super) seed_crit: f64,
    pub(super) seed_attrition: f64,
}

/// The vector before target-dependent elements, plus the aimed hit's total.
/// A receiving body selects its own element before damage and status draws;
/// the total ratio removes the aimed body's quantized elemental contribution.
#[derive(Debug, Clone, Copy)]
pub(super) struct TargetComposition {
    pub(super) echo: Option<irradiate::WeaponHit>,
    pub(super) vector: DamageVector,
    pub(super) stage_mb: f64,
    pub(super) aimed_total: f64,
    pub(super) adaptive_enabled: bool,
    pub(super) displacement: afflictions::Displacement,
    pub(super) chain_crit: Option<ChainCrit>,
}

pub(super) struct EchoInputs<'a> {
    shared_procs: Option<status::HitProcs>,
    draw: Option<SceneProcDraw<'a>>,
    composition_ratio: f64,
    extra_hit_bracket: f64,
    damage_types: [DamageType; DamageType::ALL.len()],
    positive: usize,
    pub(super) fixed_damage: bool,
    blast_origin: Option<[f32; 3]>,
}

#[wfsim_gas_macro::metered]
impl<'a> EchoInputs<'a> {
    #[inline]
    pub(super) fn for_group(
        status_vector: &'a TargetComposition,
        shares: TypeShares,
        active: &FightParams,
        params: &FightParams,
        t: f64,
        w: &mut CardWindows,
    ) -> Self {
        let independent = !status_vector.is_adaptive(active);
        let mut out = Self {
            shared_procs: None,
            draw: if independent {
                Some(SceneProcDraw::new(&status_vector.vector))
            } else {
                None
            },
            composition_ratio: if independent && status_vector.aimed_total > 0.0 {
                status_vector.vector.total() / status_vector.aimed_total
            } else {
                1.0
            },
            extra_hit_bracket: if params.has_any_abilities() {
                active.extra_hit_bracket(t, w)
            } else {
                1.0
            },
            damage_types: [DamageType::Impact; DamageType::ALL.len()],
            positive: 0,
            fixed_damage: false,
            blast_origin: None,
        };
        if independent {
            for ty in DamageType::ALL {
                if shares.share(ty) > 0.0 {
                    out.damage_types[out.positive] = ty;
                    out.positive += 1;
                }
            }
        }
        out
    }
}

#[wfsim_gas_macro::metered]
impl TargetComposition {
    fn is_adaptive(&self, active: &FightParams) -> bool {
        self.adaptive_enabled && active.adaptive_element.is_some()
    }

    pub(super) fn for_target(
        &self,
        active: &FightParams,
        foe: &Foe,
        state: &TargetState,
    ) -> DamageVector {
        active.with_adaptive_element(
            self.vector, self.stage_mb, foe, state, self.adaptive_enabled,
        )
    }
}

/// WHICH MECHANISM PUT AN INSTANCE ON A BODY — one of the five in
/// MECHANICS §12.
///
/// AN ENUM AND NOT A BOOL: `spread_from_seeds` also takes
/// `multishot_half: bool`, one argument away, in calls that look alike. Two
/// bools there are two things that can be handed to the wrong parameter and
/// still compile; an enum cannot be.
///
/// It decides exactly ONE thing, and that is the whole of why it exists: a
/// TENDRIL's own kill spawns no tendril, and every other kind of kill does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SpreadBy {
    Chain,
    Blast,
    /// A LINGERING CLOUD goes through `field_tick` rather than `spread_hit` —
    /// it is a tick of a thing that is already there, not an instance this shot
    /// produced — so nothing constructs this today. It is listed because the
    /// five mechanisms are five, and a missing arm would read as an oversight
    /// rather than as a routing fact.
    #[allow(dead_code)]
    Cloud,
    Tendril,
    Echo,
    /// …AND THE OTHER ONE THAT IS NOT A SPREAD: the same shot, ARRIVING AGAIN
    /// somewhere else. It is the only one that may land on a head.
    Ricochet,
    /// …AND THE ONE THAT IS NOT A SPREAD: the same shot, still travelling.
    /// It is here because it routes through `spread_hit` like the others, and
    /// it is told apart from them because it is the only one that may headshot.
    PunchThrough,
    /// …AND THE MELEE ONE: the same SWING, reaching past the first body.
    ///
    /// *"Each melee weapon has a Follow Through statistic that tells what
    /// proportion of damage is dealt to successive targets in a single melee
    /// strike"*, `FT^(n-1)` (wiki, Melee). It is punch through's opposite in
    /// every way that matters: nothing is SPENT, there is no budget to run out,
    /// the decay is geometric rather than distance-based, and it never
    /// headshots — so it is its own arm rather than a flag on that one.
    FollowThrough,
    /// Other bodies caught by the same capped melee hit sphere.
    MeleeRadius,
    /// The selected body's own contact hit.
    Contact,
}

#[wfsim_gas_macro::metered]
impl SpreadBy {
    /// WHICH METER ROW THIS DAMAGE IS, and the split is what the reader is
    /// being told: an EXPLOSION is the radial attack part however many bodies
    /// it reaches, while a chain hop, a punched body and a ricochet are the
    /// weapon's own hit ARRIVING SOMEWHERE ELSE — the same instance, not a
    /// second kind of damage.
    pub(super) fn meter_row(self) -> bool {
        matches!(self, SpreadBy::Blast | SpreadBy::Echo)
    }

    /// Does a kill by this mechanism spawn a tendril? Everything but a
    /// tendril's own hit — including a status a tendril applied, which kills
    /// through the DoT path rather than through this one.
    pub(super) fn spawns_a_tendril(self) -> bool {
        self != SpreadBy::Tendril
    }

    /// IS THIS THE SHOT ITSELF? Punch through is the same round still
    /// travelling, which is why a charged shot that finishes three bodies
    /// leaves three ghosts. Everything else here is a second thing it produced.
    pub(super) fn is_the_shot_itself(self) -> bool {
        self == SpreadBy::PunchThrough
    }
}

/// CAN MELEE INFLUENCE CARRY THIS STATUS?
///
/// The wiki lists both halves, and they partition the elements exactly: the
/// four primaries (*"Cold, Electricity, Heat, Toxin"*) and the six combinations
/// (*"Blast, Corrosive, Gas, Magnetic, Radiation, Viral"*) spread; *"Physical
/// (Impact, Puncture, Slash), Void, Tau, Knockdown, Stagger, Ragdoll, Lifted,
/// and Microwave"* do not.
///
/// WRITTEN AS THE PAGE'S OWN LIST rather than as "not physical", because the
/// exclusions include types this engine has (`Void`, `Tau`) and states it
/// tracks outside the proc list — so a negative test would let the next
/// `DamageType` in silently.
#[wfsim_gas_macro::metered]
pub(super) fn influence_can_spread(ty: DamageType) -> bool {
    matches!(
        ty,
        DamageType::Cold
            | DamageType::Electricity
            | DamageType::Heat
            | DamageType::Toxin
            | DamageType::Blast
            | DamageType::Corrosive
            | DamageType::Gas
            | DamageType::Magnetic
            | DamageType::Radiation
            | DamageType::Viral
    )
}

#[wfsim_gas_macro::metered]
pub(super) fn influence_in_range(a: [f32; 3], b: [f32; 3], radius: f32) -> bool {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    x * x + y * y + z * z <= radius * radius
}

/// MELEE INFLUENCE — one swing's statuses arriving on the whole room.
///
/// Every spreadable status the swing applied lands again on each body within
/// the arcane's radius of the one that took it, dealt *"damage equal to that
/// element's damage from the original attack"*. The epicentre is a BODY:
/// *"spread radius extends from the position of the enemy hit"*.
///
/// AN EXTRA HIT PER BODY, with two clauses of its own: its Condition Overload
/// is the STRUCK body's rather than the receiver's, and its status burns off
/// the swing's own base rather than this instance's — which is why it is not a
/// `SpreadBy` arm. Both are the page's, and both are argued in
/// docs/EXTRA_HIT.md §"…and the one that is not a percentage".
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_influence(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // WHERE EVERY BODY STANDS, built once for the fight rather than per landed
    // hit — Influence spreads 20 m across a 361-body formation, so that was the
    // allocation this engine could least afford.
    body_at: &[crate::rules::space::Vec2],
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    // WHICH BODY IT SPREADS FROM — the fight's numbering, where 0 is the aimed
    // one (`FightParams::body`).
    from: usize,
    // WHAT THAT BODY TOOK, per spreadable element: the element's share of the
    // instance's damage, with the struck body's own Condition Overload and
    // crit already inside it.
    landed: &[(DamageType, f64)],
    // The scale the STRUCK body's own statuses were settled at.
    scale: InstanceScale,
    radius_m: f64,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
) {
    if landed.is_empty() || radius_m <= 0.0 {
        return;
    }
    // SpreadStatusOnCondition visits a sphere around the victim's simulation position.
    let center = |i, at: crate::rules::space::Vec2| {
        params.scene_3d.as_ref().map_or([at.x, 0.0, at.y], |scene| scene.root(i).0).map(|x| x as f32)
    };
    let Some(&source) = body_at.get(from) else { return };
    let epicentre = center(from, source);
    // ONE MORE RUNG THAN THE HIT ALREADY CARRIES. `raw` came out of an
    // instance that was multiplied by `f` once, so this takes it to `f^2` —
    // `faction_at(f, DEPTH_PROC) / faction_at(f, DEPTH_HIT)`, said as the one
    // factor that is missing.
    let f = params.faction_at_time(t);
    let status_damage = params.status_duration_multiplier;
    // SpreadStatusOnCondition.lua (PROTO 4 PC 0152: JUMPIFEQ R17, R6 -> PC 0164)
    // skips the source victim `from` itself; in a multi-target swing hitting A
    // and B, A spreads to B and others while B spreads to A and others.
    for (b, at) in body_at.iter().copied().enumerate() {
        if b == from || !influence_in_range(epicentre, center(b, at), radius_m as f32) {
            continue;
        }
        let (Some(spec), Some(here)) = (params.body(b), bodies.get_mut(b)) else { continue };
        let (state, dbf, tparams) = (&mut here.state, &mut here.debuffs, spec.params);
        let f_body = if tparams.faction == params.foe.faction
            && (tparams.faction_bracket_multiplier - params.foe.faction_bracket_multiplier).abs() <= 1e-12
        {
            f
        } else {
            params.faction_at_time_for(t, tparams)
        };
        for &(ty, elem_raw) in landed {
            let raw = elem_raw * f_body;
            let mit = dbf.mitigation(
                t,
                status_damage,
                params.armor_strip_per_puncture,
                params.squad.enemy_armor_multiplier,
            );
            // A 0%-share forced elemental proc (e.g. a stance-forced element
            // absent from the weapon's modded damage) deals 0 direct spread
            // damage but still applies its full-strength status proc below.
            if raw > 0.0 {
                let mut breakdown = watching(rec);
                let settled = state.apply(
                    raw,
                    TypeShares::single(ty),
                    // A SPREAD LANDS ON A BODY. Melee puts nothing on a head
                    // anywhere, and this is further from one than a swing is.
                    false,
                    t,
                    tparams,
                    false,
                    &mit,
                    WeaponDamageRules { hit_proxy: false, ..active.ranged_rules(seat, active.fire_rate) },
                    breakdown.as_mut(),
                );
                let (eff, killed) = (settled.effective, settled.killed);
                r.sources.extra_hit += eff;
                r.sources.extra_hit_by_type[ty as usize] += eff;
                ledger::settle(
                    r, rec, t, seat, b, || ty, PopKind::Extra, breakdown.as_ref(), settled, Some(dbf),
                    ledger::Clock::Hit,
                    || Instance {
                        origin: crate::record::Origin::Influence,
                        // THE STRUCK BODY'S OWN NUMBER IN THIS ELEMENT, which is
                        // what the arcane copies — its Condition Overload included,
                        // and this body's excluded.
                        base: elem_raw,
                        layers: mul_layers(elem_raw, &faction_layers(params, t, DEPTH_HIT)),
                        head: false,
                        ..Instance::default()
                    },
                );
                // `at` IS THIS BODY'S PLACE — the loop is over every body the
                // sphere caught, not over the aimed one.
                r.note_kills(u32::from(killed), t, params.drop_is_in_reach(at));
                if killed {
                    // A SPREAD KILL IS THE WEAPON'S KILL. The host is the melee
                    // weapon that swung: Influence copies its number into the
                    // neighbours, so a body that dies to the copy died to that
                    // swing. Every on-kill grant fires — the same rule the gas
                    // cloud states (MEASUREMENTS M70), for the same reason, and it
                    // was counted here without firing anything.
                    gal.bump_on_kill(params, t);
                    arc.body_kill(seat, params, active, t, b, at, dbf);
                    continue;
                }
            }
            // SpreadStatusOnCondition.lua iterates _procsToSpread = {Heat, Cold, Elec, Toxin,
            // Blast, Rad, Mag, Gas, Viral, Corrosive} and overwrites sourceProcType on each match.
            // Blast (PT_FLASHBANG) rejects self-triggered procs (CanTriggerFromSameType = 0) unless
            // a later status in _procsToSpread (Rad/Mag/Gas/Viral/Corrosive) overwrote sourceProcType.
            if ty == DamageType::Blast
                && !landed.iter().any(|(other, _)| matches!(
                    other,
                    DamageType::Radiation
                        | DamageType::Magnetic
                        | DamageType::Gas
                        | DamageType::Viral
                        | DamageType::Corrosive
                ))
            {
                continue;
            }
            // …AND THE STATUS ITSELF, which is the half the card is named for.
            // Forced: the arcane does not roll, it copies what landed.
            let forced = std::slice::from_ref(&ty);
            let procs = crate::rules::status::procs_for_hit(
                forced,
                0.0,
                &DamageVector::new().with(ty, raw.max(1.0)),
                state.proc_handlers,
                &mut d.status,
            );
            settle_procs(
                &procs,
                seat,
                t,
                b,
                scale,
                dbf,
                gal,
                arc,
                state,
                params,
                active,
                &mit,
                r,
                rec,
                &mut d.status,
                tparams,
                // ONE DERIVATION PAST THE HIT'S OWN STATUS, which is the whole
                // of *"thrice on damaging status procs caused by it"*.
                DEPTH_DERIVED_PROC,
            );
        }
    }
}

/// ONE CHAIN OR SPLASH INSTANCE LANDING ON A BODY OTHER THAN THE AIMED ONE.
///
/// It is the SAME hit the aimed body took, scaled — a chain hop is *"a beam
/// with a smaller base damage"* — so nothing here re-derives a damage rule.
/// What it does re-derive belongs to the RECEIVING body:
///
///   · ITS OWN CONDITION OVERLOAD. The bucket is one multiplicative factor of
///     `raw` and `gunco_bucket` takes a debuff state, so
///     `raw x share x bucket_here / bucket_there` is EXACT. A body carrying
///     four status types takes more from the same chain than a clean one.
///   · ITS OWN HALF-HEALTH TERM, off its own health line.
///   · ITS OWN MITIGATION — armour, shields, overguard, and whatever this
///     body's own procs have stripped.
///   · ITS OWN PROCS AND ITS OWN DEATH.
///
/// NEVER A HEADSHOT. `rules::chain::Instance::headshot` is true for the directly
/// struck body alone, so `part_factor` is 1.0 here and the hit lands on the
/// body — which is the clause that reorders builds in a crowd (MECHANICS §12).
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_hit(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — an instance's statuses are settled here.
    w: &mut CardWindows,
    inst: &crate::rules::chain::Instance,
    foe: &mut Body,
    spec: &BodySpec<'_>,
    // The aimed hit with its OWN CO bucket divided back out, so this body can
    // multiply its own in.
    raw_per_bucket: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    params: &FightParams,
    active: &FightParams,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    // WHICH MECHANISM PUT IT HERE — see [`SpreadBy`]. The only thing it
    // changes is which kills spawn another tendril.
    by: SpreadBy,
    // IS THIS A HEAVY ATTACK'S INSTANCE — a Tennokai heavy, or a glaive's
    // detonation? Killing Blow's term joins this body's bucket then, as it
    // joins the aimed body's.
    tennokai_heavy: bool,
    // DOES CONDITION OVERLOAD REACH IT? A direct hit's spread does; an
    // explosion's only where its entry says so (`takes_condition_overload`),
    // the rule the aimed body's half of the same blast already follows.
    takes_co: bool,
    co_base: crate::model::CoBase,
    echo: Option<&mut EchoInputs<'_>>,
) -> Landed {
    // KILLED BY THIS SHOT ALREADY — see `Body::fallen`.
    if foe.fallen {
        return Landed::default();
    }
    let (raw_per_bucket, crit_multiplier, crit_tier, attrition) =
        if by == SpreadBy::Chain && echo.is_none() {
            if let Some(cc) = status_vector.chain_crit {
                let hop_weakened =
                    WEAKENED_FLAT_CC_PER_STACK * foe.debuffs.weakened_active(t) as f64;
                let hop_cold = foe.debuffs.cold_cd_bonus(t);
                let hop_tier = upgrade_crit_tier(
                    roll_crit_tier((cc.cc_without_weakened + hop_weakened).max(0.0), &mut d.extra),
                    active.crit_tier_upgrade_chance,
                    &mut d.extra,
                );
                let hop_attr = noncrit_mult(active.noncrit_bonus, hop_tier, &mut d.extra);
                let hop_crit =
                    crate::rules::critical::factor(hop_tier, (cc.cd_without_cold + hop_cold) as f32)
                        as f64;
                let scale = (hop_crit * hop_attr) / (cc.seed_crit * cc.seed_attrition).max(1e-12);
                (raw_per_bucket * scale, hop_crit, hop_tier, hop_attr)
            } else {
                (raw_per_bucket, crit_multiplier, crit_tier, attrition)
            }
        } else {
            (raw_per_bucket, crit_multiplier, crit_tier, attrition)
        };
    let adapted;
    let (vector, shares) = if status_vector.is_adaptive(active) {
        adapted = status_vector.for_target(active, spec.params, &foe.state);
        (&adapted, TypeShares::of(&adapted))
    } else {
        (&status_vector.vector, shares)
    };
    let composition_ratio = match echo.as_deref() {
        Some(e) if e.fixed_damage => 1.0,
        Some(e) if e.draw.is_some() => e.composition_ratio,
        _ if status_vector.aimed_total > 0.0 => vector.total() / status_vector.aimed_total,
        _ => 1.0,
    };
    let fixed_dmg = echo.as_deref().is_some_and(|e| e.fixed_damage);
    let base_damage = active.base_damage_bonus;
    let strain_fever_add = match active.strain_set {
        Some(st) if st.fever_per_cyst > 0.0 => {
            st.fever_per_cyst * f64::from(st.live_cysts(t))
        }
        _ => 0.0,
    };
    let arcane_base_damage =
        (if active.melee_damage_mods_apply { arc.total(&params.arcane.buffs, ArcGrant::BaseDamage, t) } else { 0.0 })
            + heavy_attack_base_damage(active, tennokai_heavy, arc, t)
            + arc.rage_bonus(t)
            + strain_fever_add;
    let arc_ratio = (1.0 + base_damage + arcane_base_damage) / (1.0 + base_damage);
    let half_hp = if active.base_damage_below_half_health != 0.0
        && foe.state.max_health > 0.0
        && foe.state.health < 0.5 * foe.state.max_health
    {
        active.base_damage_below_half_health
    } else {
        0.0
    };
    let bucket = if fixed_dmg {
        Gunco { bucket: 1.0, ..Default::default() }
    } else if takes_co {
        gunco_bucket(
            params,
            active,
            &mut foe.debuffs,
            gal,
            t,
            base_damage,
            arcane_base_damage,
            arc_ratio,
            half_hp,
            co_base,
            co_base.stage(),
            if co_base.stage() == crate::model::CoStage::MeleeSlam { crate::model::CoBehavior::Independent } else { active.co_behavior },
            None,
        )
    } else {
        Gunco { bucket: arc_ratio, ..Default::default() }
    };
    let careen = if fixed_dmg { 1.0 } else { careen_factor(params, &mut foe.debuffs, t) };
    let faction_ratio = if spec.params.faction == params.foe.faction
        && (spec.params.faction_bracket_multiplier - params.foe.faction_bracket_multiplier).abs() <= 1e-12
    {
        1.0
    } else {
        params.faction_at_time_for(t, spec.params) / params.faction_at_time(t).max(1e-12)
    };
    let dauntless_scale = if fixed_dmg || params.arcane.dauntless_overguard_cost <= 0.0 {
        1.0
    } else {
        let orig = modded_base / (1.0 + active.base_damage_bonus).max(1e-9);
        arc.try_consume_dauntless(params, active, t, orig)
    };
    let hunter_mult = if !fixed_dmg && active.hunter_slash_damage_bonus > 0.0 && foe.debuffs.has_live_bleed(t) {
        1.0 + active.hunter_slash_damage_bonus
    } else {
        1.0
    };
    let mecha_mult = if !fixed_dmg && active.mecha_empowered_bonus > 0.0 && foe.debuffs.mecha_marked_until > t {
        1.0 + active.mecha_empowered_bonus
    } else {
        1.0
    };
    let was_aero_slept = foe.debuffs.is_aero_slept(t);
    let aero_mult = if !fixed_dmg && active.form.is_melee() && was_aero_slept {
        8.0
    } else {
        1.0
    };
    let melee_mult = spec.params.melee_damage_multiplier(active.player_melee(seat));
    let raw = raw_per_bucket * faction_ratio * composition_ratio * bucket.bucket * inst.share * inst.part_factor * careen * dauntless_scale * hunter_mult * mecha_mult * aero_mult * melee_mult;
    if raw <= 0.0 {
        return Landed::default();
    }
    let status_damage = params.status_duration_multiplier;
    let mit = foe.debuffs.mitigation(t, status_damage, params.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
    // BEFORE `apply`, like the aimed path: breaking overguard changes which
    // column the next read returns, and the split belongs to the hit that
    // broke it rather than to the state it left behind.
    if active.melee_perks.undamaged_combo > 0.0 && matches!(by, SpreadBy::FollowThrough | SpreadBy::MeleeRadius)
        && target_undamaged(&foe.state, spec.params, t) { arc.extra_combo(seat, t, active.melee_perks.undamaged_combo); }
    let col = foe.state.incoming_column(spec.params);
    let target_had_overguard = foe.state.overguard > 0.0;
    let mut breakdown = watching(rec);
    let mut settled_types = None;
    let settled = foe.state.apply_weapon(
        raw,
        shares,
        // THE SHIELD GATE'S QUESTION, and the only thing this bool decides: a
        // headshot goes through a gated shield.
        //
        // TWO MECHANISMS SET IT, and for opposite reasons. A RICOCHET arrives
        // at a new angle, so it rolls its own. PUNCH THROUGH is the same round
        // still flying in a straight line at one height, so it CARRIES the
        // aimed pellet's answer — a round that entered a head enters the head
        // of whatever is behind it, and a body shot stays a body shot all the
        // way down the line. Reading `true` unconditionally would punch a body
        // shot THROUGH a shield gate.
        inst.headshot,
        t,
        spec.params,
        false,
        &mit,
        {
            let mut rules = active.ranged_rules(seat, active.fire_rate);
            if by == SpreadBy::Blast { rules.kind = super::target_state::HitKind::Radial; }
            rules
        },
        breakdown.as_mut(),
        &mut settled_types,
    );
    let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
    if !killed && eff > 0.0 && was_aero_slept {
        foe.debuffs.note_aero_sleep_damage(eff, t);
    }
    // ShotgunMultiPelletHit and UpgradeOnMultiHitThreshold accept weapon contacts.
    let chipflip_contact = !fixed_dmg && matches!(by, SpreadBy::PunchThrough | SpreadBy::Contact | SpreadBy::Ricochet);
    let chipflip_weak = inst.headshot && spec.body_parts.iter().any(|part| part.is_head && part.is_weak_point);
    if !fixed_dmg {
        if eff > 0. && shares.share(DamageType::Slash) > 0. && (chipflip_contact || by == SpreadBy::FollowThrough) {
            arc.ability_slash_hit(active, t);
        }
        if killed && chipflip_contact && inst.headshot
            && spec.body_parts.iter().any(|p| p.is_head && p.is_weak_point && p.multiplier >= 1.5) {
            arc.pistol_weakpoint_kill(active, t, &mut d.extra);
        }
        arc.note_darkshot_hit(params, arc.shot_invisible, target_had_overguard, eff, t);
        if chipflip_contact && eff > 0.0 {
            arc.note_chipflip_pellet(params, arc.shot_key, (inst.target, settled.generation), chipflip_weak, killed, t, 1);
        }
    }
    if active.base_armor_strip_on_impact > 0.0 && !fixed_dmg && !killed && eff > 0.0
        && shares.share(DamageType::Impact) > 0.0 {
        foe.state.strip_base_armor(spec.params, active.base_armor_strip_on_impact);
    }
    let record_index = rec.events().len();
    // A SPREAD INSTANCE IS A WHOLE VECTOR, so the number reads as its biggest
    // component — see `DamageVector::dominant`. Computed only while tracing.
    ledger::settle(
        r, rec, t, seat, inst.target, || shares.dominant(),
        // WHAT THE GAME DRAWS THIS AS, and the crit half of it is carried the
        // way the headshot is: the crit multiplier is already inside
        // `raw_per_bucket`, so a body a shot punched through takes the crit and
        // was POPPING A WHITE NUMBER for it. The record is the one output that
        // can be laid beside a recording, and it was drawing an orange hit as a
        // plain one on every body but the aimed one.
        match (inst.headshot, crit_tier > 0) {
            (true, true) => PopKind::HeadCrit,
            (true, false) => PopKind::Head,
            (false, true) => PopKind::Crit,
            (false, false) => PopKind::Direct,
        },
        breakdown.as_ref(), Settled {
            callback_origin: echo.as_deref().and_then(|g| g.blast_origin), ..settled
        }, Some(&foe.debuffs),
        ledger::Clock::Hit,
        || Instance {
            // WHY THIS BODY GOT HIT AT ALL — the one column a formation
            // fight cannot be read without. `SpreadBy` already names the
            // five mechanisms; this is the same list said to a reader.
            origin: match by {
                SpreadBy::Chain => crate::record::Origin::Chain,
                SpreadBy::Blast => crate::record::Origin::Splash,
                SpreadBy::Cloud => crate::record::Origin::Field,
                SpreadBy::Tendril => crate::record::Origin::Chain,
                SpreadBy::Echo => crate::record::Origin::Echo,
                SpreadBy::Ricochet => crate::record::Origin::Ricochet,
                SpreadBy::PunchThrough => crate::record::Origin::PunchThrough,
                SpreadBy::FollowThrough => crate::record::Origin::FollowThrough,
                SpreadBy::MeleeRadius => crate::record::Origin::MeleeRadius,
                SpreadBy::Contact => crate::record::Origin::Own,
            },
            // THE AIMED PELLET'S OWN NUMBER with its Condition Overload
            // bucket divided back out, so this body multiplies in its own —
            // which is why a neighbour's row can read a different CO term
            // from the body that was aimed at.
            base: raw_per_bucket,
            layers: mul_layers(raw_per_bucket, &[
                (crate::record::Factor::ElementBracket, composition_ratio),
                (crate::record::Factor::ConditionOverload, bucket.bucket),
                (crate::record::Factor::HopFalloff, inst.share),
                (crate::record::Factor::BodyPart, inst.part_factor),
                (crate::record::Factor::ArcaneFinal, careen),
                (crate::record::Factor::TargetMultiplier, melee_mult),
            ]),
            head: inst.headshot,
            // …AND THE TIER, so the row states the multiplier it was built
            // with rather than leaving a reader to infer it from the size.
            crit_tier,
            crit_damage: crit_multiplier,
            ..Instance::default()
        },
    );
    // …AND IT REACHES THE DAMAGE METER.
    //
    // `effective_damage`, the score and the DPS count every body; the METER is
    // written on the aimed body's path (`r.sources.direct`/`.radial` at the end
    // of the pellet loop) and needs its own arm here. Without one a four-body
    // fight reports 5304 of damage by source against 15980 actually dealt, and
    // a reader comparing the headline with the breakdown correctly concludes
    // that one of them is made up.
    //
    // THE CROWD IS NOT ITS OWN ROW. An explosion that reaches nine bodies is
    // the radial attack part nine times, not a tenth kind of damage — the
    // meter answers "what hurt them", and a per-body split is the ROLL CALL's
    // question, which has its own panel.
    if by.is_the_shot_itself() {
        arc.heal_weapon_hit(active, t, eff, r);
    }
    let by_type = if by.meter_row() {
        r.sources.radial += eff;
        &mut r.sources.radial_by_type
    } else {
        r.sources.direct += eff;
        &mut r.sources.direct_by_type
    };
    if let Some(types) = settled_types {
        for (ty, value) in types.iter_nonzero() { by_type[ty as usize] += value; }
    } else if let Some(e) = echo.as_deref() {
        if e.draw.is_some() {
            add_positive_by_type(by_type, &shares, eff, &col, &e.damage_types[..e.positive]);
        } else {
            add_by_type(by_type, shares, eff, &col);
        }
    } else {
        add_by_type(by_type, shares, eff, &col);
    }
    if let Some(sp) = active.bespoke.as_deref().and_then(|b| b.spore_on_kill) {
        foe.debuffs.spore_contact(sp, t, killed);
    }
    if killed && (active.projectile_speed_mps.is_none() || active.pins_corpses) && matches!(by, SpreadBy::Contact | SpreadBy::FollowThrough | SpreadBy::PunchThrough | SpreadBy::MeleeRadius) {
        r.dismember(seat, spec.params, &foe.debuffs, t);
    }
    if killed && by.is_the_shot_itself() && leaves_one(active, params, inst.target, spec.at) {
        r.ghost_kills += 1;
    }
    if killed {
        let in_reach = params.drop_is_in_reach(foe.state.at);
        if by.spawns_a_tendril() { r.note_kills(1, t, in_reach); }
        else { r.note_tendril_kills(1, t, in_reach); }
    }
    if let Some(pool) = broke.filter(|_| !killed) {
        if push_break_proc(&mut foe.debuffs, seat, params, t, pool, active, spec.params,
            &mut foe.state, gal, arc, r, rec, &mut d.status, 0.0, inst.target) {
            foe.fallen = true;
            return Landed { plain_blast: false, procs: Vec::new(), raw, shares, mb_live: 0.0, killed: true };
        }
    }
    // …AND IT IS STILL THE WEAPON'S KILL, whichever mechanism carried it there.
    // A chain, a blast and a spread all deal the weapon's own number to a
    // second body, so a kill by one is a kill by the weapon and every on-kill
    // grant fires. This counted them and fired nothing.
    if active.bespoke.as_deref().is_some_and(|b| b.toxin_death_burst.is_some())
        && matches!(by, SpreadBy::FollowThrough | SpreadBy::MeleeRadius | SpreadBy::Contact)
    {
        foe.debuffs.spinnerex_hit_at = Some((seat, t));
    }
    // Q83 checks the victim's existing Radiation before this packet applies its procs.
    let want_irradiate = params.arcane.echo_share > 0.0
        && matches!(by, SpreadBy::Chain | SpreadBy::Tendril | SpreadBy::Ricochet
            | SpreadBy::PunchThrough | SpreadBy::Contact)
        && foe.debuffs.confusion.len() >= params.arcane.echo_needs_radiation_stacks as usize;
    let echo_strike = |forced: &[DamageType], procs: &[DamageType]| SpreadStrike {
        raw_per_bucket, shares, crit_multiplier, crit_tier, attrition, modded_base,
        status_chance, forced: status::HitProcs::from_slice(forced),
        triggered_procs: Some(status::HitProcs::from_slice(procs)),
        status_vector: *status_vector,
    };
    if killed {
        foe.fallen = true;
        gal.bump_on_kill(params, t);
        if by != SpreadBy::Echo {
            arc.weapon_kill(seat, active, t, inst.target, foe.state.at,
                displacement::live_offset(foe, t), inst.headshot && by != SpreadBy::Blast);
        }
        arc.body_kill(seat, params, active, t, inst.target, foe.state.at, &foe.debuffs);
        if by == SpreadBy::FollowThrough && (active.spends_combo || tennokai_heavy) { arc.heavy_kill(active, t); }
        // …AND THE BODY THAT STANDS BACK UP IS A NEW INDIVIDUAL, which the
        // aimed path has said since the engine had statuses and this one did
        // not say at all. `apply` respawns it with full pools; leaving the
        // pile standing gave the formation an enemy at full health wearing six
        // seconds of somebody else's Viral. On an instant-respawn ruler that
        // is most of the fight: every body but the aimed one snowballed, and
        // the aimed one — the only one obeying the rule — read as the weak one.
        //
        // NO ACID SHELLS HERE. The radial path fires them under its own
        // once-per-corpse guard (`exploded`); this path has none, so passing
        // them would detonate a Sobek's corpse once per spread instance. It
        // does not fire them today and this does not start.
        let want_prolif = params.tenno.contagious_bond.is_some()
            || foe.debuffs.mecha_marked_until > t;
        let want_tau_impact = (vector.get(DamageType::TauImpact) > 0.0 || forced.contains(&DamageType::TauImpact))
            && !spec.params.status_immunities.contains(&DamageType::TauImpact);
        let want_melee_vortex = params.arcane.melee_vortex_chance > 0.0
            && seat == Seat::WIELDER
            && (vector.get(DamageType::Magnetic) > 0.0 || forced.contains(&DamageType::Magnetic))
            && !spec.params.status_immunities.contains(&DamageType::Magnetic);
        let force = params.arcane.force > 0. && matches!(by, SpreadBy::FollowThrough | SpreadBy::MeleeRadius | SpreadBy::Contact);
        let mut procs = Vec::new();
        if force || want_prolif || want_tau_impact || want_melee_vortex || want_irradiate {
            let received_chance = foe.debuffs.received_proc_chance(status_chance, t);
            let handlers = foe.state.proc_handlers;
            let ordinary;
            let killing_procs: &[DamageType] = match echo {
                Some(e) if e.shared_procs.is_some() => e.shared_procs.as_ref().unwrap(),
                Some(e) if e.draw.is_some() => {
                    e.draw.as_mut().unwrap().procs_for_hit(forced, received_chance, handlers, &mut d.status)
                }
                _ => {
                    ordinary = status::procs_for_hit(forced, received_chance, vector, handlers, &mut d.status);
                    &ordinary
                }
            };
            if want_irradiate {
                irradiate::submit_direct_echo(t, foe, inst.target, params, arc, || echo_strike(forced, killing_procs));
            }
            if force {
                procs.extend(status::applied_procs(killing_procs, &spec.params.status_immunities));
            }
            if want_tau_impact {
                for &kp in killing_procs {
                    if kp == DamageType::TauImpact {
                        foe.debuffs.tau_impact.push(t + 8.0);
                    }
                }
            }
            if want_melee_vortex && killing_procs.contains(&DamageType::Magnetic) {
                foe.debuffs.disrupt.push(t + 6.0);
            }
            if want_prolif {
                let mb_here = modded_base * bucket.bucket * inst.share * dauntless_scale * hunter_mult * mecha_mult;
                foe.debuffs.add_lethal_procs_for_proliferation(
                    killing_procs, seat, t, mb_here, crit_multiplier, inst.status_part_factor,
                    status_damage, params, active, spec.params,
                );
            }
        }
        if params.saxum_set.is_some()
            && status_vector.displacement.lifted
            && !target_had_overguard
            && params.scene_3d.as_ref().is_none_or(|s| s.can_apply_lifted(inst.target))
        {
            let until = t + super::debuffs::proc_duration(LIFTED_SECONDS, active.status_duration_multiplier);
            foe.debuffs.lifted = Some(foe.debuffs.lifted.map_or(until, |e| e.max(until)));
        }
        foe.debuffs.on_death(t, seat, None, spec.params);
        // A FRESH INDIVIDUAL TAKES NO STATUS FROM THE HIT THAT KILLED THE LAST
        // ONE — the aimed path returns here for the same reason.
        return Landed { plain_blast: false, procs, raw, shares, mb_live: 0.0, killed };
    }

    let xh_bracket = match echo.as_deref() {
        Some(e) => e.extra_hit_bracket,
        None if params.has_any_abilities() => active.extra_hit_bracket(t, w),
        None => 1.0,
    };
    if settled.contacted_damage() > 0. && (params.has_any_abilities() || w.perfect_reload_heat) {
        let stage_bracket = if status_vector.stage_mb > 0.0 {
            vector.total() / status_vector.stage_mb
        } else {
            1.0
        };
        let reads_shift = if by == SpreadBy::Blast {
            active.radial.as_ref().map_or(active.extra_hit_reads_shift, |r| r.extra_hit_reads_shift)
        } else {
            active.extra_hit_reads_shift
        };
        if fire_extra_hits(
            seat,
            raw,
            xh_bracket / stage_bracket.max(1e-12),
            (xh_bracket + reads_shift) / stage_bracket.max(1e-12),
            inst.status_part_factor,
            if by == SpreadBy::Echo { ExtraHitTrigger::Irradiate } else { ExtraHitTrigger::Direct },
            w.perfect_reload_heat,
            inst.headshot,
            status_chance,
            t,
            inst.target,
            spec.params,
            false,
            &mut foe.debuffs,
            gal,
            arc,
            &mut foe.state,
            params,
            active,
            &mit,
            r,
            rec,
            &mut d.status,
        ) {
            foe.fallen = true;
            return Landed { plain_blast: false, procs: Vec::new(), raw, shares, mb_live: 0.0, killed: true };
        }
    }

    if chipflip_contact && inst.headshot && active.weakpoint_void_proc_seconds > 0.
        && spec.body_parts.iter().any(|p| p.is_head && p.is_weak_point && p.multiplier >= 1.5)
        && foe.debuffs.point_attraction(spec.params, t, active.weakpoint_void_proc_seconds)
    {
        r.procs += 1;
    }

    // …AND ITS OWN STATUS ROLL, at FULL chance. The share scales the damage and
    // nothing else, so a hop dealing 24% of the hit still
    // rolls the whole status chance — which is why a chain is worth more in
    // procs than it is in damage.
    if active.applies_microwave && matches!(by, SpreadBy::Chain | SpreadBy::PunchThrough | SpreadBy::Contact) {
        foe.debuffs.microwave_contact(spec.params, foe.state.overguard, t);
    }
    if by == SpreadBy::PunchThrough && active.independent_procs.contains(&"big_stagger") {
        apply_independent_forced(crate::rules::damage::ForcedProcs::from_names(["big_stagger"]),
            foe, inst.target, params.scene_3d.as_deref(), t, params.status_duration_multiplier);
    }
    arc.next_instance();
    let received_chance = foe.debuffs.received_proc_chance(status_chance, t);
    let handlers = foe.state.proc_handlers;
    let extra_forced;
    let forced = if matches!(by, SpreadBy::PunchThrough | SpreadBy::FollowThrough | SpreadBy::Contact)
        && active.forced_impact_range.is_some_and(|range| range.contains(params.player_distance_m(inst.target, spec.at)))
        && !forced.contains(&DamageType::Impact) {
        extra_forced = forced.iter().copied().chain(std::iter::once(DamageType::Impact)).collect::<Vec<_>>();
        &extra_forced
    } else { forced };
    let ordinary;
    let procs: &[DamageType] = match echo {
        Some(e) if e.shared_procs.is_some() => e.shared_procs.as_ref().unwrap(),
        Some(e) if e.draw.is_some() => {
            e.draw.as_mut().unwrap().procs_for_hit(forced, received_chance, handlers, &mut d.status)
        }
        _ => {
            ordinary = status::procs_for_hit(forced, received_chance, vector, handlers, &mut d.status);
            &ordinary
        }
    };
    if want_irradiate {
        irradiate::submit_direct_echo(t, foe, inst.target, params, arc, || echo_strike(forced, procs));
    }
    let mut branch;
    let procs = if params.arcane.encumber_chance > 0. && matches!(by, SpreadBy::Chain | SpreadBy::Tendril) {
        branch = status::HitProcs::from_slice(procs);
        arc.encumber(params, t, spec.params, &mut branch);
        &branch[..]
    } else { procs };
    let mut packet;
    let procs = if !matches!(by, SpreadBy::Echo) && (active.slash_on_crit > 0. || active.proc_conversion.is_some()
        || active.independent_status_proc.is_some()
        || active.bespoke.as_ref().is_some_and(|b| b.discharge_random_status)) {
        packet = status::HitProcs::from_slice(procs);
        packet_extras(active, crit_tier, &spec.params.status_immunities, d, &mut packet, arc.packet_status_bonus);
        roll_proc_conversion(active, d, arc.packet_fire_rate.or(arc.shot_rate).unwrap_or(active.fire_rate), &spec.params.status_immunities, &mut packet);
        &packet[..]
    } else { procs };
    if matches!(by, SpreadBy::Echo | SpreadBy::Chain | SpreadBy::Tendril) {
        rec.note_spread_procs(record_index, t, inst.target, procs, &spec.params.status_immunities);
    }
    // WHAT THIS INSTANCE LEFT, for Melee Influence — see [`Landed`]. Taken
    // before `settle_procs` consumes the list.
    let applied = if (params.arcane.influence_chance > 0.0 || params.arcane.force > 0.) && matches!(by, SpreadBy::FollowThrough | SpreadBy::MeleeRadius | SpreadBy::Contact) {
        status::applied_procs(procs, &spec.params.status_immunities).collect()
    } else { Vec::new() };
    let mb_here = modded_base * bucket.bucket * inst.share * dauntless_scale;
    let duplicate = params.arcane.displacement_stacks > 0 && matches!(by,
        SpreadBy::FollowThrough | SpreadBy::Contact | SpreadBy::Blast | SpreadBy::MeleeRadius)
        && status_vector.displacement.accepted(foe, params.scene_3d.as_deref(), inst.target, t);
    let hit_generation = foe.state.generation;
    // M11 counts each surviving blast recipient after its own status immunities.
    let plain_blast = by == SpreadBy::Blast && crit_tier == 0
        && status::applied_procs_count(procs, &spec.params.status_immunities) == 0;
    let mut landed = Landed { plain_blast, procs: applied, raw, shares, mb_live: mb_here, killed };
    let landing = if inst.headshot {
        let mut found = ProcLanding::default();
        for p in spec.body_parts {
            if p.is_head {
                found = ProcLanding::at(inst.status_landing, p);
                break;
            }
        }
        found
    } else {
        ProcLanding::default()
    };
    settle_procs(
        procs,
        seat,
        t,
        inst.target,
        InstanceScale { extra_proc_seconds: if by == SpreadBy::Blast { active.bespoke.as_ref().map_or(0.0, |b| b.radial_extra_proc_seconds) } else if by == SpreadBy::PunchThrough { active.bespoke.as_ref().map_or(0.0, |b| b.direct_extra_proc_seconds) } else { 0.0 }, native_source: None, native_part: None,
            // THE HEAD FACTOR IS NOT IN HERE, which is the point of keeping it
            // off `share`: a Slash bleed off a headshot is the same size as one
            // off a bodyshot, because a status effect reads the modded base.
            mb_live: mb_here,
            crit_multiplier,
            // …AND IT IS IN HERE, because Heat and Blast are computed as a
            // fraction of the HIT rather than of the base — the same two the
            // direct path multiplies by its own part factor.
            //
            // `status_part_factor` AND NOT `part_factor`: they are the same
            // number for every mechanism but punch through, which carries the
            // head's multiplier inside the raw it was handed and therefore
            // reads 1.0 for the hit. Reading that 1.0 here burned a punched
            // body for a third of what the aimed body took from the same
            // round, on a ruler whose own rule is that a punched body IS a
            // weak-point hit.
            part_factor: inst.status_part_factor,
            landing,
            attrition,
            // THE FIRING FORM'S bracket, like any other instance of this shot —
            // a chain hop is the same shot, and the Extra Hit it may set off is
            // the same weapon's.
            xh_bracket,
            status_damage_live: 0.0,
        },
        &mut foe.debuffs,
        gal,
        arc,
        &mut foe.state,
        params,
        active,
        &mit,
        r,
        rec,
        &mut d.status,
        spec.params,
        DEPTH_PROC,
    );
    if !fixed_dmg
        && matches!(by, SpreadBy::FollowThrough | SpreadBy::MeleeRadius | SpreadBy::Contact)
        && foe.state.generation == hit_generation
    {
        let mut scourge_buf = crate::rules::status::ORDINARY_DAMAGE_TYPES;
        let scourge_len = ArcRuntime::sample_scourge_procs(
            params,
            arc.shot_combo_multiplier,
            &mut d.extra,
            &mut scourge_buf,
        );
        if scourge_len > 0 {
            settle_procs(
                &scourge_buf[..scourge_len],
                seat,
                t,
                inst.target,
                InstanceScale {
                    extra_proc_seconds: 0.0,
                    native_source: None,
                    native_part: None,
                    mb_live: 0.0,
                    crit_multiplier: 1.0,
                    part_factor: 1.0,
                    landing: ProcLanding::default(),
                    attrition: 1.0,
                    xh_bracket: 1.0,
                    status_damage_live: 0.0,
                },
                &mut foe.debuffs,
                gal,
                arc,
                &mut foe.state,
                params,
                active,
                &mit,
                r,
                rec,
                &mut d.status,
                spec.params,
                DEPTH_PROC,
            );
        }
    }
    if by == SpreadBy::FollowThrough && active.melee_perks.shard_echo.is_some() && foe.state.generation == hit_generation {
        arc.shard_contact(seat, active, inst.target, hit_generation, active.spends_combo || tennokai_heavy, t);
    }
    if duplicate && foe.state.generation == hit_generation {
        landed.killed |= afflictions::duplicate_status(seat, inst.target, foe, spec.params, params, active,
            t, gal, arc, r, rec, &mut d.status, 0.0);
    }
    if !landed.killed
        && foe.state.generation == hit_generation
        && foe.state.overguard <= 0.0
        && (params.scene_3d.is_some() || active.knockdown_on_contact)
        && matches!(by, SpreadBy::FollowThrough | SpreadBy::Contact | SpreadBy::Blast | SpreadBy::MeleeRadius)
    {
        let scene_cc = params.scene_3d.as_deref();
        if (status_vector.displacement.knockdown || status_vector.displacement.ragdoll)
            && scene_cc.is_none_or(|s| s.can_apply_knockdown(inst.target))
        {
            let pose_idx = scene_cc.and_then(|s| s.pose_idx(inst.target));
            if status_vector.displacement.ragdoll {
                foe.debuffs.apply_ragdoll(t, 0.45, pose_idx, params.status_duration_multiplier);
            } else {
                foe.debuffs.apply_knockdown(t, pose_idx, params.status_duration_multiplier);
            }
        } else if scene_cc.is_some()
            && status_vector.displacement.lifted
            && foe.debuffs.knockdown.is_none_or(|e| e <= t)
            && foe.debuffs.stunned_until <= t
            && scene_cc.is_none_or(|s| s.can_apply_lifted(inst.target))
        {
            let dur = super::debuffs::proc_duration(LIFTED_SECONDS, params.status_duration_multiplier);
            foe.debuffs.apply_lifted(t, dur, false);
        }
    }
    if by == SpreadBy::FollowThrough && active.form == crate::model::FormKind::Neutral
        && arc.evolution.prompt_chance > 0. && foe.state.generation == hit_generation
        && foe.state.overguard <= 0. && d.extra.chance(arc.evolution.prompt_chance) {
        let db = &mut foe.debuffs;
        db.stunned_until = db.stunned_until.max(t + 3.);
        db.finisher_until = t + 3.;
    }
    if by == SpreadBy::FollowThrough && active.form == crate::model::FormKind::Neutral
        && active.melee_perks.neutral_stun_chance > 0.0 && foe.state.generation == hit_generation
        && foe.state.overguard <= 0.0 && d.extra.chance(active.melee_perks.neutral_stun_chance) {
        foe.debuffs.stunned_until = t + 3.0;
    }
    if active.status_vulnerability_on_heated_hit > 0.0 && foe.state.generation == hit_generation {
        foe.debuffs.mark_heated_target(active.status_vulnerability_on_heated_hit, t);
    }
    if by == SpreadBy::FollowThrough {
        landed.killed |= detonate_heavy_status(seat, inst.target, foe, spec.params, params, active, w,
            active.spends_combo || tennokai_heavy, t, gal, arc, r, rec, &mut d.status);
    }
    landed
}

/// ONE SHOT'S FACTORS, carried out of the pellet loop so the radius-caught
/// seeds' chains can fire once for the shot rather than once per pellet.
///
/// TAKEN FROM THE FIRST LANDING PELLET, and that is a simplification with one
/// moving part in it: crit is rolled per pellet, so a shot whose pellets
/// critted differently has no single crit multiplier and this takes the first
/// one's. Everything else in here is identical across a shot's pellets. The
/// alternative — rolling a fresh crit for the spread — would be inventing an
/// instance the game does not describe, so the shot it actually belongs to is
/// the honest source.
///
/// …EXCEPT WHERE IT DOES DESCRIBE ONE, and one member's page does: Secondary
/// Irradiate's notes say its spread *"will roll a separate critical hit chance
/// per enemy"* (re-read 2026-08-21). Inheriting is still what happens, so every
/// body in that radius crits together or not at all. The MEAN is unaffected
/// either way; the CORRELATION is not, and a kill count reads correlation where
/// a damage total does not. Recorded rather than changed, because re-rolling
/// moves the seeded draw stream and therefore every golden value after it —
/// which is the owner's call and needs a measurement, not a wiki line.
pub(super) struct SpreadStrike {
    pub(super) raw_per_bucket: f64,
    /// Quantized direct-damage shares, also used by the damage meter.
    pub(super) shares: TypeShares,
    pub(super) crit_multiplier: f64,
    pub(super) crit_tier: u32,
    pub(super) attrition: f64,
    pub(super) modded_base: f64,
    pub(super) status_chance: f64,
    pub(super) forced: status::HitProcs,
    pub(super) triggered_procs: Option<status::HitProcs>,
    /// The attack-part composition before each body's adaptive element.
    pub(super) status_vector: TargetComposition,
}

/// PUNCH THROUGH — the sixth way a shot reaches a body, and the only one that
/// is not a spread at all: it is the SAME shot, still travelling.
///
/// *"The total distance of material (object or enemy) that a weapon's
/// projectile, bullet or beam can pass through before dissipating"* — so a body
/// behind the aimed one takes the shot itself, at FULL damage: the page names
/// no attenuation per body and the engine invents none. What the budget buys is
/// HOW MANY (`rules::space::struck_along`, priced by `rules::space::BODY_MATERIAL_M`).
///
/// A DIRECT HIT IN EVERY SENSE: it may HEADSHOT and it is per PELLET, the
/// opposite of a chain hop. ONLY FOR A WEAPON WITH NO BEAM — where there is
/// one, `spread_from_seeds` already emits these bodies as its seeds.
/// Other bodies reached by a swing or capped melee contact sphere.
///
/// `struck` is `melee_struck`'s answer, nearest first with the aimed body at
/// index 0, so `n` is the position in it. NEVER A HEADSHOT: melee here puts
/// nothing on a head (`Capability::AimsAtHead`). A ZERO follow through gives
/// the aimed body alone.
#[derive(Clone, Copy)]
pub(super) struct Melee3dSpread<'a> {
    pub hits: &'a [crate::rules::geometry::MeleeSweepHit],
    pub ignore_headshot_bonus: bool,
    pub qtotal: f64,
    pub non_crit_non_part_scale: f64,
    pub hb_head: f64,
    pub hi_head: f64,
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_melee(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    struck: &[usize],
    // WHAT EACH BODY TOOK, appended. Melee Influence spreads from every body a
    // SWING struck, and these are the ones the aimed path never sees.
    seeds: &mut Vec<(usize, Landed)>,
    follow_through: f64,
    by: SpreadBy,
    raw_per_bucket: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    first_part: &BodyPart,
    first_factor: f64,
    base_tier: u32,
    crit_damage_total: f64,
    attrition: f64,
    modded_base: f64,
    co_base: crate::model::CoBase,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    tennokai_heavy: bool,
    melee_3d: Option<Melee3dSpread<'_>>,
) {
    if let Some(m3d) = melee_3d {
        let ft_clamped = (follow_through as f32).clamp(0.0, 1.0);
        for (idx, hit) in m3d.hits.iter().enumerate().skip(1) {
            let sidx = hit.body;
            if bodies[sidx].fallen || bodies[sidx].state.phase != Phase::Physical {
                continue;
            }
            let share = f64::from(crate::rules::math::powf_f32(ft_clamped, idx as f32));
            if share <= 0.0 {
                break;
            }
            let Some(spec) = params.body(sidx) else { continue };
            let part_n = crate::scene::sweep_part(spec.params, spec.body_parts, hit, m3d.ignore_headshot_bonus);
            let (part_factor_n, status_landing_n, crit_damage_n, headshot_flag) = if m3d.ignore_headshot_bonus {
                (1.0, 1.0, crit_damage_total, false)
            } else {
                let (hb, hi) = if part_n.is_head { (m3d.hb_head, m3d.hi_head) } else { (0.0, 0.0) };
                let wp_rate = crate::target::weak_point_damage_rate(part_n);
                let mercy_extra = if active.mercy_weakpoint_damage > 0.0 && wp_rate > 0.0 && bodies[sidx].can_mercy(spec.params, t) {
                    active.mercy_weakpoint_damage
                } else {
                    0.0
                };
                let wp_mult = active.part_value_at(part_n, params, t, mercy_extra);
                let pf = wp_mult * (1.0 + hb) * (1.0 + hi);
                let sl = (1.0 + hb) * (1.0 + hi);
                let head_mult = active.headshot_multiplier.unwrap_or(part_n.location_multiplier(active.form.is_melee()));
                let cd_here = part_n.critical_damage(head_mult, crit_damage_total);
                (pf, sl, cd_here, part_n.is_head)
            };
            let shard_bonus = bodies[sidx].debuffs.shard_proxies.iter()
                .map(|p| p.bonus(t, hit.proxy, hit.point, None)).fold(0.0, f64::max);
            let crit_tier = base_tier + shard_bonus as u32
                + roll_crit_tier(part_n.flat_crit_chance, &mut d.spine);
            let crit_tier = crit_tier.saturating_add_signed(part_n.crit_tier_bonus);
            let cm_n = f64::from(crate::rules::critical::factor(crit_tier, crit_damage_n as f32));
            let raw_per_bucket_n =
                f64::from(crate::rules::critical::apply_factor(m3d.qtotal as f32, cm_n as f32))
                    * m3d.non_crit_non_part_scale;
            if headshot_flag && part_n.is_weak_point {
                r.headshots_on_others += 1;
            }
            let inst = crate::rules::chain::Instance {
                target: sidx,
                share,
                multishot: true,
                headshot: headshot_flag,
                part_factor: part_factor_n * part_n.fixed_damage_multiplier,
                status_part_factor: part_factor_n,
                status_landing: status_landing_n,
            };
            let foe = &mut bodies[sidx];
            let landed = spread_hit(
                seat,
                w,
                &inst,
                foe,
                &spec,
                raw_per_bucket_n,
                shares,
                cm_n,
                crit_tier,
                attrition,
                modded_base,
                status_chance,
                forced,
                status_vector,
                params,
                active,
                gal,
                arc,
                r,
                rec,
                d,
                t,
                by,
                tennokai_heavy,
                true,
                co_base,
                None,
            );
            if !landed.killed && active.melee_perks.shard_proxy.is_some() {
                if let Some(scene) = &params.scene_3d {
                    melee_shards::install(seat, active, foe, sidx, hit.proxy, scene, t, &mut d.extra);
                }
            }
            if params.arcane.influence_chance > 0.0 || params.arcane.force > 0. {
                seeds.push((sidx, landed));
            }
        }
        return;
    }
    let all_contacts = active.target_preference.is_some();
    let cap = active.melee_radius.map_or(if all_contacts { 1 } else { usize::MAX }, |r| r.max_targets);
    let skip = usize::from(!all_contacts);
    let mut reached = skip;
    for (n, &sidx) in struck.iter().enumerate().skip(skip) {
        if reached >= cap { break; }
        if by == SpreadBy::MeleeRadius
            && (bodies[sidx].fallen || bodies[sidx].state.phase != Phase::Physical) { continue; }
        let share = follow_through.powi_portable(n as i32);
        if share <= 0.0 {
            break;
        }
        let Some(spec) = params.body(sidx) else { continue };
        let part = spec.body_parts.iter().find(|p| !p.is_head).unwrap_or(&spec.body_parts[0]);
        let local = |p: &BodyPart| p.melee_multiplier.is_some() || p.fixed_damage_multiplier != 1.
            || p.crit_tier_bonus != 0 || p.flat_crit_chance != 0.;
        let (raw_per_bucket, crit_multiplier, crit_tier) = if local(first_part) || local(part) {
            let tier = (base_tier + roll_crit_tier(part.flat_crit_chance, &mut d.spine))
                .saturating_add_signed(part.crit_tier_bonus);
            let cm = f64::from(crate::rules::critical::factor(tier, crit_damage_total as f32));
            let factor = active.part_value_at(part, params, t, 0.) * part.fixed_damage_multiplier;
            (raw_per_bucket / (first_factor * crit_multiplier).max(1e-9) * factor * cm, cm, tier)
        } else { (raw_per_bucket, crit_multiplier, crit_tier) };
        let inst = crate::rules::chain::Instance {
            target: sidx,
            share,
            multishot: true,
            headshot: false,
            part_factor: 1.0,
            status_part_factor: 1.0,
            status_landing: 1.0,
        };
        let foe = &mut bodies[sidx];
        let landed = spread_hit(
            seat,
            w,
            &inst, foe, &spec, raw_per_bucket, shares, crit_multiplier, crit_tier, attrition,
            modded_base, status_chance, forced, status_vector, params, active, gal, arc, r, rec, d, t,
            if all_contacts && n == 0 { SpreadBy::Contact } else { by },
            tennokai_heavy,
            true,
            co_base,
            None,
        );
        if params.arcane.influence_chance > 0.0 || params.arcane.force > 0. { seeds.push((sidx, landed)); }
        reached += 1;
    }
}

/// WHAT A ROUND LEFT IN THE BODIES BEHIND THE FIRST — the weak-point hits
/// among them, and how many of those finished a body.
///
/// A PUNCHED BODY'S HEAD IS A WEAK-POINT HIT LIKE ANY OTHER (MEASUREMENTS
/// M103): one round through two heads is two of them, so the Incarnon gauge
/// charges twice and everything else a head fires fires twice. Counted here
/// and PAID on the aimed path, which is where the buff bar, the piles and the
/// magazine live — a bounce reports nothing, because where it lands is an
/// assumption of ours rather than the shot's own line.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PunchedWeakPoints {
    pub(super) shocked: u32,
    pub(super) hits: u32,
    pub(super) kills: u32,
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_punch_through(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    struck: &[usize],
    // Before critical and noncritical rolls: each body applies its own.
    raw_per_bucket: f64,
    shares: TypeShares,
    // THE ROUND'S ROLLS, made again at every body (M119): two bodies punched
    // read five numbers, each its own crit.
    punch: PunchRolls,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    // WHETHER THE AIMED PELLET FOUND A HEAD, and WHAT THE PART WAS WORTH.
    // Both carried rather than re-rolled: the same round flying in a straight
    // line enters the same part of whatever is behind. The multiplier is
    // already inside `raw_per_bucket` for the HIT and is needed all the same
    // for the STATUSES — see `rules::chain::Instance::status_part_factor`.
    head_direct: bool,
    head_part_factor: f64,
    // …and what a tick its statuses leave is worth there (`Dot::landing`).
    head_status_landing: f64,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    target_ramp_ctx: Option<TargetRampCtx>,
    target_ramps: &mut Vec<TargetRamp>,
) -> PunchedWeakPoints {
    let mut punched = PunchedWeakPoints::default();
    if struck.len() <= 1 {
        return punched;
    }
    let bodies_len = bodies.len();
    let mut group = EchoInputs::for_group(status_vector, shares, active, params, t, w);
    // The FIRST is the body the rest of the engagement is already scored
    // against; everything behind it is what this function is for.
    for (crossed, &s) in struck.iter().enumerate().skip(1) {
        let Some(spec) = params.body(s) else { continue };
        // …AND IT HAS TO BE INSIDE THE WEAPON'S RANGE. A range is a WALL, not a
        // ramp — the aimed path has said so since ranges were modelled, and
        // this path never asked at all: the gate was computed once off the
        // AIMED body's gap and every body behind it was punched through
        // whatever distance it stood at. On the multi-target ruler that is a
        // Phantasma Prime's 25 m beam reaching all nineteen ranks, the last of
        // them 54.4 m away — and it is the whole of why a beam-range card was
        // worth nothing in a crowd.
        //
        // BREAK, NOT CONTINUE: `struck_bodies` is in the order the ray meets
        // them, so the first one out of reach is the end of the line.
        let gap_here = (params.range_to(spec.at) - crate::rules::space::BODY_RADIUS_M).max(0.0);
        if gap_here > active.range_m {
            break;
        }
        // Distance and crossed bodies spend shares of the original damage.
        // The aimed body's distance factor is already in raw_per_bucket.
        let lost = active.damage_loss_per_body * crossed as f64;
        let ratio = match active.falloff {
            None => (1.0 - lost).max(0.0),
            Some(f) => {
                let here = (f.factor(gap_here) - lost).max(0.0);
                let there = f.factor(params.gap());
                if there > 0.0 { here / there } else { 0.0 }
            }
        };
        if ratio <= 0.0 {
            continue;
        }
        let inst = crate::rules::chain::Instance {
            target: s,
            // THE WHOLE SHOT, undiminished — except by the distance it flew.
            share: ratio,
            multishot: true,
            // A HEADSHOT IS CARRIED, NOT RE-ROLLED, and this is the one spread
            // where that is right. Punch through is the
            // SAME round still flying in a STRAIGHT LINE: this plane holds it
            // at one height, so a round that entered a head enters the head of
            // whatever is behind, and one that entered a body enters bodies.
            // A BOUNCE is the opposite — it leaves at a new angle, so where it
            // lands next is independent and gets its own roll. Conflating the
            // two is what this fixes.
            //
            // It read `headshot: true, part_factor: 1.0`, which was wrong in
            // both directions at once: every punched body counted as a headshot
            // for the conditions that read one even when the shot was a body
            // hit, and none of them took the head's MULTIPLIER when it was.
            headshot: head_direct,
            // ONE, AND THE MULTIPLIER IS STILL CARRIED. `raw` is built as
            // `qtotal * part_factor * ...`, and punch through is handed
            // `raw / bucket` rather than `body_only(raw / bucket)` — so the
            // aimed pellet's head factor is ALREADY inside it, which is the
            // propagation itself. Setting it here as well multiplies it twice;
            // that was tried on 2026-08-21 and caught by the test below refusing
            // to fail on the old code.
            part_factor: 1.0,
            // …AND THE STATUSES NEED IT ANYWAY. Heat and Blast read the hit's
            // weak point and are built from the modded base, which carries no
            // head factor — so the one place the hit must not see it again is
            // the one place its payloads must. See `rules::chain::Instance`.
            status_part_factor: head_part_factor,
            status_landing: head_status_landing,
        };
        // The round carries raw damage before either body's independent rolls.
        let instances = punch.multishot.floor() as u32 + d.spine.chance(punch.multishot.fract()) as u32;
        if bodies[s].fallen {
            continue;
        }
        let ramp_ratio = match target_ramp_ctx {
            Some(ctx) => ctx.ratio(target_ramps, bodies_len, s, bodies[s].state.generation, t),
            None => 1.0,
        };
        for _ in 0..instances {
            let tier = upgrade_crit_tier(
                roll_crit_tier(punch.crit_chance, &mut d.spine),
                active.crit_tier_upgrade_chance,
                &mut d.spine,
            );
            let crit_multiplier = crate::rules::critical::factor(tier, punch.crit_damage as f32) as f64;
            let attrition = noncrit_mult(active.noncrit_bonus, tier, &mut d.spine);
            let foe = &mut bodies[s];
            if foe.fallen { break; }
            let landed = spread_hit(
                seat,
                w,
                &inst,
                foe,
                &spec,
                crate::rules::critical::apply_factor((raw_per_bucket * ramp_ratio) as f32, crit_multiplier as f32) as f64 * attrition,
                shares,
                crit_multiplier,
                tier,
                attrition,
                modded_base * ramp_ratio,
                status_chance,
                forced,
                status_vector,
                params,
                active,
                gal,
                arc,
                r,
                rec,
                d,
                t,
                SpreadBy::PunchThrough,
                false,
                true,
                active.co_base,
                Some(&mut group),
            );
            if !landed.killed && has_status(&foe.debuffs, DamageType::Electricity) {
                punched.shocked += 1;
            }
            r.punched_contacts += 1;
            if inst.headshot {
                punched.hits += 1;
                punched.kills += u32::from(landed.killed);
            }
        }
    }
    punched
}

/// WHAT A ROUND ROLLS AT A BODY IT PUNCHES THROUGH TO — see
/// [`spread_from_punch_through`].
#[derive(Debug, Clone, Copy)]
pub(super) struct PunchRolls {
    /// The multishot the round carries, rolled again at each body.
    pub(super) multishot: f64,
    pub(super) crit_chance: f64,
    pub(super) crit_damage: f64,
}

/// A RICOCHET — the projectile arriving again, at a body it has not hit yet.
///
/// The SEVENTH way a shot reaches a body, and the only one that is a second
/// arrival of the whole shot rather than a share of it: *"a traveling
/// projectile that can ricochet off enemies and terrain, exploding up to 6
/// times with a 4 meter radius, dealing damage once for any collision on
/// enemies, and again for the explosion"*.
///
/// TWO INSTANCES PER BOUNCE — this fires the COLLISION, the explosion rides the
/// radial part and walks the same path (`bounces`) — IN FULL, since the page
/// names no attenuation per bounce. AND IT MAY HEADSHOT, at a flat chance the
/// data states, alone among the spreads: a ricochet IS the shot and is not
/// aimed either, so `headshot_pct` is the wrong number for it.
///
/// It does NOT bounce off terrain (this arena has no walls) and does not return
/// to a body it has hit, which is the chain path's rule.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_ricochet(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    // Where the projectile went and whether each arrival found a head, decided
    // ONCE for the pellet so the collision and the explosion agree.
    path: &[(usize, bool)],
    raw_per_bucket: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    head_brackets: (f64, f64),
    // What an Electricity or Gas tick is worth on a head (`Dot::landing`).
    head_landing: f64,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
) {
    if path.is_empty() {
        return;
    }
    let mut group = EchoInputs::for_group(status_vector, shares, active, params, t, w);
    for &(body, head) in path {
        // THE AIMED BODY IS NEVER A BOUNCE TARGET — it is where the projectile
        // came from, and `bounce_path` has it visited before the walk starts.
        if body == 0 {
            continue;
        }
        let Some(spec) = params.body(body) else { continue };
        let hf = if head {
            let value = spec.body_parts.iter().find(|p| p.is_head)
                .map_or_else(|| active.head_value(1., 1.5), |p| active.part_value_at(p, params, t, 0.));
            value * head_brackets.0 * head_brackets.1
        } else {
            1.0
        };
        let inst = crate::rules::chain::Instance {
            target: body,
            // THE WHOLE COLLISION, undiminished.
            share: 1.0,
            // NO MULTISHOT. Multishot is pellets, and each pellet is its own
            // projectile with its own bounces — this is called once per landing
            // pellet, so the count is already there.
            multishot: false,
            headshot: head,
            part_factor: hf,
            // A RICOCHET ROLLS ITS OWN, so the hit and its statuses read the
            // same answer — `raw_per_bucket` is handed to it body-only.
            status_part_factor: hf,
            status_landing: if head { head_landing } else { 1.0 },
        };
        spread_hit(
            seat,
            w,
            &inst,
            &mut bodies[body],
            &spec,
            raw_per_bucket,
            shares,
            crit_multiplier,
            crit_tier,
            attrition,
            modded_base,
            status_chance,
            forced,
            status_vector,
            params,
            active,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            SpreadBy::Ricochet,
            false,
            true,
            active.co_base,
            Some(&mut group),
        );
    }
}

/// Settle a consumed echo around its actual source victim, excluding that victim.
/// Factors and recipient crit/proc projection follow the scene adapter;
/// docs/SECONDARY_IRRADIATE.md separates it from the recovered count rule.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_echo(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    source: usize,
    geometry: &SpreadGeometry<'_>,
    share: f64,
    params: &FightParams,
    active: &FightParams,
    raw_per_bucket: f64,
    shares: TypeShares,
    propagate: bool,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    triggered_procs: Option<&status::HitProcs>,
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
) {
    // Q85 resumes on the next frame. Only the planar formation has static neighbours.
    let posed = params.scene_3d.as_ref().map(|scene| {
        let host = &bodies[source];
        let origin = scene.body_aabb_center_posed(source, displacement::live_offset(host, t),
            displacement::active_pose(host, t));
        (scene, origin)
    });
    let planar = posed.is_none().then(|| geometry.echo_recipients(source));
    let count = planar.map_or(bodies.len(), <[usize]>::len);
    if count == 0 { return; }
    let mut echo = EchoInputs::for_group(status_vector, shares, active, params, t, w);
    let share = share * crate::data::abilities::irradiate_multiplier_at(&params.abilities_now(), t);
    // P5 DoRadialAttack copies eventDamageData:GetProcCount(0..12) verbatim as forced procs
    // onto every recipient with radial.procChance = 0 (zero per-recipient proc RNG draws).
    let copied_procs: Option<status::HitProcs> = triggered_procs.map(|tp| {
        let mut out = status::HitProcs::default();
        for &dt in tp.iter() {
            if !matches!(
                dt,
                DamageType::Void
                    | DamageType::Tau
                    | DamageType::TauImpact
                    | DamageType::TauPuncture
                    | DamageType::TauSlash
                    | DamageType::True
                    | DamageType::Cinematic
            ) {
                out.push(dt);
            }
        }
        out
    });
    let mut shared = None;
    let mut last_draw = None;
    for index in 0..count {
        let b = planar.map_or(index, |row| row[index]);
        if b == source { continue; }
        let Some(foe) = bodies.get_mut(b) else { break };
        if foe.fallen || foe.state.phase != Phase::Physical { continue; }
        if let Some((scene, origin)) = posed {
            let radius = params.arcane.echo_radius_m;
            if scene.distance_if_near_posed(origin, b, displacement::live_offset(foe, t),
                displacement::active_pose(foe, t), radius) > radius { continue; }
        }
        let Some(spec) = params.body(b) else { continue };
        let (crit_tier, crit_multiplier, attrition) = match status_vector.echo {
            Some(hit) => {
                let tier = upgrade_crit_tier(roll_crit_tier(hit.chance, &mut d.extra),
                    active.crit_tier_upgrade_chance, &mut d.extra);
                let cd = hit.crit_damage + foe.debuffs.cold_cd_bonus(t);
                (tier, crate::rules::critical::factor(tier, cd as f32) as f64,
                    noncrit_mult(active.noncrit_bonus, tier, &mut d.extra))
            }
            None => (0, 1., 1.),
        };
        let chance = foe.debuffs.received_proc_chance(status_chance, t);
        let handlers = foe.state.proc_handlers;
        if !propagate {
            echo.shared_procs = Some(status::HitProcs::default());
        } else if let Some(copied) = copied_procs.as_ref() {
            echo.shared_procs = Some(copied.clone());
        } else if echo.draw.is_none() || last_draw != Some((chance, handlers)) {
            let mut replay;
            let rng = if let Some(start) = shared {
                replay = start;
                &mut replay
            } else {
                shared = Some(d.status);
                &mut d.status
            };
            echo.shared_procs = Some(match &mut echo.draw {
                Some(draw) => draw.hit_procs(forced, chance, handlers, rng),
                None => status::procs_for_hit(forced, chance,
                    &status_vector.for_target(active, spec.params, &foe.state), handlers, rng),
            });
            last_draw = Some((chance, handlers));
        }
        let inst = crate::rules::chain::Instance {
            target: b,
            share,
            multishot: false,
            headshot: false,
            part_factor: 1.0,
            status_part_factor: 1.0,
            status_landing: 1.0,
        };
        spread_hit(
            seat,
            w,
            &inst,
            foe,
            &spec,
            raw_per_bucket * crit_multiplier * attrition,
            shares,
            crit_multiplier,
            crit_tier,
            attrition,
            modded_base,
            if propagate && copied_procs.is_none() { status_chance } else { 0. },
            forced,
            status_vector,
            params,
            active,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            SpreadBy::Echo,
            false,
            false,
            active.co_base,
            Some(&mut echo),
        );
    }
}

/// TENDRILS — the fourth way a shot reaches a body, and the only one that is
/// not a spread at all: they are EXTRA BEAMS.
///
/// The Ocucor grows one per kill up to four, and the COUNT is modelled because
/// a mod reads it (Sentient Surge). Against ONE target their damage is worth
/// nothing: *"Tendrils homing in on the main beam's target are only COSMETIC,
/// and don't deal any additional damage or status effects"*, and every tendril
/// homes on the one body.
///
/// A FORMATION IS WHERE THEY BECOME REAL. Each locks a body that is NOT the
/// beam's, and *"their base damage equals the primary beam's, and they roll
/// their own crits and status"* — a full instance each. WHAT PICKS THE BODY:
/// *"home-in on enemies close to the targeting reticle"*, within `acquire_deg`
/// and `range_m`, nearest by ANGLE rather than distance, and one body per
/// tendril — a tendril locking an already-locked body is the cosmetic case
/// again.
///
/// NOT PER PELLET. A tendril is its own beam, so it fires once for the shot
/// however many pellets the main beam put out.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_tendrils(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    geometry: &SpreadGeometry<'_>,
    struck: &[usize],
    live: u32,
    raw_per_bucket: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    target_ramp_ctx: Option<TargetRampCtx>,
    target_ramps: &mut Vec<TargetRamp>,
) {
    if live == 0 || params.tendril_max == 0 {
        return;
    }
    let candidates = geometry.tendril_candidates();
    if candidates.is_empty() {
        return;
    }
    let bodies_len = bodies.len();
    let mut group = EchoInputs::for_group(status_vector, shares, active, params, t, w);
    let mut taken = 0usize;
    let limit = live as usize;
    // …AND THE BEAM'S OWN TARGET IS NOT ONE OF THEM: "Tendrils homing in on the
    // main beam's target are only COSMETIC, and don't deal any additional
    // damage or status effects". Index 0 is that body.
    for &cand in candidates {
        let b = cand as usize;
        if params.respawn_cooldown_seconds > 0.0 {
            if struck.contains(&b) || bodies[b].fallen || bodies[b].state.phase != Phase::Physical {
                continue;
            }
        } else if b == 0 {
            continue;
        }
        if taken >= limit {
            break;
        }
        taken += 1;
        let Some(spec) = params.body(b) else { continue };
        let inst = crate::rules::chain::Instance {
            target: b,
            // A WHOLE BEAM, not a share of one.
            share: 1.0,
            // Active tendrils scale with weapon multishot.
            multishot: true,
            // …and it lands on a body, never a head.
            headshot: false,
            part_factor: 1.0,
            status_part_factor: 1.0,
            status_landing: 1.0,
        };
        let foe = &mut bodies[b];
        if foe.fallen {
            continue;
        }
        let ramp_ratio = match target_ramp_ctx {
            Some(ctx) => ctx.ratio(target_ramps, bodies_len, b, foe.state.generation, t),
            None => 1.0,
        };
        spread_hit(
            seat,
            w,
            &inst,
            foe,
            &spec,
            raw_per_bucket * ramp_ratio,
            shares,
            crit_multiplier,
            crit_tier,
            attrition,
            modded_base * ramp_ratio,
            status_chance,
            forced,
            status_vector,
            params,
            active,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            SpreadBy::Tendril,
            false,
            true,
            active.co_base,
            Some(&mut group),
        );
    }
}

/// Returns the number of plain hits on neighbors. Separate spatial arrivals
/// evaluate their own hit triggers in the pellet path.
///
/// The chain's sibling and the simpler of the two: a blast has no path and no
/// hops, so every body the sphere catches takes one instance at its own
/// falloff. THE THREE BLAST RULES DECIDE ALL OF IT (`engine::space`): it goes
/// off on the aimed body's SURFACE, any body touching the sphere is caught, and
/// each one's falloff reads its own NEAREST point.
///
/// NO HEADSHOT AND NO MULTISHOT for anything but the body the pellet struck —
/// an explosion lands on a body rather than a head, and a radial takes
/// multishot only where its own spec says so.
///
/// THE EPICENTRE IS ON THE AIM LINE, exact for a pellet that hit and an
/// assumption for one that missed: a missed pellet's blast goes off
/// `aim_offset` metres to one SIDE, and nothing draws which side. Putting it on
/// the line is the only choice that invents nothing.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_blast(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    // WHERE THE ROUND WENT OFF, decided by the caller from the pellet's own
    // deviation — not assumed to be the aimed body's surface, which is what it
    // was until 2026-08-19 and the whole of the bug this signature ends.
    det: crate::rules::space::Detonation,
    skip_body: usize,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    rad: &crate::build::loadout::ResolvedRadial,
    // The aimed hit with its own CO bucket AND its own falloff divided back
    // out, so each body can multiply in its own of both.
    raw_per_bucket_per_falloff: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
) -> usize {
    blast_at_ex(
        seat,
        w,
        det,
        Some(skip_body),
        bodies,
        params,
        active,
        rad,
        raw_per_bucket_per_falloff,
        shares,
        crit_multiplier,
        crit_tier,
        attrition,
        modded_base,
        status_chance,
        forced,
        status_vector,
        gal,
        arc,
        r,
        rec,
        d,
        t,
        SpreadBy::Blast,
    )
}

/// [`spread_from_blast`] AT AN EPICENTRE OF ITS OWN.
///
/// The aimed body's explosion goes off on its surface and that is the only
/// place a blast happened until a projectile started BOUNCING: a ricochet
/// explodes wherever it landed, which is another body entirely. Same rules from
/// there — any body touching the sphere is caught, each reads its own falloff.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn blast_at(
    seat: Seat,
    w: &mut CardWindows,
    det: crate::rules::space::Detonation,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    rad: &crate::build::loadout::ResolvedRadial,
    raw_per_bucket_per_falloff: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    by: SpreadBy,
) {
    blast_at_ex(
        seat,
        w,
        det,
        Some(0),
        bodies,
        params,
        active,
        rad,
        raw_per_bucket_per_falloff,
        shares,
        crit_multiplier,
        crit_tier,
        attrition,
        modded_base,
        status_chance,
        forced,
        status_vector,
        gal,
        arc,
        r,
        rec,
        d,
        t,
        by,
    );
}

#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn blast_at_ex(
    seat: Seat,
    w: &mut CardWindows,
    det: crate::rules::space::Detonation,
    skip_body: Option<usize>,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    rad: &crate::build::loadout::ResolvedRadial,
    raw_per_bucket_per_falloff: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    by: SpreadBy,
) -> usize {
    if bodies.len() <= 1 {
        return 0;
    }
    let mut plain_hits = 0;
    let mut group: Option<EchoInputs<'_>> = None;
    for (b, foe) in bodies.iter_mut().enumerate() {
        if skip_body == Some(b) {
            continue;
        }
        let Some(spec) = params.body(b) else { continue };
        // THREE DIMENSIONS: the floor gap and how far over or under the shot
        // went are legs of the same triangle, and a pellet that sailed above
        // the crowd is genuinely farther from every one of them.
        let distance = if let Some(scene) = params.scene_3d.as_ref().filter(|_| active.uses_melee_volume() || rad.fixed_damage) {
            if foe.debuffs.displacement.is_some() {
                let world = scene.input().player.world.0;
                let origin = crate::rules::geometry::Vec3([det.at.x, world[7] + det.height_m, det.at.y]);
                super::displacement::radial_distance(foe, scene, b, origin, t)
            } else {
                scene.melee_blast_distance(det, b)
            }
        } else {
            let distance = det.distance_to(super::displacement::live_floor_at(foe, spec.at, t));
            if !crate::rules::space::caught_by_blast(distance, rad.radius_m) {
                continue;
            }
            crate::rules::space::blast_reach(distance)
        };
        let share = rad.falloff_at(distance);
        if share <= 0.0 {
            continue;
        }
        if rad.blast_kind == crate::model::BlastKind::Slam && active.shockwave.is_some_and(|wave| wave.shatters_glass) {
            arc.shatter_glass(seat, foe, b, params, t);
        }
        let inst = crate::rules::chain::Instance {
            target: b,
            share,
            multishot: false,
            headshot: false,
            part_factor: 1.0,
            status_part_factor: 1.0,
            status_landing: 1.0,
        };
        let grp = match &mut group {
            Some(g) => g,
            None => {
                let mut g = EchoInputs::for_group(status_vector, shares, active, params, t, w);
                g.fixed_damage = rad.fixed_damage;
                g.blast_origin = Some([det.at.x as f32, det.height_m as f32, det.at.y as f32]);
                group.insert(g)
            }
        };
        let landed = spread_hit(
            seat,
            w,
            &inst,
            foe,
            &spec,
            raw_per_bucket_per_falloff,
            shares,
            crit_multiplier,
            crit_tier,
            attrition,
            modded_base,
            status_chance,
            forced,
            status_vector,
            params,
            active,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            by,
            rad.blast_kind == crate::model::BlastKind::InFlight,
            rad.takes_co_on(false),
            rad.co_base,
            Some(grp),
        );
        plain_hits += usize::from(landed.plain_blast);
        if !foe.fallen {
            apply_independent_forced(
                rad.forced_procs,
                foe,
                b,
                params.scene_3d.as_deref(),
                t,
                params.status_duration_multiplier,
            );
        }
    }
    plain_hits
}

/// RESOLVE THE SHOT'S CHAIN AND LAND EVERY INSTANCE THAT IS NOT THE AIMED
/// BODY'S OWN.
///
/// `multishot_half` splits the work the way the wiki splits the mod:
///
///   · `true` — the instances launched from the body the BEAM struck. Called
///     from inside the pellet loop, so they fire once per landing pellet, which
///     is what "only targets directly hit by the beam benefit" means for a
///     merged beam whose multishot IS its pellet count.
///   · `false` — everything launched from a body the RADIUS caught. Called once
///     for the shot, because *"beams chaining from targets that were in the
///     damage radius but not directly struck by the initial beam itself will
///     also not benefit from multishot"*.
///
/// The aimed body's own instance is skipped in both passes: it already took the
/// hit through the ordinary path, and the splash is not a second instance.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_from_seeds(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — this instance's statuses are settled here.
    w: &mut CardWindows,
    bodies: &mut [Body],
    params: &FightParams,
    active: &FightParams,
    beam: crate::model::BeamGeometry,
    raw_per_bucket: f64,
    shares: TypeShares,
    crit_multiplier: f64,
    crit_tier: u32,
    attrition: f64,
    modded_base: f64,
    status_chance: f64,
    forced: &[DamageType],
    status_vector: &TargetComposition,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    layout: Option<&crate::rules::chain::Layout>,
    cached_chains: Option<&[crate::rules::chain::Instance]>,
    multishot_half: bool,
    // EVERY BODY THE BEAM STRUCK, in ray order — one of them ordinarily, more
    // with punch through, and EMPTY when it struck the floor. It decides who
    // may headshot and who carries multishot, and nothing else.
    struck: &[usize],
    target_ramp_ctx: Option<TargetRampCtx>,
    target_ramps: &mut Vec<TargetRamp>,
) {
    let bodies_len = bodies.len();
    if let Some(cached) = cached_chains {
        if cached.is_empty() {
            return;
        }
        let mut group = EchoInputs::for_group(status_vector, shares, active, params, t, w);
        for inst in cached {
            let Some(spec) = params.body(inst.target) else { continue };
            let foe = &mut bodies[inst.target];
            if foe.fallen {
                continue;
            }
            let ramp_ratio = match target_ramp_ctx {
                Some(ctx) => ctx.ratio(target_ramps, bodies_len, inst.target, foe.state.generation, t),
                None => 1.0,
            };
            spread_hit(
                seat,
                w,
                inst,
                foe,
                &spec,
                raw_per_bucket * ramp_ratio,
                shares,
                crit_multiplier,
                crit_tier,
                attrition,
                modded_base * ramp_ratio,
                status_chance,
                forced,
                status_vector,
                params,
                active,
                gal,
                arc,
                r,
                rec,
                d,
                t,
                SpreadBy::Chain,
                false,
                true,
                active.co_base,
                Some(&mut group),
            );
        }
        return;
    }
    let spec = crate::rules::chain::Spec {
        hops: beam.chain_hops,
        range_m: beam.chain_range_m,
        falloff: beam.chain_damage_per_hop,
        compounds: beam.chain_compounds,
        branching: beam.chain_branching,
    };
    // FROM THE PRECOMPUTED LAYOUT. Nothing in this arena moves, so which body
    // the sphere catches and which body is nearest to which are constants —
    // asked once per engagement instead of once per landing pellet. On a 19x19
    // grid the scan was ~11,000 distance computations a pellet to reach the
    // same thirteen bodies a 7x7 reaches. `resolve_in` answers instance for
    // instance what `resolve` does (`a_layout_answers_exactly_what_the_scan_does`),
    // which is what makes this an optimisation rather than a model change.
    let landed = match layout {
        Some(layout) => crate::rules::chain::resolve_in(layout, params.body_count(), struck, spec),
        // No layout means no formation — the one-body fight, where the chain
        // has nowhere to go and the old path is as cheap as anything.
        None => {
            let body_at = params.body_positions();
            crate::rules::chain::resolve(
                &body_at,
                struck,
                crate::rules::chain::Splash {
                    at: match (struck.first(), params.aim_at) {
                        (Some(_), _) => {
                            crate::rules::space::detonation_point(params.target_at, params.player_at)
                        }
                        (None, Some(a)) => a,
                        (None, None) => params.target_at,
                    },
                    radius_m: beam.damage_radius_m,
                },
                spec,
            )
        }
    };
    let mut group: Option<EchoInputs<'_>> = None;
    for inst in &landed {
        if inst.multishot != multishot_half || inst.target == 0 {
            continue;
        }
        let Some(spec) = params.body(inst.target) else { continue };
        let foe = &mut bodies[inst.target];
        if foe.fallen {
            continue;
        }
        let ramp_ratio = match target_ramp_ctx {
            Some(ctx) => ctx.ratio(target_ramps, bodies_len, inst.target, foe.state.generation, t),
            None => 1.0,
        };
        let grp = match &mut group {
            Some(g) => g,
            None => group.insert(EchoInputs::for_group(status_vector, shares, active, params, t, w)),
        };
        spread_hit(
            seat,
            w,
            inst,
            foe,
            &spec,
            raw_per_bucket * ramp_ratio,
            shares,
            crit_multiplier,
            crit_tier,
            attrition,
            modded_base * ramp_ratio,
            status_chance,
            forced,
            status_vector,
            params,
            active,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            SpreadBy::Chain,
            false,
            true,
            active.co_base,
            Some(grp),
        );
    }
}

/// FIRE A SYNDICATE RADIAL — 1000 of its element in 25 m, with a guaranteed
/// proc for five of the six.
///
/// A FLAT INSTANCE, like Cascadia Empowered's: the build does not scale it. No
/// damage mods, no crit, no multishot, no body part — the explosion is the
/// SYNDICATE's, not the weapon's, and nothing on the card changes its size.
/// Faction bonuses and the target's own mitigation still apply, because those
/// are properties of what is being hit rather than of what is hitting it.
///
/// The 25 m radius is why this lands whole: the arena's only enemy is always
/// inside it.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn fire_syndicate_radial(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // WHOSE BLAST. A syndicate radial is the weapon's, so it is the seat's.
    sy: &crate::data::syndicates::SyndicateDef,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    // THE BODY THIS LANDS ON. Its pools and the statuses on them are
    // one thing, so they arrive as one.
    body: &mut Body,
    index: usize,
    foe: &Foe,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    rng: &mut Rng,
    at: f64,
) {
    let Body { state: target, debuffs, .. } = body;
    let status_damage = params.status_duration_multiplier;
    let mit = debuffs.mitigation(at, status_damage, params.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
    let amt = sy.damage * params.faction_at_time_for(at, foe);
    let mut breakdown = watching(rec);
    let settled = target.apply(
        amt,
        TypeShares::single(sy.element),
        false,
        at,
        foe,
        false,
        &mit,
        WeaponDamageRules { owner: seat, strip_armor: 0., ..params.weapon_damage_rules() },
        breakdown.as_mut(),
    );
    let (eff, killed, broke) = (settled.effective, settled.killed, settled.broken);
    r.sources.syndicate += eff;
    r.sources.syndicate_by_type[sy.element as usize] += eff;
    ledger::settle(
        r, rec, at, seat, index, || sy.element, PopKind::Arcane, breakdown.as_ref(), settled,
        Some(debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin: crate::record::Origin::Arcane,
            base: sy.damage,
            layers: mul_layers(sy.damage, &faction_layers_for(params, foe, at, DEPTH_HIT)),
            ..Instance::default()
        },
    );
    r.note_kills(u32::from(killed), at, params.drop_is_in_reach(target.at));
    if killed {
        debuffs.trap_mark = None;
        gal.bump_on_kill(params, at);
        arc.body_kill(seat, params, params, at, index, target.at, debuffs);
        debuffs.on_death(at, seat, None, foe);
        return;
    }
    if let Some(pool) = broke.filter(|_| !killed) {
        if push_break_proc(debuffs, seat, params, at, pool, params, foe,
            target, gal, arc, r, rec, rng, 0.0, index) {
            return;
        }
    }
    // GUARANTEED, for five of the six — Justice stuns instead of applying
    // Blast, the one place these effects differ in kind rather than in element.
    //
    // Through `settle_procs` like any other proc, with THIS instance as the
    // scale: a Gas cloud from a syndicate blast burns off the blast's own 1000,
    // not off the weapon's modified base, because the blast is what applied it.
    // The five whose procs are multipliers rather than DoTs (Viral, Corrosive,
    // Magnetic, Radiation) do not read that number at all.
    if !sy.guaranteed_status && target.overguard <= 0.0 && !killed {
        debuffs.stunned_until = debuffs.stunned_until.max(at + 3.0);
    }
    if sy.guaranteed_status {
        // Its own instance, like the field tick above.
        arc.next_instance();
        settle_procs(
            &[sy.element],
            seat,
            at,
            index,
            InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None,
                mb_live: sy.damage,
                crit_multiplier: 1.0,
                part_factor: 1.0,
                landing: ProcLanding::default(),
                attrition: 1.0,
                // A syndicate blast is 1000 of one element and "the build does
                // not scale it", so a Blast stack it applies detonates with no
                // elemental bracket behind it either.
                xh_bracket: 1.0,
                status_damage_live: 0.0,
            },
            debuffs,
            gal,
            arc,
            target,
            params,
            params,
            &mit,
            r,
            rec,
            rng,
            foe,
            DEPTH_PROC,
        );
    }
}

/// WHAT DISTANCE LEAVES OF THIS INSTANCE — the explosion's own ramp from its
/// epicentre, or the direct hit's falloff over the gap it flew.
#[wfsim_gas_macro::metered]
pub(super) fn falloff_factor(
    active: &FightParams,
    params: &FightParams,
    rad: Option<&crate::build::loadout::ResolvedRadial>,
    det: crate::rules::space::Detonation,
    gap_m: f64,
) -> f64 {
    match (rad, active.falloff) {
        // THE EXPLOSION reads the distance from its EPICENTRE to
        // the body's NEAREST POINT, not to its centre — a body
        // standing across a falloff gradient takes the best number
        // on it (`rules::space::blast_reach`,). Zero when
        // the pellet hit, and zero for anything the blast is
        // standing inside.
        (Some(r), _) => {
            let distance = params.scene_3d.as_ref().filter(|_| active.uses_melee_volume())
                .map_or_else(|| crate::rules::space::blast_reach(det.distance_to(params.target_at)),
                    |scene| scene.melee_blast_distance(det, 0));
            r.falloff_at(distance)
        }
        // THE DIRECT HIT reads the GAP, which IS the distance it
        // flew: a bullet vanishes at the surface it hits.
        (None, Some(f)) => f.factor(gap_m),
        (None, None) => 1.0,
    }
}

/// WHAT THE SHOT REACHED BEYOND THE BODY IT WAS AIMED AT — the tendrils and
/// the radius-caught chains, which are the shot's and not any pellet's, and
/// every other body's own status burning.
///
/// NOTHING TO DO WITHOUT A FORMATION, and the caller checks that rather than
/// this: every line here is a no-op on an empty one, and paying a call for
/// them on every shot of the single-target fight cost 3.4%.
///
/// ONCE PER SHOT, which is the multishot rule these two spreads are named by:
/// a tendril is an extra BEAM rather than a spread of this one, so it neither
/// takes the multishot nor fires per pellet.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn spread_beyond_the_target(
    // WHOSE ATTACK REACHED HERE. One strike, however far it travelled
    // and whatever it travelled through.
    seat: Seat,
    // See `process_ticks` — what is already burning reads the live windows.
    w: &mut CardWindows,
    params: &FightParams,
    active: &FightParams,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    t: f64,
    strike_spread: &Option<SpreadStrike>,
    beam_merge: f64,
    weakpoint_sc: f64,
    bodies: &mut [Body],
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    r: &mut RunResult,
    tendril_count: u32,
    chain_layout: Option<&crate::rules::chain::Layout>,
    chain_splash: Option<&[crate::rules::chain::Instance]>,
    geometry: &SpreadGeometry<'_>,
    struck: &[usize],
    target_ramp_ctx: Option<TargetRampCtx>,
    target_ramps: &mut Vec<TargetRamp>,
) {
    // Tendrils fire once per tick and scale with weapon multishot (`beam_merge`)
    // while only locking non-aimed bodies.
    if let (Some(s), false) = (&strike_spread, bodies.len() < 2) {
        spread_from_tendrils(
            seat,
            w,
            bodies,
            params,
            active,
            geometry,
            struck,
            tendril_count,
            s.raw_per_bucket * beam_merge,
            s.shares,
            s.crit_multiplier,
            s.crit_tier,
            s.attrition,
            s.modded_base * beam_merge,
            (s.status_chance - weakpoint_sc) * beam_merge + weakpoint_sc,
            &s.forced,
            &s.status_vector,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            target_ramp_ctx,
            target_ramps,
        );
    }
    // …AND THE RADIUS-CAUGHT SEEDS' CHAINS, ONCE FOR THE SHOT. The other
    // half of the multishot rule: "beams chaining from targets that were in
    // the damage radius but not directly struck by the initial beam itself
    // will also not benefit from multishot", so these fire here rather than
    // inside the pellet loop above.
    if let (Some(s), Some(beam), false) = (&strike_spread, active.beam, bodies.len() < 2) {
        spread_from_seeds(
            seat,
            w,
            bodies,
            params,
            active,
            beam,
            s.raw_per_bucket,
            s.shares,
            s.crit_multiplier,
            s.crit_tier,
            s.attrition,
            s.modded_base,
            s.status_chance,
            &s.forced,
            &s.status_vector,
            gal,
            arc,
            r,
            rec,
            d,
            t,
            chain_layout,
            chain_splash,
            false,
            // THE SAME STRUCK LIST the per-pellet half used — this pass
            // fires the seeds the RADIUS caught, and it tells them apart by
            // filtering on `multishot`, so it has to agree with that half
            // about who was struck directly.
            struck,
            target_ramp_ctx,
            target_ramps,
        );
    }

    // EVERY BODY'S STATUS BURNS, not just the aimed one's — see
    // `settle_crowd_ticks`, which the end of the engagement runs too.
    //
    // The PLAYER's buff state (`gal`, `arc`) is shared, which is right: a
    // kill is a kill whichever body it was.
    if params.arcane.echo_share > 0.0 {
        irradiate::drain_echoes(seat, w, bodies, params, active, geometry, gal, arc, r, rec, d, t);
    }
    settle_crowd_ticks(w, bodies, gal, arc, t + 1e-9, params, active, r, rec, &mut d.status);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formation::FoeSpec;
    use crate::rules::space::{Vec2, BODY_RADIUS_M};

    fn with_positions(params: &mut FightParams, positions: &[Vec2]) {
        for &at in positions {
            params.others.push(FoeSpec {
                id: String::new(),
                params: params.foe.clone(),
                body_parts: Vec::new(),
                at,
            });
        }
    }

    #[test]
    fn echo_rows_match_the_ordered_scan_from_every_origin() {
        let mut p = FightParams {
            player_at: Vec2::new(0.0, -20.0),
            target_at: Vec2::ORIGIN,
            ..FightParams::default()
        };
        p.arcane.echo_radius_m = 7.0;
        assert!(SpreadGeometry::new(&p).echo_recipients(0).is_empty());
        let edge = p.arcane.echo_radius_m + BODY_RADIUS_M + 1e-9;
        with_positions(&mut p, &[
            Vec2::new(-6.0, -BODY_RADIUS_M),
            Vec2::new(0.1, -BODY_RADIUS_M),
            Vec2::new(edge, -BODY_RADIUS_M),
            Vec2::new(edge.next_up(), -BODY_RADIUS_M),
            Vec2::ORIGIN,
            Vec2::new(-2.173, 3.819),
            Vec2::new(f64::NAN, 0.0),
        ]);
        let geometry = SpreadGeometry::new(&p);
        assert_eq!(geometry.echo_recipients(0), &[1, 2, 3, 5, 6]);
        let positions = p.body_positions();
        for (origin, &source) in positions.iter().enumerate().rev() {
            let at = detonation_point(source, p.player_at);
            let expected: Vec<_> = positions.iter().enumerate()
                .filter(|&(b, &pos)| b != origin && caught_by_blast(pos.distance(at), p.arcane.echo_radius_m))
                .map(|(b, _)| b)
                .collect();
            assert_eq!(geometry.echo_recipients(origin), expected.as_slice());
        }
        assert!(geometry.echo_recipients(positions.len()).is_empty());
    }

    #[test]
    fn tendril_candidates_keep_angle_ties_and_belong_to_the_mode() {
        let mut p = FightParams {
            player_at: Vec2::ORIGIN,
            target_at: Vec2::new(0.0, 5.0),
            tendril_acquire_deg: 30.0,
            tendril_range_m: 10.0,
            ..FightParams::default()
        };
        with_positions(&mut p, &[
            Vec2::new(0.0, 8.0),
            Vec2::new(0.0, 3.0),
            Vec2::new(1.0, 3.0),
            Vec2::new(0.0, 30.0),
        ]);
        let mut other = p.clone();
        other.aim_at = Some(Vec2::new(1.0, 3.0));
        let main = SpreadGeometry::new(&p);
        let alt = SpreadGeometry::new(&other);
        assert_eq!(main.tendril_candidates(), &[0, 1, 2, 3]);
        assert_eq!(alt.tendril_candidates().first(), Some(&3));
        assert_eq!(main.tendril_candidates(), &[0, 1, 2, 3]);
    }
}
