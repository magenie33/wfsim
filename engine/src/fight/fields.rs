use super::*;

/// One live LINGERING FIELD attached to the target — one entity per grenade
/// that stuck, since each multishot projectile is its own grenade and its own
/// cloud. `FieldStacking::Reresh` keeps this list at length 1.
#[derive(Debug, Clone, Copy)]
pub(super) struct FieldState {
    pub(super) attack: modular::Attack,
    pub(super) disc: Option<DiscClock>,
    pub(super) carrier: Option<(usize, u32)>,
    pub(super) corpse_motion: Option<super::displacement::CorpseMotion>,
    pub(super) attraction: Option<crate::model::AttractionField>,
    pub(super) attached_host: Option<(usize, u32)>,
    pub(super) evolution: bool,
    pub(super) co_host: Option<(usize, u32)>,
    pub(super) glass_recipient: Option<(usize, bool)>,
    /// An absolute lifetime for fields whose pulse speed can change in flight.
    pub(super) expires_at: Option<f64>,
    /// WHOSE CLOUD IT IS. A field outlives the pull that left it and burns
    /// whoever walks in, so it cannot ask who is firing now — it remembers.
    pub(super) owner: Seat,
    pub(super) next_tick: f64,
    pub(super) ticks_left: u32,
    /// The part AS RESOLVED BY THE FORM THAT SPAWNED IT. A cloud outlives a
    /// transmute, and only one form of a transform group has a field at all, so
    /// the field cannot be re-read from the active form.
    pub(super) part: crate::build::loadout::ResolvedLingering,
    /// Plentiful Mayhem: the independent damage multiplier the SPAWNING pellet
    /// carried (1.0 for the weapon's own projectile, 1+bonus for one multishot
    /// generated). Per field, because within one pull some grenades have it and
    /// some do not.
    pub(super) damage_multiplier: f64,
    /// Posed projectile contact. Planar fields use the aimed body's position.
    pub(super) center: Option<crate::rules::geometry::Vec3>,
}

/// The attacker-side buff state a FIELD tick reads, as of the most recent
/// shot.
///
/// The parts that MATTER are live, not snapshotted: Condition Overload and the
/// arcane runtime are both read at the tick itself (the CO catalog's Pox row is
/// explicit — "damage recalculates on every tick"). What this carries is the
/// MOD-side buffs whose state lives in the shot loop's locals — Galvanized
/// Scope's crit buff, Overwhelming Attrition's stacks — snapshotted at the
/// shot. At Torid's 1.5 shots/s that is under a second of staleness on buffs
/// measured in seconds; it is recorded here rather than hidden because it IS an
/// approximation.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct FieldCtx {
    pub(super) attack: modular::Attack,
    pub(super) direct_hit: bool,
    /// Declared area direct hits may take weak-point crit chance and headcrits.
    pub(super) weakpoint_direct: bool,
    pub(super) critical_head_direct: bool,
    /// True when a 3D radial blast's nearest ray-enabled HitProxy is `HEAD (1)`.
    pub(super) radial_head: bool,
    /// True when a 3D radial blast's nearest ray-enabled HitProxy is a weak point.
    pub(super) radial_weakpoint: bool,
    /// True when a 3D radial blast's nearest ray-enabled HitProxy is non-`HEAD`.
    pub(super) radial_non_head: bool,
    /// Attacker BuffBar flat crit chance — ABSOLUTE, lands on every part.
    pub(super) flat_crit: f64,
    /// Σ RELATIVE crit-chance bonuses from MOD buffs.
    pub(super) crit_chance_relative_mods: f64,
    /// Σ RELATIVE crit-damage bonuses from stacking buffs (Galvanized Steel).
    pub(super) crit_damage_relative_mods: f64,
    /// Σ live base-damage bucket additions from MOD/evolution buffs.
    pub(super) base_damage_add_mods: f64,
    /// WHAT A HEAD ON THIS FIGHT'S TARGET IS WORTH — the location multiplier
    /// with the whole additive headshot ladder folded on (M60: they ADD).
    ///
    /// Read by a field whose ticks can find a head at all (the Grimoire's orb;
    /// [`crate::build::loadout::ResolvedLingering::headshot_chance`]), and by nothing
    /// else — a cloud carries no body part.
    ///
    /// DELIBERATELY NOT the pellet loop's own copy of this ladder, which stays
    /// per PELLET: Lingering Judgement's window can open on a headshot in the
    /// middle of a pull, so the two are computed at different instants on
    /// purpose. Snapshotting it here is this struct's whole convention, and it
    /// is under a second of staleness for the same reason the crit buffs are.
    pub(super) head_factor: f64,    /// The same brackets over a 1x base: what an Electricity or Gas tick is
    /// worth when the field's hit found a head (`Dot::landing`).
    pub(super) head_landing: f64,
    /// Compounds final critical chance and critical multiplier from parent to child projectile.
    pub(super) compounds_crit: bool,
}

#[wfsim_gas_macro::metered]
pub(super) fn radial_part_flags_posed(
    scene: &crate::scene::Scene,
    params: &FightParams,
    center: crate::rules::geometry::Vec3,
    b: usize,
    offset: crate::rules::geometry::Vec3,
    pose: u8,
) -> (bool, bool, bool) {
    let (proxy, part) = scene.nearest_proxy_to_posed(center, b, offset, pose);
    let is_head = part == 1;
    let is_weakpoint = is_head
        || params
            .body(b)
            .and_then(|spec| spec.params.body_part_for_proxy(proxy, spec.body_parts))
            .is_some_and(|p| p.is_weak_point);
    (is_head, is_weakpoint, !is_head)
}

#[wfsim_gas_macro::metered]
impl FightParams {
    /// **WHAT THE PLAYER DID BEFORE THIS FIGHT** (`data::apl::Precombat`), read
    /// off the piles it opens on, so the list and the opening cannot disagree.
    /// A form the Alternate Fire toggle enters opens the list with the switch.
    ///
    /// A cycle's base form carries its own.
    pub fn precombat(&self) -> Vec<crate::data::apl::Precombat> {
        use crate::data::apl::{PreAction, Precombat};
        let mut out = Vec::new();
        if self.alt_fire_toggles {
            out.push(Precombat { action: PreAction::SwitchMode { form: self.form.id() }, until: None });
        }
        let until = |id: &str, n: u32| Some((id.to_string(), n));
        let own = |p: &FightParams, out: &mut Vec<Precombat>| {
            for b in p.stacking_buffs.iter().filter(|b| b.precombat && b.initial_stacks > 0) {
                if let Some(action) = Precombat::earning(b.trigger) {
                    let line = Precombat { action, until: until(b.id, b.initial_stacks) };
                    if !out.contains(&line) {
                        out.push(line);
                    }
                }
            }
        };
        own(self, &mut out);
        if let Some(c) = self.cycle.as_ref() {
            own(&c.base_form, &mut out);
        }
        out
    }

    /// **THE ACTION PRIORITY LIST THIS FIGHT RUNS** — the player's inserted
    /// rules above the fight's own half (`data::apl::for_fight`).
    ///
    /// COMPOSED, NEVER STORED. The fight's half turns on one fact this struct
    /// already carries — whether there is a cycle to decide — and a stored copy
    /// is the second source that would disagree with it.
    pub fn apl(&self) -> crate::data::apl::Apl {
        let single = self.cycle.as_ref().filter(|c| c.ends == crate::fight::Ends::SingleShot);
        let firing = single.map_or(self, |c| &c.base_form);
        crate::data::apl::for_fight(
            &self.apl_inserted,
            &crate::data::apl::Shape {
                // A MODE THE TOGGLE PUT THE WEAPON IN IS FIRED ON THE TRIGGER;
                // the toggle itself was pressed before the fight.
                attack: if firing.alt_fire_toggles {
                    crate::data::apl::Action::Shoot
                } else {
                    crate::data::apl::Action::firing(firing.form)
                },
                has_cycle: self.cycle.is_some() && single.is_none(),
                // THE SAME TWO GUARDS THE SWING READS (`fight::melee`): a form
                // that spends combo pays the flash the other way, and a weapon
                // with no heavy attack has nothing to convert into.
                tennokai_heavy: self.tennokai.enabled
                    && !self.spends_combo
                    && (self.heavy.is_some()
                        || (self.form.is_throw()
                            && self
                                .radial
                                .as_ref()
                                .is_some_and(|r| r.blast_kind == crate::model::BlastKind::InFlight))),
                manual_detonate: self.max_live_projectiles.is_some(),
            },
        )
    }

    /// A TOME'S CYCLE: fire the weapon, fill the meter, throw an orb, carry on.
    ///
    /// The params are the BASE form's — a Tome shoots its primary fire the
    /// whole engagement and never leaves it — with the other form's ORB and
    /// METER laid on top. There is no transformation and no second magazine,
    /// which is what makes this a constructor rather than a second
    /// [`IncarnonCycle`]: the orb is an ENTITY you throw, not a form you enter,
    /// so nothing about the shot loop has to switch.
    ///
    /// That is the whole cycle. The meter's three terms (a second a second, a
    /// second per landing pellet, ten a secondary ammo pickup) are read in the
    /// run loop, and every one of them is a thing the BASE form is doing —
    /// which is why they only ever pay here and not in `transformed`.
    pub fn tome_cycle_from_panels(
        base: &crate::build::loadout::ResolvedPanel,
        orb_form: &crate::build::loadout::ResolvedPanel,
        arena: &crate::arena::Arena,
        arcane: &crate::data::arcanes::ArcaneFx,
    ) -> Self {
        let mut d = Self::from_panel(base, arena, arcane);
        let thrown = Self::from_panel(orb_form, arena, arcane);
        d.meter = orb_form.meter;
        d.orb = thrown.orb;
        d.orb_strike = thrown.orb_strike;
        d.orb_blast = thrown.orb_blast;
        // THE BASE FORM'S OWN AIM IS LEFT ALONE. You POINT a Tome's primary
        // fire, so its pellets follow the scenario's headshot_pct; the orb does
        // not, and its strikes read the chance carried on the orb itself. One
        // field could not hold both answers, which is why that one lives on
        // `ResolvedOrb` rather than beside this.
        d
    }
}

/// Number of scheduled ticks within a lingering field's lifetime.
#[wfsim_gas_macro::metered]
pub(super) fn lingering_tick_count(part: &crate::build::loadout::ResolvedLingering) -> u32 {
    if part.first_tick_delay_seconds <= 0.0 {
        return (part.duration_seconds * part.tick_rate).round() as u32;
    }
    if part.first_tick_delay_seconds >= part.duration_seconds - 1e-9 {
        return 0;
    }
    (((part.duration_seconds - part.first_tick_delay_seconds) * part.tick_rate) + 1e-9).floor() as u32 + 1
}

/// ONE tick of a lingering field, resolved as a full damage INSTANCE — returns
/// whether it killed the target. MECHANICS §7 "Lingering damage FIELDS".
///
/// It follows the radial's rules — no body-part multiplier and no crit-headshot
/// fold-in ("Explosion has a headshot multiplier of 1x and cannot trigger
/// headshot conditions"), its own crit roll ("…the Torid's gas cloud not
/// allowing for criticals" was a fixed BUG), its own status draw ("Toxin clouds
/// can proc Hunter Munitions on each tick of damage") — and adds the one thing
/// a field has that a radial does not: it TAKES Condition Overload, on the
/// attached target, which a single-target arena always is.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn field_tick(
    w: &CardWindows,
    owner: Seat,
    f: &crate::build::loadout::ResolvedLingering,
    damage_multiplier: f64,
    at: f64,
    ctx: &FieldCtx,
    body: &mut Body,
    body_index: usize,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    foe: &Foe,
    origin: crate::record::Origin,
    head_chance: Option<f64>,
    is_blast: bool,
) -> bool {
    field_tick_seeded(
        w, owner, f, damage_multiplier, at, ctx, body, body_index, gal, arc, params, active, r, rec, d,
        foe, origin, head_chance, is_blast, None,
    ).killed
}

pub(super) struct FieldOutcome {
    pub(super) killed: bool,
    pub(super) crit_tier: u32,
}

/// WHAT A TIMED INSTANCE LEFT FOR MELEE INFLUENCE — the statuses it rolled,
/// each with its share of the instance, and the scale they were settled at.
/// Only a spectral dagger asks for one (`fight::daggers`).
#[derive(Debug, Clone, Default)]
pub(super) struct InfluenceSeed {
    /// The ROLLED statuses Influence may carry, forced ones left out: *"Forced
    /// cold procs will not be spread"*.
    pub(super) carried: Vec<(DamageType, f64)>,
    pub(super) scale: Option<InstanceScale>,
    /// Did it land an Electricity status — what opens the window.
    pub(super) electricity: bool,
}

/// [`field_tick`], and when `seed` is given, what it left for Melee Influence.
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn field_tick_seeded(
    w: &CardWindows,
    // WHOSE CLOUD — carried from the [`FieldState`] rather than assumed, for
    // the same reason the state holds it: this tick can be long after the
    // pull that left it, and long after whoever left it stopped firing.
    owner: Seat,
    f: &crate::build::loadout::ResolvedLingering,
    // Plentiful Mayhem's independent multiplier, carried from the grenade that
    // left this cloud (1.0 = the weapon's own projectile, or no such perk).
    damage_multiplier: f64,
    at: f64,
    ctx: &FieldCtx,
    // THE BODY THIS LANDS ON. Its pools and the statuses on them are
    // one thing, so they arrive as one.
    body: &mut Body,
    // …AND ITS NUMBER in the fight's numbering, which is who the ledger books it
    // to. A number and the body it names arrive together or a splash on a
    // neighbour is booked to the aimed one.
    body_index: usize,
    gal: &mut GalStacks,
    arc: &mut ArcRuntime,
    params: &FightParams,
    active: &FightParams,
    r: &mut RunResult,
    rec: &mut crate::record::Record,
    d: &mut crate::rules::rng::Draws,
    // WHICH BODY THIS BURNS — `params.foe` until a cloud could stand over
    // more than one. Its pools, its stack caps, its immunities.
    foe: &Foe,
    // WHICH MECHANISM PRODUCED IT. The arithmetic of a damage instance on a
    // clock of its own is the same for a cloud's tick and a deployed orb's
    // strike, so the two share this function; the RECORD must still say which,
    // because they are different mechanics and a reader laying the panel beside
    // the game needs to tell them apart.
    origin: crate::record::Origin,
    // WHERE IT MAY LAND. `None` is a cloud, which is an area and finds no body
    // part at all; a chance is an unaimed strike's, and it takes no draw unless
    // it is stated — which is what keeps every existing field's dice where they
    // were.
    head_chance: Option<f64>,
    // …AND WHICH METER IT GOES IN. An orb ends its fuse in an EXPLOSION, and an
    // explosion belongs in the radial bucket wherever it was fired from — a
    // reader looking for what the blast was worth must not have to know that
    // this engine happens to settle it through the same function a cloud's tick
    // goes through.
    is_blast: bool,
    seed: Option<&mut InfluenceSeed>,
) -> FieldOutcome {
    let Body { state: target, debuffs, .. } = body;
    // MELEE CAREEN reaches a spectral dagger, and a melee weapon's only timed
    // parts are its daggers.
    let residual = matches!(ctx.attack, modular::Attack::Snare | modular::Attack::Pod { .. } | modular::Attack::Residual | modular::Attack::Shockwave | modular::Attack::Suspend(_));
    let independent = residual || ctx.attack == modular::Attack::Discharge || matches!(ctx.attack, modular::Attack::Oversphere { .. });
    let fixed = independent || ctx.attack == modular::Attack::Force;
    let careen = if fixed { 1. } else { careen_factor(params, debuffs, at) };
    let status_damage = params.status_duration_multiplier;
    let mit = debuffs.mitigation(at, status_damage, params.armor_strip_per_puncture, params.squad.enemy_armor_multiplier);
    // The field is its own attack part, so the ability elements are sized off
    // ITS ModifiedBase — same rule as the explosion's.
    let qvec = if independent { f.damage } else {
        params.with_live_elements(f.damage.quantized_against(f.modified_base), f.modified_base, at, w)
    };
    let status_vector = qvec;
    let qtotal = qvec.total();
    let shares = TypeShares::of(&qvec);

    // WHERE THIS TICK LANDED. A CLOUD lands nowhere — it is an area, and the
    // radial's rule holds for it: *"Explosion has a headshot multiplier of 1x
    // and cannot trigger headshot conditions"*. That is every field in the
    // roster but one, and it takes NO draw, which is what keeps their dice
    // exactly where they were.
    //
    // The Grimoire's orb is the other kind. The wiki says outright that its
    // strikes find weak points — *"The strikes and the forced Electricity proc
    // can hit weakspots"* — so a strike picks a body part through the same
    // helper an unaimed shot does, and everything below treats it as that part.
    //
    // THE CHANCE IS AN ARGUMENT, not `active.unaimed_headshot_chance`, because in a
    // TOME'S CYCLE the two disagree on purpose: you POINT the primary fire, so
    // its pellets follow the scenario's aim, and the orb you threw picks its
    // own body. One field on the params could hold one of those answers.
    let part = head_chance.map(|c| unaimed_part(&params.body_parts, c, &mut d.spine));

    // Crit: the field's OWN base stats. Relative bonuses scale its base,
    // absolute ones land flat (MECHANICS §7).
    // Critical Mutation's pile is a global buff, the reload grenade's too (M107).
    let (bf_cc_rel, bf_cd_rel) = match params.tenno.biting_frost {
        Some(pair) if debuffs.frozen_until.is_some_and(|e| e > at) => pair,
        _ => (0.0, 0.0),
    };
    let crit_chance_relative = ctx.crit_chance_relative_mods
        + arc.chipflip_cc(params, at)
        + params.arcane.crit_chance_relative
        + if at < arc.darkshot_until { params.arcane.darkshot_crit_chance } else { 0.0 }
        + gal.mutation.bonus
        + bf_cc_rel;
    let relative = crit_chance_relative + if ctx.weakpoint_direct || ctx.radial_head || ctx.radial_weakpoint {
        active.weakpoint_crit_chance_relative + params.arcane.weakpoint_crit_chance_relative
    } else { 0.0 };
    let flat = ctx.flat_crit + if ctx.direct_hit { WEAKENED_FLAT_CC_PER_STACK * debuffs.weakened_active(at) as f64 } else { 0.0 };
    let cc = f.critical_inputs.map_or_else(
        || f.crit_chance + f.base_crit_chance * relative + flat,
        |inputs| inputs.chance(relative, flat),
    );
    let cc = if ctx.compounds_crit { 2.0 * cc } else { cc };
    let tier = if fixed { 0 } else {
        upgrade_crit_tier(roll_crit_tier(cc, &mut d.spine), active.crit_tier_upgrade_chance, &mut d.spine)
    };
    let crit_damage_relative = arc.total(&params.arcane.buffs, ArcGrant::CritDamage, at)
        + arc.chipflip_cd(params, at)
        + arc.cd_bonus(active, at)
        + gal.mutation.bonus
        + ctx.crit_damage_relative_mods
        + params.arcane.crit_damage_relative
        + bf_cd_rel;
    // Ordinary area damage excludes Cold and Puncture. Declared area direct
    // hits take their direct-hit bonuses (Stug, M127); GunCO is a separate gate.
    let flat_damage = if ctx.direct_hit { debuffs.cold_cd_bonus(at) } else { 0.0 }
        + crate::data::abilities::final_crit_damage_at(&params.abilities_now(), at);
    let cd = f.critical_inputs.map_or_else(
        || f.crit_damage + f.base_crit_damage * crit_damage_relative + flat_damage,
        |inputs| inputs.damage(cc, crit_damage_relative, flat_damage),
    );
    let cd = if ctx.compounds_crit { 2.0 * cd } else { cd };
    // …AND THE CRIT-HEADSHOT FOLD-IN, on a tick that found an eligible head.
    // No exception is invented for it: a strike that can hit a weak point is a
    // hit on a weak point, and `Critical_Hit` §Critical Headshots is the rule
    // for one. A cloud never reaches this, because a cloud has no part.
    let cd = match part {
        Some(p) if p.is_head && p.crit_bonus && p.multiplier > 1.0 => 2.0 * cd,
        _ if ctx.critical_head_direct => 2.0 * cd,
        _ => cd,
    };
    let crit_multiplier = crate::rules::critical::factor(tier, cd as f32) as f64;

    // Damage buckets: the same live base-damage additions the direct hit reads,
    // then the GunCO bracket off the target's CURRENT status count.
    let base_damage = active.base_damage_bonus;
    // …NONE OF WHICH REACHES A PART THAT MELEE DAMAGE BONUSES DO NOT (the
    // spectral dagger): on a melee weapon every live term here is one.
    let arcane_base_damage = if f.excludes_live_base_damage {
        0.0
    } else {
        (if active.melee_damage_mods_apply { arc.total(&params.arcane.buffs, ArcGrant::BaseDamage, at) } else { 0.0 })
            + ctx.base_damage_add_mods
            + if f.heavy_damage_mods_apply { heavy_attack_base_damage(active, false, arc, at) } else { 0.0 }
            + arc.rage_bonus(at)
    };
    let arc_ratio = if f.excludes_live_base_damage { 1. } else {
        (1.0 + base_damage + arcane_base_damage) / (1.0 + base_damage)
    };
    // CO on an AoE part is the EXCEPTION, not the default. What the mods say is
    // direct hits only — which is why the radial path never takes it — and the
    // Torid's cloud is an anomaly the CO catalog gives its own row: in theory
    // an AoE would not get it, and DE let this one. So the field takes CO only
    // where the weapon declares it; otherwise it gets
    // the same bracket the radial does.
    let behavior = f.co_behavior.unwrap_or(active.co_behavior);
    let (bucket, co_share) = if f.takes_condition_overload {
        // A FIELD keeps the direct hit's base fraction unless it states its own:
        // the CO catalog puts the Torid's cloud on the same base as its main fire.
        // A FIELD TICK carries no half-health term: the bonus is a DIRECT-hit
        // bonus like CO itself, and nothing in the catalog says otherwise.
        let co_base = f.co_base.unwrap_or_else(|| active.co_base.borrowed_for(crate::model::CoStage::Field));
        let g = gunco_bucket(params, active, debuffs, gal, at, base_damage, arcane_base_damage, arc_ratio, 0.0,
            co_base, crate::model::CoStage::Field, behavior, f.co_status_types);
        (g.bucket, g.co_share)
    } else {
        (arc_ratio, 0.0)
    };
    // PRIMARY COMPRESSION, where it reaches the part, stands where it does on
    // the direct hit: its own factor, which an Adding CO term escapes.
    let compression = if f.takes_compression {
        beside_adding_co(active.compression_multiplier, co_share, behavior)
    } else {
        1.0
    };
    let mb_live = f.modified_base * bucket
        * if ctx.attack == modular::Attack::Discharge { damage_multiplier } else { 1. };

    // WHAT THE PART IS WORTH — the head ladder as of this shot (`FieldCtx`), or
    // the part's own multiplier, or 1.0 for a field with no part at all.
    let part_factor = match part {
        Some(p) if p.is_head => ctx.head_factor,
        Some(p) => p.multiplier,
        None if ctx.radial_head && !independent => ctx.head_landing,
        None if ctx.radial_non_head && !independent => 1.0 + active.bodyshot_damage_bonus,
        None => 1.0,
    };

    // Falloff is 1.0: the grenade STICKS to the target, so the target stands at
    // the epicentre for every tick — which is exactly why the wiki calls a
    // direct hit "the maximum possible damage".
    //
    // `damage_multiplier` (Plentiful Mayhem) rides here rather than inside ModifiedBase:
    // the wiki calls it "multiplicative to base damage bonuses like Serration",
    // i.e. its own bracket. Consequence, recorded because nothing sources it:
    // the status payloads below are left OUT of it, the same treatment the beam
    // ramp and Devouring Attrition already get.
    // Depth 1: a direct hit carries the faction bonus once. Written through
    // `faction_at` like the other two rungs so the ladder is visible at every
    // level rather than only where it compounds.
    let faction = if independent { 1. } else { faction_at(params.faction_at_time(at), DEPTH_HIT) };
    let ability = if independent { 1. } else { params.ability_final_at(at) };
    let raw =
        crate::rules::critical::apply_factor(qtotal as f32, crit_multiplier as f32) as f64
            * part_factor * bucket * faction
            * compression
            * damage_multiplier
            * ability
            * careen;
    let col = target.incoming_column(foe);
    let mut breakdown = watching(rec);
    let settled = target.apply(
        raw,
        shares,
        false,
        at,
        foe,
        false,
        &mit,
        WeaponDamageRules { owner, ..params.weapon_damage_rules() },
        breakdown.as_mut(),
    );
    let (effective, killed, broke) = (settled.effective, settled.killed, settled.broken);
    if is_blast {
        r.sources.radial += effective;
        add_by_type(&mut r.sources.radial_by_type, shares, effective, &col);
    } else {
        r.sources.field += effective;
        add_by_type(&mut r.sources.field_by_type, shares, effective, &col);
    }
    ledger::settle(
        r, rec, at, owner, body_index, || DamageType::Cinematic,
        // THE NUMBER'S OWN SHAPE ON SCREEN: a blast draws as a blast.
        if is_blast { PopKind::BlastArea } else { PopKind::Field },
        breakdown.as_ref(), settled,
        Some(debuffs),
        ledger::Clock::Hit,
        || Instance {
            origin,
            radial: is_blast,
            crit_tier: tier,
            head: ctx.critical_head_direct || part.is_some_and(|p| p.is_head),
            // A CLOUD'S TICK IS WEAPON DAMAGE ON ITS OWN CLOCK — neither a
            // hit nor a status — so it carries a hit's factors, and no falloff
            // term because the grenade sticks to the target.
            //
            // THE BODY PART IS x1 FOR EVERY FIELD BUT ONE, and it is written
            // down rather than omitted: a row whose number carries a x3 the
            // ledger does not name is a row the reader cannot check, which is
            // the one thing this stream exists to prevent.
            base: qtotal,
            layers: mul_layers(qtotal, &[
                (crate::record::Factor::BodyPart, part_factor),
                (crate::record::Factor::Critical, crit_multiplier),
                (crate::record::Factor::ConditionOverload, bucket),
            ].into_iter().chain(faction_layers(params, at, DEPTH_HIT).into_iter().filter(|_| !independent)).chain([
                (crate::record::Factor::FieldDamage, damage_multiplier),
                (crate::record::Factor::WarframeAbility, ability),
                (crate::record::Factor::ArcaneFinal, careen * compression),
            ]).collect::<Vec<_>>()),
            ..Instance::default()
        },
    );
    // AND IT IS NOT A TICK. `field_ticks` is how many times a CLOCK paid out;
    // a fuse running out once is not one of them, and counting it there made
    // the orb report 6.88 strikes an orb when it makes at most six.
    r.field_ticks += u32::from(!is_blast);
    r.note_kills(killed as u32, at, params.drop_is_in_reach(target.at));
    if let Some(pool) = broke.filter(|_| !killed) {
        if push_break_proc(debuffs, owner, params, at, pool, active, foe,
            target, gal, arc, r, rec, &mut d.status, 0.0, body_index) {
            return FieldOutcome { killed: true, crit_tier: tier };
        }
    }
    if killed {
        gal.bump_on_kill(params, at);
        arc.body_kill(owner, params, active, at, body_index, target.at, debuffs);
        return FieldOutcome { killed: true, crit_tier: tier };
    }
    // Status per TICK, from the field's own vector and its own status chance,
    // plus THIS FIELD'S OWN forced procs — declared per attack part, which is
    // why a cloud (declaring none) passes an empty set and lands exactly where
    // it always did. The Grimoire's orb forces Electricity on every pulse and
    // its final explosion forces nothing, which is one attack answering the
    // question both ways.
    //
    // A tick is its OWN damage instance, at its own time — so a per-instance
    // arcane cap resets here rather than sharing the shot's allowance.
    if ctx.attack == modular::Attack::Force || (residual && f.status_chance == 0.) {
        return FieldOutcome { killed: false, crit_tier: tier };
    }
    arc.next_instance();
    let mut forced_buf = [DamageType::Impact; DamageType::ALL.len()];
    let forced_n = f.forced_procs.fill(&mut forced_buf);
    // TEN OF THE SAME FORCED PROC is ten entries — the spectral dagger's
    // strike — and every other part forces one of each.
    let repeated: Vec<DamageType>;
    let forced: &[DamageType] = if f.forced_proc_count > 1 {
        repeated = (0..f.forced_proc_count).flat_map(|_| forced_buf[..forced_n].iter().copied()).collect();
        &repeated
    } else {
        &forced_buf[..forced_n]
    };
    let mut procs = status::procs_for_hit(
        forced,
        debuffs.received_proc_chance(f.status_chance, at),
        &status_vector,
        foe.proc_handlers(),
        &mut d.status,
    );
    if !independent {
        packet_extras(active, tier, &foe.status_immunities, d, &mut procs, arc.packet_status_bonus);
        roll_proc_conversion(active, d, arc.packet_fire_rate.unwrap_or(active.fire_rate), &foe.status_immunities, &mut procs);
    }
    let scale = InstanceScale { extra_proc_seconds: 0.0, native_source: None, native_part: None,
            mb_live,
            crit_multiplier,
            // A STATUS IS STAMPED WITH THE MULTIPLIERS OF THE HIT THAT APPLIED
            // IT — measured (M54), and 1.0 for every field that cannot find a
            // head, which is the value this passed before the orb arrived.
            part_factor,
            landing: if let Some(p) = part {
                ProcLanding::at(if p.is_head { ctx.head_landing } else { 1.0 }, p)
            } else if ctx.radial_head && !independent {
                let head_p = params.body_parts.iter().find(|p| p.is_head).unwrap_or(&params.body_parts[0]);
                ProcLanding::at(ctx.head_landing, head_p)
            } else {
                ProcLanding::default()
            },
            attrition: 1.0,
            // The BASE ATTACK's, not the cloud's: a Blast stack the cloud
            // applies still detonates off a gun, and the bracket its extra hit
            // takes is that gun's.
            xh_bracket: active.extra_hit_bracket(at, w),
            status_damage_live: 0.0,
        };
    if let Some(s) = seed {
        s.electricity = status::applied_procs(&procs, &foe.status_immunities)
            .any(|ty| ty == DamageType::Electricity);
        s.carried = status::applied_procs(&procs[forced.len().min(procs.len())..], &foe.status_immunities)
            .filter(|ty| influence_can_spread(*ty))
            .map(|ty| (ty, raw * shares.share(ty)))
            .collect();
        s.scale = Some(scale);
    }
    let heat_seconds = (origin == crate::record::Origin::Field)
        .then(|| active.bespoke.as_ref().and_then(|b| b.granted_field_heat_seconds))
        .flatten();
    if let Some(seconds) = heat_seconds.filter(|_| procs.contains(&DamageType::Heat)) {
        for ty in procs.iter() {
            let offset = if *ty == DamageType::Heat {
                seconds - STATUS_DURATION
            } else {
                0.
            };
            settle_procs(
                std::slice::from_ref(ty),
                owner,
                at,
                body_index,
                InstanceScale {
                    extra_proc_seconds: offset,
                    ..scale
                },
                debuffs,
                gal,
                arc,
                target,
                params,
                active,
                &mit,
                r,
                rec,
                &mut d.status,
                foe,
                DEPTH_PROC,
            );
        }
    } else {
    settle_procs(
        &procs,
        owner,
        at,
        body_index,
        scale,
        debuffs,
        gal,
        arc,
        target,
        params,
        active,
        &mit,
        r,
        rec,
        &mut d.status,
        foe,
        DEPTH_PROC,
    );
    }
    FieldOutcome { killed: false, crit_tier: tier }
}

/// Q93: a single volley clock drives all traces of one carrier.
#[derive(Debug, Clone, Copy)]
pub(super) struct DiscClock {
    pub(super) start: f64,
    pub(super) duration: f64,
    pub(super) rule: crate::model::TurretDiscSpec,
    pub(super) due: f64,
}

#[wfsim_gas_macro::metered]
impl DiscClock {
    pub(super) fn advance(&mut self, at: f64, rate: f64) -> f64 {
        let progress = ((at - self.start + 1.0 / 60.0) / self.duration).clamp(0.0, 1.0);
        self.due += 1.0 / (rate * (1.0 + (self.rule.end_rate / self.rule.start_rate - 1.0) * progress)).max(1e-9);
        self.start + ((self.due * 60.0).ceil() - 1.0) / 60.0
    }
}
