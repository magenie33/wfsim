// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

// U45-FLOOR-ROUNDING-DOT-BATCH-01, SubtractPools. Every pool consumes its own integer.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn pool_loss(v: f64) -> f64 {
    f64::from((v as f32 + 0.5).clamp(0., 2_147_483_520.).floor())
}

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn overflow_share(damage: f64, pool: f64) -> f64 {
    if damage > pool { f64::from((damage - pool) as f32 / damage as f32) } else { 0. }
}

// PoolScale 0xf47191..0xf471c7. Both instructions are conditional on the channel.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn armor_channel(x: f32, dr: f32, ty: DamageType) -> (f32, f32) {
    if x > 1. && dr > 0. && !matches!(ty, DamageType::Cinematic | DamageType::True) {
        let reduced = x * (1. - dr);
        (reduced, reduced.max(1.))
    } else { (x, x) }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum HitKind { Trace, Projectile, Melee, Radial, Dot, Script }

#[derive(Clone, Copy)]
pub(crate) struct WeaponDamageRules {
    pub(super) kind: HitKind,
    pub(super) hit_part: Option<u8>,
    pub(super) overguard: f64,
    pub(super) strip_armor: f64,
    pub(super) owner: Seat,
    pub(super) rate: f32,
    pub(super) native_multishot: bool,
    pub(super) resets_sentient_adaptation: bool,
    pub(super) frame_seconds: f64,
    /// True when the damage packet carries a victim `HitProxy` (gunfire,
    /// projectile, beam, radial/slam, melee, Electricity/Gas radial proc ticks);
    /// false when `*pkt->mHitProxy == NULL` (Heat/Slash/Toxin DoTs, Blast 1.5 s
    /// single-target expiry, body Lua `AddDamage` extra hits -> 0% non-Toxin gate).
    pub(super) hit_proxy: bool,
}

#[wfsim_gas_macro::metered]
impl From<f64> for WeaponDamageRules {
    fn from(overguard: f64) -> Self {
        Self {
            kind: HitKind::Script, hit_part: None,
            overguard,
            resets_sentient_adaptation: false,
            strip_armor: 0., owner: Seat::WIELDER, rate: 1., native_multishot: false, frame_seconds: 1. / 60.,
            hit_proxy: true,
        }
    }
}

/// ONE ENEMY IN THE FORMATION — everything the fight does TO it, and nothing
/// it does back.
///
/// WHERE THE LINE IS: a counter belongs to whoever it counts on. The pools, the
/// procs, the DoTs and the armour a hit strips are the BODY's, so they are
/// here; the buff bar, the Galvanized stacks, the arcane runtime and the
/// damage-instance number are a COMBATANT's and live on the seat.
///
/// THE AIMED BODY IS ONE OF THESE — `Fight::bodies[0]`, and nothing else
/// distinguishes it. Anything the fight holds ABOUT a body belongs here rather
/// than beside the list, because a mechanism that reaches a body does not know
/// which one it reached, and a rule it has to ask `if 0` about is a rule that
/// can be added to one arm and not the other.
pub(super) struct Body {
    pub(super) irradiate: irradiate::SceneListener,
    pub(super) state: TargetState,
    pub(super) debuffs: DebuffState,
    /// KILLED BY THE SHOT BEING SETTLED: the rest of that shot finds nothing
    /// here (M119). Its pools stand back up at once, but nothing of
    /// the same shot reaches it — not the aimed round's later instances, not a
    /// blast's, not a punch through behind it. Cleared when the shot is done.
    pub(super) fallen: bool,
}

#[wfsim_gas_macro::metered]
impl Body {
    pub(super) fn can_mercy(&self, foe: &Foe, at: f64) -> bool {
        self.state.phase == Phase::Physical
            && foe.mode != TargetMode::InfiniteHealth
            && crate::rules::mercy::can_mercy(
                &crate::rules::mercy::MercyContext {
                    mercy_eligible: foe.mercy_eligible || foe.eximus,
                    eximus: foe.eximus,
                    corpus: foe.faction == crate::model::Faction::Corpus,
                    level: foe.level,
                    impact_stacks: self.debuffs.stagger.iter().filter(|&&end| end > at).count() as u32,
                    shields: self.state.shield_at(foe, at),
                    overguard: self.state.overguard,
                },
                self.state.health / self.state.max_health.max(1.),
            )
    }
}

/// WHICH HALF OF ITS DEATH A BODY IS IN. Only a Thrax has a second half, and
/// only when the fight asked for it (`Foe::spectral`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Phase {
    Physical,
    /// The physical form is down and the spectre has not stood up yet: nothing
    /// can be damaged, and nothing ticks.
    Reforming { until: f64 },
    /// Dead and waiting to respawn into the physical form at `until`.
    Respawning { until: f64 },
    /// A bar only the OPERATOR can empty. This engine fires weapons, so
    /// everything it does to a spectre is refused — which is the whole point of
    /// the switch: it says out loud that no gun finishes a Thrax.
    Spectral,
}

/// Live pools of the target during a run.
#[derive(Clone)]
pub(super) struct Glass {
    pub(super) expires: f64,
    pub(super) burst: crate::build::loadout::ResolvedRadial,
    pub(super) outer: DamageVector,
}

#[derive(Clone)]
pub(super) struct TargetState {
    /// Distinguishes a corpse's attachments from the next spawned individual.
    pub(super) generation: u32,
    pub(super) glass: Option<Box<Glass>>,
    pub(super) projector: super::nullifier::Projector,
    /// See [`Phase`]. `Physical` on every body in every fight but one.
    pub(super) phase: Phase,
    /// WHERE THIS BODY STANDS, so what it drops falls somewhere rather than
    /// into the Tenno's hand: `engine::ammo` pays a pickup only to a player
    /// within `pickup_range_m` of it. A respawn puts the new body in the same
    /// place, which is what `TargetMode::InstantRespawn` means.
    pub(super) at: crate::rules::space::Vec2,
    recharge: super::shield_recharge::ShieldClock,
    pub(super) max_overguard: f64,
    pub(super) max_shield: f64,
    spawn_shield: f64,
    pub(super) max_health: f64,
    pub(super) scaled_armor: f64,
    removed_base_armor: f64,
    pub(super) first_kill_at: Option<f64>,
    pub(super) last_death_at: Option<f64>,
    pub(super) respawn_cooldown_seconds: f64,
    pub(super) proc_handlers: crate::rules::status::SceneProcHandlers,
    pub(super) overguard: f64,
    pub(super) shield: f64,
    pub(super) health: f64,
    /// Remaining flat HP on a destructible `HEAD` `ArmourGroup` helmet
    /// (`RifleSpacemanDamageController`: 100 HP per life, `ScaleHealth = 0`).
    pub(super) head_armor: f64,
    /// Shield-gate window end (0.1 s after a shield break; active strictly while
    /// `now < gate_until`, expiring at exact `dt = 0.100 s`).
    pub(super) gate_until: f64,
    /// Attenuation bookkeeping: 1 s buckets anchored at spawn.
    pub(super) atten_window_start: f64,
    pub(super) atten_window_damage: f64,
    pub(crate) sentient: super::sentient::SentientAdaptationState,
    damper: super::attenuation::DamperWindow,
    pool_histories: Vec<[super::attenuation::PoolHistory; 2]>,
}

/// THE UNDAMAGED TEST, and every perk that asks the question asks it here.
/// VERBATIM (wiki, Paris Incarnon Genesis): *"Enemies are undamaged as long as
/// their health and shield have not been damaged. Damaging Overguard is not
/// taken into account."*
///
/// IT READS LIVE STATE, NOT HISTORY: a pool restored to full is undamaged
/// again, and a target whose overguard absorbs everything never stops being.
///
/// A free function because the OVERGUARD EXCLUSION has to be assertable
/// DIRECTLY: no sim can catch it, since every fixture that keeps health intact
/// long enough freezes all three pools at once (`TargetMode::InfiniteHealth`),
/// and there a wrong implementation reads the same "undamaged" a right one does.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn target_undamaged(t: &TargetState, p: &Foe, now: f64) -> bool {
    t.health >= t.max_health - 1e-9 && t.shield_at(p, now) >= t.max_shield - 1e-9
}

#[wfsim_gas_macro::metered]
impl TargetState {
    /// Shattering Impact removes base armor independently of percentage strips.
    /// Source: https://wiki.warframe.com/w/Shattering_Impact
    pub(super) fn strip_base_armor(&mut self, foe: &Foe, amount: f64) {
        if foe.base_armor > 0.0 && self.scaled_armor > 0.0 {
            self.removed_base_armor = (self.removed_base_armor + amount).min(foe.base_armor);
            self.scaled_armor = foe.armor_with_base(foe.base_armor - self.removed_base_armor);
        }
    }

    pub(super) fn spawn(p: &Foe, at: crate::rules::space::Vec2) -> Self {
        Self::spawn_at(p, 0.0, at)
    }

    pub(super) fn spawn_at(p: &Foe, now: f64, at: crate::rules::space::Vec2) -> Self {
        if let Err(e) = p.validate() {
            panic!("invalid target: {e}");
        }
        let max_overguard = p.overguard();
        let max_shield = p.max_shield();
        let max_health = p.max_health();
        let scaled_armor = p.armor_with_base(p.base_armor);
        let proc_handlers = p.proc_handlers();
        Self {
            at,
            generation: 0,
            glass: None,
            projector: Default::default(),
            recharge: super::shield_recharge::ShieldClock::spawn(now),
            phase: Phase::Physical,
            max_overguard,
            max_shield,
            spawn_shield: max_shield,
            max_health,
            scaled_armor,
            removed_base_armor: 0.0,
            first_kill_at: None,
            last_death_at: None,
            respawn_cooldown_seconds: 0.0,
            proc_handlers,
            overguard: max_overguard,
            shield: max_shield,
            health: max_health,
            head_armor: p.head_armor_group.map_or(0.0, |g| g.max_health),
            gate_until: 0.0,
            atten_window_start: now,
            atten_window_damage: 0.0,
            sentient: Default::default(),
            pool_histories: Vec::new(),
            damper: Default::default(),
        }
    }

    fn advance_shield(&mut self, p: &Foe, now: f64) {
        if let Some(profile) = p.shield_recharge {
            if self.phase == Phase::Physical && p.mode != TargetMode::InfiniteHealth {
                self.recharge.advance(&mut self.shield, self.max_shield, profile, now);
            }
        }
    }

    pub(super) fn shield_at(&self, p: &Foe, now: f64) -> f64 {
        let mut value = self.shield;
        if let Some(profile) = p.shield_recharge {
            if self.phase == Phase::Physical && p.mode != TargetMode::InfiniteHealth {
                let mut clock = self.recharge;
                clock.advance(&mut value, self.max_shield, profile, now);
            }
        }
        value
    }

    pub(super) fn sync_shield_block(&mut self, p: &Foe, now: f64, debuffs: &DebuffState) {
        if p.shield_recharge.is_some() {
            let until = debuffs.disrupt.iter().copied().fold(debuffs.frozen_until.unwrap_or(now), f64::max);
            self.advance_shield(p, now);
            self.recharge.block(until);
        }
    }

    /// The ink culling strike reads the remaining health and shield together.
    pub(super) fn cull_inked(
        &mut self,
        foe: &Foe,
        threshold: f64,
        t: f64,
        mit: &Mitigation,
        rec: &crate::record::Record,
    ) -> Option<(Settled, Option<Breakdown>)> {
        let left = self.health + self.shield;
        if self.phase != Phase::Physical
            || foe.mode == TargetMode::InfiniteHealth
            || self.overguard > 0.0
            || foe.attenuation.is_some()
            || foe.spectral.is_some()
            || left >= (self.max_health + self.max_shield) * threshold
        {
            return None;
        }
        Some(self.execution(foe, t, mit, rec, DamageType::Corrosive))
    }

    pub(super) fn execution(
        &mut self,
        foe: &Foe,
        t: f64,
        mit: &Mitigation,
        rec: &crate::record::Record,
        dtype: DamageType,
    ) -> (Settled, Option<Breakdown>) {
        let left = self.health + self.shield;
        let amount = Settled {
            raw: left,
            effective: left,
            health: self.health,
            generation: self.generation,
            callback_shield: self.shield,
            ..Default::default()
        };
        let mut breakdown = watching(rec);
        if let Some(b) = &mut breakdown {
            let before = self.snapshot(foe, mit, t);
            b.reset(1., before.armor, before);
            for (pool, effective) in [
                (crate::target::Pool::Shield, self.shield),
                (crate::target::Pool::Health, self.health),
            ] {
                b.push(Portion {
                    pool,
                    dtype,
                    share: effective / left,
                    effective,
                    ..Default::default()
                });
            }
        }
        (self.finish(foe, t, 0., self.shield, self.health, amount, false), breakdown)
    }

    /// THE POOLS AND THE LIVE ARMOUR, as a row of the combat record needs them.
    ///
    /// Taken BEFORE the instance lands, which is what makes the record a chain
    /// a reader can walk: row `n`'s pools are row `n−1`'s minus what row `n−1`
    /// took out of them, so damage counted twice or never recorded breaks the
    /// chain where it happened (see [`crate::record::TargetAt`]).
    pub(super) fn snapshot(&self, p: &Foe, mit: &Mitigation, now: f64) -> crate::record::TargetAt {
        crate::record::TargetAt {
            overguard: self.overguard,
            shield: self.shield_at(p, now),
            health: self.health,
            armor: p.queried_armor(self.scaled_armor * mit.armor_multiplier),
            shield_gate_until: (self.gate_until - 1e-12 > now).then_some(self.gate_until),
        }
    }

    /// Which vulnerability column an instance landing RIGHT NOW would read.
    /// Same rule [`apply`](Self::apply) uses — the Overguard layer has its
    /// own table — exposed so a caller can split the reported damage by type
    /// the way the target actually took it. Call it BEFORE `apply`: the pool
    /// it answers for is the one that is still standing.
    pub(super) fn incoming_column(&self, p: &Foe) -> crate::data::factions::Column {
        if self.overguard > 0.0 {
            p.type_mods.overguard
        } else {
            p.type_mods.faction
        }
    }

    /// Apply one damage instance under a live [`Mitigation`] snapshot.
    /// Returns `(effective_damage, killed, broken_pool)`.
    ///
    /// Mitigation model (docs/MECHANICS.md §8). Order is
    /// Overguard → Shields → Health, and every component is first
    /// scaled by the vulnerability COLUMN the pool reads (System B,
    /// `data::factions`) — which is what `shares` is for.
    /// - Overguard: raw × its column × Disrupt amp, no armour, and Toxin does
    ///   NOT bypass it. What the pool cannot absorb CARRIES ON into what is
    ///   under it — the depletion protection is the PLAYER's alone (M82).
    /// - Shields: the non-Toxin portion × Disrupt amp; the Toxin portion goes
    ///   straight to health.
    /// - Health: apply Viral and the gate before each channel's armor guard.
    ///   Toxin bypasses shields. A missing hit proxy gives no ordinary gate leak.
    /// - Attenuation (boss types): clamped per instance and per 1 s bucket,
    ///   after every other layer.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply(
        &mut self,
        raw: f64,
        shares: TypeShares,
        head_direct: bool,
        now: f64,
        p: &Foe,
        ignores_armor: bool,
        mit: &Mitigation,
        rules: impl Into<WeaponDamageRules>,
        led: Option<&mut Breakdown>,
    ) -> Settled {
        let rules = rules.into();
        // Let the scorer omit the breakdown and per-type accounting. Both
        // entry points still use the same damage and target transitions.
        let result = if led.is_some() {
            self.apply_inner::<true, false>(raw, shares, head_direct, now, p, ignores_armor, mit, rules, led, None, None)
        } else {
            self.apply_inner::<false, false>(raw, shares, head_direct, now, p, ignores_armor, mit, rules, None, None, None)
        };
        if rules.strip_armor > 0. && result.effective > 0. && !result.killed {
            self.strip_base_armor(p, rules.strip_armor);
        }
        result
    }

    /// The same settlement, retaining the effective contribution of each type.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_weapon(
        &mut self, raw: f64, shares: TypeShares, head_direct: bool, now: f64, p: &Foe,
        ignores_armor: bool, mit: &Mitigation, rules: WeaponDamageRules, led: Option<&mut Breakdown>,
        types: &mut Option<DamageVector>,
    ) -> Settled {
        if p.sentient_adaptation.is_some() || self.scaled_armor > 0. || self.shield > 0. || self.overguard > 0. || now < self.gate_until {
            self.apply_with_types(raw, shares, head_direct, now, p, ignores_armor, mit, rules, led,
                types.insert(DamageVector::new()))
        } else {
            self.apply(raw, shares, head_direct, now, p, ignores_armor, mit, rules, led)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_with_types(
        &mut self,
        raw: f64,
        shares: TypeShares,
        head_direct: bool,
        now: f64,
        p: &Foe,
        ignores_armor: bool,
        mit: &Mitigation,
        rules: impl Into<WeaponDamageRules>,
        led: Option<&mut Breakdown>,
        by_type: &mut DamageVector,
    ) -> Settled {
        let rules = rules.into();
        let result = self.apply_inner::<true, false>(
            raw,
            shares,
            head_direct,
            now,
            p,
            ignores_armor,
            mit,
            rules,
            led,
            Some(by_type),
            None,
        );
        if rules.strip_armor > 0. && result.effective > 0. && !result.killed {
            self.strip_base_armor(p, rules.strip_armor);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_drain(&mut self, health: f32, shield: f32, at: f64, p: &Foe,
        mit: &Mitigation, owner: Seat, led: Option<&mut Breakdown>) -> Settled {
        let base = health + shield;
        if base <= 0.0 { return Settled::default(); }
        let rules = WeaponDamageRules { owner, ..1.0.into() };
        // R83 matrix.json: component 20 enters the recipient's ordinary NPC armor branch.
        self.apply_inner::<true, false>(f64::from(base), TypeShares::default(), false, at, p, false,
            mit, rules, led, None, Some(f64::from(health / base)))
    }

    /// DHT_LINK copies the incoming channels into one torso packet without a HitProxy.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_link(&mut self, raw: f64, shares: TypeShares, now: f64, p: &Foe,
        mit: &Mitigation, owner: Seat, led: Option<&mut Breakdown>, types: &mut DamageVector) -> Settled {
        let rules = WeaponDamageRules { owner, hit_proxy: false, ..1.0.into() };
        self.apply_inner::<true, true>(raw, shares, false, now, p, false, mit, rules, led, Some(types), None)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_inner<const DETAILS: bool, const LINK: bool>(
        &mut self,
        raw: f64,
        shares: TypeShares,
        head_direct: bool,
        now: f64,
        p: &Foe,
        ignores_armor: bool,
        mit: &Mitigation,
        // SECONDARY FORTIFIER'S MULTIPLIER, or 1.0 — never already inside
        // `raw`. Whether it applies is a fact about this body at the moment
        // the damage lands (its own Overguard), so it is decided here and
        // nowhere else: a hit, a tick, an extra hit and a body a shot spread
        // to all pass through this door.
        rules: WeaponDamageRules,
        // WHERE THE BREAKDOWN GOES, when anyone is watching. `None` is the
        // 999 runs of a thousand that are never replayed.
        led: Option<&mut Breakdown>,
        mut by_type: Option<&mut DamageVector>,
        drain_health_share: Option<f64>,
    ) -> Settled {
        let led = if DETAILS { led } else { None };
        if !DETAILS { by_type = None; }
        let overguard_multiplier = rules.overguard;
        self.advance_shield(p, now);
        if let Some(out) = by_type.as_deref_mut() { *out = DamageVector::new(); }
        // A BODY PAST ITS FIRST DEATH TAKES NOTHING FROM A WEAPON. The
        // reforming window is invulnerable, and the spectre after it is
        // Operator-only — *"Void damage deals 10x damage to the spectral
        // form"*, and this engine has no Operator. Refusing here rather than at
        // the call sites is what makes it hold for a DoT tick, an explosion and
        // a chain alike.
        if self.phase != Phase::Physical {
            match self.phase {
                Phase::Reforming { until } => {
                    if now >= until {
                        self.phase = Phase::Spectral;
                    }
                    return Settled::default();
                }
                Phase::Respawning { until } => {
                    if now < until {
                        return Settled::default();
                    }
                    self.phase = Phase::Physical;
                }
                _ => return Settled::default(),
            }
        }
        let filtered = matches!(p.attenuation, Some(crate::target::Attenuation::FilteredTier { .. }));
        let fixed = match p.attenuation {
            Some(crate::target::Attenuation::Fixed { fixed_post_crit }) => Some(fixed_post_crit),
            _ => None,
        };
        // Native enemy shield-gate (`LotusDamageController` 4-state timer):
        // active strictly for `dt < 0.100 s` after a shield break; expires at
        // exact `dt = 0.100 s` (`CheckShieldGateExpiry` `0.0f < mShieldGateTimer`).
        // Leak factor on non-bypassing damage: 1.0 on weakpoint (`Spaceman/Head`
        // `Weakness = 1`) or `DT_FINISHER` (`True`), 0.05 on body `HitProxy`, and
        // 0.0 when `*pkt->mHitProxy == NULL` (Heat/Slash DoTs, Blast 1.5 s expiry,
        // non-Toxin Lua `AddDamage` extra hits). `DT_POISON` (Toxin) bypasses
        // both shields and the 0.1 s gate window.
        let gate = 1.0;
        let is_true_finisher = shares.share(DamageType::True) == 1.0;
        let attack_gate_leak = if !p.shield_gating_enabled
            || fixed.is_some()
            || head_direct
            || (is_true_finisher && !LINK)
        {
            1.0
        } else if rules.hit_proxy {
            ENEMY_SHIELD_GATE_LEAK
        } else {
            0.0
        };
        let mut helmet_left = if head_direct { self.head_armor } else { 0.0 };
        let mut helmet_part = 0.0f64;
        let gated = raw.max(0.0);
        // THE TARGET AS IT STOOD, before any of this. Read while `led` is still
        // `Some` — i.e. only when somebody is reading — and before the pools
        // below are spent, since a killing instance respawns the body outright
        // and a snapshot taken afterwards would describe a different fight.
        let before = if led.is_some() {
            self.snapshot(p, mit, now)
        } else {
            crate::record::TargetAt::default()
        };

        // Route into pools. The vulnerability COLUMN is chosen by
        // the pool, not only by the enemy: Overguard has its own table (wiki
        // Overguard — neutral but ×1.5 Void), and it is a layer over the unit
        // rather than part of it, so the unit's own column never reaches it.
        //
        // THE LEDGER IS DERIVED FROM THESE VERY NUMBERS, never from a second
        // pass over `shares`. `TypeShares::whole` and its siblings each walk
        // the seventeen damage types, and asking them again for the display
        // half cost **+10.3%** on `one_fight` with every answer unchanged
        // — so `share × column` is recovered by dividing the
        // portion this function already computed, which is O(1) and cannot
        // disagree with it by construction.
        let mut attenuate = |channel: usize, amount: f64| {
            if let Some(profile) = fixed {
                if self.pool_histories.len() <= rules.owner.0 {
                    self.pool_histories.resize_with(rules.owner.0 + 1, Default::default);
                }
                self.pool_histories[rules.owner.0][channel].damage(if p.persistent_spawn_squad.is_some() { 0.25 * amount } else { amount }, now, rules, profile, p.level, self.max_health)
            } else if let Some(crate::target::Attenuation::FilteredTier { filtered_tier }) = &p.attenuation {
                super::attenuation::filtered(filtered_tier, rules.kind, i32::from(rules.hit_part.unwrap_or(u8::from(head_direct))), amount)
            } else { amount }
        };
        let mut shield_factor = 1.;
        let mut health_factor = 1.;
        let mut overflow_fraction = 1.;
        let mut shield_part = 0.0f64;
        let mut callback_shield = 0.0;
        let mut health_part = 0.0f64;
        let mut og_part = 0.0f64;
        let mut led_armor_effective = 0.0f64;
        let mut led_hp_armor = 1.0f64;
        let mut led_hp_floored = false;
        let mut led_hp_floor = 1.0f64;
        // What the overflow past a broken shield was multiplied by on its way
        // into health: the gate's 5%, or 1.0 for a weakpoint hit that ignored
        // it. Left at 0.0 while no shield broke, which is not a factor and is
        // why the ledger only lists it when it happened.
        let mut led_gate_leak = 0.0f64;
        let mut led_shield_cap = 1.0f64;
        let mut led_past_shield = 1.0f64;
        // Fraction of health damage carried through the gate.
        let mut leak_part = 0.0f64;

        let mut led_og_column = 1.0f64;
        let mut led_sh = (0.0f64, 1.0f64);
        let mut led_hp = (0.0f64, 1.0f64);
        let mut led_sh_dtype = DamageType::Impact;
        let mut led_hp_dtype = DamageType::Impact;
        // WHAT IS LEFT OF THE INSTANCE ONCE OVERGUARD HAS TAKEN ITS SHARE —
        // the whole of it when the target carries none.
        let mut passed = gated;
        let mut led_og_remaining = 1.0f64;
        let mut led_fortifier = 1.0f64;

        let mut og_whole_cached: Option<f64> = None;
        let mut non_toxin_cached: Option<f64> = None;
        if self.overguard > 0.0 {
            let whole = shares.whole(&p.type_mods.overguard);
            og_whole_cached = Some(whole);
            let unrounded = gated * whole * mit.disrupt_amp;
            let plain = pool_loss(unrounded);
            if plain < self.overguard && overguard_multiplier > 1.0 {
                // SECONDARY FORTIFIER, CHECKED AS THE DAMAGE LANDS on this
                // body's own Overguard, and capped by it: an instance that
                // cannot break the pool on its own deals `min(×N, pool)` to it
                // and nothing past it. Measured (M120): ×8 at max rank, a pop
                // that reads exactly the pool left, health untouched.
                let fortified = pool_loss(unrounded * overguard_multiplier);
                og_part = fortified.min(self.overguard);
                passed = 0.0;
                led_fortifier = overguard_multiplier;
                if fortified > 0. { led_og_remaining = og_part / fortified; }
            } else if plain > self.overguard {
                // ENEMY OVERGUARD CARRIES OVER, and it is the PLAYER's that
                // does not. wiki `Overguard`: a player's has *"a 0.5 second
                // invulnerability gate when fully depleted, preventing any
                // excess damage from leaking into their shield or health
                // pool"*, added in Update 33.6 — whose own note says
                // *"This Overguard Depletion Protection applies only to Player
                // Overguard, not Overguard seen on enemies"*, and the enemy
                // paragraph says *"Enemies do not have any invulnerability
                // gating when their Overguard is depleted."* Measured in game:
                // an Overguard holder can be killed by one shot.
                //
                // An instance that breaks the pool on its own takes no
                // Fortifier at all: the pool takes what it had and `plain`
                // minus that carries on (M120).
                og_part = self.overguard;
                led_og_remaining = self.overguard / plain;
                passed = gated * overflow_share(plain, self.overguard);
            } else {
                og_part = plain;
                passed = 0.0;
            }
            if let Some(g) = p.head_armor_group.filter(|g| !g.protected_by_overguard && helmet_left > 0.0 && og_part > 0.0) {
                let pre = og_part;
                let absorbed = pre.min(helmet_left);
                helmet_part += absorbed;
                helmet_left -= absorbed;
                og_part = if g.allow_carry_over { (pre - absorbed).max(0.0) } else { 0.0 };
            }
            if led.is_some() {
                led_og_column = whole;
            }
        }
        // A GUARDIAN'S AURA, AND IT STARTS HERE ON PURPOSE. wiki `Eximus`
        // §Guardian: *"Damage reduction does not apply to Overguard of nearby
        // units"* — so it comes off what is LEFT once overguard has had its
        // share, not off the instance. Taken at the one door every damage site
        // passes through, so a DoT tick, an explosion and a chain hop are all
        // reduced by it without knowing it exists.
        let led_guardian = if p.guardian_aura { 1.0 - crate::target::GUARDIAN_AURA_DR } else { 1.0 };
        passed *= led_guardian;
        let mut sentient_parts = None;
        let mut in_window_gated = false;
        if let Some(adapt) = p.sentient_adaptation.as_ref().filter(|_| fixed.is_none() && passed > 0.) {
            led_armor_effective = p.queried_armor(self.scaled_armor * mit.armor_multiplier);
            let leak = attack_gate_leak;
            let (shield, health, callback) = self.sentient_pools(
                p, adapt, gated, passed, led_guardian, shares, led_armor_effective, ignores_armor, mit,
                leak, drain_health_share.unwrap_or(1.), by_type.as_deref_mut(),
            );
            shield_part = shield.effective;
            health_part = health.effective;
            callback_shield = callback;
            sentient_parts = Some((shield, health));
        } else if passed > 0.0 {
            let col = &p.type_mods.faction;
            let (_, mut bypass, mut blocked) = shares.pool_portions(col);
            if fixed.is_some() {
                let cinematic = shares.share(DamageType::Cinematic) * col.get(DamageType::Cinematic);
                bypass += cinematic;
                blocked -= cinematic;
            }
            non_toxin_cached = Some(blocked);
            let toxin = passed * bypass;
            let rest = passed * blocked;
            if self.shield > 0.0 {
                let unscaled = rest * mit.disrupt_amp;
                let scaled = attenuate(1, unscaled);
                callback_shield = pool_loss(scaled);
                shield_part = callback_shield.min(self.shield);
                if unscaled > 0. { shield_factor = scaled / unscaled; }
                led_past_shield = overflow_share(callback_shield, self.shield);
                if callback_shield > self.shield {
                    led_shield_cap = self.shield / callback_shield;
                    if fixed.is_some() || filtered {
                        overflow_fraction = (rest * led_past_shield + toxin) / (rest + toxin);
                    }
                }
            } else {
                in_window_gated = now < self.gate_until - 1e-12 && attack_gate_leak < 1.;
            }
            let split_health = self.shield > 0. || in_window_gated;
            led_gate_leak = if split_health { attack_gate_leak } else { 1. };
            // R79 discards the shield-drain component on health.
            let drain = drain_health_share.unwrap_or(1.);
            let before = (toxin + rest * led_past_shield * led_gate_leak) * drain;
            if before > 0. || shares.share(DamageType::True) > 0. {
                let armor = p.queried_armor(self.scaled_armor * mit.armor_multiplier);
                let dr = if ignores_armor { 0. } else {
                    scaling::armor_damage_reduction(armor) as f32
                };
                let past = led_past_shield;
                let mut total = 0_f32;
                let mut reduced = 0_f32;
                let mut leaked = 0_f32;
                let shape = if shares.shaped() { shares } else { TypeShares::single(DamageType::Impact) };
                for ty in shape.positive_types() {
                    let bypasses = ty == DamageType::Toxin || (fixed.is_some() && ty == DamageType::Cinematic);
                    let route = if bypasses { 1. } else if ty == DamageType::True { past } else { past * led_gate_leak };
                    let column = if shares.shaped() { col.get(ty) } else { 1. };
                    let x = (passed * shape.share(ty) * drain) as f32
                        * route as f32 * mit.virus_amp as f32 * column as f32;
                    let (plain, value) = armor_channel(x, dr, ty);
                    reduced += plain;
                    total += value;
                    if !bypasses && split_health { leaked += value; }
                    if let Some(out) = by_type.as_deref_mut() { out.set(ty, f64::from(value)); }
                }
                let mitigated = f64::from(total);
                let result = if (fixed.is_some() || filtered) && mitigated > 0. {
                    attenuate(0, mitigated / overflow_fraction) * overflow_fraction
                } else { mitigated };
                health_part = pool_loss(result);
                if mitigated > 0. {
                    health_factor = result / mitigated;
                    leak_part = f64::from(leaked) / mitigated;
                }
                if let Some(g) = p.head_armor_group.filter(|_| head_direct && helmet_left > 0.0 && health_part > 0.0) {
                    let absorbed = health_part.min(helmet_left);
                    helmet_part += absorbed;
                    health_part = if g.allow_carry_over { health_part - absorbed } else { 0. };
                }
                if led.is_some() {
                    led_armor_effective = armor;
                    if before * mit.virus_amp > 0. {
                        led_hp_armor = f64::from(reduced) / (before * mit.virus_amp);
                    }
                    led_hp_floored = total > reduced;
                    if reduced > 0. { led_hp_floor = mitigated / f64::from(reduced); }
                }
            }
            if led.is_some() && gated != 0.0 {
                let carried = passed / gated;
                let toxin_share = (shares.toxin() + if fixed.is_some() { shares.share(DamageType::Cinematic) } else { 0. }) * carried;
                let split = |portion: f64, share: f64| {
                    if share > 1e-12 {
                        (share, portion / gated / share)
                    } else {
                        (share, 1.0)
                    }
                };
                if self.shield > 0.0 || in_window_gated {
                    led_sh = split(rest, carried - toxin_share);
                    led_hp = split(toxin, toxin_share);
                    led_sh_dtype = shares.dominant_non_toxin();
                    led_hp_dtype = if self.shield > 0.0 && fixed.is_some() && shares.toxin() == 0. { DamageType::Cinematic } else { DamageType::Toxin };
                } else {
                    led_hp = split(before, carried);
                    led_hp_dtype = shares.dominant();
                }
            }
        }

        // Attenuation: clamp the instance total, then the 1 s bucket.
        let mut effective = og_part + shield_part + health_part;
        let mut atten = 1.0f64;
        if let Some(crate::target::Attenuation::Budget { instance_fraction, dps_fraction }) = p.attenuation {
            while now >= self.atten_window_start + 1.0 {
                self.atten_window_start += 1.0;
                self.atten_window_damage = 0.0;
            }
            let hp = self.max_health;
            let allowed = (instance_fraction * hp)
                .min(dps_fraction * hp - self.atten_window_damage)
                .max(0.0);
            if effective > allowed {
                let k = if effective > 0.0 {
                    allowed / effective
                } else {
                    0.0
                };
                og_part = pool_loss(og_part * k);
                shield_part = pool_loss(shield_part * k);
                health_part = pool_loss(health_part * k);
                effective = og_part + shield_part + health_part;
                atten = k;
            }
            self.atten_window_damage += effective;
        }

        if health_part > 0. && (p.excess_damper.is_some() || p.health_segments.is_some()) {
            let before = health_part;
            if let Some(spec) = p.excess_damper {
                health_part = self.damper.apply(spec, now, health_part);
            }
            if let Some(n) = p.health_segments.filter(|&n| n >= 2) {
                let step = self.max_health / f64::from(n);
                let floor = ((self.health / step - 1e-10).ceil() - 1.).max(0.) * step;
                health_part = health_part.min((self.health - floor).max(0.));
            }
            effective = og_part + shield_part + health_part;
            health_factor *= health_part / before;
        }

        if let Some(out) = by_type {
            let og_total = match og_whole_cached {
                Some(w) => w,
                None => shares.whole(&p.type_mods.overguard),
            };
            let non_toxin = match non_toxin_cached {
                Some(nt) => nt,
                None => shares.pool_portions(&p.type_mods.faction).2,
            };

            let health_sum = out.total();
            for ty in shares.positive_types() {
                let share = shares.share(ty);
                let og_weight = share * p.type_mods.overguard.get(ty) / og_total.max(1e-12);
                if sentient_parts.is_some() {
                    out.add(ty, og_part * og_weight);
                    continue;
                }
                let bypass = ty == DamageType::Toxin || (fixed.is_some() && ty == DamageType::Cinematic);
                let rest_weight = if bypass { 0.0 } else {
                    share * p.type_mods.faction.get(ty) / non_toxin.max(1e-12)
                };
                let health_weight = if health_sum > 0. { out.get(ty) / health_sum } else { 0. };
                out.set(ty, og_part * og_weight + shield_part * rest_weight + health_part * health_weight);
            }
            if out.total() == 0.0 && effective > 0.0 { out.set(shares.dominant(), effective); }
        }

        // THE PORTIONS, once every factor is final. Pushed in the order the
        // game shows them and skipped where nothing landed, so `portions()` is
        // exactly the numbers that popped.
        //
        // ONLY THE RUN BEING RECORDED PAYS FOR THEM. The breakdown is read by
        // exactly one consumer — the combat record — and a Monte Carlo would
        // pay for it 999 times out of 1000. Filling it unconditionally measured
        // +13.3% on `one_fight`'s four shapes with every answer unchanged —
        // a pure tax.
        let mut out = Settled {
            raw,
            effective,
            killed: false,
            overkill: 0.0,
            spilled: 0.0,
            health: health_part,
            helmet_absorbed: helmet_part,
            generation: self.generation,
            callback_shield: (callback_shield * atten).max(shield_part),
            callback_origin: None,
            virus_stack_health: f64::from(mit.virus_stacks) * health_part,
            armor_left_health: mit.armor_multiplier * health_part,
            broken: None,
        };
        let Some(b) = led else {
            return self.finish(p, now, og_part, shield_part, health_part, out, rules.resets_sentient_adaptation);
        };
        // EMPTIED FIRST — the slot is reused for every instance in the fight,
        // so a breakdown that only ever appended would grow into a record of
        // the whole run and one instance's row would carry another's numbers.
        b.reset(gate, led_armor_effective, before);
        b.push(Portion {
            pool: Pool::Overguard,
            dtype: shares.dominant(),
            share: 1.0,
            column: led_og_column,
            disrupt_amp: mit.disrupt_amp,
            // SPARED BY NAME — wiki `Eximus` §Guardian.
            guardian: 1.0,
            past_shield: 1.0,
            shield_gate: 1.0,
            virus_amp: 1.0,
            armor: 1.0,
            floored: false,
            floor: 1.,
            attenuation: atten,
            fortifier: led_fortifier,
            pool_remaining: led_og_remaining,
            effective: og_part,
        });
        if let Some((shield, health)) = sentient_parts {
            b.push(shield);
            b.push(health);
            return self.finish(p, now, og_part, shield_part, health_part, out, rules.resets_sentient_adaptation);
        }
        b.push(Portion {
            pool: Pool::Shield,
            dtype: led_sh_dtype,
            share: led_sh.0,
            column: led_sh.1,
            disrupt_amp: mit.disrupt_amp,
            guardian: led_guardian,
            past_shield: 1.0,
            shield_gate: 1.0,
            virus_amp: 1.0,
            armor: 1.0,
            floored: false,
            floor: 1.,
            attenuation: atten * shield_factor,
            fortifier: 1.0,
            pool_remaining: led_shield_cap,
            effective: shield_part,
        });
        // TWO WAYS INTO HEALTH, and each gets its own row when both happened.
        // Toxin never met the shield; the leak crossed a broken one, so it
        // carries the gate and the post-round overflow share.
        let leak_effective = leak_part * health_part;
        b.push(Portion {
            pool: Pool::Health,
            dtype: led_hp_dtype,
            share: led_hp.0,
            column: led_hp.1,
            disrupt_amp: 1.0,
            guardian: led_guardian,
            past_shield: 1.0,
            shield_gate: 1.0,
            virus_amp: mit.virus_amp,
            armor: led_hp_armor,
            floored: led_hp_floored,
            floor: led_hp_floor,
            attenuation: atten * health_factor,
            fortifier: 1.0,
            pool_remaining: 1.0,
            effective: health_part - leak_effective,
        });
        b.push(Portion {
            pool: Pool::Health,
            dtype: led_sh_dtype,
            share: led_sh.0,
            column: led_sh.1,
            disrupt_amp: 1.0,
            guardian: led_guardian,
            past_shield: led_past_shield,
            // THE GATE, on the portion it actually multiplied. A field of its
            // own rather than folded into a neighbour, because a ledger whose
            // point is that every line is nameable cannot afford a line whose
            // name is somebody else's.
            shield_gate: led_gate_leak,
            virus_amp: mit.virus_amp,
            armor: led_hp_armor,
            floored: led_hp_floored,
            floor: led_hp_floor,
            attenuation: atten * health_factor,
            fortifier: 1.0,
            pool_remaining: 1.0,
            effective: leak_effective,
        });

        if raw > 0. && out.contacted_damage() == 0. && b.portions().is_empty() {
            // SubtractPools still emits the zero popup and primary proc row.
            let pool = if self.overguard > 0. { Pool::Overguard }
                else if self.shield > 0. && shares.toxin() == 0. { Pool::Shield }
                else { Pool::Health };
            b.portions[0] = Portion { pool, dtype: shares.dominant(), share: 1., ..Default::default() };
            b.n_portions = 1;
        }
        out = self.finish(p, now, og_part, shield_part, health_part, out, rules.resets_sentient_adaptation);
        out
    }

    /// SPEND THE POOLS. Split out of [`Self::apply`] because the ledger's
    /// early exit and the full path must not be two spellings of the pool
    /// arithmetic — a fight whose numbers depended on whether anyone was
    /// watching would be the one bug this whole feature exists to prevent.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish(
        &mut self,
        p: &Foe,
        now: f64,
        og_part: f64,
        shield_part: f64,
        health_part: f64,
        mut out: Settled,
        reset_adaptation: bool,
    ) -> Settled {
        if self.glass.is_some() && (og_part > 0.0 || shield_part > 0.0 || health_part > 0.0) { self.glass = None; }
        if p.mode == TargetMode::InfiniteHealth {
            if reset_adaptation { self.sentient.clear_adapted_resistances(); }
            return out;
        }

        if out.helmet_absorbed > 0.0 {
            self.head_armor = (self.head_armor - out.helmet_absorbed).max(0.0);
        }

        if og_part > 0.0 {
            self.overguard -= og_part;
            if self.overguard <= 0.0 {
                out.spilled += -self.overguard;
                self.overguard = 0.0;
                out.broken = Some(BrokenPool::Overguard);
            }
        }
        if shield_part > 0.0 {
            self.shield -= shield_part;
            if let Some(profile) = p.shield_recharge {
                self.recharge.damaged(shield_part, self.max_shield, self.shield <= 0.0, profile);
            }
            if self.shield <= 0.0 {
                out.spilled += -self.shield;
                self.shield = 0.0; // no spill
                if p.shield_gating_enabled { self.gate_until = now + 0.1; }
                out.broken = Some(if out.broken == Some(BrokenPool::Overguard) {
                    BrokenPool::ShieldAndOverguard
                } else {
                    BrokenPool::Shield
                });
            }
        }
        self.health -= health_part;
        if let Some(adapt) = &p.sentient_adaptation {
            self.sentient.on_damaged(self.health, self.max_health, reset_adaptation, &adapt.thresholds);
        }
        if self.health <= 0.0 {
            // READ BEFORE THE RESPAWN WIPES IT. Whichever instance takes the
            // bar past zero owns the whole excess — a DoT tick as much as a
            // bullet — and that is the same number as (everything that landed)
            // minus (the bar), because every instance before it was absorbed
            // whole.
            out.overkill = -self.health;
            // A THRAX DIES TWICE, and the FIGHT decides whether the second half
            // happens. The physical form falling is not a kill: no on-kill
            // buff, no drop, no respawn — every one of those waits for the
            // spectre, which no weapon can reach. Its bar is what is left of
            // the individual, and the statuses on the body go with the body.
            self.last_death_at = Some(now);
            if let Some(sp) = p.spectral {
                self.phase = Phase::Reforming { until: now + sp.delay_seconds };
                self.overguard = 0.0;
                self.shield = 0.0;
                self.health = self.max_health * sp.health_share;
                self.head_armor = 0.0;
                self.gate_until = 0.0;
                self.atten_window_start = now;
                self.atten_window_damage = 0.0;
                self.pool_histories.clear();
                self.damper = Default::default();
                return out;
            }
            if self.removed_base_armor > 0.0 {
                self.scaled_armor = p.armor_with_base(p.base_armor);
                self.removed_base_armor = 0.0;
            }
            self.sentient = Default::default();
            self.projector = Default::default();
            self.generation = self.generation.wrapping_add(1);
            self.phase = if self.respawn_cooldown_seconds > 0.0 {
                Phase::Respawning { until: now + self.respawn_cooldown_seconds }
            } else {
                Phase::Physical
            };
            self.overguard = self.max_overguard;
            self.max_shield = self.spawn_shield;
            self.shield = self.max_shield;
            self.recharge = super::shield_recharge::ShieldClock::spawn(now);
            self.health = self.max_health;
            self.head_armor = p.head_armor_group.map_or(0.0, |g| g.max_health);
            self.gate_until = 0.0;
            self.atten_window_start = now;
            self.atten_window_damage = 0.0;
            self.pool_histories.clear();
            self.damper = Default::default();
            self.first_kill_at.get_or_insert(now);
            out.killed = true;
        }
        out
    }
}
