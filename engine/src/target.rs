// SPDX-License-Identifier: AGPL-3.0-or-later
//! THE TARGET — who is being shot, as the fight sees them: pools scaled to a
//! level, the faction and its vulnerability columns, the body parts a shot can
//! land on, and how the fight treats a death.
//!
//! A catalog entry (`data::enemies`) becomes one of these; the fight, the arena
//! and the formation all hold one. It is the input, never the fight's state —
//! what a body has LEFT mid-fight is `fight::TargetState`.

use crate::rules::damage::{DamageType, DamageVector};
use crate::rules::math::{ComponentMath, Portable};
use crate::rules::scaling;

#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartingConditions {
    pub armor_strip_pct: f64,
    pub shield_strip_pct: f64,
    pub fixed_types: Option<u8>,
    pub extra_types: u8,
    pub statuses: std::collections::BTreeMap<String, StartingStatus>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingStatus {
    pub stacks: u16,
    pub seconds: f64,
    #[serde(default)]
    pub damage_per_tick: f64,
    #[serde(default)]
    pub slow_pct: f64,
}

/// WHAT A GUARDIAN EXIMUS'S AURA TAKES OFF.
///
/// wiki `Eximus` §Guardian, of the three rotating shields: they *"provide
/// '''90%''' damage reduction to all attacks to their allies in range, but not
/// for themselves or special units such as Demolishers, Capture targets, and
/// Bosses, and the damage reduction does not stack with other nearby Guardian
/// Eximus"*.
///
/// IT DOES NOT REACH OVERGUARD: *"Damage reduction does not apply to Overguard
/// of nearby units"* — so it is taken off what is LEFT once overguard has had
/// its share, never off the instance.
pub const GUARDIAN_AURA_DR: f64 = 0.90;

/// WHAT AN ANCIENT PROTECTOR'S AURA IS WORTH, as a multiple of the recipient's
/// maximum health.
///
/// wiki `Ancient Protector`: it *"Periodically emits '''4''' pulses, granting
/// each allied enemy within '''10''' meters '''200%''' of their maximum health
/// as Overguard per pulse"*, and *"Overguard granted by the Ancient is capped
/// at '''800%''' of a unit's maximum health"* — four pulses of 200% IS the cap,
/// so a body that has been in the aura is at it.
///
/// THE STEADY STATE, AND THAT IS THE MODELLED CASE. The pool decays at 6.67% a
/// second, but *"Multiple Ancients cannot increase the total, but rather
/// regenerates it up to the total"* — a living Protector tops it back up, and
/// the pulse PERIOD is not published, so a ramp or a sawtooth would be invented
/// rather than read. A fight against a body standing in a live aura is a fight
/// against the cap; `docs/UNMODELLED.md` §8 states what that leaves out.
///
/// NOT GRANTED TO A BODY THAT HAS ITS OWN: *"Cannot grant Overguard to itself,
/// other Ancients, the spectral forms of Thrax Centurion and Thrax Legatus, or
/// any enemy with innate Overguard"* — which is why this is a branch on the
/// innate pool rather than an addition to it.
pub const ANCIENT_PROTECTOR_OVERGUARD: f64 = 8.0;
/// The simulated target: base stats + level, scaled via [`scaling`].
///
/// Prefer building this through `data::enemies::EnemySpec::target_params`, which
/// rejects combinations that do not exist in-game (e.g. an Eximus of a unit
/// with no Eximus variant). Hand-built values are re-checked at spawn.
///
/// NOT `TargetParams`: `target` meant two things — this, and the BODY being
/// aimed at (`Run::target`, `Arena::target_at`) — and only one of them can
/// keep the word. `foe` is what thirty-six call sites already named their
/// parameter, so the type is catching up with them rather than inventing a
/// fourth word for an enemy.
///
/// The pair is `data::enemies::EnemySpec` — what the roster file says — and
/// this, the same shape as `WeaponBase` against a resolved panel: the spec,
/// and the spec brought to a level and ready to be fought.
#[derive(Debug, Clone)]
pub struct Foe {
    pub excess_damper: Option<crate::data::enemies::ExcessDamperSpec>,
    pub health_segments: Option<u32>,

    pub sentient_adaptation: Option<SentientAdaptation>,
    pub persistent_melee_multiplier: Option<f64>,
    pub suppress_void_attractor: bool,
    pub shield_gating_enabled: bool,
    /// Destructible flat-HP `ArmourGroup` mounted on `Part = HEAD` (e.g.
    /// Crewman 100 HP helmet on `RifleSpacemanDamageController`).
    pub head_armor_group: Option<crate::data::enemies::HeadArmorGroupSpec>,
    pub proxy_body_parts: Vec<Option<String>>,
    pub sever_body_chance: f64,
    pub proc_handlers: Option<crate::rules::status::SceneProcHandlers>,
    pub valid_double_procs: u32,
    pub magnetic_break_proxy: Option<crate::rules::status::HitProxy>,
    pub name: String,
    pub base_level: u32,
    pub level: u32,
    pub base_health: f64,
    pub base_armor: f64,
    pub base_overguard: f64,
    pub shield_recharge: Option<ShieldRecharge>,
    /// What this unit is worth in affinity BEFORE level scaling — the enemy
    /// file's own number. Scaled by `rules::scaling::affinity_multiplier` at the kill.
    pub base_affinity: f64,
    /// Base shields (mitigation order: Overguard → Shield → Health;
    /// Toxin bypasses shields but NOT overguard).
    pub base_shield: f64,
    /// M8: player Shield aura bonus, applied only in the post-level maximum query.
    pub shield_aura_bonus: f64,
    pub health_curve: scaling::Curve,
    pub shield_curve: scaling::Curve,
    /// Boss-type damage attenuation (Acolytes etc.); `None` = none.
    pub attenuation: Option<Attenuation>,
    /// Per-unit status stack caps; `None` = the normal per-status caps.
    pub stack_caps: Option<StackCaps>,
    /// Cold never converts on this target — see
    /// [`crate::data::enemies::EnemySpec::cannot_be_frozen`]. The stacks climb to
    /// the ordinary ten-stack cap and STAY there, so the Cold crit-damage bonus
    /// is up for the whole fight instead of being spent every tenth proc.
    pub cannot_be_frozen: bool,
    /// THE SECOND HALF OF A THRAX'S DEATH, when the FIGHT asked for it —
    /// `data::enemies::SpectralForm`. `None` is a unit that dies once, which is
    /// every other enemy and every fight that leaves the box unticked.
    pub spectral: Option<crate::model::SpectralForm>,
    /// Steel Path: health ×2.5 (armor and overguard untouched). The +100 level
    /// shift is a mission-spawn effect — pick `level` accordingly.
    pub steel_path: bool,
    /// Human squad size for the persistent-enemy spawn script, when active.
    pub persistent_spawn_squad: Option<u32>,
    /// A mission's Empowered Enemies and the squad size it reads
    /// ([`scaling::Empowered`]). Overguard is untouched: no source says the
    /// modifier reaches it.
    pub empowered: Option<(scaling::Empowered, u32)>,
    /// Eximus variant: boosted base health + overguard (wiki `Eximus`). Only
    /// legal when `can_be_eximus` — the combination is validated at spawn.
    pub eximus: bool,
    /// Whether this unit has an Eximus variant in-game (wiki
    /// `Eximus/Compatibilities`; Thrax units do not).
    pub can_be_eximus: bool,
    pub mercy_eligible: bool,
    pub tether_immune: bool,
    pub flying: bool,
    pub nullifier_radius_m: f64,
    /// IS THIS BODY STANDING IN A GUARDIAN EXIMUS'S AURA?
    ///
    /// The first effect this engine models that a body's OWN side gave it. A
    /// status is something a shot did to a body; this is the other direction,
    /// and it had nowhere to live: a body carried pools and a debuff pile and
    /// nothing else. `docs/UNMODELLED.md` names the rest of the class.
    ///
    /// WHO IS IN RANGE IS TOLD, NOT DERIVED. The wiki states no radius for the
    /// aura, so the scenario says which bodies stand in one rather than the
    /// engine inventing a distance. It does not stack, so a boolean says all
    /// there is — see [`GUARDIAN_AURA_DR`].
    pub guardian_aura: bool,
    pub starting_conditions: Option<Box<StartingConditions>>,
    /// IS THIS BODY STANDING IN AN ANCIENT PROTECTOR'S AURA?
    ///
    /// The second member of the class `guardian_aura` opened, and a different
    /// shape: that one takes damage off, this one puts a POOL in front of the
    /// body. See [`ANCIENT_PROTECTOR_OVERGUARD`] — the aura has a published
    /// radius (10 m), but the engine has no Protector standing anywhere, so
    /// this is told the same way.
    pub ancient_protector_aura: bool,
    /// Unit-level status immunities: these types are EXCLUDED from the proc
    /// draw (weights renormalize — wiki `Status_Effect` §Immunity
    /// Interactions). Mechanic states (Frozen, Overguard suppression) are NOT
    /// immunities: those procs are drawn normally and nulled on landing.
    pub status_immunities: Vec<DamageType>,
    pub overguard_blocks_microwave: bool,
    /// Combat faction — the match key for faction-damage mods (Bane/Expel).
    /// `Unknown` (the default for hand-made targets) means no faction mod
    /// applies. Set from the enemy YAML `combat_faction:` field.
    pub faction: crate::model::Faction,
    /// The post-U36 damage-type vulnerability columns (System B): this unit's
    /// own, keyed by `FactionDamageOverride ?? Faction`, plus the Overguard
    /// pool's. A per-COMPONENT multiplier, independent of `faction` above —
    /// the two systems have different keys and stack multiplicatively
    /// (docs/MECHANICS.md §8).
    pub type_mods: crate::data::factions::Columns,
    /// Canonical damage-column key, or `custom` for an inline replacement.
    pub damage_column: String,
    /// A FLAT MULTIPLIER THIS UNIT APPLIES INSIDE THE FACTION BRACKET, 1.0 on
    /// everything that does not declare one. It is NOT attenuation and not a
    /// vulnerability column: it rides `faction_at_time`, so it is re-applied at
    /// every derivation step exactly as a Bane is — ×m on a hit, ×m² on a
    /// status that hit applied (`faction_at`). 0.8 therefore reads ×0.8 and
    /// ×0.64, which is the shape it was measured in (MEASUREMENTS M89).
    pub faction_bracket_multiplier: f64,
    pub mode: TargetMode,
}

/// The SHAPE of one damage instance — what fraction of it is each type.
///
/// The defence side reads the shape twice: Toxin bypasses shields, and the
/// vulnerability column is per component. Passing a bare `toxin_frac` down
/// answers one of them and makes the next per-type question a growing list of
/// scalars, so the shape travels as one value.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeShares {
    amounts: [f64; DamageType::ALL.len()],
    sum: f64,
    nonzero: u32,
    positive: u32,
}

#[derive(Clone, Copy)]
struct ShareTypes(u32);

#[wfsim_gas_macro::metered]
impl Iterator for ShareTypes {
    type Item = DamageType;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.0 == 0 {
            return None;
        }
        let index = self.0.trailing_zeros() as usize;
        self.0 &= self.0 - 1;
        Some(DamageType::ALL[index])
    }
}

/// WHAT THE WIELDER TOOK FROM THEIR OWN BUILD, by damage type.
///
/// **NOBODY DIES HERE AND NOTHING IS APPLIED.** This arena has no Tenno to
/// damage — `nobody_shoots_back` is one of its declared classes — so self
/// damage is COUNTED and never paid. That is not a shrug: a card or a weapon
/// that charges the wielder is making a trade, and a model that drops the cost
/// prices the trade wrong even when it cannot simulate the consequence.
///
/// BY TYPE rather than a total, because the types are not interchangeable to a
/// reader: Heat over six seconds and one lump of Blast are different problems
/// and a single number cannot be either.
///
/// Truth's Flame is the first source — 100 Heat a second for six, every time a
/// Tennokai attack fails its kill — and it will not be the last: a self-damaging
/// launcher lands in the same accumulator with no new machinery.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SelfDamage([f64; DamageType::ALL.len()]);

#[wfsim_gas_macro::metered]
impl SelfDamage {
    pub fn add(&mut self, t: DamageType, v: f64) {
        self.0[t as usize] += v;
    }
    pub fn of(&self, t: DamageType) -> f64 {
        self.0[t as usize]
    }
    pub fn total(&self) -> f64 {
        self.0.iter().sum()
    }
    /// Every type that took something, biggest first — what a reader is shown.
    pub fn parts(&self) -> Vec<(DamageType, f64)> {
        let mut v: Vec<(DamageType, f64)> = DamageType::ALL
            .iter()
            .copied()
            .filter(|&t| self.0[t as usize] > 0.0)
            .map(|t| (t, self.0[t as usize]))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
    pub fn merge(&mut self, o: &Self) {
        for (a, b) in self.0.iter_mut().zip(o.0.iter()) {
            *a += b;
        }
    }
    pub fn scale(&self, k: f64) -> Self {
        let mut out = *self;
        for a in &mut out.0 {
            *a *= k;
        }
        out
    }
}

#[wfsim_gas_macro::metered]
impl TypeShares {
    /// THE BIGGEST SHARE — which type a mixed instance reads AS, for DISPLAY
    /// only. Same contract as `DamageVector::dominant`, and nothing in the
    /// damage path reads either.
    pub fn dominant(&self) -> DamageType {
        let mut best = 0;
        for i in 1..self.amounts.len() {
            if self.amounts[i] > self.amounts[best] {
                best = i;
            }
        }
        DamageType::ALL[best]
    }

    /// An instance that is entirely one type — a DoT tick, a Blast
    /// detonation, an arcane's flat instance.
    pub fn single(t: DamageType) -> Self {
        let bit = 1 << t as u32;
        let mut amounts = [0.0; DamageType::ALL.len()];
        amounts[t as usize] = 1.0;
        Self { amounts, sum: 1.0, nonzero: bit, positive: bit }
    }

    /// A hit's shape, from the vector it was quantized to. A zero vector has
    /// no shape and no damage; its multipliers come out 1.0 either way.
    pub fn of(v: &DamageVector) -> Self {
        Self::of_total(v, v.total())
    }

    /// Reuse the total of this exact vector when the caller already needs it.
    pub(crate) fn of_total(v: &DamageVector, total: f64) -> Self {
        let mut shares = Self::default();
        if total > 0.0 {
            for t in DamageType::ALL {
                let amount = v.get(t).component_ratio(total);
                shares.amounts[t as usize] = amount;
                shares.sum += amount;
                let bit = 1 << t as u32;
                if amount != 0.0 {
                    shares.nonzero |= bit;
                }
                if amount > 0.0 {
                    shares.positive |= bit;
                }
            }
        }
        shares
    }

    /// The Toxin share — what bypasses shields straight to health.
    pub fn toxin(&self) -> f64 {
        self.amounts[DamageType::Toxin as usize]
    }

    /// ONE TYPE'S SHARE of the instance — what Melee Influence copies, since
    /// it spreads *"that element's damage from the original attack"* and not
    /// the attack.
    pub fn share(&self, t: DamageType) -> f64 {
        self.amounts[t as usize]
    }

    #[inline]
    pub(crate) fn positive_types(&self) -> impl Iterator<Item = DamageType> + Copy {
        ShareTypes(self.positive)
    }

    #[inline]
    pub(crate) fn positive_weight(&self, col: &crate::data::factions::Column) -> f64 {
        if self.positive == self.nonzero && self.positive & col.modified_types() == 0 {
            return self.sum;
        }
        self.sum_for(col, self.positive_types())
    }

    /// Does this instance have a shape at all? A shapeless one (nothing but
    /// zeros) is treated as one untyped, neutral lump rather than as damage
    /// that vanishes — the shares are bookkeeping, never a gate on damage.
    #[inline]
    pub(crate) fn shaped(&self) -> bool {
        self.sum > 0.0
    }

    /// The whole instance's multiplier under a column. Each component takes
    /// its own factor, so with shares summing to 1 this is the weighted mean.
    #[inline]
    pub(crate) fn whole(&self, col: &crate::data::factions::Column) -> f64 {
        if self.shaped() { self.weighted(col) } else { 1.0 }
    }

    #[inline]
    fn weighted(&self, col: &crate::data::factions::Column) -> f64 {
        if col.all_finite() {
            if self.nonzero & col.modified_types() == 0 {
                return self.sum;
            }
            self.sum_for(col, ShareTypes(self.nonzero))
        } else {
            // Even an absent component participates when its multiplier is nonfinite.
            self.sum_for(col, DamageType::ALL)
        }
    }

    #[inline]
    fn sum_for(&self, col: &crate::data::factions::Column, types: impl IntoIterator<Item = DamageType>) -> f64 {
        let mut sum = 0.0;
        for t in types {
            sum += self.share(t) * col.get(t);
        }
        sum
    }

    /// The whole, shield-bypassing and shield-blocked portions under one column.
    #[inline]
    pub(crate) fn pool_portions(&self, col: &crate::data::factions::Column) -> (f64, f64, f64) {
        let toxin = self.toxin() * col.get(DamageType::Toxin);
        if !self.shaped() {
            return (1.0, toxin, 1.0);
        }
        let whole = self.weighted(col);
        (whole, toxin, whole - toxin)
    }

    /// THE BIGGEST SHARE THAT A SHIELD ACTUALLY STOPS — what the non-Toxin
    /// half of a split instance reads as. Same contract as [`Self::dominant`]
    /// and, like it, display only. Falls back to the whole instance's dominant
    /// where there is no non-Toxin share to speak of.
    pub(crate) fn dominant_non_toxin(&self) -> DamageType {
        let mut best: Option<usize> = None;
        for i in 0..self.amounts.len() {
            if DamageType::ALL[i] == DamageType::Toxin {
                continue;
            }
            let take = match best {
                None => true,
                Some(b) => self.amounts[i] > self.amounts[b],
            };
            if take {
                best = Some(i);
            }
        }
        match best {
            Some(b) if self.amounts[b] > 0.0 => DamageType::ALL[b],
            _ => self.dominant(),
        }
    }
}

/// Resolved NPC recharge curves from LotusDifficultyTable slots 9 and 10.
#[derive(Clone, Copy, Debug)]
pub struct ShieldRecharge {
    pub(crate) flat: f32,
    pub(crate) percent: f32,
    pub(crate) min_delay: f32,
    pub(crate) max_delay: f32,
    pub(crate) acceleration_scale: f32,
}

#[wfsim_gas_macro::metered]
impl ShieldRecharge {
    /// DifficultyTable 0x366bf2 blends the two power terms before adding one.
    fn level_scale(delta: f32, exponent: f32, multiplier: f32, high_exponent: f32, high_multiplier: f32) -> f32 {
        let low = (f64::from(delta).powf_portable(f64::from(exponent)) as f32) * multiplier;
        let high = (f64::from(delta).powf_portable(f64::from(high_exponent)) as f32) * high_multiplier;
        let t = (delta.clamp(70.0, 80.0) - 70.0) / 10.0;
        1.0 + (low + ((high - low) * (3.0 - (t + t))) * (t * t))
    }

    fn for_level(p: crate::data::enemies::ShieldRechargeSpec, level: u32) -> Self {
        let delta = level.saturating_sub(1) as f32;
        let inverse = 1.0 / Self::level_scale(delta, 1.2, 0.001, 0.4, 0.17);
        Self {
            flat: p.flat,
            percent: p.percent,
            min_delay: (3.0 * inverse).max(0.5),
            max_delay: (5.0 * inverse).max(3.0),
            // The client powf rounds this curve one ULP below the portable power.
            acceleration_scale: match level {
                5972 => f32::from_bits(0x43faca0f),
                _ => Self::level_scale(delta, 1.0, 0.08, 0.9, 0.2),
            },
        }
    }
}

#[wfsim_gas_macro::metered]
impl Foe {
    pub fn body_part_for_proxy<'a>(&self, proxy_index: usize, parts: &'a [BodyPart]) -> Option<&'a BodyPart> {
        let name = self.proxy_body_parts.get(proxy_index)?.as_ref()?;
        parts.iter().find(|part| part.name == *name)
    }

    pub(crate) fn melee_damage_multiplier(&self, player_melee: bool) -> f64 {
        if player_melee && self.persistent_spawn_squad.is_some() {
            self.persistent_melee_multiplier.unwrap_or(1.0)
        } else {
            1.0
        }
    }

    /// Explicit graphs override the scene eligibility fallback, independently of immunity.
    #[inline]
    pub fn proc_handlers(&self) -> crate::rules::status::SceneProcHandlers {
        match self.proc_handlers {
            Some(h) => h,
            None => crate::rules::status::SceneProcHandlers::from_scene_immunity(&self.status_immunities),
        }
    }
    /// A plain training dummy: no defenses, never dies. Damage passes through
    /// unmitigated, which keeps raw-damage calibration runs simple.
    pub fn training_dummy() -> Self {
        Self {
            sever_body_chance: 0.0,
            valid_double_procs: crate::model::ProcCounters::ORDINARY_MASK,
            proc_handlers: None,
            name: "training dummy".into(),
            magnetic_break_proxy: None,
            sentient_adaptation: None,
            persistent_melee_multiplier: None,
            suppress_void_attractor: false,
            shield_gating_enabled: true,
            head_armor_group: None,
            proxy_body_parts: Vec::new(),
            // A DUMMY DIES ONCE, like everything but a Thrax.
            spectral: None,
            base_level: 1,
            level: 1,
            base_health: 1.0,
            base_armor: 0.0,
            base_overguard: 0.0,
            base_affinity: 0.0,
            base_shield: 0.0,
            shield_recharge: None,
            shield_aura_bonus: 0.0,
            health_curve: scaling::health::UNAFFILIATED,
            shield_curve: scaling::shield::GRINEER, // unused at 0 shields
            attenuation: None, excess_damper: None, health_segments: None,
            stack_caps: None,
            cannot_be_frozen: false,
            steel_path: false,
            persistent_spawn_squad: None,
            empowered: None,
            eximus: false,
            can_be_eximus: false,
            mercy_eligible: false,
            tether_immune: false,
            flying: false,
            nullifier_radius_m: 0.,
            guardian_aura: false, starting_conditions: None,
            ancient_protector_aura: false,
            status_immunities: Vec::new(),
            overguard_blocks_microwave: false,
            faction: crate::model::Faction::Unknown,
            // A training dummy has no faction and takes damage as written.
            type_mods: crate::data::factions::Columns::NEUTRAL,
            damage_column: "unknown".into(),
            faction_bracket_multiplier: 1.0,
            mode: TargetMode::InfiniteHealth,
        }
    }

    /// Impossible-combination check (see `data::enemies` for the rigor rule).
    pub fn validate(&self) -> Result<(), String> {
        if self.eximus && !self.can_be_eximus {
            return Err(format!(
                "{} cannot be an Eximus: no such unit exists in-game",
                self.name
            ));
        }
        if self.health_segments.is_some_and(|n| n < 2) {
            return Err(format!("{} needs at least two health segments", self.name));
        }
        if self.excess_damper.is_some_and(|d| !d.threshold.is_finite() || d.threshold < 0.
            || !(0.0..=1.0).contains(&d.scale) || !d.window_seconds.is_finite() || d.window_seconds <= 0.) {
            return Err(format!("{} has invalid excess damper parameters", self.name));
        }
        if let Some(Attenuation::FilteredTier { filtered_tier }) = &self.attenuation {
            for curve in filtered_tier {
                let mut lower = 0.;
                for &(upper, reduction) in &curve.tiers {
                    if !upper.is_finite() || upper <= lower || !(0.0..=1.0).contains(&reduction) {
                        return Err(format!("{} has invalid attenuation tiers", self.name));
                    }
                    lower = upper;
                }
            }
        }
        if let Some(Attenuation::Fixed { fixed_post_crit: f }) = self.attenuation {
            let high = f.peak_high.unwrap_or(f.peak_fraction);
            let values = [f.peak_floor, f.dps_floor, f.peak_fraction, high, f.dps_low, f.dps_high];
            if f.upper_level == 0 || values.iter().any(|x| !x.is_finite() || *x < 0.)
                || (f.peak_floor == 0. && f.peak_fraction.min(high) == 0.)
                || (f.dps_floor == 0. && f.dps_low.min(f.dps_high) == 0.)
                || [f.recovery_seconds, f.native_pellet_factor].iter().any(|x| !x.is_finite() || *x <= 0.) {
                return Err(format!("{} requires positive attenuation parameters", self.name));
            }
        }
        Ok(())
    }

    /// Effective base health: Eximus units replace theirs with the boosted
    /// level-dependent value before the faction curve applies.
    pub(crate) fn effective_base_health(&self) -> f64 {
        if self.eximus {
            scaling::eximus_base_health(self.base_health, self.level, self.base_armor > 0.0)
        } else {
            self.base_health
        }
    }

    /// …AND THE SAME NUMBER WITHOUT THE MODE'S GIFT, which one mechanic reads
    /// and nothing else does.
    ///
    /// VERBATIM (Acid Shells): *"The Blast damage bonus does not account for
    /// the bonus Health given to enemies in The Steel Path, Archon Hunt, Deep
    /// Archimedea, and similar modes."* So a percentage of "maximum Health"
    /// there means the unit's own scaled maximum before the multiplier the
    /// MODE applies (Steel Path's or Empowered Enemies') — which is this, and
    /// it is `max_health()` on any fight that is not one of those modes.
    pub fn max_health_before_steel_path(&self) -> f64 {
        let delta = self.level.saturating_sub(self.base_level) as f64;
        self.effective_base_health() * self.health_curve.multiplier(delta)
    }

    /// Scaled max health at `level` (Steel Path ×2.5 and Empowered applied).
    pub fn max_health(&self) -> f64 {
        let delta = self.level.saturating_sub(self.base_level) as f64;
        let sp = if self.steel_path {
            scaling::STEEL_PATH_HEALTH_MULT
        } else {
            1.0
        };
        if let Some(squad) = self.persistent_spawn_squad {
            // SetupPersistentEnemy inverts the first integer maximum-health writeback.
            let scaled = (self.base_health as f32 * self.health_curve.multiplier_f32(delta)).round();
            let query = |base: f64| f64::from((base as f32 * sp as f32).trunc());
            if scaled <= 0. { return 0.; }
            let desired = query(f64::from(scaled)) * [0.75, 1.25, 2., 3.][squad.clamp(1, 4) as usize - 1];
            return query((desired * desired / query(desired.trunc())).trunc()) * self.empowered_mults().0;
        }
        self.effective_base_health() * self.health_curve.multiplier(delta) * sp * self.empowered_mults().0
    }

    /// `(health and shields, armor)` from the mission's Empowered Enemies.
    #[inline]
    fn empowered_mults(&self) -> (f64, f64) {
        match self.empowered {
            Some((e, squad)) => e.multipliers(squad),
            None => (1.0, 1.0),
        }
    }

    /// Scaled armor (spawn minimum 200, cap 2,700; Steel Path does not touch
    /// armor since U36). The Icebind's multiplier lands on the scaled value and
    /// the cap still holds: no source lets an enemy's armor exceed 2,700.
    pub fn armor(&self) -> f64 {
        self.queried_armor(self.armor_with_base(self.base_armor))
    }

    pub(crate) fn queried_armor(&self, scaled: f64) -> f64 {
        if self.persistent_spawn_squad.is_some() { scaled.trunc() } else { scaled }
    }

    pub(crate) fn armor_with_base(&self, base: f64) -> f64 {
        let a = scaling::armor_at(base, self.level, self.base_level);
        (a * self.empowered_mults().1).min(scaling::ARMOR_CAP)
    }

    /// M8: Shield maximum queries round around the level-scaled stored maximum.
    pub fn max_shield(&self) -> f64 {
        let delta = self.level.saturating_sub(self.base_level) as f64;
        let sp = if self.steel_path {
            scaling::STEEL_PATH_SHIELD_AURA
        } else {
            1.0
        };
        let mode = self.empowered_mults().0 as f32;
        let aura = (1.0_f32 + self.shield_aura_bonus as f32).max(0.0);
        // M8: Empowered installation uses the assumed Steel Path ordering.
        scaling::shield_maximum(self.base_shield, self.shield_curve, delta,
            &[sp, mode], &[sp, mode, aura])
    }

    /// Scaled overguard (uses `level − 1`; no Steel Path bonus documented).
    /// Eximus base overguard is 12; no in-game unit combines innate overguard
    /// with Eximus status, so the max() is only a defensive guess.
    pub fn overguard(&self) -> f64 {
        let base = if self.eximus {
            scaling::EXIMUS_BASE_OVERGUARD.max(self.base_overguard)
        } else {
            self.base_overguard
        };
        let innate = scaling::overguard_at(base, self.level);
        // …AND WHAT AN ALLY PUT THERE, which a body with its own is refused by
        // name — see [`ANCIENT_PROTECTOR_OVERGUARD`]. A MULTIPLE OF HEALTH
        // rather than a level curve of its own: the wiki states it against the
        // recipient's maximum health, so it scales exactly as that does and
        // Steel Path carries into it without being mentioned.
        if self.ancient_protector_aura && innate <= 0.0 {
            return self.max_health() * ANCIENT_PROTECTOR_OVERGUARD;
        }
        innate
    }
}

/// What happens when the target's health reaches zero.
///
/// These are simulator conveniences for calibration (the real Simulacrum has
/// neither an enemy-invincibility nor an instant-respawn toggle):
/// - `InfiniteHealth`: pools never deplete — measure steady per-shot damage
///   against a fixed defensive state.
/// - `InstantRespawn`: the target dies and instantly respawns in place at full
///   pools; overkill damage is lost. **Decision: no on-death
///   transformation is modeled** (e.g. Thrax spectral forms are skipped — the
///   respawned target is always the physical form).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    InfiniteHealth,
    InstantRespawn,
}

pub use crate::data::enemies::AttenuationSpec as Attenuation;

pub use crate::data::enemies::SentientAdaptationSpec as SentientAdaptation;

/// Per-unit status stack caps (Acolytes: general 4, Impact and Puncture 3).
#[derive(Debug, Clone, Copy)]
pub struct StackCaps {
    pub general: usize,
    pub impact: usize,
    pub puncture: usize,
}

/// One aimable location on the target (wiki `Enemy_Body_Parts`).
#[derive(Debug, Clone)]
pub struct BodyPart {
    pub melee_multiplier: Option<f64>,
    pub fixed_damage_multiplier: f64,
    pub crit_tier_bonus: i32,

    pub flat_crit_chance: f64,
    pub crit_damage_multiplier: Option<f64>,
    pub radial_preserves_crit: bool,
    pub name: String,
    /// Relative probability of a shot landing here (weights are normalized).
    pub aim_weight: f64,
    /// Location damage multiplier.
    pub multiplier: f64,
    /// A HEAD: what the shot is WORTH. The part's own multiplier, the additive
    /// headshot-damage bracket (Deadhead, Prowl, a sniper's zoom) and the 1.5x
    /// rate a head takes Weak Point Damage at, all hang off this — and so does
    /// Incarnon charge, which the wiki lists under Heads.
    pub is_head: bool,
    /// A WEAK POINT: what the shot TRIGGERS. "On weak point hit" and "on weak
    /// point kill" effects, the weak-point critical-chance bracket, and Weak
    /// Point Damage itself.
    ///
    /// NOT A SYNONYM FOR A HEAD, and that is the whole reason it exists: the
    /// wiki calls them *"distinct, but mostly overlapping categories"*, and
    /// Update 44 made the overlap smaller — every Bursa's and MOA's rear is a
    /// weak point that is not a head. It runs the other way too: the
    /// Ropalolyst's head and the H-09 Efervon Tank's proboscises are heads that
    /// are not weak points, so they pay the multiplier and fire none of the
    /// triggers.
    ///
    /// A part that states neither is a bodyshot.
    pub is_weak_point: bool,
    /// Eligible for the critical-location bonus (the `2*cd` fold-in). False
    /// for e.g. MOA fanny packs and helmeted Corpus heads; locations at 1x
    /// never get the bonus regardless of this flag.
    pub crit_bonus: bool,
}

/// WHICH POOL a portion of a damage instance landed in.
///
/// The game pops ONE NUMBER PER POOL, which is why this is carried rather than
/// summed away: Toxin bypasses a shield while its siblings do not, so a single
/// pellet on a shielded Corpus unit shows two numbers side by side. An engine
/// that reports their sum cannot be checked against a recording.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Pool {
    Overguard,
    Shield,
    /// THE DEFAULT, because it is the pool every fight ends in and the only one
    /// a target is guaranteed to have.
    #[default]
    Health,
}

#[wfsim_gas_macro::metered]
impl Pool {
    pub fn name(self) -> &'static str {
        match self {
            Pool::Overguard => "overguard",
            Pool::Shield => "shield",
            Pool::Health => "health",
        }
    }
}

/// AT WHAT RATE A PART TAKES WEAK POINT DAMAGE — the wiki's own three cases
/// (Enemy Body Parts §Heads, §Weak Points), written once because three sites
/// ask and a fourth will.
///
/// *"If the weak point is also a head, then bonuses apply at 1.5x rate"*;
/// *"If the weak point is not a head, applies at normal rate"*; and a part
/// that is no weak point at all takes none, however large its own multiplier
/// (the Leaping Thrasher's 3x skull is strictly a bodyshot location).
#[wfsim_gas_macro::metered]
pub fn weak_point_damage_rate(part: &BodyPart) -> f64 {
    match (part.is_weak_point, part.is_head) {
        (true, true) => 1.5,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

#[wfsim_gas_macro::metered]
impl Default for BodyPart {
    fn default() -> Self {
        Self {
            melee_multiplier: None, fixed_damage_multiplier: 1., crit_tier_bonus: 0,
            flat_crit_chance: 0., crit_damage_multiplier: None, radial_preserves_crit: false,
            name: String::new(), aim_weight: 0., multiplier: 0., is_head: false,
            is_weak_point: false, crit_bonus: false,
        }
    }
}

#[wfsim_gas_macro::metered]
impl BodyPart {
    pub(crate) fn location_multiplier(&self, melee: bool) -> f64 {
        if melee { self.melee_multiplier.unwrap_or(self.multiplier) } else { self.multiplier }
    }

    pub(crate) fn critical_damage(&self, head_mult: f64, damage: f64) -> f64 {
        let ordinary = if self.crit_bonus && head_mult > 1. && self.multiplier > 1. { 2. } else { 1. };
        self.crit_damage_multiplier.unwrap_or(ordinary) * damage
    }

    /// A generic humanoid: body 1x, head 3x (headshot-triggering, crit-bonus
    /// eligible), aimed at 50/50.
    pub fn humanoid() -> Vec<BodyPart> {
        vec![
            BodyPart {
                name: "body".into(),
                aim_weight: 0.5,
                multiplier: 1.0,
                is_head: false,
                is_weak_point: false,
                crit_bonus: false,
                ..Default::default()
            },
            BodyPart {
                name: "head".into(),
                aim_weight: 0.5,
                multiplier: 3.0, // humanoid head (wiki: Enemy_Body_Parts)
                is_head: true,
                is_weak_point: true,
                crit_bonus: true,
                ..Default::default()
            },
        ]
    }
}

/// A CATALOG ENTRY BECOMES A TARGET here, not in the catalog: the enemy file
/// says what a unit is, and only the layer that holds `Foe` says what
/// the fight makes of it.
#[wfsim_gas_macro::metered]
impl crate::data::enemies::EnemySpec {
    /// Build the simulation target. Fails on combinations that do not exist
    /// in-game (e.g. `eximus` for a unit with no Eximus variant).
    pub fn target_params(
        &self,
        level: u32,
        steel_path: bool,
        eximus: bool,
        mode: TargetMode,
    ) -> Result<Foe, String> {
        self.target_params_in_squad(level, steel_path, eximus, mode, 1)
    }

    pub fn target_params_in_squad(&self, level: u32, steel_path: bool, eximus: bool,
        mode: TargetMode, squad: u32) -> Result<Foe, String> {
        let persistent = steel_path && self.steel_path_persistent_spawn;
        if eximus && !self.can_be_eximus {
            return Err(format!(
                "{} cannot be an Eximus: no such unit exists in-game \
                 (wiki Eximus/Compatibilities)",
                self.name
            ));
        }
        if let Some(p) = self.shield_recharge {
            if [p.flat, p.percent].iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err(format!("{}: shield recharge needs finite nonnegative rates", self.name));
            }
        }
        // The damage table defines the columns. A faction it
        // does not name takes every type as written, so this cannot fail.
        // A CUSTOM ENEMY MAY BRING ITS OWN COLUMN, and then it is the answer —
        // see `damage_modifiers`. The Overguard pool keeps the table's own
        // column either way: Overguard is a layer over the enemy rather than
        // part of it, and a player inventing a target does not get to invent
        // that.
        let type_mods = if self.damage_modifiers.is_some() {
            crate::data::factions::Columns {
                faction: crate::data::factions::Column::from_multipliers(&self.inline_column()?),
                overguard: crate::data::factions::overguard_column(),
            }
        } else {
            crate::data::factions::columns_for(self.damage_column_key())
        };
        let mut sentient_adaptation = self.sentient_adaptation.clone();
        if let Some(spec) = &mut sentient_adaptation {
            if spec.thresholds.len() > 4 || spec.thresholds.iter().any(|th|
                !(0.0..=1.0).contains(&th.health_pct) || !(0.0..=1.0).contains(&th.damage_resistance)
            ) {
                return Err(format!("{}: invalid adaptation thresholds", self.name));
            }
            spec.thresholds.sort_by(|a, b| b.health_pct.total_cmp(&a.health_pct));
        }
        Ok(Foe {
            sentient_adaptation,
            persistent_melee_multiplier: self.persistent_melee_multiplier,
            suppress_void_attractor: self.suppress_void_attractor,
            shield_gating_enabled: self.shield_gating_enabled,
            head_armor_group: self.head_armor_group,
            proxy_body_parts: self.hit_proxies.iter().map(|p| p.body_part.clone()).collect(),
            proc_handlers: None,
            sever_body_chance: self.sever_body_chance,
            valid_double_procs: match &self.valid_double_procs {
                None => crate::model::ProcCounters::ORDINARY_MASK,
                Some(types) => {
                    let mut mask = 0;
                    for &kind in types {
                        let Some(kind) = crate::model::ProcType::new(kind) else {
                            return Err(format!("invalid ValidDoubleProcs id {kind}"));
                        };
                        mask |= 1 << kind.id();
                    }
                    mask
                }
            },
            magnetic_break_proxy: crate::rules::status::magnetic_break_proxy(&self.hit_proxies),
            name: self.name.clone(),
            base_level: self.stats.base_level,
            level,
            base_health: self.stats.health,
            base_armor: self.stats.armor,
            base_overguard: self.stats.overguard,
            base_affinity: self.stats.affinity,
            base_shield: self.stats.shield,
            shield_recharge: self.shield_recharge.map(|p| ShieldRecharge::for_level(p, level)),
            shield_aura_bonus: 0.0,
            health_curve: self.scaling_faction.health_curve(),
            shield_curve: self.scaling_faction.shield_curve(),
            attenuation: self.attenuation.clone(),
            excess_damper: self.excess_damper,
            health_segments: self.health_segments,
            faction_bracket_multiplier: self.faction_bracket_multiplier,
            stack_caps: self.status_stack_caps.map(|c| StackCaps {
                general: c.general,
                impact: c.impact,
                puncture: c.puncture.unwrap_or(c.general),
            }),
            cannot_be_frozen: self.cannot_be_frozen,
            // OFF UNLESS THE FIGHT ASKS. `spectral_form` is what the second
            // half of this unit's death WOULD be; a fight that has never heard
            // of the switch cannot get it, which is why this is `None` here and
            // filled by the caller rather than read off the spec.
            spectral: None,
            steel_path,
            persistent_spawn_squad: persistent.then_some(squad.clamp(1, 4)),
            // OFF UNLESS THE FIGHT ASKS: a property of the mission, not the unit.
            empowered: None,
            eximus,
            can_be_eximus: self.can_be_eximus,
            mercy_eligible: self.mercy_eligible,
            tether_immune: self.tether_immune,
            flying: self.flying,
            nullifier_radius_m: self.nullifier_radius_m,
            // OFF UNLESS THE FIGHT ASKS, the same way `spectral` is: whether a
            // body stands in a Guardian's aura is a fact about the FIGHT, not
            // about the unit, so the scenario fills it and the spec cannot.
            guardian_aura: false, starting_conditions: None,
            ancient_protector_aura: false,
            type_mods,
            damage_column: if self.damage_modifiers.is_some() { "custom" } else { self.damage_column_key() }.to_string(),
            overguard_blocks_microwave: self.overguard_blocks_microwave,
            status_immunities: self
                .status_immunities
                .iter()
                .map(|k| {
                    crate::rules::damage::DamageType::from_name(k)
                        .ok_or_else(|| format!("{}: no damage type named '{k}'", self.name))
                })
                .collect::<Result<Vec<_>, _>>()?.into_iter()
                .chain(self.steel_path_extra_immunities().iter().copied().filter(|_| steel_path)).collect(),
            faction: self
                .combat_faction
                .as_deref()
                .map(crate::model::Faction::from_name)
                .unwrap_or(crate::model::Faction::Unknown),
            mode,
        })
    }

    /// This enemy's inline column, resolved against the damage-type names.
    ///
    /// A NAME IT DOES NOT KNOW IS AN ERROR rather than a silently ignored
    /// entry: the whole point of the field is to state something unusual, and
    /// "heatt: 0" that quietly does nothing is a target the reader believes is
    /// immune and is not.
    fn inline_column(&self) -> Result<Vec<(crate::rules::damage::DamageType, f64)>, String> {
        let m = match &self.damage_modifiers {
            Some(m) => m,
            None => return Ok(Vec::new()),
        };
        m.iter()
            .map(|(k, v)| {
                let t = crate::rules::damage::DamageType::from_name(k)
                    .ok_or_else(|| format!("{}: no damage type named '{k}'", self.name))?;
                if !(0.0..=100.0).contains(v) {
                    return Err(format!("{}: {k} x{v} is not a damage multiplier", self.name));
                }
                Ok((t, *v))
            })
            .collect()
    }

    /// Body parts with explicit aim weights, matched by part name. Every
    /// weight must name an existing part (typos are errors, not 0% aim).
    pub fn aim_parts(&self, weights: &[(&str, f64)]) -> Result<Vec<BodyPart>, String> {
        weights
            .iter()
            .map(|(name, w)| {
                let p = self
                    .body_parts
                    .iter()
                    .find(|p| p.name == *name)
                    .ok_or_else(|| format!("{} has no body part named '{name}'", self.name))?;
                Ok(BodyPart {
                    name: p.name.clone(),
                    aim_weight: *w,
                    multiplier: p.multiplier,
                    is_head: p.is_head,
                    is_weak_point: p.is_weak_point(),
                    crit_bonus: p.crit_bonus,
                    flat_crit_chance: p.flat_crit_chance,
                    melee_multiplier: p.melee_multiplier,
                    fixed_damage_multiplier: p.fixed_damage_multiplier,
                    crit_tier_bonus: p.crit_tier_bonus,
                    crit_damage_multiplier: p.crit_damage_multiplier,
                    radial_preserves_crit: p.radial_preserves_crit,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_portions_match_separate_queries_in_component_order() {
        use crate::data::factions::Column;
        use DamageType::{Cinematic, Impact, Slash, Toxin, Void};
        let mixed = DamageVector::new().with(Slash, 7.0).with(Toxin, 23.0).with(Cinematic, 0.25);
        let cancellation = DamageVector::new().with(Impact, -1e30).with(Toxin, 1e30).with(Cinematic, 7.0);
        let mut dense = DamageVector::new();
        for ty in DamageType::ALL {
            dense.set(ty, f64::from((ty as u32 + 1).pow(2)) / 11.0);
        }
        let columns = [
            Column::NEUTRAL,
            crate::data::factions::column("grineer"),
            crate::data::factions::overguard_column(),
            Column::from_multipliers(&[(Slash, 0.0), (Toxin, -0.0), (Cinematic, 1.5)]),
            Column::from_multipliers(&[(Toxin, -1.5), (Cinematic, f64::MAX)]),
            Column::from_multipliers(&[(Void, f64::INFINITY)]),
            Column::from_multipliers(&[(Toxin, f64::NAN)]),
            Column::from_multipliers(&[(Toxin, f64::NAN), (Toxin, 1.0)]),
        ];
        let eq = |got: f64, want: f64| {
            if want.is_nan() {
                assert!(got.is_nan(), "{got:?} is not NaN");
            } else {
                assert_eq!(got.to_bits(), want.to_bits(), "{got:?} vs {want:?}");
            }
        };
        for vector in [DamageVector::new(), mixed, mixed.with(Impact, -2.0), cancellation,
            dense, DamageVector::new().with(Toxin, 1.0), DamageVector::new().with(Void, 1.0),
            mixed.with(Void, f64::INFINITY)] {
            let total = vector.total();
            let amounts = DamageType::ALL.map(|ty| if total > 0.0 { vector.get(ty) / total } else { 0.0 });
            let shares = TypeShares::of_total(&vector, total);
            let shaped = amounts.iter().fold(0.0, |sum, &x| sum + x) > 0.0;
            assert_eq!(shares.shaped(), shaped);
            assert_eq!(shares.positive_types().collect::<Vec<_>>(), DamageType::ALL.into_iter()
                .filter(|&ty| amounts[ty as usize] > 0.0).collect::<Vec<_>>());
            for col in columns {
                let mut weighted = 0.0;
                let mut positive_weight = 0.0;
                for ty in DamageType::ALL {
                    let amount = amounts[ty as usize];
                    eq(shares.share(ty), amount);
                    weighted += amount * col.get(ty);
                    if amount > 0.0 {
                        positive_weight += amount * col.get(ty);
                    }
                }
                let whole = if shaped { weighted } else { 1.0 };
                let toxin = amounts[Toxin as usize] * col.get(Toxin);
                let blocked = if shaped { whole - toxin } else { 1.0 };
                let (a, b, c) = shares.pool_portions(&col);
                eq(a, whole);
                eq(b, toxin);
                eq(c, blocked);
                eq(shares.whole(&col), whole);
                eq(shares.positive_weight(&col), positive_weight);
            }
        }
    }

    #[test]
    fn empowered_shield_applies_multiplier_before_level_scaling() {
        for (mode, maximum_squad) in [(scaling::Empowered::Archimedea, 4), (scaling::Empowered::Icebind, 6)] {
            for squad in 1..=maximum_squad {
                let multiplier = mode.multipliers(squad).0 as f32;
                let expected = scaling::shield_maximum(120.0, scaling::shield::CORRUPTED, 99.0, &[multiplier], &[multiplier]);
                let foe = Foe { base_shield: 120.0, level: 100,
                    shield_curve: scaling::shield::CORRUPTED,
                    empowered: Some((mode, squad)), ..Foe::training_dummy() };
                assert_eq!(foe.max_shield(), expected, "{mode:?}/{squad}");
                assert!(foe.max_shield() > scaling::shield_maximum(120.0, scaling::shield::CORRUPTED, 99.0, &[], &[]));
            }
        }
    }

    /// THE ICEBIND MULTIPLIES ARMOR BELOW THE CAP AND NOT PAST IT.
    #[test]
    fn empowered_armor_multiplies_then_caps() {
        let foe = |armor: f64| Foe {
            base_armor: armor,
            empowered: Some((scaling::Empowered::Icebind, 6)),
            ..Foe::training_dummy()
        };
        assert_eq!(foe(200.0).armor(), 1800.0);
        assert_eq!(foe(1000.0).armor(), scaling::ARMOR_CAP);
        let arch = Foe { empowered: Some((scaling::Empowered::Archimedea, 4)), ..foe(200.0) };
        assert_eq!(arch.armor(), 200.0, "Archimedea leaves armor alone");
    }
}
