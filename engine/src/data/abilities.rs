// SPDX-License-Identifier: AGPL-3.0-or-later
//! WARFRAME ABILITY BUFFS — the fight's PLAYER, loaded from `data/abilities/`.
//!
//! A mod, an arcane and an evolution belong to the BUILD; Roar belongs to the
//! fight — which is why this is its own family and why the BOARD carries none
//! of these. [`resolve`] takes `strength` and a duration override as ARGUMENTS,
//! those being the two inputs that move when frames land.
//!
//! Four effect kinds, each difference measured or quoted:
//!
//! - [`AbilityEffect::FactionDamage`] (Roar) joins a Bane mod's bracket and so
//!   DOUBLE-DIPS on status for free.
//! - [`AbilityEffect::FinalDamage`] (Eclipse) is "an unique multiplier" and
//!   explicitly not double-dipped: "Unlike faction damage, which double dips
//!   for status effects, the one from Eclipse is applied once."
//! - [`AbilityEffect::AddElement`] (Nourish and the four augments) adds a
//!   percentage of ModifiedBase as its element and DOES NOT COMBINE — it lands
//!   on the finished vector, after the elemental hierarchy has run.
//! - [`AbilityEffect::ExtraHit`] (Xata's Whisper) fires a SECOND damage
//!   instance worth a percentage of the first (`fight::fire_extra_hit`).
//!
//! THE FIRST THREE ARE MULTIPLIERS AND THE FOURTH IS AN INSTANCE, which a
//! fifth effect kind has to land on one side of.

use std::sync::OnceLock;

use serde::Deserialize;

use crate::rules::damage::DamageType;

/// Priority tier on a weapon's shared Elemental Ammo slot (`Low < Medium < Max`).
///
/// Only one Elemental Ammo Extra Hit can run on a weapon at a time; sources
/// outside Elemental Ammo (`None`, such as Xata's Whisper and Toxic Lash) run
/// independently in parallel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElementalAmmoPriority {
    Low,
    Medium,
    Max,
}

impl ElementalAmmoPriority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::Max => "max",
        }
    }
}

/// What an ability buff does to a weapon's damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AbilityEffect {
    /// Additive inside the FACTION bracket (Bane's), and matching every
    /// faction rather than one. Double-dips on status because that bracket
    /// does.
    FactionDamage(f64),
    /// Adds to the weak point damage from mods on scanned enemies (wiki Seek).
    WeakpointDamage(f64),
    /// Its own multiplicative bucket, applied ONCE — to the hit and to the
    /// status payload alike, never squared.
    FinalDamage(f64),
    /// A FLAT CRITICAL CHANCE, added AFTER the mods rather than into their
    /// bracket — Wrathful Advance's own sentence: *"The final critical chance
    /// applied to melee weapons is a flat value applied after mods (e.g. a
    /// melee weapon with 25% critical chance becomes 225%)"*.
    FlatCritChance(f64),
    /// A FLAT CRITICAL DAMAGE, added to the finished multiplier after the mods
    /// and before the tier: *"Total Critical Damage Multiplier = Base Critical
    /// Damage Multiplier × (1 + Relative Bonus) + Absolute Bonus"* (wiki
    /// `Critical_Hit`), the bucket Cold's received bonus is already in.
    FinalCritDamage(f64),
    /// **ATTACK SPEED / FIRE RATE, ADDITIVE WITH THE MODS.** Warcry states the
    /// bracket and works the example: *"Attack Speed bonus is additive to mods
    /// (e.g., Fury)"*, `Attack Speed Mods + Warcry Modifier × (1 + Strength
    /// Mods)` = `0.3 + 0.5 × (1 + 0.3)`. So the strength knob multiplies this
    /// ability's own share — which is what `scales_with: strength` already does
    /// — and the result joins the same sum a fire-rate mod does.
    FireRate(f64),
    /// `+x of ModifiedBase` as this element, NOT entering the elemental
    /// hierarchy. Additive with elemental mods in SIZE, separate from them in
    /// PLACEMENT.
    /// The element, its size, and whether its STATUS is guaranteed.
    ///
    /// The third field is Valence Formation's and nothing else's so far:
    /// *"applies that Element as a 200% bonus to your weapons WITH GUARANTEED
    /// STATUS for 20s"* (wiki `Valence_Formation`). It is not decoration — a
    /// hit that always procs can never be a hit that procs nothing, which is
    /// exactly the condition Overwhelming Attrition asks about ("On Hit that is
    /// neither Critical nor applies a Status Effect"). Reported from the game:
    /// the two cannot be used together and the augment silently wins.
    AddElement(DamageType, f64, bool),
    /// An EXTRA HIT: a whole second damage instance, entirely of this element,
    /// worth this fraction of the instance that triggered it. Not a multiplier
    /// on anything — `fight::fire_extra_hits`, MECHANICS §7 §"Extra Hit", and
    /// docs/EXTRA_HIT.md for the law its members share.
    ///
    /// Per-source trigger and scaling rules are described in docs/EXTRA_HIT.md.
    ExtraHit {
        element: DamageType,
        fraction: f64,
        forced_status: bool,
        body_part_again: bool,
        triggered_by_blast_detonation: bool,
        irradiate_multiplier: Option<f64>,
        copies_the_hit: bool,
        reads_hidden_split: bool,
        melee_doubled: bool,
        elemental_ammo: Option<ElementalAmmoPriority>,
        excludes_incarnon_form: bool,
        excludes_battery: bool,
    },
    /// AMMO EFFICIENCY (Energized Munitions). Multiplies cost with other sources.
    AmmoEfficiency(f64),
    /// Additive weapon base damage (Serration / Pressure Point bucket:
    /// Madurai Void Strike +1000%, Naramon Lethal Levitation +200%).
    BaseDamage(f64),
    /// Additive modded critical chance (True Steel / Blood Rush bucket:
    /// Naramon Killer's Rush +50% on melee).
    ModdedCritChance(f64),
    /// Additive modded status chance (Rifle Aptitude / 60/60 bucket:
    /// Zid-an Asheir +6%/hit up to +300%).
    ModdedStatusChance(f64),
    /// Additive melee combo count chance (Quickening bucket:
    /// Naramon Opening Slam +100%).
    ComboCountChance(f64),
    /// Additive ammo efficiency (same `-consume_rate` bucket as Primary Crux:
    /// Madurai Void Fuel +40%, Zid-an Haras +48%).
    AdditiveAmmoEfficiency(f64),
    /// Separate multiplicative headshot multiplier applied AFTER modded
    /// headshot multipliers (Zenurik Temporal Shot: +1.0 = x2.00 on headshots).
    MarkedHeadshotMultiplier(f64),
    /// Arcane Glacier: additive weapon Condition Overload damage bonus against
    /// targets currently afflicted by Cold status.
    ColdVictimConditionOverload(f64),
    /// BryskoHound.lua health and shield contribution fraction.
    Takedown(f64),
    /// Additive weapon multishot bonus (`WEAPON_FIRE_ITERATIONS` `STACKING_MULTIPLY`),
    /// optionally doubled on a named summoned Exalted weapon (Brysko's Blood Gambit on Corecracker).
    Multishot {
        bonus: f64,
        doubled_on_summoned_by: Option<&'static str>,
    },
}

/// One selectable buff, as the data declares it.
#[derive(Debug, Clone)]
pub struct AbilityDef {
    pub id: &'static str,
    /// ITS AUGMENT, where one changes what the FIGHT does rather than what the
    /// builder prints: `(mod id, seconds per melee kill, cap as a multiple of
    /// the window)`. Eternal War is the only one so far.
    pub augment: Option<(&'static str, f64, f64)>,
    /// **WHAT ONE CAST COSTS**, before Ability Efficiency — `None` where no
    /// source states it.
    ///
    /// Read from the BUILDER'S CARD (`data/warframe_abilities/<id>.yaml`) where
    /// the frame is one this app seats, so the number is written once. Seven of
    /// these buffs belong to frames the builder does not seat and no page this
    /// repo has read states their cost, so they are `None` and the fight
    /// REFUSES TO CAST THEM rather than inventing a price — they keep the
    /// assumed-up reading, and the page says which.
    pub energy_cost: Option<f64>,
    pub recast_delay_seconds: Option<f64>,
    /// Whether casting it STOPS THE SHOOTING. True is the honest default: most
    /// casts root the frame, and a fight that assumed otherwise would invent
    /// shots a player never took.
    pub interrupts_fire: bool,
    /// Seconds one cast takes at 100% casting speed — [`CAST_SECONDS_UNMEASURED`]
    /// until a measurement replaces it.
    pub cast_seconds: f64,
    pub name: &'static str,
    /// The Warframe it comes from, or `Helminth` for a subsumed version.
    pub frame: &'static str,
    /// Buffs that REPLACE each other rather than adding: same family, only the
    /// strongest runs (wiki, Freeze Force: "Multiple Freeze Forces do not
    /// stack; the buff with the highest Ability Strength will take effect").
    pub family: &'static str,
    pub helminth: bool,
    /// THE SLOT THIS ABILITY CAN BUFF AT ALL, when its card names one.
    ///
    /// Wrathful Advance is *"melee final critical chance"* and pays a gun
    /// nothing — so a weapon it does not name never sees it, rather than the
    /// buff being declared unmodelled on the ability and quietly paid anyway.
    pub requires_slot: Option<&'static str>,
    /// Weapon slots this ability cannot buff (e.g. Elemental Ammo abilities
    /// exclude melee and archgun slots).
    pub excludes_slots: Vec<&'static str>,
    /// True when the buff applies only to companion weapons (`sentinel` slot or `beast_claws` class).
    pub requires_companion_weapon: bool,
    /// At max rank and 100% Ability Strength.
    pub value: f64,
    /// At max rank and 100% Ability Duration, in seconds — `None` for a source
    /// with no window of its own (an arcane or a precept held on a condition).
    pub duration_seconds: Option<f64>,
    /// EVERY bracket this one cast grants. A list because a single ability can
    /// touch more than one — Redline sets fire rate AND reload speed off one
    /// gauge — and splitting those into two entries would let a player tick
    /// half of an ability.
    pub effects: Vec<AbilityEffect>,
    /// The elements this ability lets you CHOOSE between, empty when it fixes
    /// one. The page draws a picker from this; `resolve` reads the choice off
    /// the pick.
    pub elements: Vec<&'static str>,
    /// (class, multiplier) — a weapon class this is worth more on. See
    /// [`AbilityEffect::ExtraHit`].
    pub class_bonus: Option<(&'static str, f64)>,
    /// Does the page's Ability Strength knob move this one's numbers? False for
    /// the buffs whose wiki row carries no Strength icon — see the yaml field.
    pub scales_with_strength: bool,
    /// What this ability does that the sim does NOT compute, in the player's
    /// own words on the card. Same field name and same meaning as a mod's and
    /// an arcane's, so `/api/meta` publishes it under the same key and the page
    /// renders all three with one function — a gap that lives only in a yaml
    /// comment is a gap nobody can act on.
    pub unmodelled: Vec<&'static str>,
    pub url: Option<&'static str>,
}

/// One buff as it RUNS in a fight: strength applied, duration decided.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveAbility {
    pub id: &'static str,
    /// When this cast opened it — `f64::NEG_INFINITY` for one assumed up before
    /// the fight began. A cast ability is one entry PER CAST, each resolved at
    /// the strength its cast snapshotted (`data::casting`).
    pub starts_at_seconds: f64,
    /// When it stops, in seconds from the start of the engagement.
    /// `f64::INFINITY` = the whole fight (the page's "whole fight" button).
    pub ends_at_seconds: f64,
    pub effects: Vec<AbilityEffect>,
    /// **SECONDS THIS WINDOW GROWS BY, PER MELEE KILL** — an augment's doing
    /// (Eternal War on Warcry), 0 when the frame casting it does not carry one.
    /// The fight's frame moves `ends_at_seconds` itself (`data::casting`), so
    /// every reader sees the longer window.
    pub extend_per_melee_kill_seconds: f64,
    /// …and the latest it may end, from the fight's start: *"up to a maximum of
    /// double the ability's duration after mods"* (W`Eternal_War`).
    pub extend_cap_seconds: f64,
    /// The Ability Strength this window was resolved at — its cast's snapshot.
    pub snapshot_strength: f64,
    /// WHAT ONE CAST COSTS in this fight, efficiency already spent — `None`
    /// where no source states it, which is what stops it being cast at all.
    pub energy_cost: Option<f64>,
    /// …and what it costs in TIME, casting speed already spent.
    pub cast_seconds: f64,
    /// Whether that time comes out of the shooting.
    pub interrupts_fire: bool,
    /// How long one cast lasts — `ends_at_seconds` is the FIRST window's end,
    /// and a recast opens another of this length.
    pub window_seconds: f64,
}

/// **HOW LONG A CAST TAKES, UNTIL EACH ONE IS MEASURED.** One number for every
/// ability rather than eighteen invented ones: no page this repo has read
/// publishes a cast time, and a per-ability guess would read as sourced.
///
/// It is not idle: the builder already resolves CASTING SPEED, which divides
/// this (`time / (1 + bonus)`), so a build made for it genuinely casts faster.
/// Replace it one ability at a time with `cast: {seconds: …}` and a measurement.
pub const CAST_SECONDS_UNMEASURED: f64 = 1.0;

impl ActiveAbility {
    /// Is it running at `t`? Half-open, so a 30s Roar is gone at exactly 30.
    pub fn live_at(&self, t: f64) -> bool {
        self.starts_at_seconds <= t && t < self.ends_at_seconds
    }
}

#[derive(Deserialize)]
struct EffectFile {
    kind: String,
    /// This effect's own number, when the ability's headline `value` is not it.
    /// Redline grants +75% fire rate and +50% reload speed off one cast.
    #[serde(default)]
    value: Option<f64>,
    #[serde(default)]
    element: Option<String>,
    /// `element: selectable` — the choices, in the order the game offers them.
    #[serde(default)]
    elements: Vec<String>,
    /// Does its status always land, or does it roll the weapon's chance?
    #[serde(default)]
    forced_status: bool,
    /// A weapon CLASS this is worth more on, and by how much (Resupply doubles
    /// on `sniper`). Two fields rather than a map: there is one such rule.
    #[serde(default)]
    class_bonus_for: Option<String>,
    #[serde(default)]
    class_bonus: Option<f64>,
    /// An extra hit whose own instance keeps the body part (Xata's Whisper).
    #[serde(default)]
    body_part_again: bool,
    /// An extra hit a Blast detonation fires (Xata's Whisper).
    #[serde(default)]
    triggered_by_blast_detonation: bool,
    #[serde(default)]
    irradiate_multiplier: Option<f64>,
    /// See [`ExtraHitLive::copies_the_hit`] (Resupply).
    #[serde(default)]
    copies_the_hit: bool,
    /// Whether this extra hit reads the weapon behavior's hidden physical split (Toxic Lash).
    #[serde(default)]
    reads_hidden_split: bool,
    /// Shared Elemental Ammo slot priority (`low`, `medium`, `max`).
    #[serde(default)]
    elemental_ammo_priority: Option<String>,
    /// True when the buff does not apply while a firearm is in Incarnon Form.
    #[serde(default)]
    excludes_incarnon_form: bool,
    /// True when the buff applies to battery firearms and zero-ammo-cost Tomes cannot receive this buff (Resupply).
    #[serde(default)]
    excludes_battery: bool,
    /// Summoning ability id whose Exalted weapon doubles a multishot grant (Blood Gambit -> `corecracker`).
    #[serde(default)]
    doubled_on_summoned_by: Option<String>,
}

#[derive(Deserialize)]
struct AugmentFile {
    id: String,
    seconds_per_melee_kill: f64,
    cap_multiple: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceFile {
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
struct AbilityFile {
    id: String,
    name: String,
    frame: String,
    family: String,
    /// See [`AbilityDef::requires_slot`].
    #[serde(default)]
    requires_slot: Option<String>,
    /// See [`AbilityDef::excludes_slots`].
    #[serde(default)]
    excludes_slots: Vec<String>,
    #[serde(default)]
    requires_companion_weapon: bool,
    #[serde(default)]
    helminth: bool,
    value: f64,
    #[serde(default)]
    duration_seconds: Option<f64>,
    /// ONE effect, the shape every ability had before Redline. Kept because it
    /// is what most of them are and a list of one reads worse than a value.
    #[serde(default)]
    effect: Option<EffectFile>,
    /// …or SEVERAL, for a cast that touches more than one bracket. Exactly one
    /// of the two is written; both or neither is a data error and says so.
    #[serde(default)]
    effects: Vec<EffectFile>,
    /// DOES ABILITY STRENGTH MOVE THIS NUMBER? `strength` (the default) for
    /// every buff whose card carries the Strength icon; `none` for the ones
    /// whose wiki row does not, and a buff that ignores the knob says so on its
    /// own card.
    ///
    /// **READ THE ICON, NEVER THE FAMILY**: a column heading carrying
    /// `{{Stat|<X>|icon=only}}` scales with X and a merely underlined one
    /// scales with nothing. Four of the five element-adding augments are
    /// identical and the fifth is not:
    ///
    /// ```text
    /// Shock Trooper      ! {{Stat|Ability Strength|icon=only}}Electricity Damage
    /// Fireball Frenzy    ! {{Stat|Ability Strength|icon=only}}Heat Damage
    /// Freeze Force       ! {{Stat|Ability Strength|icon=only}}Cold Damage
    /// Venom Dose         ! {{Stat|Ability Strength|icon=only}}Corrosive Damage
    /// Valence Formation  ! <u>Elemental Damage</u>
    /// ```
    ///
    /// Valence Formation does what the other four do and does NOT scale the
    /// way they do: its Duration column carries the Duration icon, so the row
    /// is marked to say Duration and not Strength.
    #[serde(default)]
    scales_with: Option<String>,
    /// `augment: {id, seconds_per_melee_kill, cap_multiple}` — see
    /// `AbilityDef::augment`.
    #[serde(default)]
    augment: Option<AugmentFile>,
    /// ONLY WHERE THERE IS NO BUILDER CARD to read it off — the loader refuses
    /// both, so the cost is stated once.
    #[serde(default)]
    energy_cost: Option<f64>,
    /// Whether the cast stops the shooting; true where it is not said.
    #[serde(default)]
    interrupts_fire: Option<bool>,
    /// Seconds at 100% casting speed, once one is measured.
    #[serde(default)]
    cast_seconds: Option<f64>,
    #[serde(default)]
    unmodelled: Vec<String>,
    #[serde(default)]
    source: Option<SourceFile>,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Every ability buff in the data, in id order.
pub fn all() -> &'static [AbilityDef] {
    static A: OnceLock<Vec<AbilityDef>> = OnceLock::new();
    A.get_or_init(|| {
        let mut out: Vec<AbilityDef> = Vec::new();
        for (path, text) in crate::data::files_under("abilities/") {
            let f: AbilityFile = serde_norway::from_str(text)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            // ONE `effect:` OR A LIST OF `effects:`, never both and never
            // neither — a file that says both would have a silent winner, and
            // one that says neither is an ability that does nothing.
            let list: Vec<EffectFile> = match (f.effect, f.effects.is_empty()) {
                (Some(e), true) => vec![e],
                (None, false) => f.effects,
                (Some(_), false) => panic!("{path}: write `effect:` or `effects:`, not both"),
                (None, true) => panic!("{path}: needs an `effect:` or `effects:`"),
            };
            // THE PICKER'S CHOICES AND THE CLASS BONUS belong to the ABILITY,
            // not to one of its effects — only an extra hit carries either
            // today, and an ability has at most one. Taken off whichever effect
            // states them, before the list is consumed.
            let elements: Vec<String> =
                list.iter().find(|e| !e.elements.is_empty()).map_or(Vec::new(), |e| e.elements.clone());
            let class_bonus: Option<(String, f64)> = list.iter().find_map(|e| {
                match (e.class_bonus_for.clone(), e.class_bonus) {
                    (Some(c), Some(x)) => Some((c, x)),
                    _ => None,
                }
            });
            let effects: Vec<AbilityEffect> = list
                .into_iter()
                .map(|ef| {
                    // The two element-carrying kinds read the same field the
                    // same way, so it is parsed once — a second copy of these
                    // four lines is how one of them ends up accepting a typo
                    // the other rejects.
                    //
                    // A SELECTABLE ELEMENT IS PART OF THAT, and used not to be:
                    // it was handled in the `extra_hit` arm alone, so
                    // `add_element` rejected `selectable` outright — which is
                    // exactly the divergence the paragraph above forbids, one
                    // arm short of the rule. It cost the ONE ability that adds a
                    // COMBINED element: Lavos casts whichever mix he infused, so
                    // Valence Formation needs a picker without being an extra
                    // hit, and could not be stated at all.
                    //
                    // The choice DEFAULTS to the first entry and is replaced by
                    // the pick at resolve; a fixed element is itself.
                    let element = |kind: &str| {
                        let e = ef
                            .element
                            .as_deref()
                            .unwrap_or_else(|| panic!("{path}: {kind} needs an element"));
                        let e = if e == "selectable" {
                            ef.elements.first().map(String::as_str).unwrap_or_else(|| {
                                panic!("{path}: `element: selectable` needs `elements:`")
                            })
                        } else {
                            e
                        };
                        DamageType::from_name(e)
                            .unwrap_or_else(|| panic!("{path}: unknown element {e}"))
                    };
                    // EACH EFFECT MAY CARRY ITS OWN NUMBER, and falls back to
                    // the ability's headline `value`. Redline's fire rate and
                    // reload speed are 75% and 50% off one cast, so one value
                    // could not have served both.
                    let v = ef.value.unwrap_or(f.value);
                    match ef.kind.as_str() {
                        "faction_damage" => AbilityEffect::FactionDamage(v),
                        "weakpoint_damage" => AbilityEffect::WeakpointDamage(v),
                        "final_damage" => AbilityEffect::FinalDamage(v),
                        "add_element" => AbilityEffect::AddElement(
                            element("add_element"), v, ef.forced_status),
                        "ammo_efficiency" => AbilityEffect::AmmoEfficiency(v),
                        "flat_crit_chance" => AbilityEffect::FlatCritChance(v),
                        "final_crit_damage" => AbilityEffect::FinalCritDamage(v),
                        "fire_rate" => AbilityEffect::FireRate(v),
                        "base_damage" => AbilityEffect::BaseDamage(v),
                        "cold_victim_condition_overload" => AbilityEffect::ColdVictimConditionOverload(v),
                        "takedown" => AbilityEffect::Takedown(v),
                        "multishot" => AbilityEffect::Multishot {
                            bonus: v,
                            doubled_on_summoned_by: ef.doubled_on_summoned_by.map(leak),
                        },
                        "extra_hit" => {
                            let elemental_ammo = match ef.elemental_ammo_priority.as_deref() {
                                None => None,
                                Some("low") => Some(ElementalAmmoPriority::Low),
                                Some("medium") => Some(ElementalAmmoPriority::Medium),
                                Some("max") => Some(ElementalAmmoPriority::Max),
                                Some(other) => panic!("{path}: unknown `elemental_ammo_priority: {other}`"),
                            };
                            AbilityEffect::ExtraHit {
                                element: element("extra_hit"),
                                fraction: v,
                                forced_status: ef.forced_status,
                                body_part_again: ef.body_part_again,
                                triggered_by_blast_detonation: ef.triggered_by_blast_detonation,
                                irradiate_multiplier: ef.irradiate_multiplier,
                                copies_the_hit: ef.copies_the_hit,
                                reads_hidden_split: ef.reads_hidden_split,
                                melee_doubled: false,
                                elemental_ammo,
                                excludes_incarnon_form: ef.excludes_incarnon_form,
                                excludes_battery: ef.excludes_battery,
                            }
                        }
                        other => panic!("{path}: unknown ability effect kind {other}"),
                    }
                })
                .collect();
            let scales_with_strength = match f.scales_with.as_deref() {
                None | Some("strength") => true,
                Some("none") => false,
                Some(other) => panic!("{path}: unknown `scales_with: {other}`"),
            };
            // THE CARD IS THE AUTHORITY on what a cast costs, and the yaml may
            // state it only where the frame is not one this app seats.
            // BY THE BASE ID: a subsumed variant is the same ability, and its
            // card is filed under the name the frame casts it by.
            let base_id = f.id.trim_end_matches("_helminth");
            let card = crate::data::warframes::ability(base_id);
            let card_cost = card.map(|a| a.energy_cost);
            let energy_cost = match (card_cost, f.energy_cost) {
                (Some(_), Some(_)) => {
                    panic!("{path}: the builder's card already states this energy cost")
                }
                (Some(c), None) => Some(c),
                (None, v) => v,
            };
            out.push(AbilityDef {
                id: leak(f.id),
                name: leak(f.name),
                frame: leak(f.frame),
                family: leak(f.family),
                helminth: f.helminth,
                requires_slot: f.requires_slot.map(leak),
                excludes_slots: f.excludes_slots.into_iter().map(leak).collect(),
                requires_companion_weapon: f.requires_companion_weapon,
                value: f.value,
                duration_seconds: f.duration_seconds,
                effects,
                scales_with_strength,
                elements: elements.iter().cloned().map(leak).collect(),
                class_bonus: class_bonus.map(|(c, x)| (leak(c), x)),
                unmodelled: f.unmodelled.into_iter().map(leak).collect(),
                augment: f.augment.map(|a| {
                    (leak(a.id), a.seconds_per_melee_kill, a.cap_multiple)
                }),
                energy_cost,
                recast_delay_seconds: card.and_then(|a| a.recast_delay_seconds),
                interrupts_fire: f.interrupts_fire.unwrap_or(true),
                cast_seconds: f.cast_seconds.unwrap_or(CAST_SECONDS_UNMEASURED),
                url: f.source.and_then(|s| s.url).map(leak),
            });
        }
        out.sort_by_key(|a| a.id);
        out
    })
}

pub fn get(id: &str) -> Option<&'static AbilityDef> {
    all().iter().find(|a| a.id == id)
}

/// One entry of a request: which buff, how long it lasts, and optionally its own Ability Strength.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AbilityPick<'a> {
    pub id: &'a str,
    /// Seconds, or `None` for "the whole fight".
    pub duration_seconds: Option<f64>,
    /// Which element, where the ability offers a choice (Resupply's gear
    /// wheel). `None` everywhere else, and on a stored pick that predates the
    /// picker — the definition's own first choice stands in.
    pub element: Option<&'a str>,
    /// Ability Strength specific to this buff (1.0 = 100%, 2.0 = 200%).
    /// `None` inherits the caster's Ability Strength.
    pub strength: Option<f64>,
}

/// Scale an ability's value by Ability Strength.
///
/// LINEAR, for all three kinds. Every page here states the bonus as a single
/// max-rank number "affected by Ability Strength" with a per-rank table that is
/// itself linear in rank, and none of them documents a cap — so 300% strength
/// is 3x the printed number and the calculator says so rather than guessing at
/// a ceiling DE has not written down.
pub fn at_strength(v: f64, strength: f64) -> f64 {
    v * strength
}

/// The buffs that are actually RUNNING, given what was picked and how strong
/// the frame is.
///
/// THE FAMILY RULE IS APPLIED HERE, once, so no consumer can forget it: within
/// a family only the strongest survives. Comparing by
/// resolved VALUE rather than by whether one is subsumed is what makes the
/// rule survive a buffed Helminth Roar beating an unbuffed Rhino's — which
/// is the case the wiki's "highest Ability Strength will take effect" is
/// about.
///
/// Unknown ids are dropped rather than erroring: a stored scenario outlives the
/// data, and a fight that refuses to run because a buff was renamed is worse
/// than one that runs without it. The page reports what it dropped.
/// **THE FRAME CASTING THEM**, as the four stats and the cards that change what
/// a cast is worth. One struct rather than six positional arguments: every one
/// of these arrives from the same resolve of the same Warframe build, and the
/// day a fifth stat matters it is added in one place.
#[derive(Debug, Clone, Copy)]
pub struct Caster<'a> {
    /// 1.0 = 100%.
    pub strength: f64,
    pub duration: f64,
    pub efficiency: f64,
    /// A share, not a multiplier: `time / (1 + bonus)`.
    pub casting_speed_bonus: f64,
    /// Augment mod ids the frame seats (`Resolved::augments`).
    pub augments: &'a [&'a str],
    /// Per-slot additive Ability Strength bonuses (slots 1..=4, 0-indexed).
    pub slot_strength_bonus: [f64; 4],
    /// Equipped ability id per slot `(ability_id, slot_1_to_4)` on the frame.
    pub ability_slots: &'a [(String, u8)],
}

impl Default for Caster<'_> {
    /// THE FRAME NOBODY NAMED: every stat at 100% and no card, which is what
    /// the board is scored under.
    fn default() -> Self {
        Self {
            strength: 1.0,
            duration: 1.0,
            efficiency: 1.0,
            casting_speed_bonus: 0.0,
            augments: &[],
            slot_strength_bonus: [0.0; 4],
            ability_slots: &[],
        }
    }
}

impl Caster<'_> {
    /// Additive per-slot Ability Strength bonus for an ability id (matching
    /// both native ids and `<id>_helminth` fight buff ids).
    pub fn slot_bonus_for(&self, ability_id: &str) -> f64 {
        let base_id = ability_id.strip_suffix("_helminth").unwrap_or(ability_id);
        self.ability_slots
            .iter()
            .find(|(id, _)| id == base_id)
            .and_then(|(_, slot)| slot.checked_sub(1))
            .and_then(|i| self.slot_strength_bonus.get(i as usize))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn strength_for(&self, ability_id: &str) -> f64 {
        self.strength + self.slot_bonus_for(ability_id)
    }
}

pub fn resolve(
    picks: &[AbilityPick<'_>],
    by: &Caster<'_>,
    weapon_class: &str,
    weapon_slot: &str,
) -> Vec<ActiveAbility> {
    let (duration, efficiency, casting_speed_bonus, augments) =
        (by.duration, by.efficiency, by.casting_speed_bonus, by.augments);
    let mut best: Vec<(&'static str, f64, ActiveAbility)> = Vec::new();
    for p in picks {
        let Some(def) = get(p.id) else { continue };
        // AN ABILITY THAT NAMES A SLOT PAYS NO OTHER; one that excludes slots
        // skips those slots (e.g. Elemental Ammo excludes melee and archgun).
        if def.requires_slot.is_some_and(|s| s != weapon_slot)
            || def.excludes_slots.contains(&weapon_slot)
            || (def.requires_companion_weapon && weapon_slot != "sentinel" && weapon_class != "beast_claws")
        {
            continue;
        }
        let pick_strength = p.strength.unwrap_or_else(|| by.strength_for(def.id));
        // THE STRENGTH KNOB, applied once per effect and skipped entirely by an
        // ability whose card carries no Strength icon. `value` (the headline)
        // still decides the family contest below, so a buff that ignores
        // strength cannot be beaten by a weaker sibling that scales.
        let scale = |v: f64| {
            if def.scales_with_strength {
                at_strength(v, pick_strength)
            } else {
                v
            }
        };
        let value = scale(def.value);
        // THE PICK'S element wins wherever the ability offers a choice, and
        // "wherever" is the whole point: this was written into the `extra_hit`
        // arm alone, so an `add_element` with a gear wheel would have drawn the
        // picker, taken the pick, and paid the FIRST entry whatever was chosen. An ability offers at most one choice, so one reading of
        // it serves every effect it has.
        let picked = |stated: DamageType| {
            p.element
                .and_then(DamageType::from_name)
                .filter(|_| !def.elements.is_empty())
                .unwrap_or(stated)
        };
        let effects: Vec<AbilityEffect> = def
            .effects
            .iter()
            .map(|e| match *e {
                AbilityEffect::FactionDamage(v) => AbilityEffect::FactionDamage(scale(v)),
                AbilityEffect::WeakpointDamage(v) => AbilityEffect::WeakpointDamage(scale(v)),
                AbilityEffect::FinalDamage(v) => AbilityEffect::FinalDamage(scale(v)),
                AbilityEffect::AddElement(t, v, f) => {
                    AbilityEffect::AddElement(picked(t), scale(v), f)
                }
                AbilityEffect::AmmoEfficiency(v) => AbilityEffect::AmmoEfficiency(scale(v)),
                AbilityEffect::FlatCritChance(v) => AbilityEffect::FlatCritChance(scale(v)),
                AbilityEffect::FinalCritDamage(v) => AbilityEffect::FinalCritDamage(scale(v)),
                AbilityEffect::FireRate(v) => AbilityEffect::FireRate(scale(v)),
                AbilityEffect::BaseDamage(v) => AbilityEffect::BaseDamage(scale(v)),
                AbilityEffect::ModdedCritChance(v) => AbilityEffect::ModdedCritChance(scale(v)),
                AbilityEffect::ModdedStatusChance(v) => AbilityEffect::ModdedStatusChance(scale(v)),
                AbilityEffect::ComboCountChance(v) => AbilityEffect::ComboCountChance(scale(v)),
                AbilityEffect::AdditiveAmmoEfficiency(v) => AbilityEffect::AdditiveAmmoEfficiency(scale(v)),
                AbilityEffect::MarkedHeadshotMultiplier(v) => AbilityEffect::MarkedHeadshotMultiplier(v),
                AbilityEffect::ColdVictimConditionOverload(v) => AbilityEffect::ColdVictimConditionOverload(scale(v)),
                AbilityEffect::Takedown(v) => AbilityEffect::Takedown(scale(v).min(1.0)),
                AbilityEffect::Multishot { bonus, doubled_on_summoned_by } => AbilityEffect::Multishot {
                    bonus: scale(bonus),
                    doubled_on_summoned_by,
                },
                AbilityEffect::ExtraHit {
                    element,
                    fraction,
                    forced_status,
                    body_part_again,
                    triggered_by_blast_detonation,
                    irradiate_multiplier,
                    copies_the_hit,
                    reads_hidden_split,
                    elemental_ammo,
                    excludes_incarnon_form,
                    excludes_battery,
                    ..
                } => {
                    let melee_doubled = def
                        .class_bonus
                        .is_some_and(|(c, x)| c == "melee" && weapon_slot == "melee" && (x - 2.0).abs() < 1e-9);
                    AbilityEffect::ExtraHit {
                        element: picked(element),
                        fraction: scale(fraction)
                            * def.class_bonus.map_or(1.0, |(c, x)| {
                                if c == weapon_class || c == weapon_slot { x } else { 1.0 }
                            }),
                        forced_status,
                        body_part_again,
                        triggered_by_blast_detonation,
                        irradiate_multiplier,
                        copies_the_hit,
                        reads_hidden_split,
                        melee_doubled,
                        elemental_ammo,
                        excludes_incarnon_form,
                        excludes_battery,
                    }
                }
            })
            .collect();
        // THE AUGMENT IS THE FRAME'S, not the pick's: it pays only when the
        // Warframe casting this is carrying it.
        let grows = def
            .augment
            .filter(|(id, _, _)| augments.contains(id))
            .map_or((0.0, 0.0), |(_, per_kill, cap_multiple)| {
                let ends = p.duration_seconds.unwrap_or(f64::INFINITY);
                (per_kill * duration, ends * cap_multiple)
            });
        let live = ActiveAbility {
            id: def.id,
            starts_at_seconds: f64::NEG_INFINITY,
            ends_at_seconds: p.duration_seconds.unwrap_or(f64::INFINITY),
            effects,
            extend_per_melee_kill_seconds: grows.0,
            extend_cap_seconds: grows.1,
            snapshot_strength: pick_strength,
            // EFFICIENCY AND CASTING SPEED ARE SPENT HERE, the one place handed
            // both the ability and the frame casting it — the same reason the
            // strength knob is spent here (W`Ability_Efficiency`:
            // `cost x max(2 - efficiency, 25%)`; W`Ability_Duration`'s sibling
            // rule for speed: `time / (1 + bonus)`).
            energy_cost: def.energy_cost.map(|c| c * (2.0 - efficiency).max(0.25)),
            cast_seconds: def.cast_seconds / crate::rules::sim::time_divisor(1.0 + casting_speed_bonus),
            interrupts_fire: def.interrupts_fire,
            window_seconds: p.duration_seconds.unwrap_or(f64::INFINITY),
        };
        match best.iter_mut().find(|(f, _, _)| *f == def.family) {
            Some(slot) if slot.1 >= value => {}
            Some(slot) => *slot = (def.family, value, live),
            None => best.push((def.family, value, live)),
        }
    }
    best.into_iter().map(|(_, _, a)| a).collect()
}

/// Additive weak point damage active at the time of impact.
pub fn weakpoint_damage_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::WeakpointDamage(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// The FACTION-bracket total running at `t` (Roar's contribution to the bucket
/// a Bane mod is in).
pub fn faction_bonus_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::FactionDamage(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// The FIRE-RATE share running at `t` (Warcry's attack speed). Summed, and the
/// caller adds it to the mods' own sum rather than multiplying by it.
pub fn fire_rate_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::FireRate(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// The FINAL multiplier running at `t` (Eclipse). Multiplicative between
/// distinct sources, which is what "an unique multiplier" says — and there is
/// only ever one of these today, since Eclipse's two variants share a family.
pub fn final_mult_at(list: &[ActiveAbility], t: f64) -> f64 {
    final_mult_except(list, t, None)
}

#[wfsim_gas_macro::metered]
pub fn final_mult_except(list: &[ActiveAbility], t: f64, excluded_family: Option<&str>) -> f64 {
    list.iter()
        .filter(|a| excluded_family.is_none_or(|family| get(a.id).is_none_or(|def| def.family != family)))
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::FinalDamage(v) => Some(1.0 + v),
            _ => None,
        })
        .product()
}

/// FLAT CRITICAL CHANCE running at `t` — added after the mods, never into
/// their bracket. Two sources would add, the way two of anything here do.
pub fn flat_crit_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::FlatCritChance(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// FLAT CRITICAL DAMAGE running at `t` — added to the finished multiplier,
/// never scaled by the weapon's base. Two sources add.
pub fn final_crit_damage_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::FinalCritDamage(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Which of the ADD-ELEMENT buffs are running at `t`, as (element, fraction of
/// ModifiedBase). Two buffs granting the SAME element add, because they are
/// additive with elemental mods and therefore with each other.
pub fn added_elements_at(list: &[ActiveAbility], t: f64) -> Vec<(DamageType, f64)> {
    let mut out: Vec<(DamageType, f64)> = Vec::new();
    for a in list.iter().filter(|a| a.live_at(t)) {
        for e in &a.effects {
            if let AbilityEffect::AddElement(ty, v, _) = *e {
                match out.iter_mut().find(|(t2, _)| *t2 == ty) {
                    Some(slot) => slot.1 += v,
                    None => out.push((ty, v)),
                }
            }
        }
    }
    out
}

/// The EXTRA HITS running at `t`, as (element, fraction of the triggering
/// instance).
///
/// THE ELEMENTS WHOSE STATUS IS GUARANTEED, at time `t`.
///
/// Valence Formation imbues an element *"with guaranteed Status"* (wiki), so
/// every hit while it is up applies that element's proc whatever the weapon's
/// status chance. It rides the same `forced` list a weapon's own "guaranteed
/// Impact proc" rides, which is what makes the rest of the status path — the
/// immunity renormalisation, the DoT bookkeeping — need to know nothing about
/// it.
///
/// A SET, not a sum: two abilities forcing the same element force it once.
pub fn forced_status_elements_at(list: &[ActiveAbility], t: f64) -> Vec<DamageType> {
    let mut out: Vec<DamageType> = Vec::new();
    for a in list.iter().filter(|a| a.live_at(t)) {
        for e in &a.effects {
            if let AbilityEffect::AddElement(ty, _, true) = *e {
                if !out.contains(&ty) {
                    out.push(ty);
                }
            }
        }
    }
    out
}

/// Secondary Irradiate's spread factor is independent of Ability Strength.
/// The extra hit uses its own scaled fraction of that resulting hit.
pub fn irradiate_multiplier_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter().filter(|a| a.live_at(t)).flat_map(|a| &a.effects)
        .find_map(|e| match e {
            AbilityEffect::ExtraHit { irradiate_multiplier, fraction, .. } if *fraction > 0. => *irradiate_multiplier,
            _ => None,
        }).unwrap_or(1.)
}

/// A LIST, and they do not merge the way [`added_elements_at`] merges two
/// grants of one element: each source is its own second damage instance with
/// its own status roll, so Toxic Lash and Xata's Whisper on one weapon are two
/// extra hits and not one bigger one (wiki `Extra_Hit`, which counts them
/// per source). Only one per FAMILY can be in this list — [`resolve`] settled
/// that before anything got here.
pub fn extra_hits_at(list: &[ActiveAbility], t: f64) -> Vec<ExtraHitLive> {
    extra_hits_for_weapon(list, t, false, false, None)
}

/// Resolve every Extra Hit firing on a weapon at time `t`.
///
/// Non-Elemental-Ammo Extra Hits (Xata's Whisper, Toxic Lash) run in parallel.
/// Elemental Ammo sources share a single prioritized slot per weapon
/// (`Max > Medium > Low`, ties broken by higher fraction), and obey Incarnon
/// Form and battery/Tome exclusions on the live weapon form.
pub fn extra_hits_for_weapon(
    list: &[ActiveAbility],
    t: f64,
    is_incarnon_form: bool,
    is_battery_or_tome: bool,
    low_fallback: Option<ExtraHitLive>,
) -> Vec<ExtraHitLive> {
    let mut out: Vec<ExtraHitLive> = Vec::new();
    let mut best_ammo: Option<(ElementalAmmoPriority, ExtraHitLive)> = None;
    for a in list.iter().filter(|a| a.live_at(t)) {
        for e in &a.effects {
            let AbilityEffect::ExtraHit {
                element,
                fraction,
                forced_status,
                body_part_again,
                triggered_by_blast_detonation,
                irradiate_multiplier,
                copies_the_hit,
                reads_hidden_split,
                melee_doubled,
                elemental_ammo,
                excludes_incarnon_form,
                excludes_battery,
            } = *e
            else {
                continue;
            };
            if (excludes_incarnon_form && is_incarnon_form)
                || (excludes_battery && is_battery_or_tome)
            {
                continue;
            }
            let live = ExtraHitLive {
                element,
                fraction,
                forced_status,
                body_part_again,
                triggered_by_blast_detonation,
                irradiate_multiplier,
                copies_the_hit,
                reads_hidden_split,
                melee_doubled,
            };
            match elemental_ammo {
                None => out.push(live),
                Some(prio) => {
                    let wins = match best_ammo {
                        None => true,
                        Some((cur_p, cur_live)) => {
                            prio > cur_p || (prio == cur_p && live.fraction > cur_live.fraction)
                        }
                    };
                    if wins {
                        best_ammo = Some((prio, live));
                    }
                }
            }
        }
    }
    if best_ammo.is_none() {
        if let Some(low) = low_fallback.filter(|_| !is_incarnon_form) {
            best_ammo = Some((ElementalAmmoPriority::Low, low));
        }
    }
    if let Some((_, winner)) = best_ammo {
        out.push(winner);
    }
    out
}

/// AMMO EFFICIENCY running at `t`, composed MULTIPLICATIVELY between abilities
/// — "Stacks multiplicatively with other sources of Ammo Efficiency" (wiki,
/// Energized Munitions). What multiplies is the ammo COST, so two 75% sources
/// are `1 - 0.25 x 0.25` = 93.75% and never 150%.
///
/// The other sources (the buff bar, the arcanes) add among themselves and this
/// composes with their total — `fight::ammo_efficiency` is where that happens,
/// and where the 75% cap takes the result, because it is the one function that
/// has all of them.
pub fn ammo_efficiency_at(list: &[ActiveAbility], t: f64) -> f64 {
    let cost: f64 = list
        .iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::AmmoEfficiency(v) => Some(1.0 - v),
            _ => None,
        })
        .product();
    1.0 - cost
}

/// Additive weapon base damage from live buffs (Void Strike, Lethal Levitation).
pub fn base_damage_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::BaseDamage(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Additive weapon multishot from live buffs (Blood Gambit, doubled on Corecracker).
pub fn multishot_for_weapon_at(list: &[ActiveAbility], t: f64, summoned_by: Option<&str>) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::Multishot { bonus, doubled_on_summoned_by } => {
                let mult = if doubled_on_summoned_by.is_some() && doubled_on_summoned_by == summoned_by {
                    2.0
                } else {
                    1.0
                };
                Some(bonus * mult)
            }
            _ => None,
        })
        .sum()
}

/// Additive modded critical chance from live buffs (Killer's Rush).
pub fn modded_crit_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::ModdedCritChance(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Additive modded status chance from live buffs (Zid-an Asheir).
pub fn modded_status_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::ModdedStatusChance(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Additive melee combo count chance from live buffs (Opening Slam).
pub fn combo_count_chance_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::ComboCountChance(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Additive ammo efficiency from live buffs (Void Fuel, Zid-an Haras).
pub fn additive_ammo_efficiency_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::AdditiveAmmoEfficiency(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// Separate multiplicative headshot multiplier (Temporal Shot: 1.0 + bonus).
pub fn marked_headshot_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::MarkedHeadshotMultiplier(v) => Some(1.0 + v),
            _ => None,
        })
        .product::<f64>()
}

/// Additive weapon Condition Overload bonus against Cold-afflicted targets (Arcane Glacier).
pub fn cold_victim_co_at(list: &[ActiveAbility], t: f64) -> f64 {
    list.iter()
        .filter(|a| a.live_at(t))
        .flat_map(|a| a.effects.iter())
        .filter_map(|e| match *e {
            AbilityEffect::ColdVictimConditionOverload(v) => Some(v),
            _ => None,
        })
        .sum()
}

/// One extra hit as the sim needs it: what element, what share of the instance
/// that triggered it, and whether its status is a roll or a certainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtraHitLive {
    pub element: DamageType,
    pub fraction: f64,
    /// Toxic Lash is "100% (Toxin status chance)" and Resupply grants "the
    /// selected Elemental Damage and Status Effect"; Xata's rolls the weapon's
    /// own. The difference is per member, so it travels with the member.
    pub forced_status: bool,
    /// Xata's Whisper alone takes the struck body part on its own instance too.
    pub body_part_again: bool,
    /// Xata's Whisper alone fires off a Blast detonation.
    pub triggered_by_blast_detonation: bool,
    /// A live extra hit enabled on an Irradiate emission, with its spread multiplier.
    pub irradiate_multiplier: Option<f64>,
    /// RESUPPLY COPIES THE HIT AS IT WAS DEALT — quantized, with no bracket
    /// put back: 787 on screen and 197 off it is 0.25 of the hit to the digit
    /// (MEASUREMENTS M115). The others take the bracket correction.
    pub copies_the_hit: bool,
    /// Toxic Lash always queries the active weapon behavior's hidden physical split,
    /// whereas Xata's Whisper reads the projectile entity's card split when present.
    pub reads_hidden_split: bool,
    /// True when a melee slot bonus doubled this extra hit; thrown glaive
    /// flights and mid-air detonations revert to the ranged 1x share.
    pub melee_doubled: bool,
}

/// Every distinct moment the ACTIVE SET changes, `0.0` first and each cast and
/// expiry after it, deduplicated and sorted.
///
/// The sim precomputes a damage vector per interval rather than per shot: the
/// set is piecewise constant between these, so a per-shot rebuild becomes one
/// per interval.
pub fn checkpoints(list: &[ActiveAbility]) -> Vec<f64> {
    let mut out = vec![0.0];
    for a in list {
        for at in [a.starts_at_seconds, a.ends_at_seconds] {
            if at.is_finite() && at > 0.0 && !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out.sort_by(|a, b| a.partial_cmp(b).expect("no NaN in checkpoints"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ability_loads_and_says_where_it_came_from() {
        let a = all();
        assert!(a.len() >= 12, "{} abilities", a.len());
        for d in a {
            assert!(!d.name.is_empty());
            assert!(d.value > 0.0, "{}", d.id);
            // A window is stated wherever there is one, and a castable ability
            // always has one: a price with no window buys nothing.
            assert!(d.duration_seconds.is_none_or(|s| s > 0.0), "{}", d.id);
            assert!(d.energy_cost.is_none() || d.duration_seconds.is_some(), "{}", d.id);
            // A NUMBER WITHOUT A SOURCE IS A GUESS. Every one of these is a
            // wiki figure and the file has to name the page it came off.
            assert!(
                d.url.is_some_and(|u| u.starts_with("https://wiki.warframe.com/")),
                "{} has no wiki source",
                d.id
            );
        }
    }

    #[test]
    fn companion_bonds_grant_independent_fixed_bonuses() {
        let picks = ["reinforced_bond", "tenacious_bond"].map(|id| AbilityPick {
            id, duration_seconds: None, element: None, strength: None,
        });
        let caster = Caster { strength: 2.0, ..Default::default() };
        for slot in ["primary", "secondary"] {
            let live = resolve(&picks, &caster, "", slot);
            assert_eq!(fire_rate_at(&live, 60.0), 0.6, "{slot}");
            assert_eq!(final_crit_damage_at(&live, 60.0), 1.2, "{slot}");
        }
        for slot in ["melee", "archgun", "sentinel"] {
            let live = resolve(&picks, &caster, "", slot);
            assert_eq!(fire_rate_at(&live, 60.0), 0.0, "{slot}");
        }
    }

    /// THE ONE RULE THE PAGE CANNOT BE TRUSTED WITH. Picking Roar and Roar
    /// (Helminth) is an ordinary thing to do — one is your frame, one is a
    /// squadmate's — and adding them would be worth +80% instead of +50%.
    #[test]
    fn two_buffs_of_a_family_do_not_stack_and_the_stronger_wins() {
        let picks = [
            AbilityPick { id: "roar_helminth", duration_seconds: None, element: None, strength: None },
            AbilityPick { id: "roar", duration_seconds: None, element: None, strength: None },
        ];
        let live = resolve(&picks, &Caster { strength: 1.0, ..Default::default() }, "", "melee");
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].id, "roar");
        assert_eq!(faction_bonus_at(&live, 0.0), 0.5);

        // …and STRENGTH decides it, not which one is subsumed: the wiki's rule
        // is "the buff with the highest Ability Strength will take effect", so
        // a 200%-strength Helminth Roar (0.60) beats a 100% Rhino's (0.50) in
        // the very same squad fight.
        let mixed = resolve(
            &[
                AbilityPick { id: "roar", duration_seconds: None, element: None, strength: Some(1.0) },
                AbilityPick { id: "roar_helminth", duration_seconds: None, element: None, strength: Some(2.0) },
            ],
            &Caster::default(),
            "",
            "melee",
        );
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].id, "roar_helminth");
        assert!((faction_bonus_at(&mixed, 0.0) - 0.6).abs() < 1e-9);

        // Adding ten Roars at different strengths never stacks them: only the
        // single highest resolved bonus runs.
        let ten_roars: Vec<AbilityPick<'static>> = [1.0, 1.2, 0.8, 2.4, 1.5, 2.4, 1.0, 1.9, 1.1, 2.0]
            .into_iter()
            .enumerate()
            .map(|(i, s)| AbilityPick {
                id: if i % 3 == 0 { "roar_helminth" } else { "roar" },
                duration_seconds: None,
                element: None,
                strength: Some(s),
            })
            .collect();
        let resolved_ten = resolve(&ten_roars, &Caster::default(), "rifle", "primary");
        assert_eq!(resolved_ten.len(), 1);
        assert!((faction_bonus_at(&resolved_ten, 0.0) - 1.2).abs() < 1e-9);

        // Different families each keep their own Ability Strength: 100% Roar
        // (+50% faction) alongside 200% Toxic Lash (+60% Toxin extra hit).
        let duo = resolve(
            &[
                AbilityPick { id: "roar", duration_seconds: None, element: None, strength: Some(1.0) },
                AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: Some(2.0) },
            ],
            &Caster { strength: 3.5, ..Default::default() },
            "rifle",
            "primary",
        );
        assert_eq!(duo.len(), 2);
        assert!((faction_bonus_at(&duo, 0.0) - 0.5).abs() < 1e-9);
        assert!((extra_hits_at(&duo, 0.0)[0].fraction - 0.6).abs() < 1e-9);
    }

    /// Different families DO add — Roar and Eclipse are different buckets, and
    /// two different elements are two different elements.
    #[test]
    fn different_families_all_run_at_once() {
        let picks = [
            AbilityPick { id: "roar", duration_seconds: None, element: None, strength: None },
            AbilityPick { id: "eclipse", duration_seconds: None, element: None, strength: None },
            AbilityPick { id: "shock_trooper", duration_seconds: None, element: None, strength: None },
            AbilityPick { id: "freeze_force", duration_seconds: None, element: None, strength: None },
            AbilityPick { id: "xatas_whisper", duration_seconds: None, element: None, strength: None },
        ];
        let live = resolve(&picks, &Caster { strength: 1.0, ..Default::default() }, "", "melee");
        assert_eq!(live.len(), 5);
        assert_eq!(faction_bonus_at(&live, 0.0), 0.5);
        assert!((final_mult_at(&live, 0.0) - 3.0).abs() < 1e-9);
        let els = added_elements_at(&live, 0.0);
        assert_eq!(els.len(), 2);
        assert!(els.iter().all(|(_, v)| (*v - 1.0).abs() < 1e-9));
        // …and the extra hit is in NEITHER of those two lists, which is the
        // whole point of it being a fourth kind: it is not an element added to
        // the vector and not a multiplier on it.
        let xh = extra_hits_at(&live, 0.0);
        assert_eq!(xh.len(), 1);
        assert_eq!(xh[0].element, DamageType::Void);
        assert!((xh[0].fraction - 0.26).abs() < 1e-9);
    }

    /// THE SUBSUMED COPY IS THE WHOLE ABILITY, and that is why there is only
    /// one card for it.
    ///
    /// Every other Helminth variant here exists because the subsumed version is
    /// WEAKER — Roar loses 20 points, Eclipse 170. The wiki lists no reduced
    /// ladder for this one, so the two would have been the same 26% under two
    /// names, and a family whose members are identical is one buff listed twice. Asserted from the other side: the pairs that DO
    /// differ still differ, so deleting the duplicate cannot be mistaken for
    /// a licence to collapse the rest.
    #[test]
    fn the_subsumed_whisper_needed_no_card_of_its_own() {
        assert!(get("xatas_whisper").is_some());
        assert!(
            get("xatas_whisper_helminth").is_none(),
            "the subsumed copy carries the same numbers — it is one buff"
        );
        for (full, cut) in [
            ("roar", "roar_helminth"),
            ("eclipse", "eclipse_helminth"),
            ("nourish", "nourish_helminth"),
        ] {
            assert!(get(cut).unwrap().value < get(full).unwrap().value, "{cut}");
        }
    }

    /// AN EXTRA HIT ADMITS WHAT IT DOES NOT DO — the Bullet Attractor it
    /// applies, on its own card, because a card renders its own text and
    /// nothing else speaks for it.
    #[test]
    fn the_whisper_states_its_gaps() {
        let d = get("xatas_whisper").expect("xatas_whisper");
        assert!(
            d.unmodelled.iter().any(|u| u.contains("Bullet Attractor")),
            "it says nothing about the Void proc"
        );
        // NEGATIVE CONTROL: an ability with nothing to admit admits nothing. A
        // check that only asserts presence passes just as well on a data set
        // that shouts "not modelled" at everything.
        let roar = get("roar").expect("roar");
        assert!(roar.unmodelled.is_empty());
    }

    /// A DURATION IS A DURATION. The buff bar is not consulted; these start at
    /// the first shot and stop, which is what the page's control means.
    /// WRATHFUL ADVANCE IS A FLAT CRITICAL CHANCE, AND A GUN NEVER SEES IT.
    ///
    /// *"The final critical chance applied to melee weapons is a flat value
    /// applied AFTER mods (e.g. a melee weapon with 25% critical chance becomes
    /// 225% when a rank 3 Wrathful Advance is active)"* — so +200% is +2.00 on
    /// the finished number, and the subsumed version is half of it: *"melee
    /// critical chance bonus reduced to 25% / 50% / 75% / 100%"*.
    ///
    /// THE SLOT IS THE GATE. The card says MELEE, so a rifle resolves the pick
    /// to nothing at all rather than the buff being declared and paid anyway.
    #[test]
    fn wrathful_advance_is_flat_melee_crit_and_a_gun_resolves_none_of_it() {
        let at = |id: &'static str, slot: &str| {
            let picks = [AbilityPick { id, duration_seconds: None, element: None, strength: None }];
            flat_crit_at(&resolve(&picks, &Caster { strength: 1.0, ..Default::default() }, "hammer", slot), 0.0)
        };
        assert_eq!(at("wrathful_advance", "melee"), 2.0, "Kullervo's own is +200%");
        assert_eq!(at("wrathful_advance_helminth", "melee"), 1.0, "subsumed is half");
        assert_eq!(at("wrathful_advance", "primary"), 0.0, "a gun is not what the card names");

        // …AND ABILITY STRENGTH MOVES IT, the way it moves every other value
        // whose card carries the Strength icon.
        let picks = [AbilityPick { id: "wrathful_advance", duration_seconds: None, element: None, strength: None }];
        assert_eq!(flat_crit_at(&resolve(&picks, &Caster { strength: 1.5, ..Default::default() }, "hammer", "melee"), 0.0), 3.0);
        // …and it ends when the buff does. An unset duration is the page's
        // WHOLE FIGHT, so the ten seconds the card states have to be asked for.
        let ten = [AbilityPick {
            id: "wrathful_advance",
            duration_seconds: Some(10.0),
            element: None,
            strength: None,
        }];
        assert_eq!(flat_crit_at(&resolve(&ten, &Caster { strength: 1.0, ..Default::default() }, "hammer", "melee"), 9.0), 2.0);
        assert_eq!(flat_crit_at(&resolve(&ten, &Caster { strength: 1.0, ..Default::default() }, "hammer", "melee"), 11.0), 0.0);
    }

    #[test]
    fn a_duration_ends_the_buff_and_whole_fight_never_does() {
        let live = resolve(
            &[
                AbilityPick { id: "roar", duration_seconds: Some(30.0), element: None, strength: None },
                AbilityPick { id: "eclipse", duration_seconds: None, element: None, strength: None },
            ],
            &Caster { strength: 1.0, ..Default::default() },
            "",
            "melee",
        );
        assert_eq!(faction_bonus_at(&live, 29.9), 0.5);
        assert_eq!(faction_bonus_at(&live, 30.0), 0.0);
        assert_eq!(faction_bonus_at(&live, 1e9), 0.0);
        assert!((final_mult_at(&live, 1e9) - 3.0).abs() < 1e-9);
        assert_eq!(checkpoints(&live), vec![0.0, 30.0]);
    }

    /// The four augments pay a MEASURED element each, and Venom Dose's is the
    /// one a rule engine would get wrong: it is named for a toxin and pays
    /// Corrosive.
    #[test]
    fn the_augments_pay_the_elements_the_wiki_says() {
        for (id, want) in [
            ("shock_trooper", DamageType::Electricity),
            ("fireball_frenzy", DamageType::Heat),
            ("freeze_force", DamageType::Cold),
            ("venom_dose", DamageType::Corrosive),
            ("nourish", DamageType::Viral),
        ] {
            let d = get(id).unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                d.effects.iter().any(|e| matches!(*e, AbilityEffect::AddElement(t, _, _) if t == want)),
                "{id}: {:?}",
                d.effects
            );
        }
    }

    /// THE ONE THAT ADDS A **COMBINED** ELEMENT, which is what makes it worth
    /// having and what made it impossible to state.
    ///
    /// Every other member of this family pays one fixed primary, so a picker
    /// and an `add_element` had never met: `selectable` was implemented on the
    /// `extra_hit` arm alone, in both the parser and the resolver. Two failures
    /// in a row, the second silent — the file would have loaded, the page would
    /// have drawn the wheel, and every pick would have paid Heat.
    ///
    /// WHY A COMBINED ELEMENT IS THE POINT: a DoT tick reads `1 + Σ THAT
    /// ELEMENT's own bonuses` and only literal same-element sources count, so
    /// 90% Toxin + 90% Heat makes the HIT Gas and contributes nothing to the
    /// Gas burn. Nothing in a mod list can add Gas literally; this can — the
    /// wiki's own sentence being *"added parallel to the weapon's Elemental
    /// Damage, meaning it will NOT combine with elements on the weapon"*
    /// (measured on a Braton Prime).
    #[test]
    fn valence_formation_imbues_the_combined_element_it_was_given() {
        let def = get("valence_formation").expect("valence_formation");
        assert_eq!(def.elements.len(), 10, "four primaries and six combinations");
        let pick = |e: Option<&'static str>| {
            let live =
                resolve(&[AbilityPick { id: "valence_formation", duration_seconds: None, element: e, strength: None }], &Caster::default(), "rifle", "melee");
            added_elements_at(&live, 0.0)
        };
        // A COMBINATION SURVIVES THE PICK. Gas is the measured case and is not
        // reachable any other way.
        assert_eq!(pick(Some("gas")), vec![(DamageType::Gas, 2.0)]);
        // …and so does a primary, which the family's other four also do.
        assert_eq!(pick(Some("cold")), vec![(DamageType::Cold, 2.0)]);
        // No pick is the first choice, the same stand-in the gear wheel uses.
        assert_eq!(pick(None), vec![(DamageType::Heat, 2.0)]);

        // ABILITY STRENGTH DOES NOT MOVE IT, and the mod's
        // own stats table marks its two columns differently to say so: the
        // Duration column carries the Ability Duration stat icon and the
        // Elemental Damage column is underlined with no icon at all. A column
        // with a stat icon scales with that stat; this one has none.
        //
        // Asserted at a strength the knob would obviously move — 2.5x is +150%,
        // which would read as +500% elemental damage on a card and in the sim.
        let strong = resolve(
            &[AbilityPick { id: "valence_formation", duration_seconds: None, element: Some("gas"), strength: None }],
            &Caster { strength: 2.5, ..Default::default() },
            "rifle",
            "melee",
        );
        assert_eq!(added_elements_at(&strong, 0.0), vec![(DamageType::Gas, 2.0)]);
        // …AND THE CONTROL, because an assertion that a number did not move
        // passes just as well on a build where the knob is wired to nothing:
        // Roar's row DOES carry the Strength icon, and 50% x 2.5 is 125%.
        let roar = resolve(&[AbilityPick { id: "roar", duration_seconds: None, element: None, strength: None }], &Caster { strength: 2.5, ..Default::default() }, "rifle", "melee");
        assert!((faction_bonus_at(&roar, 0.0) - 1.25).abs() < 1e-9, "{}", faction_bonus_at(&roar, 0.0));
    }
}
    /// A FAMILY WITH TWO IDENTICAL MEMBERS IS ONE BUFF LISTED TWICE.
    ///
    /// The Helminth variants exist because the subsumed version is WEAKER —
    /// Roar 50% → 30%, Eclipse 200% → 30%, Nourish 75% → 45%. Where the wiki
    /// lists no reduced ladder the ability is unchanged, and a second card
    /// carrying the same number is a choice nobody can make wrongly and nobody
    /// can make rightly: the family rule already runs whichever is stronger, so
    /// ticking both is ticking one.
    #[test]
    fn no_two_abilities_of_a_family_are_the_same_buff() {
        for a in all() {
            for b in all() {
                if a.id >= b.id || a.family != b.family {
                    continue;
                }
                assert!(
                    (a.value - b.value).abs() > 1e-9 || a.duration_seconds != b.duration_seconds,
                    "{} and {} are the same buff — keep one",
                    a.id,
                    b.id
                );
            }
        }
    }

    /// THE CATEGORY'S PER-MEMBER FACTS, asserted on the members that
    /// have them — because each one is a field, and a field nobody reads is a
    /// field that quietly stops working.
    #[test]
    fn the_extra_hit_members_differ_only_in_what_the_data_says() {
        // 1. A CHOSEN element. Resupply's gear wheel offers ten; the pick
        //    decides, and the definition's first choice stands in for a pick
        //    that predates the picker.
        let def = get("resupply").expect("resupply");
        assert_eq!(def.elements.len(), 10, "the gear wheel");
        let dflt = resolve(&[AbilityPick { id: "resupply", duration_seconds: None, element: None, strength: None }], &Caster::default(), "rifle", "primary");
        assert_eq!(extra_hits_at(&dflt, 0.0)[0].element, DamageType::Heat, "the first choice");
        let cold = resolve(
            &[AbilityPick { id: "resupply", duration_seconds: None, element: Some("cold"), strength: None }],
            &Caster { strength: 1.0, ..Default::default() },
            "rifle",
            "primary",
        );
        assert_eq!(extra_hits_at(&cold, 0.0)[0].element, DamageType::Cold);
        // …and a chosen element is ignored where the ability fixes one.
        let fixed = resolve(
            &[AbilityPick { id: "xatas_whisper", duration_seconds: None, element: Some("cold"), strength: None }],
            &Caster { strength: 1.0, ..Default::default() },
            "rifle",
            "primary",
        );
        assert_eq!(extra_hits_at(&fixed, 0.0)[0].element, DamageType::Void);

        // 2. A WEAPON CLASS that doubles it: 25% on a rifle, 50% on a sniper;
        //    excluded on melee and archgun slots.
        let rifle = extra_hits_at(&dflt, 0.0)[0].fraction;
        let sniper = extra_hits_at(
            &resolve(&[AbilityPick { id: "resupply", duration_seconds: None, element: None, strength: None }], &Caster::default(), "sniper", "primary"),
            0.0,
        )[0]
        .fraction;
        assert!((rifle - 0.25).abs() < 1e-9, "{rifle}");
        assert!((sniper - 0.50).abs() < 1e-9, "{sniper}");
        for slot in ["melee", "archgun"] {
            assert!(
                resolve(&[AbilityPick { id: "resupply", duration_seconds: None, element: None, strength: None }], &Caster::default(), "", slot).is_empty(),
                "resupply must exclude {slot}"
            );
            assert!(
                resolve(&[AbilityPick { id: "silken_stride", duration_seconds: None, element: None, strength: None }], &Caster::default(), "", slot).is_empty(),
                "silken_stride must exclude {slot}"
            );
        }

        // 3. A FORCED status, or the weapon's own roll. Toxic Lash is "100%
        //    (Toxin status chance)" and Resupply / Silken Stride grant
        //    guaranteed elemental status; Xata's rolls.
        for (id, forced) in [("toxic_lash", true), ("resupply", true), ("silken_stride", true), ("xatas_whisper", false)] {
            let live = resolve(&[AbilityPick { id, duration_seconds: None, element: None, strength: None }], &Caster::default(), "rifle", "primary");
            assert_eq!(extra_hits_at(&live, 0.0)[0].forced_status, forced, "{id}");
        }

        // 4 + 5. THE BODY PART AGAIN, and a BLAST DETONATION as a trigger:
        //    Xata's Whisper's alone (wiki `Extra_Hit`).
        for (id, xata) in [("toxic_lash", false), ("resupply", false), ("silken_stride", false), ("xatas_whisper", true)] {
            let live = resolve(&[AbilityPick { id, duration_seconds: None, element: None, strength: None }], &Caster::default(), "rifle", "primary");
            let xh = extra_hits_at(&live, 0.0)[0];
            assert_eq!((xh.body_part_again, xh.triggered_by_blast_detonation), (xata, xata), "{id}");
        }

        // Silken Stride: 40% Toxin direct copy on primary/secondary.
        let ss = extra_hits_at(
            &resolve(&[AbilityPick { id: "silken_stride", duration_seconds: None, element: None, strength: None }], &Caster::default(), "rifle", "primary"),
            0.0,
        )[0];
        assert_eq!(ss.element, DamageType::Toxin);
        assert!((ss.fraction - 0.40).abs() < 1e-9);
        assert!(ss.copies_the_hit);

        // …and Toxic Lash: 30% Toxin on guns, doubled to 60% on melee, 45 s.
        let tl = get("toxic_lash").expect("toxic_lash");
        assert!((tl.value - 0.30).abs() < 1e-9);
        assert_eq!(tl.duration_seconds, Some(45.0));
        assert!(tl.effects.iter().any(|e| matches!(*e,
            AbilityEffect::ExtraHit { element: DamageType::Toxin, .. })));
        let tl_gun = extra_hits_at(
            &resolve(&[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }], &Caster::default(), "rifle", "primary"),
            0.0,
        )[0].fraction;
        let tl_melee = extra_hits_at(
            &resolve(&[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }], &Caster::default(), "sword", "melee"),
            0.0,
        )[0].fraction;
        assert!((tl_gun - 0.30).abs() < 1e-9, "{tl_gun}");
        assert!((tl_melee - 0.60).abs() < 1e-9, "{tl_melee}");
    }

