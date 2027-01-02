// SPDX-License-Identifier: AGPL-3.0-or-later
//! The TENNO — the player side of a fight, loaded from `data/tenno/`.
//!
//! A fight has TWO actors; this is the player. It carries what the player IS
//! (a Warframe's stat block) and what the player is DOING ([`TennoState`]), and
//! both reach the calculation. Field names are the wiki's own
//! (`Module:Warframes/data`), so a transcribed frame fills them in rather than
//! needing a second vocabulary.
//!
//! `data/tenno/default.yaml` is the NEUTRAL Tenno — no frame chosen, no
//! abilities running, aiming down sights — which a scenario starts from and
//! overrides, so every field has a defined meaning at its default.
//!
//! `health` / `shield` are still PLACEHOLDERS at 1 (see the yaml): nothing
//! reads them, because nothing shoots BACK yet. What is waiting on that, all
//! currently recorded as unmodelled:
//! - Secondary Fortifier — Overguard gained per damage dealt to Overguard;
//! - self-stagger from one's own radial attacks (Cautious Strike);
//! - the GunCO "Adding" omission list, which is mostly Warframe abilities
//!   (Vex Armor, Eclipse, Furious Javelin, Parasitic Link) — MECHANICS §6.

use std::sync::OnceLock;

use serde::Deserialize;
use crate::model::{TennoCondition, TennoScaledTerm, TennoStat};
use crate::rules::damage::{DamageType, DamageVector};

fn incoming_channels<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<DamageVector>, D::Error> {
    use serde::de::Error;
    let weights = std::collections::BTreeMap::<String, f64>::deserialize(d)?;
    let mut channels = DamageVector::new();
    for (name, weight) in weights {
        let ty = DamageType::from_name(&name).ok_or_else(|| D::Error::custom("unknown incoming damage type"))?;
        if weight < 0.0 {
            return Err(D::Error::custom("negative incoming damage weight"));
        }
        channels.set(ty, weight);
    }
    if !channels.total().is_finite() || channels.total() <= 0.0 {
        return Err(D::Error::custom("incoming damage weights need a positive finite total"));
    }
    Ok(Some(channels))
}

/// One scenario hit at the block/redirection stage. Ally distance is in metres.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
pub struct IncomingHit {
    #[serde(default)]
    pub projectile: bool,
    pub at: f64,
    pub damage: f64,
    /// Relative channel weights for an attack or a scheduled enemy status tick.
    #[serde(default, deserialize_with = "incoming_channels")]
    pub damage_types: Option<DamageVector>,
    pub blocking: bool,
    pub ally_distance_m: Option<f64>,
    pub source_body: Option<usize>,
    #[serde(default)]
    pub windup_seconds: f64,
}

/// Ranked (chance or fraction of maximum health, duration in seconds).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HitArcanes {
    pub pistol_ammo: Option<(f32, f64)>,
    pub ability_regen: Option<(f32, f64)>,
}

/// The player's stat block plus what the player is doing — the fight's second
/// actor, and the counterpart of [`crate::target::Foe`].
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Tenno {
    pub id: String,
    pub name: String,
    /// PLACEHOLDER (1). Not a Warframe value — nothing shoots back yet.
    pub health: f64,
    /// PLACEHOLDER (1). Not a Warframe value.
    pub shield: f64,
    /// Above shields, and blocks status. 0 is its true unbuffed value.
    pub overguard: f64,
    #[serde(default)]
    pub incoming_hits: Vec<IncomingHit>,
    /// Intervals during which the scenario holds another weapon.
    #[serde(default)]
    pub melee_holsters: Vec<[f64; 2]>,
    #[serde(default)]
    pub carried_gore_chance: f64,
    #[serde(default)]
    pub carried_life_steal: f64,
    #[serde(default)]
    pub carried_block_combo: f64,
    #[serde(default)]
    pub carried_dagger_strip: f64,
    /// Mitigates health damage only, and the number **Primary Bulwark** reads:
    /// "+1% damage for each unit of armor past 1,000". 0 = no frame chosen.
    pub armor: f64,
    /// MAX energy — the pool, not what is left in it (that is
    /// [`TennoState::energy_pct`]). **Primary Overcharge** reads both.
    pub energy: f64,
    /// Sprint multiplier (wiki `Sprint`; Loki Prime 1.25), and the first
    /// PLAYER stat a weapon perk reads: the Latron family's Swift Punishment is
    /// "With Sprint Speed 1.2 or Higher: +30% Direct Damage per Status Type".
    ///
    /// The neutral player's is 0.9, the SLOWEST a frame has. Same rule as every other field here: with no frame chosen
    /// the wielder claims nothing, so a perk gated on speed is OFF until
    /// someone says who is carrying the gun. A default of 1.0 would have been
    /// a frame nobody named, and it would have
    /// paid out on a build that cannot reach the threshold.
    #[serde(default = "slowest_frame")]
    pub sprint: f64,
    /// What the player is DOING.
    #[serde(default)]
    pub state: TennoState,
    /// …and what the player BRINGS, as mod-bucket adds. See [`StatBonuses`].
    /// Empty on the neutral player, which is the fight the board is scored
    /// under and the honest default: with nobody having said otherwise, this
    /// weapon is getting nothing it did not earn.
    #[serde(default)]
    pub bonuses: StatBonuses,
    /// THE SQUAD'S AURAS. On the Tenno rather than the build, because an aura
    /// is the WARFRAME's: two players with the same gun and different squads
    /// are two fights, which is the rule `data/abilities/` already follows —
    /// and it is why an aura can no more reach the BOARD than Roar can.
    #[serde(default)]
    pub auras: Vec<crate::data::auras::AuraPick>,
    /// …AND THE FRAME'S ARCHON SHARDS, up to five sockets. Same placement and
    /// the same reason: this block is what becomes a real Warframe when frames
    /// are built, so everything put here transfers rather than moves.
    #[serde(default)]
    pub shards: Vec<crate::data::shards::ShardPick>,
    /// THE WIELDER'S ABILITY STRENGTH, as a fraction (1.0 = 100%) — the linked
    /// Warframe build's `FrameStat::AbilityStrength`, or 1.0 when no build says
    /// otherwise, which is what the board is scored under.
    ///
    /// It is the WIELDER's and not the fight's: an EXALTED weapon's damage is
    /// its ability's at 100% strength, so the frame that summons it is what
    /// scales it (`WeaponBase::exalted`).
    #[serde(default = "full_strength")]
    pub ability_strength: f64,
    /// Per-ability-slot additive Ability Strength bonuses (slots 1..=4, 0-indexed),
    /// e.g. Precision Intensify (+0.90 in index 3 for the 4th ability slot).
    #[serde(default)]
    pub ability_slot_strength_bonus: [f64; 4],
    /// Equipped ability id per slot `(ability_id, slot_1_to_4)` on the linked
    /// Warframe build (including Helminth infusions).
    #[serde(default)]
    pub ability_slots: Vec<(String, u8)>,
    /// …AND ITS ABILITY DURATION, the same way. An augment's own seconds are
    /// scaled by it: *"The duration increase per enemy killed is affected by
    /// Ability Duration"* (W`Eternal_War`).
    #[serde(default = "full_strength")]
    pub ability_duration: f64,
    #[serde(default = "full_strength")]
    pub ability_range: f64,
    /// THE AUGMENTS THE WIELDER'S BUILD SEATS, by mod id — `Resolved::augments`.
    /// An ability reads it to know whether the frame casting it carries its
    /// card; empty on a wielder with no build, which is what the board scores.
    #[serde(default)]
    pub augments: Vec<String>,
    /// ABILITY EFFICIENCY, as a fraction: `cost x max(2 - efficiency, 25%)`.
    #[serde(default = "full_strength")]
    pub ability_efficiency: f64,
    /// CASTING SPEED, as a share: `time / (1 + bonus)`.
    #[serde(default)]
    pub casting_speed_bonus: f64,
    /// THE LINKED OPERATOR'S ACTIVE FOCUS SCHOOL, whose passives and triggered
    /// nodes apply to the Warframe (`data::casting`). Empty reads as no school.
    #[serde(default)]
    pub operator_school: String,
    /// THE LINKED OPERATOR'S TEKTOLYST ARTIFACT ARCANE (`data/artifact_arcanes/`).
    #[serde(default)]
    pub operator_artifact_arcane: Option<String>,
    /// THE STRENGTH AN EXALTED WEAPON WAS SUMMONED AT — the snapshot its cast
    /// took (`data::casting::Summon`). `None` reads [`Self::ability_strength`].
    #[serde(default)]
    pub summon_strength: Option<f64>,
    /// The wielder's arcanes that move a cast's strength (`data::casting`).
    #[serde(default)]
    pub cast_arcanes: crate::model::CastArcanes,
    /// …and the ones that arm a buff on a weapon of their slot (Arcane Fury).
    #[serde(skip)]
    pub weapon_buffs: Vec<crate::model::WielderBuff>,
    #[serde(skip)]
    pub hit_arcanes: HitArcanes,
    /// Set ids contributed by the linked Warframe, companion, and holstered gear.
    #[serde(default)]
    pub mod_sets: Vec<String>,
    /// Optional `(set_id, mod_id)` pairs for exact duplicate-mod deduplication across slots.
    #[serde(default)]
    pub mod_set_members: Vec<(String, String)>,
    /// WHAT A COMPANION'S CARDS PILE ON ITS WEAPON per hit (Fired Up), at the
    /// ranks seated — `data::companions::CompanionBuild::element_per_hit`.
    #[serde(skip)]
    pub element_per_hit: Option<crate::model::ElementPerHit>,
    /// CONTAGIOUS BOND on the companion body (`Proliferation`), at the seated rank.
    #[serde(skip)]
    pub contagious_bond: Option<crate::model::ContagiousBond>,
    /// `Tek Collateral` unscoped critical damage bonus inside a Tek Marked Zone.
    #[serde(default)]
    pub tek_collateral: f64,
    /// Companion ability duration multiplier (e.g. `1.30` from `Tek Enhance`).
    #[serde(default = "full_strength")]
    pub companion_ability_duration: f64,
    /// `Strain Fever` companion damage bonus per active cyst (`0.10..0.40`).
    #[serde(default)]
    pub strain_fever_per_cyst: f64,
    /// `Strain Eruption` `(radius_m, current_health_ratio)` per exploding maggot.
    #[serde(default)]
    pub strain_eruption: Option<(f64, f64)>,
    /// Linked companion compatibility kind (`kubrow`, `predasite`, `kavat`, `vulpaphyla`, `helminth_charger`, etc.).
    #[serde(default)]
    pub companion_kind: Option<String>,
    /// Summed Warframe knockdown/stagger block probability (`0.0..=1.0`).
    #[serde(default)]
    pub knockdown_resistance: f64,
    /// Summed Warframe knockdown recovery speed bonus (`Handspring`, `Constitution`).
    #[serde(default)]
    pub knockdown_recovery_bonus: f64,
    /// Summed Warframe stagger recovery speed bonus (`Pain Threshold`).
    #[serde(default)]
    pub stagger_recovery_bonus: f64,
    /// `Biting Frost` `(crit_chance_bonus, crit_damage_bonus)` against frozen targets.
    #[serde(skip)]
    pub biting_frost: Option<(f64, f64)>,
    /// Active Warframe emissive primary element (e.g. `Chromatic Blade`).
    #[serde(skip)]
    pub emissive_element: Option<DamageType>,
    /// Rank-scaled `Chromatic Blade` status chance bonus before Ability Strength.
    #[serde(skip)]
    pub chromatic_blade_status: Option<f64>,
}

fn full_strength() -> f64 {
    1.0
}

/// WHAT THE WARFRAME BRINGS, resolved — auras and shards folded into the shapes
/// the engine already reads, plus the two things that are genuinely new.
///
/// It is computed rather than stored so a pick can never disagree with its
/// effect: the picks are the state, this is a view of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SquadEffects {
    /// Corrosive Projection's term. A MULTIPLIER on the target's armour, and
    /// the engine's armour formula has named it since it was written —
    /// `x (1 - 0.18 x corrosive_projections)` in data/debuffs/ignite.yaml,
    /// documented and never fed a value until now.
    pub enemy_armor_multiplier: f64,
    /// Shield Disruption / EMP Aura, the same shape on shields.
    pub enemy_shield_multiplier: f64,
    /// THE CEILING, per status id. Emerald: *"Increase max stacks of Corrosion
    /// Status by +2 (+3)"*, and the page is explicit that a WEAPON's corrosion
    /// may exceed ten because of it. Five Tauforged sockets are +15, and the
    /// armour formula is `1 - (0.20 + 0.06 x stacks)` — so this is the only
    /// entry here that changes what a build CAN DO rather than how much it does.
    pub stack_cap_bonus: Vec<(String, f64)>,
    /// Flat additions to the two Warframe stats a weapon arcane reads.
    pub armor: f64,
    pub energy: f64,
    /// `Mecha Empowered` (`AVATAR_MARKED_DAMAGE_AMOUNT`) bonus against marked targets.
    pub marked_damage_bonus: f64,
}

impl SquadEffects {
    /// How many extra stacks of `status` the sockets are worth.
    pub fn cap_bonus(&self, status: &str) -> usize {
        self.stack_cap_bonus
            .iter()
            .filter(|(k, _)| k == status)
            .map(|(_, v)| *v)
            .sum::<f64>()
            .max(0.0) as usize
    }
}

impl Tenno {
    /// Effective Ability Strength for a 1-indexed ability slot (`1..=4`), or
    /// global [`Self::ability_strength`] when `slot` is `None` or out of range.
    pub fn ability_strength_for_slot(&self, slot: Option<u8>) -> f64 {
        let bonus = slot
            .and_then(|s| s.checked_sub(1))
            .and_then(|i| self.ability_slot_strength_bonus.get(i as usize))
            .copied()
            .unwrap_or(0.0);
        self.ability_strength + bonus
    }

    /// Additive per-slot Ability Strength bonus for an ability id (matching
    /// both native ids and `<id>_helminth` fight buff ids).
    pub fn ability_slot_bonus(&self, ability_id: &str) -> f64 {
        let base_id = ability_id.strip_suffix("_helminth").unwrap_or(ability_id);
        self.ability_slots
            .iter()
            .find(|(id, _)| id == base_id)
            .and_then(|(_, slot)| slot.checked_sub(1))
            .and_then(|i| self.ability_slot_strength_bonus.get(i as usize))
            .copied()
            .unwrap_or(0.0)
    }

    /// Effective Ability Strength for a specific ability id (global + any slot
    /// bonus for the slot carrying that ability on this wielder).
    pub fn ability_strength_for_ability(&self, ability_id: &str) -> f64 {
        self.ability_strength + self.ability_slot_bonus(ability_id)
    }

    /// Effective summoning Ability Strength for an Exalted weapon: uses the
    /// snapshotted [`Self::summon_strength`] when a fight has run its summoning
    /// cast, otherwise global strength plus any slot bonus for the summoning
    /// ability.
    pub fn exalted_strength(&self, summoned_by: Option<&str>) -> f64 {
        self.summon_strength.unwrap_or_else(|| {
            summoned_by.map_or(self.ability_strength, |id| self.ability_strength_for_ability(id))
        })
    }

    /// Resolve squad Coaction Drift state: `(per_copy_aura_strength_desc_up_to_4, self_aura_effectiveness)`.
    fn coaction_drift(&self) -> (Vec<f64>, f64) {
        use crate::data::auras::AuraEffect;
        let mut carrier_strengths: Vec<f64> = Vec::new();
        let mut self_effectiveness: f64 = 0.0;
        for pick in &self.auras {
            let Some(d) = crate::data::auras::by_id(&pick.id) else { continue };
            let copies = if d.squad_stacking { pick.count.clamp(1, 4) } else { 1 };
            for &ef in &d.effects {
                match ef {
                    AuraEffect::AuraStrength(v) => {
                        let s = d.scale_rank(v, pick.rank);
                        for _ in 0..copies {
                            carrier_strengths.push(s);
                        }
                    }
                    AuraEffect::AuraEffectiveness(v) if pick.self_equipped => {
                        self_effectiveness = self_effectiveness.max(d.scale_rank(v, pick.rank));
                    }
                    _ => {}
                }
            }
        }
        carrier_strengths.sort_by(|a, b| b.total_cmp(a));
        carrier_strengths.truncate(4);
        (carrier_strengths, self_effectiveness)
    }

    /// Total multiplier for `copies` (1..=4) of one aura given squad Coaction
    /// Drift carriers.
    ///
    /// Each Coaction Drift carrier boosts one aura copy by `(1 + s)` Aura
    /// Strength (`boosted = min(copies, carriers.len())`). Player-affecting
    /// auras (`player_affected == true`) are additionally multiplied by
    /// `(1 + self_effectiveness)` Aura Effectiveness; enemy/group-only auras receive Aura
    /// Strength only, never Aura Effectiveness.
    fn aura_copies_factor(
        carrier_strengths: &[f64],
        self_effectiveness: f64,
        copies: usize,
        player_affected: bool,
    ) -> f64 {
        let boosted = copies.min(carrier_strengths.len());
        let strength_sum: f64 = carrier_strengths[..boosted]
            .iter()
            .map(|s| 1.0 + s)
            .sum::<f64>()
            + (copies - boosted) as f64;
        if player_affected {
            strength_sum * (1.0 + self_effectiveness)
        } else {
            strength_sum
        }
    }

    fn sum_player_aura(
        &self,
        class: &str,
        pools: &[&str],
        extract: fn(crate::data::auras::AuraEffect) -> Option<f64>,
    ) -> f64 {
        let (carriers, self_effectiveness) = self.coaction_drift();
        self.auras
            .iter()
            .filter_map(|pick| {
                let d = crate::data::auras::by_id(&pick.id)?;
                if !d.pays(class, pools) {
                    return None;
                }
                let copies = if d.squad_stacking { pick.count.clamp(1, 4) as usize } else { 1 };
                let factor = Self::aura_copies_factor(&carriers, self_effectiveness, copies, true);
                let sum: f64 = d
                    .effects
                    .iter()
                    .filter_map(|&e| extract(e).map(|v| d.scale_rank(v, pick.rank) * factor))
                    .sum();
                Some(sum)
            })
            .sum()
    }

    /// Fold the picks into effects. `class` is the weapon's own class, because
    /// the Amp family pays ONE class and nothing to any other.
    pub fn squad(&self, class: &str) -> SquadEffects {
        use crate::data::auras::AuraEffect;
        use crate::data::shards::ShardEffect;
        let mut out = SquadEffects::default();
        let (carriers, self_effectiveness) = self.coaction_drift();
        for pick in &self.auras {
            let Some(d) = crate::data::auras::by_id(&pick.id) else { continue };
            // A SQUAD-STACKING AURA IS ADDITIVE WITH ITSELF, 1 to 4; one that is
            // not ignores the count rather than multiplying by it.
            let copies = if d.squad_stacking { pick.count.clamp(1, 4) as usize } else { 1 };
            for &ef in &d.effects {
                match ef {
                    AuraEffect::EnemyArmor(v) => {
                        out.enemy_armor_multiplier +=
                            d.scale_rank(v, pick.rank) * Self::aura_copies_factor(&carriers, self_effectiveness, copies, false);
                    }
                    AuraEffect::EnemyShield(v) => {
                        out.enemy_shield_multiplier +=
                            d.scale_rank(v, pick.rank) * Self::aura_copies_factor(&carriers, self_effectiveness, copies, false);
                    }
                    AuraEffect::MarkedDamage(v) => {
                        out.marked_damage_bonus +=
                            d.scale_rank(v, pick.rank) * Self::aura_copies_factor(&carriers, self_effectiveness, copies, true);
                    }
                    AuraEffect::WeaponDamage(_)
                    | AuraEffect::WeaponStatusChance(_)
                    | AuraEffect::InitialCombo(_)
                    | AuraEffect::HeavyWindUpSpeed(_)
                    | AuraEffect::MeleeComboDuration(_)
                    | AuraEffect::AuraStrength(_)
                    | AuraEffect::AuraEffectiveness(_)
                    | AuraEffect::None => {}
                }
            }
        }
        for pick in &self.shards {
            match crate::data::shards::resolve(pick) {
                Some(ShardEffect::Armor(v)) => out.armor += v,
                Some(ShardEffect::EnergyMax(v)) => out.energy += v,
                Some(ShardEffect::StatusStackCap(v, which)) => {
                    out.stack_cap_bonus.push((which, v));
                }
                _ => {}
            }
        }
        let _ = class;
        out
    }

    /// THE SHARD BONUSES THAT LAND IN A MOD BUCKET, for a weapon in this SLOT.
    ///
    /// Crimson's *"+25% Primary Status Chance"*, *"+25% Secondary Critical
    /// Chance"* and the Melee Critical Damage pair are the same quantity a mod
    /// of that stat feeds, so they go in the same bucket and every lock, every
    /// panel line and the optimizer's scoring treat them as one more card. The
    /// rest pay through [`Self::shard_elements`],
    /// [`Self::shard_status_damage_of_type`], the wielder's resolved stats or
    /// not at all, and [`ShardEffect::unmodelled_reason`] is what says which.
    ///
    /// [`ShardEffect::unmodelled_reason`]: crate::data::shards::ShardEffect::unmodelled_reason
    pub fn shard_bonuses(&self, slot: &str) -> StatBonuses {
        use crate::data::shards::ShardEffect;
        let mut out = StatBonuses::default();
        for pick in &self.shards {
            // THE SLOT GATE IS THE OPTION's, not the effect's: "Primary
            // Electricity Damage" names an element AND a slot, so the two are
            // separate fields and this reads the one it needs.
            let Some(d) = crate::data::shards::all().iter().find(|x| x.id == pick.shard) else {
                continue;
            };
            let Some(o) = d.options.iter().find(|o| o.id == pick.effect) else { continue };
            if o.slot.as_deref().is_some_and(|s| s != slot) {
                continue;
            }
            let v = self.shard_value(o, pick.tauforged);
            match o.at(pick.tauforged) {
                ShardEffect::StatusChance(..) => out.status_chance += v,
                ShardEffect::CritChance(..) => out.crit_chance += v,
                ShardEffect::CritDamage(_) => out.crit_damage += v,
                _ => {}
            }
        }
        out
    }

    /// The value socket option `o` pays on this wielder, whose `shards` it is
    /// one of: the card's number, doubled under `doubled_when`, plus `per_shard`
    /// for every socket of a named colour. Here and not on the option, because
    /// `data::shards` is below this module and may not name it.
    fn shard_value(&self, o: &crate::data::shards::ShardOption, tauforged: bool) -> f64 {
        let mut v = if tauforged { o.tauforged } else { o.value };
        if o.doubled_when.is_some_and(|c| c.holds(self)) {
            v *= 2.0;
        }
        if let Some(p) = &o.per_shard {
            let per = if tauforged { p.tauforged } else { p.value };
            let n = self
                .shards
                .iter()
                .take(5)
                .filter_map(|s| crate::data::shards::all().iter().find(|d| d.id == s.shard))
                .filter(|d| p.colours.contains(&d.colour))
                .count();
            v += per * n as f64;
        }
        v
    }

    /// The sockets' option and value for every pick paying a weapon in `slot`.
    fn shard_terms(&self, slot: &str) -> Vec<(crate::data::shards::ShardEffect, f64)> {
        self.shards
            .iter()
            .take(5)
            .filter_map(|pick| {
                let d = crate::data::shards::all().iter().find(|x| x.id == pick.shard)?;
                let o = d.options.iter().find(|o| o.id == pick.effect)?;
                if o.slot.as_deref().is_some_and(|s| s != slot) {
                    return None;
                }
                Some((o.at(pick.tauforged), self.shard_value(o, pick.tauforged)))
            })
            .collect()
    }

    /// THE ELEMENTS THE SOCKETS ADD to a weapon in `slot`, as fractions of its
    /// modified base. Violet's Electricity *"will combine with Mods"* and is
    /// *"additive with similar buffs such as Stormbringer"* (W`Archon_Shard`):
    /// it enters the hierarchy LAST, after the innate elements, and pools into
    /// a position an Electricity mod already holds — the rule-8 injection
    /// (`rules::elements::ElementalInput::injected`).
    pub fn shard_elements(&self, slot: &str) -> Vec<(DamageType, f64)> {
        let mut out: Vec<(DamageType, f64)> = Vec::new();
        for (e, v) in self.shard_terms(slot) {
            if let crate::data::shards::ShardEffect::ElementDamageOfType(_, t) = e {
                let t = DamageType::from_name(&t).unwrap_or_else(|| panic!("shard element `{t}`"));
                match out.iter_mut().find(|(x, _)| *x == t) {
                    Some(x) => x.1 += v,
                    None => out.push((t, v)),
                }
            }
        }
        out
    }

    /// Status DAMAGE the sockets add to ONE element's procs (Emerald's Toxin),
    /// on a weapon in `slot`.
    pub fn shard_status_damage_of_type(&self, slot: &str) -> Vec<(DamageType, f64)> {
        let mut out: Vec<(DamageType, f64)> = Vec::new();
        for (e, v) in self.shard_terms(slot) {
            if let crate::data::shards::ShardEffect::StatusDamageOfType(_, t) = e {
                let t = DamageType::from_name(&t).unwrap_or_else(|| panic!("shard status `{t}`"));
                match out.iter_mut().find(|(x, _)| *x == t) {
                    Some(x) => x.1 += v,
                    None => out.push((t, v)),
                }
            }
        }
        out
    }

    /// The base-damage bonus the AMP family and Steel Charge grant a weapon of `class`,
    /// which lands in the base-damage mod bucket (additive with Serration / Pressure Point).
    pub fn aura_damage_bonus(&self, class: &str, pools: &[&str]) -> f64 {
        self.sum_player_aura(class, pools, |e| match e {
            crate::data::auras::AuraEffect::WeaponDamage(v) => Some(v),
            _ => None,
        })
    }

    /// Flat initial melee combo granted by squad auras (Ready Steel).
    pub fn aura_initial_combo_bonus(&self, class: &str, pools: &[&str]) -> f64 {
        self.sum_player_aura(class, pools, |e| match e {
            crate::data::auras::AuraEffect::InitialCombo(v) => Some(v),
            _ => None,
        })
    }

    /// Additive heavy attack wind-up speed granted by squad auras (Swift Momentum).
    pub fn aura_heavy_windup_speed_bonus(&self, class: &str, pools: &[&str]) -> f64 {
        self.sum_player_aura(class, pools, |e| match e {
            crate::data::auras::AuraEffect::HeavyWindUpSpeed(v) => Some(v),
            _ => None,
        })
    }

    /// Flat seconds added to melee combo duration by squad auras (Swift Momentum).
    pub fn aura_melee_combo_duration_bonus(&self, class: &str, pools: &[&str]) -> f64 {
        self.sum_player_aura(class, pools, |e| match e {
            crate::data::auras::AuraEffect::MeleeComboDuration(v) => Some(v),
            _ => None,
        })
    }

    /// The relative weapon status-chance bonus granted by squad auras (Elemental Focus).
    pub fn aura_status_chance_bonus(&self, class: &str, pools: &[&str]) -> f64 {
        self.sum_player_aura(class, pools, |e| match e {
            crate::data::auras::AuraEffect::WeaponStatusChance(v) => Some(v),
            _ => None,
        })
    }
}

/// 0.9 — the slowest sprint any Warframe has. See [`Tenno::sprint`].
fn slowest_frame() -> f64 {
    0.9
}

fn yes() -> bool {
    true
}

/// The player STATES a card can be conditional on. One home for all of them:
/// `aiming` as a bool threaded through `build::loadout::resolve`, beside a separate
/// Tenno holding the rest, is two places for one kind of fact.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct TennoState {
    /// Holding aim. Gates every `aiming` mod (Galvanized Crosshairs /
    /// Scope, Argon Scope, Sharpened Bullets, …). Defaults TRUE — the panel's
    /// optimistic view, and what the sim silently assumed before any of this
    /// was configurable, so no stored scenario changes meaning.
    #[serde(default = "yes")]
    pub aiming: bool,
    /// WHICH ZOOM LEVEL, by its magnification — 3.5 for a Vectis Prime's lower
    /// one. 0 is the top level, the default: a scope this weapon does not have
    /// reads as 0 too (`WeaponBase::zoom_level`).
    #[serde(default)]
    pub scope_zoom: f64,
    /// Spectral Serration: "+330% Damage while Invisible".
    #[serde(default)]
    pub invisible: bool,
    /// Aerial Ace and the Aero set: "while Airborne". An aim glide is airborne
    /// too, so `TennoCondition::Airborne` also holds while `aim_gliding`.
    #[serde(default)]
    pub airborne: bool,
    /// Akimbo Slip Shot: "While sliding or aim gliding". Declared for the
    /// whole engagement — the arena has no movement to observe.
    #[serde(default)]
    pub sliding: bool,
    #[serde(default)]
    pub sprint_on_reload: bool,
    #[serde(default)]
    pub holster_to_refill: bool,
    #[serde(default)]
    pub trigger_release_seconds: f64,
    #[serde(default)]
    pub charge_release_ratio: Option<f64>,
    #[serde(default)]
    pub airborne_detonation_seconds: f64,
    #[serde(default)]
    pub aim_gliding: bool,
    /// Haven Foray / Guardian's Might: *"With Overshields: Increase Base Damage
    /// by +Y"*. A STATE and not a stat — every frame can hold overshields and
    /// none has them by default, so it is not derivable from `frames.yaml` the
    /// way armor and energy are.
    ///
    /// Defaults FALSE, the same rule as `invisible` and `airborne`: with nobody
    /// having said so, the wielder claims nothing and a perk gated on it is off.
    /// Nothing here takes them away either — see UNMODELLED.md, nobody shoots
    /// back — so this is a declaration rather than something the fight tracks.
    #[serde(default)]
    pub overshields: bool,
    #[serde(default)]
    pub ground_finishers: bool,
    #[serde(default)]
    pub overshield_points: f64,
    /// Daring Reverie, Hunter's Mantra: *"With Channeled Ability active"*.
    ///
    /// VERBATIM, and the note is the whole definition (Braton_Incarnon_Genesis):
    /// "Channeled Abilities must be draining energy to be considered active.
    /// Abilities that do not drain energy over time such as Nekros's Desecrate,
    /// Hildryn's Haven, or Sevagoth's Gloom (with no enemies nearby) do not
    /// count."
    ///
    /// A STATE the player declares, the same shape as `overshields`: this arena
    /// fires one weapon and casts nothing, so there is no cast for it to
    /// observe. The energy DRAIN the note requires is not modelled either —
    /// which is why the wording on the control has to carry the note, or a
    /// player ticks it for an ability that would not qualify.
    #[serde(default)]
    pub channeling: bool,
    /// FULLY SWITCHED TO THE MELEE WEAPON, rather than quick-melee.
    ///
    /// *"With Melee Weapon Equipped"* is a card's own wording and it means the
    /// weapon is DRAWN — a quick-melee swing from a gun does not satisfy it.
    /// Defaults TRUE, which is what every ruler runs and what a melee build is
    /// played as; a scenario may turn it off to ask what the same build is
    /// worth swung out of a rifle.
    pub melee_equipped: bool,
    /// THIS WEAPON IS THE ONLY ONE EQUIPPED — the Vasto's Lone Gun, *"With No
    /// Primary Equipped"*.
    ///
    /// It is the LOADOUT, which is a different fact from what the fight does
    /// with it. The arena has always fired one weapon for the whole engagement,
    /// and that never answered "what else are you carrying": the standing
    /// ruling is that the Tenno walks in with a full loadout, so every clause about the other slots reads FALSE. This
    /// is the knob that says otherwise.
    ///
    /// Defaults FALSE, which keeps the full loadout as the fight everyone has
    /// been measuring under — every stored scenario and every board row means
    /// exactly what it meant.
    ///
    /// It answers ONE clause today and closes several others HARDER. Lone Gun's
    /// "+40 Base Damage, +14 Base Magazine Capacity" becomes reachable; the
    /// Despair family's "With Dread and Hate Equipped" and every "while
    /// Holstered" / "On Equip from Primary" perk go from *ruled* false to
    /// *impossible* — there is no second weapon to swap to. Those stay
    /// `no_holster` edges either way (UNMODELLED.md §4).
    #[serde(default)]
    pub solo_weapon: bool,
    /// CURRENT energy as a fraction of [`Tenno::energy`]. 1.0 = full, which is
    /// the honest default for a build calculator: you are asking what the gun
    /// does, not what it does eleven casts in. Primary Overcharge's card gates
    /// on "at or above 90% Energy", so this is the number that decides it.
    #[serde(default = "full")]
    pub energy_pct: f64,
}

fn full() -> f64 {
    1.0
}

/// THE FIGHT'S OWN STAT BONUSES — "the effect equals stuffing in another mod".
///
/// Everything a weapon is handed by something that is not its build: a squad
/// buff, a Warframe ability, an arcane on another weapon, a Helminth this app
/// has no entry for. Rather than one definition per source — each needing a
/// bracket nobody published — the player says what it is WORTH and the SHAPE
/// declares the arithmetic: these join the additive buckets the MODS feed, so a
/// scenario's +60% multishot and Split Chamber's +90% sum.
///
/// PERMANENT: no trigger, no clock, no stack count, since a `data/abilities/`
/// buff is the thing with a duration. There is no uptime to model, and the
/// number the player types is what every shot gets.
///
/// It lives on the TENNO because it is the fight's side of the fight, which
/// carries it everywhere for free — every `resolve_for` is already handed the
/// fight's player.
///
/// NO ELEMENTS. An elemental mod is position-sensitive and enters a hierarchy
/// (MECHANICS §2), so "+90% Heat here" is not a number, it is a place in an
/// ordering — the one bucket on this page that a scalar cannot express.
#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct StatBonuses {
    /// Serration's bucket.
    pub base_damage: f64,
    /// Split Chamber's.
    pub multishot: f64,
    /// Point Strike's — RELATIVE to the unmodded base, like every crit mod.
    pub crit_chance: f64,
    /// Vital Sense's.
    pub crit_damage: f64,
    /// Rifle Aptitude's.
    pub status_chance: f64,
    /// The status DAMAGE bucket (Nightwatch Napalm's family).
    pub status_damage: f64,
    /// Speed Trigger's. A weapon whose fire rate is LOCKED ignores it, the same
    /// way it ignores a fire-rate mod.
    pub fire_rate: f64,
    /// AMMO EFFICIENCY, and it was the one bucket the panel had no box for. The engine has always had the quantity — several
    /// arcanes grant it — so this is the reader finally being able to say it.
    pub ammo_efficiency: f64,
    /// Fast Hands' — `time = base / (1 + bucket)`.
    pub reload_speed: f64,
    /// Magazine Warp's, as a fraction of the base magazine.
    pub magazine: f64,
    /// Status duration's (a riven's), so -0.875 leaves an eighth of every
    /// status timer. At -1 or below no duration status lands at all.
    pub status_duration: f64,
    /// NOT a bucket: percentage points added AFTER mods, the layer Elemental
    /// Excess and an ability's flat grant use. 0.25 is +25 points on any base.
    pub flat_crit_chance: f64,
    /// NOT a bucket either: an absolute critical multiplier added after every
    /// relative bonus — *"absolute (also called flat) amounts of critical
    /// damage which are applied after relative bonuses"* (wiki, Critical_Hit),
    /// Arcane Crepuscular's layer. 1.6 turns a modded 3.0x into 4.6x.
    pub final_crit_damage: f64,
    /// FLAT BASE DAMAGE added to the weapon's own, split by whether Condition
    /// Overload's base reads it (`WeaponBase::add_flat_base_damage`'s
    /// `into_co`): `_co` joins the CO base, the other does not.
    pub flat_base_damage: f64,
    pub flat_base_damage_co: f64,
}

impl StatBonuses {
    /// Is every bucket zero? The default, and what a fight that says nothing
    /// means — it keeps the panel from listing a source worth nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for TennoState {
    fn default() -> Self {
        Self {
            aiming: true,
            invisible: false,
            airborne: false,
            sliding: false,
            sprint_on_reload: false,
            holster_to_refill: false,
            trigger_release_seconds: 0.0,
            charge_release_ratio: None,
            airborne_detonation_seconds: 0.0,
            aim_gliding: false,
            overshields: false,
            ground_finishers: false,
            overshield_points: 0.0,
            channeling: false,
            // TRUE, because a melee build is played with the melee weapon out —
            // and every ruler runs it that way.
            melee_equipped: true,
            solo_weapon: false,
            energy_pct: 1.0,
            scope_zoom: 0.0,
        }
    }
}

impl Tenno {
    /// Current energy = max × `energy_pct`. What Primary Overcharge's gate
    /// compares, and what Secondary Surge will spend from.
    pub fn energy_now(&self) -> f64 {
        self.energy * self.state.energy_pct
    }
}

/// The default Tenno (`data/tenno/default.yaml`), parsed once.
pub fn default_tenno() -> &'static Tenno {
    static T: OnceLock<Tenno> = OnceLock::new();
    T.get_or_init(|| {
        let text = crate::data::file("tenno/default.yaml").expect("embedded data/tenno/default.yaml");
        serde_norway::from_str(text).expect("parse data/tenno/default.yaml")
    })
}

/// ONE WARFRAME, as the three numbers a weapon perk can ask about.
///
/// Health and shield are deliberately absent — see `data/frames.yaml`: the
/// export carries rank 0, and their rank-30 gain is per-frame (+100 on Ash,
/// +200 on Inaros Prime) where armor and sprint do not move at all and energy
/// moves by a flat +50. A number that cannot be derived is worse than a missing
/// one, and nothing reads them yet.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Frame {
    pub id: String,
    pub name: String,
    pub armor: f64,
    /// MAX energy at rank 30 (the export's rank-0 pool + 50).
    pub rank_zero_energy: f64,
    pub energy: f64,
    pub sprint: f64,
}

#[derive(Debug, Deserialize)]
struct FrameFile {
    frames: Vec<Frame>,
}

/// Every Warframe (`data/frames.yaml`), parsed once and in the file's order,
/// which is alphabetical.
pub fn frames() -> &'static Vec<Frame> {
    static F: OnceLock<Vec<Frame>> = OnceLock::new();
    F.get_or_init(|| {
        let text = crate::data::file("frames.yaml").expect("embedded data/frames.yaml");
        let f: FrameFile = serde_norway::from_str(text).expect("parse data/frames.yaml");
        f.frames
    })
}

/// The frame with this id, if the roster has one.
pub fn frame(id: &str) -> Option<&'static Frame> {
    frames().iter().find(|f| f.id == id)
}

impl Tenno {
    /// This player WITH a frame chosen: its armor, its max energy, its sprint.
    ///
    /// Everything else — what the player is DOING — is untouched, because that
    /// is the scenario's and not the frame's. A frame does not decide whether
    /// you are aiming.
    pub fn with_frame(&self, f: &Frame) -> Tenno {
        Tenno {
            armor: f.armor,
            energy: f.energy,
            sprint: f.sprint,
            ..self.clone()
        }
    }
}

// ---- WHAT A CARD ASKS OF THE PLAYER ----------------------------------------
//
// The vocabulary (`crate::model`) states a condition; the Tenno answers it, so
// the answers live beside the Tenno and the vocabulary names no player.

impl TennoStat {
    pub fn of(self, t: &Tenno) -> f64 {
        match self {
            TennoStat::Armor => t.armor,
            TennoStat::MaxEnergy => t.energy,
            TennoStat::Health => t.health,
            TennoStat::Shields => t.shield,
        }
    }
}

impl TennoCondition {
    /// Is this condition true of `t`?
    pub fn holds(self, t: &Tenno) -> bool {
        match self {
            TennoCondition::Aiming => t.state.aiming,
            TennoCondition::Invisible => t.state.invisible,
            TennoCondition::Airborne => t.state.airborne || t.state.aim_gliding,
            TennoCondition::AimGliding => t.state.aim_gliding,
            TennoCondition::Sliding => t.state.sliding,
            TennoCondition::SlidingOrAimGliding => t.state.sliding || t.state.aim_gliding,
            TennoCondition::SprintAtLeast(x) => t.sprint >= x,
            TennoCondition::ArmorOver(x) => t.armor > x,
            TennoCondition::MaxEnergyOver(x) => t.energy > x,
            TennoCondition::MaxEnergyAtLeast(x) => t.energy >= x,
            TennoCondition::Overshields => t.state.overshields,
            TennoCondition::Channeling => t.state.channeling,
            TennoCondition::MeleeEquipped => t.state.melee_equipped,
            TennoCondition::SoloWeapon => t.state.solo_weapon,
        }
    }
}

impl TennoScaledTerm {
    /// What this player is worth to it.
    ///
    /// WHOLE STEPS ONLY, which is the card's own arithmetic rather than a
    /// convenience: *"Buff is rounded down to the nearest multiple of 20%"*
    /// (wiki, Dreadful Killshot). 149 health is one step of 75, not 1.99.
    pub fn value(&self, tenno: &Tenno) -> f64 {
        let have = (self.stat.of(tenno) - self.above).max(0.0);
        let steps = (have / self.unit.max(1e-9)).floor();
        (steps * self.per_unit).min(self.cap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aim_gliding_requires_its_own_state() {
        let gate = TennoCondition::from_id("aim_gliding").unwrap();
        for (airborne, gliding, sliding, expected) in [
            (false, false, false, false),
            (true, false, false, false),
            (false, false, true, false),
            (false, true, false, true),
            (true, true, true, true),
        ] {
            let mut t = default_tenno().clone();
            t.state.airborne = airborne;
            t.state.aim_gliding = gliding;
            t.state.sliding = sliding;
            assert_eq!(gate.holds(&t), expected, "{airborne}/{gliding}/{sliding}");
        }
    }

    /// THE ROSTER LOADS, and the three numbers are the three a perk can ask
    /// about — with the one that decides a gate checked against the wiki.
    ///
    /// The export carries RANK 0 and this file carries rank 30, which for these
    /// three means: armor and sprint unchanged (they do not scale with rank)
    /// and energy +50. Ash and Inaros Prime were both read off the wiki
    /// infobox to establish that, so both are pinned here.
    #[test]
    fn the_warframe_roster_carries_the_maxed_numbers_a_perk_asks_about() {
        let all = frames();
        assert!(all.len() >= 120, "the whole roster: {}", all.len());

        let ash = frame("ash").expect("Ash");
        assert!((ash.armor - 105.0).abs() < 1e-9, "rank-invariant: {}", ash.armor);
        assert!((ash.sprint - 1.15).abs() < 1e-9);
        assert!((ash.energy - 150.0).abs() < 1e-9, "100 at rank 0, 150 maxed: {}", ash.energy);

        let inaros = frame("inaros_prime").expect("Inaros Prime");
        assert!((inaros.armor - 240.0).abs() < 1e-9);
        assert!((inaros.sprint - 1.05).abs() < 1e-9);
        assert!((inaros.energy - 190.0).abs() < 1e-9, "140 -> 190: {}", inaros.energy);

        // …AND WHICH GATES THEY CAN OPEN, which is the point of carrying them.
        let over = |f: fn(&Frame) -> bool| all.iter().filter(|x| f(x)).count();
        assert!(over(|f| f.sprint >= 1.2) >= 15, "several frames reach the sprint gates");
        assert!(over(|f| f.armor > 450.0) >= 5, "and a few the armor one");
        assert_eq!(
            over(|f| f.energy > 700.0),
            0,
            "NO frame reaches 700 max energy — the Paladin Virtue gate is unreachable              unmodded, which is why the panel keeps a typed override"
        );

        // A frame FILLS the player and touches nothing else: what the player is
        // DOING belongs to the scenario.
        let neutral = default_tenno();
        let with = neutral.with_frame(frame("valkyr_prime").expect("Valkyr Prime"));
        assert!(with.armor > neutral.armor && with.sprint != neutral.sprint);
        assert_eq!(with.state, neutral.state, "a frame does not decide whether you are aiming");
    }

    /// code == data. This is the whole consumer for now: the entry is loaded
    /// and its values are pinned, which is what `data/README.md` requires of a
    /// field with no runtime reader yet. If a future change starts feeding the
    /// Tenno into the sim, THIS test is what makes the placeholder values
    /// **A COMPANION WEAPON IS HELD BY A SENTINEL**, and the two wielders have
    /// different floors.
    ///
    /// Read off the wiki's own infoboxes across all 17 Sentinels, which agree
    /// with DE's export digit for digit — sentinel stats do not scale with rank,
    /// so there is no "at Rank 30" figure to prefer.
    ///
    /// ASSERTED AGAINST THE WARFRAME FLOOR, not as literals alone: the point of
    /// the entry is that the two DIFFER, and a test that only pinned five
    /// numbers would pass just as well on a file that had been copied.
    #[test]
    fn a_companion_weapon_is_held_by_a_sentinel_and_it_is_a_different_floor() {
        let s = crate::data::companions::sentinel_wielder();
        let w = default_tenno();
        assert_eq!(s.id, "sentinel");
        assert_eq!(s.health, 450.0, "Wyrm Prime, the Sentinel health minimum");
        assert_eq!(s.shield, 130.0, "Shade");
        assert_eq!(s.armor, 80.0, "Carrier and eleven others");
        assert_eq!(s.name, "Sentinel");
        // The wiki's Sentinel infobox has no Energy row and no sprint row; the
        // export lists `power` and the house rule is the wiki's.
        assert_eq!(s.energy, 0.0);
        assert_eq!(s.sprint, 0.0, "a sentinel flies — no legs, no sprint gate");
        // THEY ARE NOT THE SAME WIELDER. A sentinel is tougher and less
        // armoured, which is exactly why showing one for the other was wrong.
        assert!(s.health > w.health && s.armor < w.armor,
            "sentinel {}/{} vs warframe {}/{}", s.health, s.armor, w.health, w.armor);
        // A SENTINEL IS ALWAYS AIMING, restated here because `webapi` forces it
        // too and the two must not drift.
        assert!(s.state.aiming);
        assert!(!s.state.invisible && !s.state.airborne);
    }

    /// impossible to ship by accident.
    #[test]
    fn the_default_tenno_is_the_floor_of_every_released_frame() {
        let t = default_tenno();
        assert_eq!(t.id, "tenno");
        // THE LOWEST ANY RELEASED FRAME HAS AT RANK 30, stat by stat — so this is not a frame, it is the floor of all of them,
        // and a gate that opens here opens for everybody.
        assert_eq!(t.health, 250.0, "Nokko — the wiki's \"150 (250 at Rank 30)\"");
        // ZERO, AND ZERO IS A VALUE. Six frames have no shields and four have no
        // energy pool, and the first pass at these floors read those zeros as
        // MISSING DATA — leaving Grendel's 95 and a guessed 150 standing as the
        // floors of stats whose real floor is nothing. It
        // errs in the direction that costs a player: a floor that is too high
        // makes the neutral Tenno pay a bonus some frames cannot, which is the
        // one thing this file exists to prevent.
        assert_eq!(t.shield, 0.0, "Inaros, Nidus, Kullervo — \"Shields 0 (0 at Rank 30)\"");
        assert_eq!(t.armor, 105.0, "Ash, Banshee, Gyre");
        assert_eq!(t.energy, 0.0, "Hildryn, Lavos — \"Energy 0 (0 at Rank 30)\"");
        assert_eq!(t.sprint, 0.9, "Atlas and Qorvex");
        assert_eq!(t.knockdown_resistance, 1.0, "Prototype seats Primed Sure Footed by default");
        // Overguard is the exception and stays zero: it is not a frame STAT,
        // it is something an ability grants, and the neutral Tenno casts none.
        assert_eq!(t.overguard, 0.0);
        // AND THE FLOOR DECIDES THE GATES. Fortress Salvo asks for armor over
        // 450 and gets 105, so its punch through is off — a real answer rather
        // than an admission, which is the whole reason these numbers are here.
        assert!(t.armor < 450.0, "Fortress Salvo stays shut on the neutral frame");
        // The NEUTRAL state, which every scenario starts from: aiming (the
        // panel's optimistic view and the historical assumption), no ability
        // running, feet on the ground, energy full.
        assert!(t.state.aiming);
        assert!(!t.state.invisible);
        assert!(!t.state.airborne);
        assert_eq!(t.state.energy_pct, 1.0);
        // A FULL POOL OF NOTHING IS STILL NOTHING. `energy_pct` is 1.0 and the
        // pool is zero, so what is left in it is zero — the two fields say
        // different things and this is where that shows.
        assert_eq!(t.energy_now(), 0.0, "a full pool of nothing");
    }

    /// THE AMP FAMILY DOES NOT SHARE ONE GATE, and the four weapons below are
    /// the four answers.
    ///
    /// Rifle Amp asks a MOD POOL — *"also affects bows, sniper rifles and
    /// launchers"* — so a bow is paid and a shotgun is not, and no CLASS draws
    /// that line. Dead Eye asks a CLASS and is narrower than any pool:
    /// *"only affects actual sniper rifles … even though bows and launchers
    /// draw from the sniper ammo pool, they are not affected"*.
    ///
    /// It is asserted through `WeaponBase`'s own `class`/`mod_pools` rather
    /// than through typed strings, because the fault this catches is a weapon
    /// whose pools never reached the panel — which reads exactly like an aura
    /// that pays nothing.
    #[test]
    fn an_amp_pays_the_weapons_its_own_page_names_and_no_others() {
        use crate::data::auras::AuraPick;
        let mut t = crate::data::tenno::default_tenno().clone();
        let bonus = |t: &Tenno, id: &str| {
            let b = crate::model::WeaponBase::from_data(id, false, &[]);
            t.aura_damage_bonus(b.class, b.mod_pools)
        };
        // A NEUTRAL PLAYER BRINGS NOTHING. The negative control first, because
        // every assertion below is a difference from it.
        for w in ["braton_prime", "boar_prime", "cernos_prime", "rubico_prime", "lex_prime"] {
            assert_eq!(bonus(&t, w), 0.0, "{w}: no aura, no bonus");
        }

        t.auras = vec![AuraPick::new("rifle_amp", 1)];
        assert_eq!(bonus(&t, "braton_prime"), 0.27, "a rifle is the obvious one");
        assert_eq!(bonus(&t, "cernos_prime"), 0.27, "a BOW draws the rifle pool and is paid");
        assert_eq!(bonus(&t, "rubico_prime"), 0.27, "so does a sniper");
        assert_eq!(bonus(&t, "boar_prime"), 0.0, "a shotgun is NOT paid by Rifle Amp");
        assert_eq!(bonus(&t, "lex_prime"), 0.0, "nor a pistol");

        t.auras = vec![AuraPick::new("dead_eye", 1)];
        assert_eq!(bonus(&t, "rubico_prime"), 0.525, "Dead Eye pays an actual sniper");
        assert_eq!(bonus(&t, "cernos_prime"), 0.0,
            "…and NOT a bow, which draws sniper ammo and is named as excluded");
        assert_eq!(bonus(&t, "braton_prime"), 0.0, "nor an assault rifle");

        t.auras = vec![AuraPick::new("shotgun_amp", 1)];
        assert_eq!(bonus(&t, "boar_prime"), 0.18, "the shotgun amp is the SMALLER number");
        assert_eq!(bonus(&t, "braton_prime"), 0.0);

        t.auras = vec![AuraPick::new("pistol_amp", 1)];
        assert_eq!(bonus(&t, "lex_prime"), 0.27);
        assert_eq!(bonus(&t, "braton_prime"), 0.0);

        // COACTION DRIFT MULTIPLIES THE OTHERS AND DOES NOTHING ITSELF — it
        // grants +15% Aura Strength AND +15% Aura Effectiveness on player-affecting
        // auras when carried by the player (1.15 * 1.15), or +15% Aura Strength
        // alone when only a teammate carries it.
        t.auras = vec![AuraPick::new("coaction_drift", 1)];
        assert_eq!(bonus(&t, "braton_prime"), 0.0, "it grants no damage of its own");
        t.auras.push(AuraPick::new("rifle_amp", 1));
        assert!((bonus(&t, "braton_prime") - 0.27 * 1.15 * 1.15).abs() < 1e-9,
            "…and lifts the amp by Aura Strength and Aura Effectiveness");
        t.auras[0].self_equipped = false;
        assert!((bonus(&t, "braton_prime") - 0.27 * 1.15).abs() < 1e-9,
            "teammate-only Coaction Drift grants Aura Strength without self Effectiveness");
    }

    #[test]
    fn coaction_drift_splits_aura_strength_and_effectiveness_across_squad_counts() {
        use crate::data::auras::AuraPick;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;

        // Enemy-only auras (Corrosive Projection, Shield Disruption): Aura Strength ONLY.
        let mut t = default_tenno().clone();
        t.auras = vec![AuraPick::new("corrosive_projection", 1), AuraPick::new("coaction_drift", 1)];
        assert!(near(t.squad("rifle").enemy_armor_multiplier, -0.207));

        t.auras = vec![AuraPick::new("corrosive_projection", 4), AuraPick::new("coaction_drift", 1)];
        assert!(near(t.squad("rifle").enemy_armor_multiplier, -0.747));

        t.auras = vec![AuraPick::new("corrosive_projection", 4), AuraPick::new("coaction_drift", 4)];
        assert!(near(t.squad("rifle").enemy_armor_multiplier, -0.828));

        t.auras = vec![AuraPick::new("shield_disruption", 1), AuraPick::new("coaction_drift", 1)];
        assert!(near(t.squad("rifle").enemy_shield_multiplier, -0.207));

        // Player-affecting auras (Steel Charge, Ready Steel, Swift Momentum):
        // boosted carriers get (1 + s) and the wearer multiplies all copies by (1 + self_eff).
        let praedos = crate::model::WeaponBase::from_data("praedos", false, &[]);
        t.auras = vec![AuraPick::new("steel_charge", 1), AuraPick::new("coaction_drift", 1)];
        assert!(near(t.aura_damage_bonus(praedos.class, praedos.mod_pools), 0.7935));

        t.auras = vec![AuraPick::new("steel_charge", 4), AuraPick::new("coaction_drift", 1)];
        assert!(near(t.aura_damage_bonus(praedos.class, praedos.mod_pools), 2.8635));

        t.auras = vec![AuraPick::new("steel_charge", 4), AuraPick::new("coaction_drift", 4)];
        assert!(near(t.aura_damage_bonus(praedos.class, praedos.mod_pools), 3.174));

        // Teammate carries Steel Charge + Coaction Drift; active player has no Coaction Drift.
        let mut cd_mate = AuraPick::new("coaction_drift", 1);
        cd_mate.self_equipped = false;
        t.auras = vec![AuraPick::new("steel_charge", 1), cd_mate];
        assert!(near(t.aura_damage_bonus(praedos.class, praedos.mod_pools), 0.69));

        // Ready Steel & Swift Momentum with 1 Coaction Drift on self.
        t.auras = vec![
            AuraPick::new("ready_steel", 1),
            AuraPick::new("swift_momentum", 1),
            AuraPick::new("coaction_drift", 1),
        ];
        assert!(near(t.aura_initial_combo_bonus(praedos.class, praedos.mod_pools), 24.0 * 1.15 * 1.15));
        assert!(near(t.aura_heavy_windup_speed_bonus(praedos.class, praedos.mod_pools), 0.30 * 1.15 * 1.15));
        assert!(near(t.aura_melee_combo_duration_bonus(praedos.class, praedos.mod_pools), 6.0 * 1.15 * 1.15));
    }

    #[test]
    fn melee_auras_pay_melee_and_exalted_melee_only() {
        use crate::data::auras::AuraPick;
        let mut t = default_tenno().clone();
        let melee_ids = [
            "praedos",
            "glaive_prime",
            "exalted_blade",
            "valkyr_talons",
            "desert_wind",
            "iron_staff",
            "shadow_claws",
            "diwata",
            "garuda_talons",
        ];
        let gun_ids = ["braton_prime", "boar_prime", "lex_prime", "balefire_charger"];

        t.auras = vec![AuraPick::new("steel_charge", 1)];
        for w in melee_ids {
            let b = crate::model::WeaponBase::from_data(w, false, &[]);
            assert!((t.aura_damage_bonus(b.class, b.mod_pools) - 0.60).abs() < 1e-9, "{w}");
        }
        for w in gun_ids {
            let b = crate::model::WeaponBase::from_data(w, false, &[]);
            assert_eq!(t.aura_damage_bonus(b.class, b.mod_pools), 0.0, "{w}");
        }

        // 4 copies of Steel Charge in squad stack additively to +240%.
        t.auras = vec![AuraPick::new("steel_charge", 4)];
        let eb = crate::model::WeaponBase::from_data("exalted_blade", false, &[]);
        assert!((t.aura_damage_bonus(eb.class, eb.mod_pools) - 2.40).abs() < 1e-9);

        // Ready Steel (+24 Initial Combo solo, +96 four-stack) and Swift Momentum
        // (+30% Heavy Windup, +6s Combo Duration solo) apply cleanly through resolve_for.
        let praedos = crate::model::WeaponBase::from_data("praedos", false, &[]);
        let bare = crate::build::loadout::resolve_for(&praedos, &[], crate::model::StackPolicy::AssumedMax, default_tenno());
        t.auras = vec![
            AuraPick::new("ready_steel", 1),
            AuraPick::new("swift_momentum", 1),
        ];
        let with_auras = crate::build::loadout::resolve_for(&praedos, &[], crate::model::StackPolicy::AssumedMax, &t);
        assert!((with_auras.initial_combo - bare.initial_combo - 24.0).abs() < 1e-9);
        assert!((with_auras.combo_duration_seconds - bare.combo_duration_seconds - 6.0).abs() < 1e-9);
        assert!((with_auras.windup_bonus - bare.windup_bonus - 0.30).abs() < 1e-9);

        // Firearms ignore Ready Steel and Swift Momentum.
        let braton = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        assert_eq!(t.aura_initial_combo_bonus(braton.class, braton.mod_pools), 0.0);
        assert_eq!(t.aura_heavy_windup_speed_bonus(braton.class, braton.mod_pools), 0.0);
        assert_eq!(t.aura_melee_combo_duration_bonus(braton.class, braton.mod_pools), 0.0);
    }

    /// AN ARCHON SHARD LANDS IN THE BUCKET A MOD OF THAT STAT FEEDS, and only
    /// for the SLOT its card names.
    ///
    /// The slot gate is the thing worth asserting: Crimson's Primary Status
    /// Chance and Secondary Critical Chance live on the same shard, so a build
    /// that read the colour instead of the option would pay both to everything.
    /// The effects that pay nothing are covered from the other side: every one
    /// of them must be able to SAY why.
    #[test]
    fn a_shard_pays_its_own_slot_and_the_rest_say_why_they_do_not() {
        use crate::data::shards::ShardPick;
        let mut t = crate::data::tenno::default_tenno().clone();
        assert_eq!(t.shard_bonuses("primary"), crate::data::tenno::StatBonuses::default());

        t.shards = vec![ShardPick {
            shard: "crimson_archon_shard".into(),
            effect: "primary_status_chance".into(),
            tauforged: false,
        }];
        assert_eq!(t.shard_bonuses("primary").status_chance, 0.25);
        assert_eq!(t.shard_bonuses("secondary").status_chance, 0.0,
            "a PRIMARY shard pays nothing to a secondary");
        // TAUFORGED IS HALF AGAIN, and it is the same socket.
        t.shards[0].tauforged = true;
        assert_eq!(t.shard_bonuses("primary").status_chance, 0.375);

        t.shards = vec![ShardPick {
            shard: "crimson_archon_shard".into(),
            effect: "secondary_crit_chance".into(),
            tauforged: false,
        }];
        assert_eq!(t.shard_bonuses("secondary").crit_chance, 0.25);
        assert_eq!(t.shard_bonuses("primary").crit_chance, 0.0);

        // FIVE SOCKETS ARE ADDITIVE with themselves — nothing here caps a
        // repeat, which is what the game does.
        t.shards = (0..5)
            .map(|_| ShardPick {
                shard: "crimson_archon_shard".into(),
                effect: "secondary_crit_chance".into(),
                tauforged: false,
            })
            .collect();
        assert!((t.shard_bonuses("secondary").crit_chance - 1.25).abs() < 1e-9);

        // …AND EVERY OTHER EFFECT SAYS WHY IT PAYS NOTHING. Derived from the
        // roster rather than from a list of ids: an effect added tomorrow that
        // is neither applied nor explained fails here, which a hand list could
        // never report.
        for d in crate::data::shards::all() {
            for o in &d.options {
                let paid = !matches!(
                    o.at(false),
                    crate::data::shards::ShardEffect::StatusChance(..)
                        | crate::data::shards::ShardEffect::CritChance(..)
                        | crate::data::shards::ShardEffect::CritDamage(_)
                        | crate::data::shards::ShardEffect::StatusDamageOfType(..)
                        | crate::data::shards::ShardEffect::ElementDamageOfType(..)
                        | crate::data::shards::ShardEffect::WielderStat(_)
                        | crate::data::shards::ShardEffect::Armor(_)
                        | crate::data::shards::ShardEffect::EnergyMax(_)
                        | crate::data::shards::ShardEffect::StatusStackCap(..)
                );
                assert_eq!(
                    paid,
                    o.at(false).unmodelled_reason().is_some(),
                    "{}/{}: an effect is APPLIED or it SAYS WHY NOT, never neither and never both",
                    d.id, o.id
                );
            }
        }
    }
}
