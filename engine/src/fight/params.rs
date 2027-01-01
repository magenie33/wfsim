// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::target::BodyPart;

/// Points at the top of the ordinary melee combo ladder.
pub const MELEE_COMBO_MAX_POINTS: u32 = ((MELEE_COMBO_MAX - 1.0) * MELEE_COMBO_POINTS_PER_TIER) as u32;

/// WHAT ARMS THE SECOND SET OF NUMBERS — the one thing a gun's Incarnon and a
/// melee's genuinely disagree about, said as data instead of as two mechanisms.
///
/// A melee Incarnon is NOT A FORM and this does not make it one: it unlocks no
/// weapon entry and changes no animation (`unlocks_weapon` stays absent on
/// every melee Genesis). What it changes is NUMBERS, part-way through the
/// fight — which is what [`IncarnonCycle`] already is, and the second panel
/// here is the same weapon resolved twice rather than a second entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Arms {
    /// A GAUGE, filled by hits of one kind (Zariman: weak-point; Torid: any
    /// direct hit). The gun Incarnon's.
    Gauge {
        charge_on: crate::model::ChargeOn,
        /// Hits of `charge_on` to fill it (Dual Toxocyst 9, Torid 5).
        charges_to_fill: u32,
    },
    /// A HEAVY ATTACK TAKEN AT OR ABOVE A COMBO MULTIPLIER — *"Reach 6x Combo
    /// and then Heavy Attack to activate Incarnon Form"*. The melee Incarnon's,
    /// and it needs no gauge because the counter it reads is one the fight
    /// already keeps.
    HeavyAtCombo {
        at: f64,
        slam_arms: bool,
    },
}

/// …AND WHAT ENDS IT.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ends {
    /// The CHARGE MAGAZINE runs dry. The gun Incarnon's, and the reason its
    /// cycle is written around a magazine at all.
    ChargeMagazine,
    /// Fire one earned alternate shot, then resume primary fire without a refill.
    SingleShot,
    /// A CLOCK, from the moment it armed. The melee Incarnon's — and the whole
    /// of what separates a Genesis worth the engagement (180 s) from one worth
    /// half of it (the Praedos's 90 s).
    After(f64),
}

/// The real Incarnon combat cycle: the run STARTS IN THE BASE FORM WITH AN
/// EMPTY GAUGE and earns its way in — weakpoint hits (each multishot pellet
/// counts) fill it, transmute (`transmute_seconds`), spend the charge
/// magazine, revert (`transmute_out_seconds`), repeat. The source behavior controls
/// the base clip refill. Frenzy EXISTS in the Incarnon
/// Form too: the buff persists across
/// transforms and headshots keep triggering it in both forms.
#[derive(Debug, Clone)]
pub struct IncarnonCycle {
    /// The base form's full engagement params (its own panel; target/aim/
    /// duration fields are ignored — the outer params' are shared).
    pub base_form: Box<FightParams>,
    /// WHAT PUTS THE WEAPON IN ITS SECOND SET OF NUMBERS.
    pub arms: Arms,
    /// …AND WHAT TAKES IT BACK OUT.
    pub ends: Ends,
    /// Incarnon → base transition (already reload-speed scaled).
    pub transmute_out_seconds: f64,
    /// Base → Incarnon transition (already reload-speed scaled).
    pub transmute_seconds: f64,
    /// The reload-speed bucket the two times above were divided by. A
    /// LIVE bonus (Lethal Rearmament) rescales them by
    /// `(1 + bucket) / (1 + bucket + live)`.
    pub reload_bucket: f64,
    /// Does the engagement OPEN already transformed, with a full charge
    /// magazine?
    ///
    /// False, and that is the fight the benchmark runs. A full gauge is a
    /// CONSUMABLE resource, and this project's own rule for those is that they
    /// start at zero and are earned in the fight (docs/BUFFS.md) — the cycle
    /// opening transformed was an exception to a rule already written down, and
    /// it handed every Incarnon weapon a magazine it had not paid for.
    ///
    /// It matters most where the gauge cannot be refilled: on a board with no
    /// weak-point hits, eight of the nine Incarnon forms can never charge, so
    /// a free opening magazine was the only Incarnon damage they would ever
    /// deal and it was pure gift.
    ///
    /// True is still a real way to play — you walk into the room having charged
    /// on the last one — which is why it is a field rather than a deletion.
    pub starts_primed: bool,
}

/// THE OTHER MODE AN ALTERNATE-FIRE TOGGLE PUTS THE WEAPON IN, held for a list
/// that switches inside the fight (`Action::SwitchMode`). Not a cycle: nothing
/// is earned or spent to be in it, one magazine serves both, and the switch is
/// the weapon's `mode_switch_seconds` on the reload clock.
#[derive(Debug, Clone)]
pub struct Toggle {
    /// The other mode's whole params, its stacking buffs laid out on this one's.
    pub other: Box<FightParams>,
    /// The switch, already divided by `1 + reload_bucket`.
    pub switch_seconds: f64,
    pub reload_bucket: f64,
}

/// Parameters of the dummy engagement.
#[derive(Debug, Clone)]
pub struct FightParams {
    pub additional_projectile: Option<Box<FightParams>>,
    /// Native pending queries take precedence over the supplied resolved-stat adapter.
    pub critical_inputs: Option<crate::rules::critical::CriticalInputs>,
    pub weakness_bonus: Option<f64>,
    pub heavy_damage_mods_apply: bool,
    pub combo_damage_applies: bool,
    pub wait_for_lingering: bool,
    pub damage_loss_per_body: f64,
    pub melee_damage_mods_apply: bool,
    pub universal_damage_mods_apply: bool,
    pub summoned_by: Option<&'static str>,
    pub triggers_pistol_ammo: bool,
    /// EVERYTHING ELSE THAT ACTS IN THIS FIGHT, each one a whole build of its
    /// own resolved against the SAME arena.
    ///
    /// NOT "the companion". The engine does not know what a companion is, the
    /// way it does not know what a Torid is: a seat is a build and a clock,
    /// and whether the thing in it is a sentinel, a summon, a second sentinel
    /// or another Tenno is a label `data/` carries and this never asks.
    ///
    /// A WHOLE `FightParams` EACH, not a handful of numbers. The hit path
    /// reads a hundred and thirty things off `params`, and a seat that
    /// carried some of them and borrowed the rest would be firing a build
    /// nobody made. Their fight-level terms agree by construction because
    /// `from_panel` was handed the same arena.
    ///
    /// What a seat does NOT own is the fight: the pools, the status piles and
    /// the ledger are the world's, shared. That sharing is the point — a
    /// second seat's Viral is on the body your hit lands on.
    pub also_acting: Vec<FightParams>,
    /// WHICH RUN IS THE BENCHMARK FIGHT: runs are ranked by this and the one at
    /// `len / 2` is replayed. The scenario's metric decides it.
    pub sample_by: crate::rules::metrics::RunStat,
    /// WHAT THE WARFRAME BRINGS, resolved from the Tenno's auras and shards.
    /// Computed once in `from_panel` rather than re-derived per shot, and read
    /// wherever a squad effect lands — the armour multiplier at mitigation, the
    /// stack ceiling at the proc.
    pub squad: crate::data::tenno::SquadEffects,
    /// The weapon's unquantized (modded) base damage vector, retained for the
    /// ledger and Extra Hit brackets. Damage and status draws use its quantized form.
    /// With Frenzy UP when the panel injects; [`Self::resting`] is the same
    /// hit with it down.
    pub damage: DamageVector,
    /// See [`crate::build::loadout::ResolvedPanel::resting`]. Every shot picks
    /// between the two by [`super::state::CardWindows::frenzy`].
    pub resting: Option<crate::build::loadout::ResolvedResting>,
    /// See [`crate::build::loadout::ResolvedPanel::per_hit_element`]: every
    /// shot picks the vector its pile has reached ([`super::state::ElementPile`]).
    pub per_hit_element: Option<crate::build::loadout::ResolvedPerHitElement>,
    /// An independent element selected from each receiving body's live state.
    /// It changes the hit and status weights, leaving the DoT base unchanged.
    pub adaptive_element: Option<crate::model::AdaptiveElement>,
    /// RESOLVED (modded) crit chance of the DIRECT part — the name is
    /// historical; `unmodded_crit_chance` below is the real base.
    pub base_crit_chance: f64,
    /// MOD SET bonus: chance for a hit that ALREADY crit to move up one
    /// critical tier (Vigilante). 0.0 = no set member equipped.
    pub crit_tier_upgrade_chance: f64,
    /// Hunter Munitions: chance for a CRITICAL hit to apply a Slash status,
    /// rolled per pellet and independent of status chance.
    pub slash_on_crit: f64,
    pub crit_multiplier: f64,
    /// PRELUDE OF MIGHT's live gate — `(the part of `crit_multiplier` this
    /// perk is, the crit-chance threshold)`. Carried rather than settled
    /// because the condition is read at the moment of the hit; see
    /// [`crate::build::loadout::ResolvedPanel::crit_multiplier_below_crit_chance`]. Per FORM, which
    /// is what a cycle needs: the Furis's base form sits at 5% and its
    /// Incarnon form at 26%, so the same Weakened stacks push one over the
    /// 40% line and leave the other under it.
    pub crit_multiplier_below_crit_chance: Option<(f64, f64)>,
    /// UNMODDED crit stats of the DIRECT part — the bases a RELATIVE live crit
    /// buff multiplies (the radial carries its own pair on `ResolvedRadial`).
    pub unmodded_crit_chance: f64,
    pub unmodded_crit_damage: f64,
    /// Listed status chance per hit (may exceed 1.0).
    pub status_chance: f64,
    /// UNMODDED status chance — the base a RELATIVE live status-chance buff
    /// (Primary Crux) multiplies, exactly like `base_multishot`.
    pub base_status_chance: f64,
    /// Forced procs on every hit (weapon data, per attack part).
    pub forced_procs: Vec<DamageType>,
    pub pins_corpses: bool,
    pub glass_cast: Option<crate::model::GlassCast>,
    pub stun_on_contact_seconds: f64,
    pub knockdown_on_contact: bool,
    pub forced_impact_range: Option<crate::model::ImpactProcRange>,
    /// Seconds of Bullet Attractor this attack PLANTS on the target — see
    /// `data::weapons::AttackSpec::attractor_seconds`. `None` for every weapon
    /// but the thrown spearguns.
    pub attractor_seconds: Option<f64>,
    /// See [`crate::model::LockOn`]. `None` for every weapon but the Haalvu's burst.
    pub lock_on: Option<crate::model::LockOn>,
    /// See [`Toggle`]. `None` unless the list switches inside the fight.
    pub toggle: Option<Toggle>,
    /// Status duration multiplier (1.0 = unmodded).
    pub status_duration_multiplier: f64,
    /// Static modded fire rate; multiplied live by BuffBar fire-rate multipliers
    /// (Frenzy x2.5) to schedule the next shot.
    pub fire_rate: f64,
    /// Configured rate before upgrades; it selects the weapon-query floor.
    pub unmodded_fire_rate: f64,
    pub refire: crate::model::RefireRule,
    /// CHARGE trigger (bows): the modded draw before the shot. When `Some` it
    /// REPLACES `1 / fire_rate` as the interval between pulls — the weapon
    /// fires the moment the draw finishes — and live fire-rate buffs divide it
    /// by the same factor they would have multiplied the rate by. `fire_rate`
    /// stays the listed stat, which is what Hemorrhage's below-2.5 gate reads.
    pub charge_seconds: Option<f64>,
    pub charges_from_magazine: bool,
    pub charge_speed: Option<crate::model::ChargeSpeed>,
    /// See [`crate::model::BowCycle`]. A nock is not a magazine reload.
    pub bow_cycle: Option<crate::model::BowCycle>,
    /// Which charge formula paces the shot — see `ChargeCadence`.
    pub charge_cadence: crate::model::ChargeCadence,
    /// A RATE THAT FALLS WHILE THE TRIGGER IS HELD — see
    /// [`crate::model::SustainedFireRate`]. It scales the CADENCE and
    /// nothing else: `fire_rate` stays the listed stat, which is what
    /// Hemorrhage's below-2.5 gate reads and what the panel prints, exactly as
    /// on a charge weapon.
    pub sustained_fire_rate: Option<crate::model::SustainedFireRate>,
    /// A MAGAZINE THAT REFILLS ITSELF — see [`crate::model::Battery`].
    /// The EMPTY case is already `reload_seconds` (delay + a full refill); what
    /// this adds is the BETWEEN-SHOTS one, which is where the mechanic stops
    /// being a differently-spelled reload.
    pub battery: Option<crate::model::Battery>,
    /// SECONDARY IRRADIATE'S ECHO, TIMES THIS — a MEASURED coefficient with no
    /// explanation behind it. 1.0 for every entry in the roster but one; see
    /// [`crate::data::weapons::WeaponSpec::echo_multiplier`].
    pub echo_multiplier: f64,
    /// A BURST trigger's modded shape — see [`crate::model::BurstSpec`].
    pub burst: Option<crate::model::BurstSpec>,
    /// Whether the weapon's Frenzy passive is equipped (Dual Toxocyst base
    /// form): fire rate x2.5, +100% ammo efficiency and the +100% Toxin
    /// injection ([`Self::resting`]), on true headshots and ricochet heads
    /// (3 s, refreshable).
    pub frenzy: bool,
    /// Stats an equipped mod has LOCKED at the weapon's default — the panel's
    /// [`crate::build::loadout::ResolvedPanel::locked`], carried in because the panel's
    /// arithmetic is not the whole of the stat.
    ///
    /// "Equipping this mod will set weapon's Fire Rate to its default ignoring
    /// other bonuses, even negative effects" (wiki, the Cannonades); the Acuity
    /// pair says it of Multishot. `resolve` handles what it can see; the live
    /// sources are HERE — an arcane's multishot stacks and the Frenzy passive's
    /// x2.5 — and a lock that stopped at the mod bucket left them paying.
    pub locked_stats: Vec<&'static str>,
    /// Buff-lock settings (see [`LockMode`]).
    pub locked_buffs: Vec<BuffLock>,
    /// The real Incarnon two-form cycle; `None` = single-phase run.
    pub cycle: Option<IncarnonCycle>,
    /// The RADIAL (AoE) attack part, fired by every projectile that lands
    /// (Laetum Incarnon: 300 Radiation beside the 100 Impact direct hit).
    /// The directly-hit enemy takes both (MECHANICS §7). It carries its own
    /// crit stats, never takes a body-part multiplier and never feeds
    /// Condition Overload.
    ///
    /// It is resolved as a SEPARATE damage instance — wiki (Laetum):
    /// "Initial hit and explosion apply status separately" — so it rolls
    /// its own crit tier and draws its own procs from its own damage
    /// vector. Those procs land on the same target and therefore DO feed
    /// Condition Overload on subsequent direct hits.
    pub radial: Option<crate::build::loadout::ResolvedRadial>,
    /// THE BOMBLETS this attack's explosion throws out, when it throws any —
    /// see [`crate::data::weapons::ClusterSpec`]. Each one is TWO more instances
    /// on top of the explosion, resolved where the explosion was.
    pub cluster: Option<crate::build::loadout::ResolvedCluster>,
    /// THE GRENADES A RELOAD FROM EMPTY THROWS — see
    /// [`crate::build::loadout::ResolvedReloadGrenade`] and `fight::grenades`.
    pub reload_grenade: Option<Box<crate::build::loadout::ResolvedReloadGrenade>>,
    /// Reload-start Cold wave: metres of radius per round spent, one Cold proc per round.
    pub reload_cold_radius_per_round_m: Option<f64>,
    /// A Cold trail along the projectile path, independent of radius mods.
    pub cold_trail: Option<crate::model::ColdTrail>,
    /// THE BLOB EACH SHOT EMBEDS — see
    /// [`crate::build::loadout::ResolvedBlob`] and `fight::blobs`.
    pub blob: Option<crate::build::loadout::ResolvedBlob>,
    /// See [`crate::build::loadout::ResolvedEmbed`].
    pub embed: Option<crate::build::loadout::ResolvedEmbed>,
    /// DIRECT-hit damage falloff, when this attack lists one. Read against the
    /// distance the shot travelled; `None` = full damage wherever it lands.
    ///
    /// The DIRECT part only. The explosion has a falloff of its own and it is
    /// measured from the EPICENTRE, which — for a projectile that hit the
    /// target — is on the target, so the radial keeps taking full damage and
    /// its `unmodeled:` line still says so.
    pub falloff: Option<crate::model::Falloff>,
    /// THE CONE this attack fires into, accuracy mods applied — what decides
    /// whether a pellet lands on the target or beside it. `None` = this entry's
    /// spread is not transcribed, so nothing of it may miss.
    pub spread: Option<crate::model::Spread>,
    pub spread_scaling: Option<crate::model::SpreadScaling>,
    pub live_accuracy: bool,
    /// The LINGERING FIELD every landed projectile leaves (Torid's Toxin
    /// cloud). A third kind of attack part: it persists and TICKS instead of
    /// landing once, and each tick is a full damage instance — own crit roll,
    /// own status draw ("Toxin clouds can proc Hunter Munitions on each tick
    /// of damage"), the weapon's mod buckets, and Condition Overload live off
    /// the target's current status count. MECHANICS §7.
    pub lingering: Option<crate::build::loadout::ResolvedLingering>,
    /// CONTINUOUS (beam) weapon: `fire_rate` is ticks per second, and multishot
    /// beams on one target MERGE into a single damage instance.
    pub continuous: bool,
    /// Renewed Horror: what a reload-from-EMPTY does to the NEXT shot's field
    /// duration (1.0 = none). ✅ measured x2 (M13).
    pub field_duration_on_empty_reload: f64,
    /// Final Fusillade: FLAT multishot added on the magazine's last round only
    /// (0.0 = none). Base form only — the evolution loader already dropped it
    /// on a charge-backed form, so this field just carries what survived.
    pub multishot_on_last_round: f64,
    /// The same window in the BASE bracket — see
    /// [`crate::build::loadout::ResolvedPanel::base_multishot_on_last_round`]. It is
    /// carried separately rather than folded into the panel's `multishot`
    /// because it is conditional on the magazine position, which only the sim
    /// can evaluate.
    pub base_multishot_on_last_round: f64,
    /// Plentiful Mayhem: +v damage on multishot-GENERATED projectiles, and
    /// multishot spends ammo to make them (0.0 = none). See `run_once` for the
    /// two per-form rules this drives.
    pub multishot_ammo_bonus: f64,
    /// Evolution headshot-damage bonus (Caput Mortuum) — joins the
    /// headshot bracket. Direct hits only; a radial never headshots.
    pub headshot_damage_bonus: f64,
    /// The weapon's innate headshot bonus MULTIPLIES the additive bracket
    /// rather than joining it (wiki, Cernos Prime — a per-weapon anomaly).
    pub headshot_bonus_multiplicative: bool,
    /// Devouring Attrition: (chance, bonus) rolled on every instance that
    /// did NOT crit — its own multiplier, on the direct hit AND the radial.
    pub noncrit_bonus: Option<(f64, f64)>,
    /// Overwhelming Attrition: a hit that neither crits nor applies a
    /// status grants a stack worth `+per_stack` damage; on timeout ONE
    /// stack drops and the timer resets. The buff multiplies subsequent
    /// instances, the radial part included.
    /// Every stacking buff this build grants, keyed by its own id — see
    /// [`crate::model::StackingBuff`]. The roster, the config reader and the
    /// sampler all walk THIS, which is what stops a buff from existing in one
    /// of them and not the others.
    pub stacking_buffs: Vec<crate::model::StackingBuff>,
    /// Magazine size; when it runs dry a reload (below) blocks firing.
    pub magazine_size: f64,
    pub reload_seconds: f64,
    pub by_round_reload: Option<(f64, f64, f64)>,
    /// Default: infinite reserve ammo. Toggle off to
    /// simulate finite reserves - firing stops when magazine + reserve are
    /// both dry (DoTs keep ticking).
    pub infinite_reserve: bool,
    pub has_reserve: bool,
    pub recoil_runtime: Option<crate::model::RecoilRuntime>,
    /// Ammo a shot COSTS (a beam tick included). 1.0 for almost everything;
    /// the wiki states 0.5 per trace for a beam and 10 for the Larkspur
    /// Prime's alt-fire. Multiplies the magazine spend, so it changes how
    /// often a weapon reloads even when the reserve is infinite.
    pub ammo_cost: f64,
    /// Reserve pool, consumed by reloads when `infinite_reserve` is off.
    pub reserve_ammo: f64,
    pub unmodded_reserve: f64,
    pub recoil_reduction: f64,
    pub bodyshot_damage_bonus: f64,
    pub arrow_recovery: f64,
    pub holstered_reload_fraction: f64,
    /// DO THE BODIES DROP AMMO? The fight's own switch (`engine::ammo` rolls
    /// it per kill). It decides nothing while `infinite_reserve` is on, which
    /// is the state the rulers are scored under.
    pub ammo_drops: bool,
    /// Rounds one pickup gives this weapon — `ResolvedPanel::ammo_pickup`.
    pub ammo_pickup: f64,
    /// A mutation mod's share of the above for the OTHER class's packs.
    pub ammo_conversion: f64,
    /// HOW FAR A PACK IS COLLECTED FROM, in metres, measured from where the
    /// body fell. Infinite by default, which is the arena this engine has:
    /// the Tenno does not walk (docs/UNMODELLED.md), so a finite reach is a
    /// wall rather than a delay. The game's own numbers are 3 m on foot and
    /// 13.5 m with a maxed Vacuum or Fetch.
    pub pickup_range_m: f64,
    /// IS THIS A LANDSCAPE? Open-world bodies drop more (`engine::ammo`).
    pub landscape: bool,
    /// Which class this weapon's reserve takes. `None` on a weapon outside the
    /// two classes a body drops (an Arch-Gun takes HEAVY, whose drop is a
    /// per-enemy table this engine does not model).
    pub ammo_class: Option<crate::rules::ammo::Pickup>,
    /// Whether BuffBar ammo efficiency (Frenzy's +100%) reduces consumption.
    /// False for charge-backed magazines (Incarnon) - they are outside the
    /// ammo economy entirely.
    pub ammo_efficiency_applies: bool,
    /// Multishot: pellets per trigger pull = floor + fractional chance
    /// (wiki Multishot). Each pellet is an independent damage instance
    /// (own crit roll, own part, own status roll); ammo cost and Hit
    /// events stay per pull (hitscan pellets are not separate Hits).
    pub multishot: f64,
    /// UNMODDED pellet count — the base a relative arcane multishot buff
    /// (Conjunction Voltage) multiplies live.
    pub base_multishot: f64,
    /// See [`crate::data::weapons::AttackSpec::has_central_beam`].
    pub has_central_beam: bool,
    /// Σ base-damage bonuses on the panel — needed live when CO joins
    /// this bucket (the vector already includes it; only the CO ratio
    /// reads it).
    pub base_damage_bonus: f64,
    pub seeker: Option<Box<(crate::model::SeekerBase, crate::build::loadout::ResolvedLingering)>>,
    /// Condition Overload payload (assumed-max Σ per_stack × stacks),
    /// applied per `co_behavior`, direct hits only.
    pub co_per_type: f64,
    /// PER-WEAPON CO class: additive with base damage,
    /// an independent multiplier, or inert on this weapon.
    pub co_behavior: crate::model::CoBehavior,
    /// CO base effectiveness (wiki: the CO bonus excludes evolution flat
    /// damage — DT with Fevered = 75/125 = 0.6), paired with the base it is a
    /// share of — see [`crate::model::CoBase`].
    pub co_base: crate::model::CoBase,
    /// See [`crate::model::WeaponBase::unswung_fraction`] — the share of the
    /// vector a stance's, a slam's or a heavy's own multiplier leaves alone.
    pub unswung_fraction: f64,
    /// Live on-kill CO stacks, live per StackSpec (Emergent policy).
    pub co_stack: Option<crate::model::StackSpec>,
    /// Live on-kill multishot stacks, earned from zero.
    pub multishot_stack: Option<crate::model::StackSpec>,
    /// Crosshairs on-headshot buff: absolute crit chance as a timed buff.
    pub crit_chance_on_headshot: Option<crate::model::TimedBuff>,
    /// LEADED GAS: the ELEMENT and the status chance a weak-point hit turns on
    /// together. The element is a share of the modified base added to the
    /// vector and to that element's DoT bracket, which is what makes this card
    /// reach the gas clouds it is named for.
    pub on_weakpoint: Option<crate::model::WeakpointBuff>,
    /// …AND WHAT A CARD SAID ABOUT IT: `(open at t = 0, locked)`. A locked
    /// window never shuts, which is how a reader asks "what is this worth while
    /// it is up" without also asking how often they land a weak point.
    pub weakpoint_open: Option<(bool, bool)>,
    /// Crosshairs on-headshot-kill stacks: absolute cc per stack,
    /// per-stack expiry (FIFO), NOT the lose-one-reset decay.
    pub crit_chance_stack: Option<crate::model::StackSpec>,
    /// (1 + status-damage bonuses): scales every status payload value.
    pub status_damage_multiplier: f64,
    /// Some is authoritative for native stat 367; None supplies the resolved multiplier.
    pub native_status_damage_bonus: Option<f32>,
    /// Added to it for one element's procs (`ResolvedPanel::status_damage_of_type`).
    pub status_damage_of_type: Vec<(DamageType, f64)>,
    /// (element, 1 + Σ its bonuses) brackets for elemental DoT ticks.
    pub elem_dot_bonus: Vec<(DamageType, f64)>,
    /// (1 + Σ faction bonuses matching THIS target's faction) — the resolved
    /// faction-damage multiplier (System A). 1.0 vs a non-matching / Unknown
    /// faction. Applied ×1 on direct hits, ×2 (squared) on DoT/status ticks
    /// (the wiki "double dip"). Computed in `from_panel` from the panel bucket
    /// + the target's faction.
    pub faction_multiplier: f64,
    /// WARFRAME ABILITY BUFFS running in this fight (`data/abilities/`).
    ///
    /// A property of the FIGHT, not of the build: it arrives on the Arena and
    /// is copied here, so the optimizer scores its candidates under the same
    /// Roar the replay will run (the house rule — the simulator is the truth).
    ///
    /// Each carries its own end time, so they are read AT `t` rather than
    /// folded into a scalar: [`FightParams::faction_at_time`],
    /// [`FightParams::ability_final_at`] and
    /// [`FightParams::ability_element_at`] are the three reads, one per effect
    /// kind, and there is no fourth.
    pub abilities: Vec<crate::data::abilities::ActiveAbility>,
    /// **THE FRAME THAT ACTS IN THIS FIGHT** — `None` unless the action list
    /// plans something for it or a window can grow (`FrameSpec::needed`). Each
    /// run opens its own runtime on it (`data::casting::FrameRuntime`).
    pub frame: Option<std::sync::Arc<crate::data::casting::FrameSpec>>,
    /// …AND THAT RUN'S WINDOWS, which the frame writes as it casts. Set on a
    /// run's own copy of the params only; every reader goes through
    /// [`FightParams::abilities_now`].
    pub abilities_live: Option<std::sync::Arc<std::sync::Mutex<Vec<crate::data::abilities::ActiveAbility>>>>,
    /// **THE RULES THE PLAYER INSERTED ABOVE THE FIGHT'S OWN** — empty for
    /// every fight this app has run, which is exactly the mode's own list
    /// (`data::apl::for_fight`). It is the INSERTED half and not the composed
    /// one because the other half is a fact this struct already carries: a
    /// fight cycles or it does not, and a stored copy could disagree with it.
    pub apl_inserted: crate::data::apl::Apl,
    /// WHICH PRESS THIS FORM IS FIRED ON, off the panel (`ResolvedPanel::form`)
    /// — the last rule of the list the fight runs (`Self::apl`).
    pub form: crate::model::FormKind,
    /// …AND WHETHER THAT FORM IS A MODE THE TOGGLE PUT THE WEAPON IN, so the
    /// press is the trigger and the switch was made before the fight.
    pub alt_fire_toggles: bool,
    /// ModifiedBase for status-payload formulas (base × (1 + damage mods),
    /// elemental portions excluded). `None` = the vector total (correct
    /// for purely physical vectors).
    pub dot_modified_base: Option<f64>,
    /// [`crate::build::loadout::ResolvedPanel::extra_hit_reads_shift`].
    pub extra_hit_reads_shift: f64,
    /// Σ reload-speed bonuses on the panel — needed live when arcane
    /// reload buffs (Merciless r5, Conjunction Voltage stacks) join the
    /// bucket: time = base_reload / (1 + this + arcane additions).
    pub reload_bonus: f64,
    /// See [`crate::build::loadout::ResolvedPanel::reload_from_empty_speed`].
    pub reload_from_empty_speed: f64,
    /// Σ LISTED Weak Point damage (Pistol Acuity): +1.5× this on the part
    /// multiplier of true weak points, before the headshot bracket.
    pub weakpoint_damage: f64,
    pub mercy_weakpoint_damage: f64,
    pub puncture_max_stacks_bonus: usize,
    pub weakpoint_void_proc_seconds: f64,
    pub status_spread_chance: f64,
    /// The weapon's own headshot multiplier where it overrules the enemy body
    /// part's — see `data::weapons::WeaponSpec::headshot_multiplier`. `None` on
    /// every weapon whose head is worth what the body part says.
    pub headshot_multiplier: Option<f64>,
    /// ABSOLUTE crit chance added on weak-point pellets only (Acuity).
    pub weakpoint_crit_chance_relative: f64,
    /// King's Gambit: MULTIPLIES a non-weak-point pellet's crit chance.
    /// 1.0 = ordinary; the card's x0 makes a body crit impossible.
    pub bodyshot_crit_chance_multiplier: f64,
    /// Wiseman's Regard, live: `(rate, cap, what the panel already folded in)`,
    /// the first two in POST-MOD units. See the ResolvedPanel field.
    pub derived_status_from_crit: Option<(f64, f64, f64)>,
    /// The mirror (High Ground): same shape, against the live STATUS chance.
    pub derived_crit_from_status: Option<(f64, f64, f64)>,
    /// Galvanic Reload: `(status, chance, rounds)` — a magazine restore rolled
    /// ONCE PER SHOT when the target carries that status.
    /// Double Tap: `(per stack, max stacks, seconds)`. Its OWN multiplier, and
    /// counted per TRIGGER PULL. See `ModEffect::ConsecutiveHitDamage`.
    pub consecutive_hit_damage: Option<(f64, u32, f64)>,
    /// See [`crate::data::weapons::AttackSpec::consecutive_hit_radial_only`].
    pub consecutive_hit_radial_only: bool,
    /// See [`crate::model::ModEffect::ConsecutiveThrowDamage`].
    pub consecutive_throw_damage: Option<(f64, u32)>,
    /// Magazine-ending hit and proc-base bonus; charge-pool attacks bypass this gate.
    pub last_round_damage: f64,
    /// THE CHAMBERS — see [`crate::model::ModEffect::FirstRoundDamage`].
    pub first_round_damage: f64,
    pub round_restore_on_status: Option<(DamageType, f64, f64)>,
    /// Exact Penance: the chance a KILL reloads instantly. Rolled off the kill
    /// COUNTER, so a status kill counts — which the card requires.
    pub instant_reload_on_kill: Option<f64>,
    /// Resonant Restore: `(per stack, max stacks)` — the magazine GROWS on each
    /// reload from empty, up to the cap. `per_stack` arrives already scaled by
    /// the magazine mods.
    pub magazine_growth_on_empty_reload: Option<(f64, u32)>,
    /// Sharpened Bullets (Emergent): ABSOLUTE crit-damage add as a timed buff
    /// (starts inactive), granted/refreshed on every kill.
    pub crit_damage_on_kill: Option<crate::model::TimedBuff>,
    /// Pressurized Magazine (Emergent): ABSOLUTE fire-rate add as a timed buff
    /// (starts inactive), granted on every reload.
    pub fire_rate_on_reload: Option<crate::model::TimedBuff>,
    /// Deadly Efficiency: a RELATIVE base-damage bonus whose window opens when
    /// the reload COMPLETES, not when the magazine empties.
    pub base_damage_on_reload: Option<crate::model::TimedBuff>,
    /// EXIMUS ADVANTAGE: a RELATIVE base-damage bonus whose window is opened
    /// by a weak-point hit on an EXIMUS and refreshed by the next one. The
    /// target-side half of the trigger is read HERE rather than at `resolve`,
    /// because the panel has no target to ask — see
    /// [`crate::model::ModEffect::OnEximusWeakpointDamage`].
    pub base_damage_on_eximus_weakpoint: Option<crate::model::TimedBuff>,
    /// ACID SHELLS: the corpse explosion every kill by this weapon sets off —
    /// see [`crate::model::AcidShells`]. It rides on the params rather than
    /// on the target, because it is a fact about the BUILD that a death reads.
    pub ground_finisher_explosion: Option<crate::model::AcidShells>,
    pub acid_shells: Option<crate::model::AcidShells>,
    pub consume_ammo_only_on_hit: bool,
    pub impact_radial: Option<crate::build::loadout::ResolvedRadial>,
    pub max_live_projectiles: Option<u32>,
    pub clip_charge_modded_magazine: f64,
    pub compression_keeps: f64,
    pub radial_on_every_pierced_body: bool,
    pub spontaneous_singularity: Option<(f64, f64)>,
    pub bursting_mass: Option<(f64, f64)>,
    pub simulor_parts: Option<Box<crate::build::loadout::ResolvedSimulorParts>>,
    pub mutalist_parts: Option<Box<crate::build::loadout::ResolvedMutalistParts>>,
    /// HATA-SATYA: relative crit chance per HIT, and the CEILING ON WHAT THE
    /// PILE IS WORTH rather than on how deep it gets — see
    /// [`crate::model::CritPerHit`]. The pile has no clock — a RELOAD is what
    /// takes it — so it is a rate and a cap here rather than a `TimedBuff`, the
    /// same shape `crit_chance_per_tendril` carries one field down.
    pub crit_chance_per_hit: Option<crate::model::CritPerHit>,
    pub power_shot_crit_per_hit: Option<(f64, u32)>,
    // ---- MELEE: the combo counter and what reads it ----------------------
    //
    // ONE COUNTER, THREE READERS, and they want opposite things from it. A
    // HEAVY form spends it as a damage multiplier; Blood Rush and Weeping
    // Wounds read it as a bracket term and never spend it. That is why the
    // seven melee forms are seven builds rather than seven animations.
    /// The swings this form loops — see [`crate::model::ComboHit`].
    /// Empty on every gun, and its emptiness is what keeps this loop unchanged
    /// for them.
    pub combo_script: Vec<crate::model::ComboHit>,
    pub downed_script: std::sync::Arc<[crate::model::ComboHit]>,
    pub heavy_script: Vec<crate::model::ComboHit>,
    pub melee_heavy: Option<Box<FightParams>>,
    pub melee_profiles: std::collections::BTreeMap<String, FightParams>,
    pub combo_hits_per_enemy: Option<f64>,
    /// `FT^(n-1)`, the share a swing has left for the n-th body it reaches.
    /// `None` on anything that is not a melee swing.
    pub follow_through: Option<f64>,
    pub melee_radius: Option<crate::model::MeleeRadius>,
    pub target_preference: Option<crate::model::TargetPreference>,
    pub overguard_damage_bonus: f64,
    /// THE WEAPON'S OWN SLAM, fired by a combo swing that ends on one — three
    /// of Crushing Ruin's four combos do. `None` everywhere else.
    pub slam: Option<crate::build::loadout::ResolvedRadial>,
    pub stance_slam_combo_scales: bool,
    pub secondary_slam: Option<crate::build::loadout::ResolvedRadial>,
    pub heavy_radial: Option<crate::build::loadout::ResolvedRadial>,
    pub combo_tier_heat: Option<crate::build::loadout::ResolvedComboTierHeat>,
    pub glaive_pods: Option<crate::build::loadout::ResolvedGlaivePods>,
    pub reload_return: Option<crate::build::loadout::ResolvedReloadReturn>,
    pub sticky_grenade_chance: f64,
    pub impact_explosion: Option<crate::build::loadout::ImpactExplosion>,
    pub toxin_death_burst_part: Option<crate::build::loadout::ResolvedLingering>,
    /// The ground shockwave a slam of this form sends (Tenet Exec).
    pub shockwave: Option<crate::model::Shockwave>,
    /// THE CLASS'S HEAVY ATTACK, on every melee form — what a TENNOKAI swing
    /// fires when the window is open on a light combo.
    pub heavy: Option<crate::model::HeavyAttack>,
    /// TENNOKAI, resolved. `enabled` false on every build carrying none of its
    /// seven cards, which is the game's own answer.
    pub tennokai: crate::model::Tennokai,
    /// Does a swing SPEND the combo counter? True on the two heavy forms.
    pub spends_combo: bool,
    /// Does the counter multiply every swing without being spent? An
    /// ability's weapon on the Ability Combo Counter.
    pub combo_multiplies_damage: bool,
    /// SECONDS THE COUNTER SURVIVES with nothing added to it. 5.0 on almost
    /// every melee weapon; the wiki names the handful that differ (Guandao
    /// Prime 6, Pulmonars 9, Vitrica 10) and the mods that extend it.
    pub combo_duration_seconds: f64,
    /// Naramon Power Spike: hits lost per expired combo duration (`Some(5.0)`
    /// under Naramon, `None` resets the counter to zero).
    pub power_spike_decay: Option<f64>,
    /// …AND WHETHER IT IS STOPPED ALTOGETHER — see
    /// [`crate::build::loadout::ResolvedWeapon::combo_frozen`].
    pub combo_frozen: bool,
    /// THE FLOOR THE COUNTER RETURNS TO, in points.
    ///
    /// *"Heavy attacks spend initial combo, which regenerates at a rate of 40
    /// combo points per second"* (wiki, Melee Combo). It is the whole of the
    /// pure-heavy build: a Magistar in Incarnon Form carries +30, which refills
    /// in 0.75 s against a 1.07 s cycle, so every heavy lands at 2x rather
    /// than at 1x.
    pub initial_combo: f64,
    /// Scenario points present at the start, separate from the build's refilling floor.
    pub melee_combo_initial: u32,
    /// Keep at least the scenario's points through expiry and heavy attacks.
    pub melee_combo_held: bool,
    /// Fraction of the counter a heavy attack does NOT spend.
    ///
    /// *"40% heavy attack efficiency will change the amount spent to 60% combo
    /// points"*, *"stacks additively and is capped at 90%"* (wiki, Melee
    /// Combo) — so this is clamped to 0.9 where it is resolved, not here.
    pub heavy_attack_efficiency: f64,
    /// BLOOD RUSH: `crit = base x [1 + mods + this x (combo - 1)] + flat`.
    ///
    /// The bracket is the one Point Strike is already in — the wiki writes the
    /// formula that way itself — so this joins `crit_chance_relative` rather
    /// than getting a layer of its own.
    pub crit_chance_per_combo: f64,
    /// WEEPING WOUNDS, the same shape on the status side:
    /// `status = base x [1 + mods + this x (combo - 1)]`.
    pub status_chance_per_combo: f64,
    /// CHANCE OF AN EXTRA COMBO POINT per landed hit (Quickening, True
    /// Punishment, Enduring Strike). Each whole 1.0 repeats the hit's points;
    /// the rest rolls for one point per base point (MEASUREMENTS M96, M97).
    pub combo_count_chance: f64,
    /// …AND WHAT A LIFTED TARGET ADDS TO IT (Enduring Strike), plus the status
    /// bracket's own Lifted card (Enduring Affliction). A CONDITION ABOUT THE
    /// TARGET IS SIMULATED: `Lifted` is a status this engine tracks, forced by
    /// every heavy slam and by a heavy attack.
    pub combo_count_chance_on_lifted: f64,
    /// Chance to Gain Combo Count — see `build::loadout::ResolvedPanel::combo_gain_chance`.
    pub combo_gain_chance: f64,
    /// COMBO POINTS PER BODY THE SLAM REACHED (Shockwave Synergy), before the
    /// combo count chance that scales them. Zero on every other weapon.
    pub combo_count_on_slam_hit: f64,
    /// COMBO POINTS PER LANDED HIT on a target carrying the status (Seeing Red).
    pub combo_count_on_status_hit: Option<(crate::rules::damage::DamageType, f64)>,
    pub base_armor_strip_on_impact: f64,
    pub status_vulnerability_on_heated_hit: f64,
    pub heavy_random_status_at_combo: f64,
    pub combo_chance_on_bleed: f64,
    pub blocked_damage_storage: f64,
    pub blocking_ally_transfer: f64,
    pub ally_transfer_radius: f64,
    pub gore_chance: f64,
    pub heavy_teleport_range: f64,
    pub unmodded_puncture: f64,
    pub windup_bonus: f64,
    pub evolution_field: Option<crate::build::loadout::ResolvedLingering>,
    pub melee_perks: crate::model::MeleePerks,
    pub ground_finisher_damage: f64,
    pub heavy_shock_fraction: f64,
    pub status_chance_on_lifted: f64,
    /// `+X%` on a HEAVY attack alone (Killing Blow). Read only where
    /// `spends_combo` is true, which is what "heavy attack" means here.
    pub heavy_attack_damage: f64,
    /// `+X%` on a SLAM alone (Seismic Wave). Read only where the form's
    /// explosion is `BlastKind::Slam`, which is what "slam" means here.
    pub slam_damage: f64,
    pub slam_pull_radius_m: f64,
    pub saxum_set: Option<crate::model::SaxumSet>,
    pub jugulus_set: Option<crate::model::JugulusSet>,
    pub mecha_set: Option<crate::model::MechaSet>,
    pub mecha_empowered_bonus: f64,
    pub hunter_slash_damage_bonus: f64,
    pub tek_set: Option<crate::model::TekSet>,
    pub strain_set: Option<crate::model::StrainSet>,
    pub strain_infection_crit_damage_per_cyst: f64,
    pub aero_set: Option<crate::model::AeroSet>,
    pub carnis_set: Option<crate::model::CarnisSet>,
    pub motus_airborne_block: f64,
    pub boreal_airborne_dr: f64,
    pub proton_wall_latch_multiplier: f64,
    /// The stacks Hata-Satya's card OPENS with, and whether an event may take
    /// them — the same two knobs the tendrils carry, and for the same reason:
    /// a pile that costs hits is unmeasurable against a target that dies before
    /// it builds, so the card is where a player states what they walk in with.
    pub crit_chance_per_hit_initial_stacks: u32,
    pub crit_chance_per_hit_held: bool,
    /// READY RETALIATION's window: STARTING a reload from empty opens
    /// `duration` seconds of `value` extra reload speed, and the reload that
    /// opened it is the first thing that spends it — the trigger is the reload
    /// ACTION, not its completion.
    ///
    /// It reaches the transmute animations too, in BOTH directions. The
    /// Phenmor's page says it "does not affect transition from Incarnon back to
    /// base form"; that is wrong and nothing here could
    /// implement it anyway — this is an ordinary reload-speed bonus and the
    /// revert is an ordinary reload-speed-scaled animation.
    /// READY RETALIATION, as a bonus rather than a window (0.0 = none).
    ///
    /// It is scoped to the RELOAD ACTION — it arrives when the reload starts
    /// and is gone when it ends — so there is no expiry to
    /// carry, nothing to lapse mid-reload, and nothing left over afterwards for
    /// a transmute animation to pick up. A reload from empty is simply faster.
    pub rs_on_reload: f64,
    /// JAHU CANTICLE — see
    /// [`crate::model::ModEffect::StripOnKillInRange`]. `(fraction,
    /// radius_m)`; every kill takes that share off the armour of every body
    /// inside the radius OF THE PLAYER.
    pub strip_on_kill_in_range: Option<(f64, f64)>,
    /// FLENSING SPIKES: armour removed per live Puncture status (0.0 = none).
    /// A third strip source beside Corrosive and Heat, multiplying with them.
    pub armor_strip_per_puncture: f64,
    /// EXECUTIONER'S FORTUNE — see [`crate::model::InstantReload`]. Rolled by
    /// the PELLET that headshots, because only there is it known whether the
    /// hit landed in a head and whether it killed.
    pub instant_reload: Option<crate::model::InstantReload>,
    /// LINGERING JUDGEMENT — see [`crate::model::HeadshotStreak`]. Counted
    /// per PELLET that lands in a head, like every other on-hit trigger here.
    pub headshot_streak: Option<crate::model::HeadshotStreak>,
    /// SPITEFUL DEFILEMENT: `(threshold, bonus)` — see
    /// [`crate::build::loadout::ResolvedPanel::crit_damage_below_status_count`].
    pub crit_damage_below_status_count: Option<(u32, f64)>,
    /// A syndicate augment's radial (Gilded Truth grants Truth) — armed by
    /// AFFINITY this weapon earns, fired on its own cooldown.
    pub syndicate_radial: Option<crate::data::syndicates::SyndicateDef>,
    pub weapon_life_steal: f64,
    /// Where a continuous weapon's damage ramp starts, as a fraction of full.
    pub beam_ramp_floor: f64,
    /// Native client beam attenuation timing and per-target selector.
    pub beam_ramp: Option<crate::model::BeamRampSpec>,
    /// Does this weapon apply MICROWAVE? See [`DebuffState::microwave_until`].
    pub applies_microwave: bool,
    /// See `data::weapons::WeaponSpec::independent_procs` — status effects this
    /// attack lands on its own, outside the damage-type draw.
    pub independent_procs: &'static [&'static str],
    /// ONE RESOLVED VECTOR PER PROJECTILE, `(direct, radial)`, for a weapon
    /// whose missiles carry different innate elements. EMPTY on every other
    /// weapon, and then the loop reads `damage` as it always did.
    pub pellet_damage: Vec<(crate::rules::damage::DamageVector, crate::rules::damage::DamageVector)>,
    /// See `data::weapons::AttackSpec::multishot_adds_damage`.
    pub multishot_adds_damage: bool,
    /// THE SHOT COMBO COUNTER, or `None` on a weapon that has none. Aiming is
    /// `combo_builds`, since from the hip the counter still pays (M117).
    pub sniper_combo: Option<crate::model::SniperCombo>,
    /// The counter the run OPENS with. Seeded like every other stack count,
    /// and it matters more than most: the counter costs LANDING HITS and a
    /// sniper fires slowly, so a fight short enough to be worth measuring can
    /// end before the multiplier a player actually plays at ever appears.
    pub combo_initial: u32,
    /// ...and the card's "no timeout": the counter never decays.
    pub combo_held: bool,
    /// Whether a landing hit adds to the counter: only scoped in (M117). From
    /// the hip the counter still pays and still decays, and a hit builds nothing.
    pub combo_builds: bool,
    /// The Ocucor's tendril cap (0 = no tendrils). Their own damage is not
    /// modelled and should not be — see `data::weapons::TendrilSpec`; the COUNT
    /// is what Sentient Surge reads.
    pub tendril_max: u32,
    /// How far a tendril reaches, and how far off the reticle it will take a
    /// body — see [`crate::data::weapons::TendrilSpec`].
    /// THE AIMED BODY'S NAME (`arena::Arena::target_id`) — every other body's
    /// is on its own `formation::FoeSpec`.
    pub target_id: String,
    /// PUNCH-THROUGH DEPTH in metres of material — innate plus mods, and 0 on
    /// an attack that cannot use it. See [`crate::rules::space::BODY_MATERIAL_M`].
    pub punch_through_m: f64,
    /// Bodies cost none of it — see `build::loadout::WeaponBase::infinite_body_punch_through`.
    pub infinite_body_punch_through: bool,
    /// How wide the projectile is — see `build::loadout::WeaponBase::projectile_width_m`.
    pub projectile_width_m: f64,
    /// FLIGHT SPEED with its bonuses, metres a second — `None` is a shot that
    /// lands the instant it is fired. See [`Self::flight_seconds`].
    pub projectile_speed_mps: Option<f64>,
    pub homing: Option<crate::model::Homing>,
    pub projectile_reverse_query: bool,
    pub scene_3d: Option<std::sync::Arc<crate::scene::Scene>>,
    /// HOW FAR THIS WEAPON REACHES, metres — `INFINITY` when it declares none.
    /// See [`crate::data::weapons::AttackSpec::range_m`].
    pub range_m: f64,
    /// Unmodded beam/attack range in metres before percentage and flat bonuses.
    pub unmodded_range_m: f64,
    /// Static projectile-speed multiplier `(1 + static_projectile_speed_bonus).max(0)`.
    pub base_projectile_speed_scale: f64,
    pub tendril_range_m: f64,
    pub tendril_acquire_deg: f64,
    /// Sentient Surge's crit chance per ACTIVE tendril, relative to the
    /// unmodded base (it joins the crit-chance bucket).
    pub crit_chance_per_tendril: f64,
    /// ...and its status half, same bucket.
    pub sc_per_tendril: f64,
    /// The tendrils the run OPENS with — Sentient Surge's buff card, seeded
    /// exactly like every other buff's stack count. Without it the mod is
    /// unmeasurable in the fights it is played in: a tendril costs a kill and
    /// a reload takes every one back, so at a level where kills are slow the
    /// weapon's only augment contributes nothing and there was no way to say
    /// otherwise.
    pub tendrils_initial: u32,
    /// ...and the card's "no timeout". A tendril has no clock — what ENDS it
    /// is the magazine event — so locking it means that event no longer
    /// clears them. Same reading as everywhere else: the count still starts
    /// where the card sets it and still climbs on every kill.
    pub tendrils_held: bool,
    /// ...and the fraction of the magazine a kill puts back.
    pub magazine_refill_on_kill: f64,
    /// GOTVA PRIME'S PASSIVE: a pellet that lands a status has `chance` to arm
    /// the NEXT landing pellet's crit chance to `crit_chance`, exactly — the
    /// modded value and every crit bonus are ignored, because the card says
    /// "Set Critical Chance ignores all other modifiers".
    pub super_crit_on_status: Option<crate::model::SuperCritSpec>,
    pub bespoke: Option<Box<crate::model::BespokeSpec>>,
    pub resets_sentient_adaptation: bool,
    pub is_melee_weapon: bool,
    pub empty_reload_radial: Option<crate::build::loadout::ResolvedRadial>,
    pub heavy_status: Option<crate::model::HeavyStatusSpec>,
    /// See `build::loadout::WeaponBase::weakpoint_stacks` — the Knell's Death Knell.
    pub weakpoint_stacks: Option<crate::model::WeakpointStacksSpec>,
    /// See `build::loadout::WeaponBase::spawn_on_kill` — the Ballistica's ghosts.
    pub spawn_on_kill: Option<crate::model::SpawnOnKillSpec>,
    /// Pyrana Prime's second gun — see [`crate::model::KillStreakSummonSpec`].
    pub kill_streak_summon: Option<crate::model::KillStreakSummonSpec>,
    /// ...and its card: whether it is already up when the fight opens.
    pub kill_streak_summon_opens_active: bool,
    /// ...and the streak's card: the kills already banked when it opens.
    pub kill_streak_opens_at: u32,
    /// Hemorrhage's status-conversion roll (per damage instance, max one).
    pub proc_conversion: Option<crate::build::loadout::ProcConv>,
    /// Element, base chance and modded chance for a separate roll per damage instance.
    pub independent_status_proc: Option<(crate::rules::damage::DamageType, f64, f64)>,
    /// The equipped secondary arcane, resolved at its rank from
    /// data/arcanes/secondary (fixed equipment per scenario; the optimizer
    /// compares scenarios per arcane). `ArcaneFx::none()` = empty slot.
    pub arcane: ArcaneFx,
    /// Primary Compression's damage bonus when this weapon's row `multiplies`
    /// (1.0 = none) — a FINAL multiplier on the instance, the same slot
    /// Secondary Surge occupies: *"the damage bonus is multiplicative to other
    /// damage bonus sources"*. An `adds` row never reaches here; it is already
    /// inside the base-damage bucket the panel resolved.
    ///
    /// PER FORM. The Torid's cloud pays +240% and its Incarnon beam pays
    /// nothing, so the cycle's two `FightParams` disagree on purpose.
    pub compression_multiplier: f64,
    /// The same arcane's `adds` row: a flat addition to the base-damage
    /// bracket, beside a live buff's. Per form, for the same reason.
    pub compression_base_damage: f64,
    /// See [`crate::build::loadout::ResolvedPanel::base_damage_below_half_health`]. Per ATTACK
    /// PART, like every other bracket here, so a radial that the catalog
    /// exempts can carry a different number than the direct hit.
    pub base_damage_below_half_health: f64,
    /// See [`crate::build::loadout::ResolvedPanel::crit_chance_on_undamaged`].
    pub crit_chance_on_undamaged: f64,
    /// See [`crate::build::loadout::ResolvedPanel::crit_damage_on_undamaged`].
    pub crit_damage_on_undamaged: f64,
    /// Secondary Enervate's stack count at t = 0. Its own field because the
    /// ramp lives in a PERK rather than in `arcane.buffs`, so the ordinary
    /// per-buff seeding never reached it — the arcane simply always started
    /// from nothing, with no card to say so.
    ///
    /// UNCAPPED, like the mechanic: a hit adds a stack with no ceiling until a
    /// big crit wipes the pile. There is no maximum to clamp to and inventing
    /// one would be the model disagreeing with the card.
    pub enervate_stacks: u32,
    /// MELEE INFLUENCE'S WINDOW, when the reader has set it rather than earned
    /// it — `Some(end)` opens it at the start of the fight, and infinity is the
    /// lock. `None` leaves the roll to do its own work.
    pub influence_open: Option<f64>,
    /// RAGE AS THE READER SET IT — the share the fight opens at, and whether
    /// the meter is held. `None` builds it from zero (`crate::data::rage`).
    pub rage_open: Option<(f64, bool)>,
    pub body_parts: Vec<BodyPart>,
    /// WHERE A SHOT LANDS WHILE THE BASE FORM CHARGES THE GAUGE — every hit on
    /// the head when the scenario's `gauge_charging_headshots` is on, built
    /// like `body_parts`. Empty = the same aim as the rest of the fight.
    pub gauge_charging_body_parts: Vec<BodyPart>,
    /// The TARGET — one of the fight's two actors.
    pub foe: Foe,
    /// THE REST OF THE FORMATION — see [`crate::arena::Arena::others`]. Empty
    /// for every fight this engine has run, and nothing below reads it when it
    /// is.
    pub others: Vec<crate::formation::FoeSpec>,
    /// WHERE THE WEAPON POINTS — see [`crate::arena::Arena::aim_at`]. `None`
    /// is "at the target", and every fight this engine ran before a formation
    /// existed is that.
    pub aim_at: Option<crate::rules::space::Vec2>,
    /// The beam's own geometry, when this attack is one: the damage radius that
    /// SEEDS the chains and the chain's three constants. `None` for everything
    /// that is not a chaining beam, which is the whole roster but one form.
    pub beam: Option<crate::model::BeamGeometry>,
    /// A PROJECTILE THAT BOUNCES — the Latron family's Incarnon form. Every
    /// bounce is this attack's collision and this attack's explosion arriving
    /// again, at a body it has not hit yet.
    pub ricochet: Option<crate::model::Ricochet>,
    pub rebound_blast: Option<crate::model::ReboundBlast>,
    pub ballistics: Option<&'static crate::model::BallisticsRuntime>,
    pub melee_sweep: Option<&'static crate::rules::geometry::MeleeSweepProfile>,
    pub glaive_3d: Option<crate::rules::geometry::GlaiveProj3d>,
    pub ranged_melee_3d: Option<crate::rules::geometry::RangedMelee3d>,
    pub radial_impulse: Option<&'static crate::data::unified_3d::RadialImpulse3d>,
    pub self_stagger_reduction: f64,
    pub retarget_delay_seconds: f64,
    pub respawn_cooldown_seconds: f64,
    pub recoil_mode: crate::model::RecoilMode,
    pub infinite_health: bool,
    pub beast_melee_3d: Option<&'static crate::rules::geometry::BeastMelee3d>,
    pub ignore_headshot_bonus: bool,
    pub radial_first: bool,
    pub wave_ignore_headshot: bool,
    pub faction_damage: Vec<(crate::model::Faction, f64)>,
    /// A THROWN GLAIVE'S BOUNCES — docs/MELEE.md §10.
    pub thrown_bounce: Option<crate::build::loadout::ThrownBounce>,
    /// See [`crate::data::weapons::AttackSpec::unaimed_headshot_chance`] — this
    /// attack is not pointed at anything, so where each of its instances lands
    /// is a flat chance of its own rather than the scenario's `headshot_pct`.
    pub unaimed_headshot_chance: Option<f64>,
    /// See [`crate::build::loadout::ResolvedPanel::windup_seconds`] — how long after
    /// the trigger a round actually leaves.
    pub windup_seconds: f64,
    /// See [`crate::data::weapons::AttackSpec::no_magazine`]. The loop tops the
    /// magazine up silently instead of reloading, so a reload never happens and
    /// nothing keyed to one ever fires.
    pub no_magazine: bool,
    /// True for battery firearms (including Kitguns with Pax Charge) and Tomes.
    pub is_battery_or_tome: bool,
    /// A DEPLOYED ORB'S geometry and clock — see [`crate::build::loadout::ResolvedOrb`].
    ///
    /// `Some` changes what a SHOT IS: it deploys rather than arrives, so the
    /// pellet loop settles no collision and no explosion, and one orb goes out
    /// however much multishot is on the build.
    pub orb: Option<crate::build::loadout::ResolvedOrb>,
    /// WHAT ONE OF ITS STRIKES DEALS — the attack's own hit, in the shape a
    /// timed instance is resolved from. Built in [`Self::from_panel`] rather
    /// than declared in the data, because it IS the attack's `damage:` and
    /// writing it twice is how the two come to disagree.
    pub orb_strike: Option<crate::build::loadout::ResolvedLingering>,
    /// …AND WHAT ITS FUSE ENDS IN: the attack's own `radial:`, in the same
    /// shape, fired from wherever the orb had got to.
    pub orb_blast: Option<crate::build::loadout::ResolvedLingering>,
    /// THE OKINA'S SPECTRAL DAGGER — `None` on every panel but an Incarnon
    /// Form that makes them. See [`crate::fight::daggers`].
    pub spectral_dagger: Option<SpectralDaggerParams>,
    /// THE RECHARGE METER THAT GATES THE ORB — see
    /// [`crate::build::loadout::ResolvedMeter`].
    ///
    /// `Some` moves the throw off the TRIGGER and onto the clock: the shot loop
    /// stops deploying, and an orb goes out whenever the meter fills. That is
    /// the whole difference between "what this form is worth if you could hold
    /// it" — which is what this weapon reported before the meter existed, and
    /// an enormous overstatement — and what it is worth in a fight.
    pub meter: Option<crate::build::loadout::ResolvedMeter>,
    /// HOW BIG THE SQUAD IS, for the ammo drop table — see [`crate::rules::ammo`].
    /// One, because this arena has one player.
    pub squad_size: u32,
    /// The TENNO — the other one. Who is holding this weapon, and what they
    /// are doing: `resolve` has already asked its state which conditional mods
    /// pay, and the arcanes that scale off Warframe armor or energy read its
    /// stats. It rides on the params rather than being resolved away so the
    /// fight can be replayed, reported and shared as what it was: somebody,
    /// shooting somebody.
    pub tenno: crate::data::tenno::Tenno,
    /// WHERE THE TWO OF THEM STAND — straight off the arena, in metres
    /// (`crate::rules::space`). Points rather than the distance between them, so that
    /// the thing a damage instance asks — "how far did this travel to get where
    /// it went off" — keeps the same shape when the answer is no longer always
    /// the target's position (an explosion's epicentre, a second body).
    pub player_at: crate::rules::space::Vec2,
    pub target_at: crate::rules::space::Vec2,
    pub duration_seconds: f64,
}

#[wfsim_gas_macro::metered]
impl FightParams {
    /// What `status_damage_of_type` adds for `t`'s procs, 0 for any other.
    pub fn status_damage_of(&self, t: DamageType) -> f64 {
        self.status_damage_of_type.iter().filter(|(x, _)| *x == t).map(|(_, v)| *v).sum()
    }

    /// Seek and Acuity share the location bonus (wiki Seek and Enemy Body Parts).
    /// The active form owns the weapon stats. The seat owns the cast windows.
    pub(super) fn part_value_at(&self, part: &BodyPart, caster: &Self, t: f64, extra: f64) -> f64 {
        if part.is_head {
            if let Some(fixed) = self.headshot_multiplier { return fixed; }
        }
        let rate = crate::target::weak_point_damage_rate(part);
        let base = part.location_multiplier(self.form.is_melee());
        if rate == 0.0 { return base; }
        let ability = crate::data::abilities::weakpoint_damage_at(&caster.abilities_now(), t);
        base + rate * (self.weakpoint_damage + ability + extra)
    }

    /// A HEAD'S MULTIPLIER BEFORE THE HEADSHOT BRACKET: the part's own plus Weak
    /// Point Damage at `weakpoint_rate`, unless the weapon overrules the part —
    /// and then acuity pays nothing. VERBATIM (wiki `Enemy_Body_Parts`): these
    /// weapons are "always defaulting to the 1x multiplier, unaffected by
    /// acuity-like bonuses but affected by deadhead-like bonuses".
    pub fn head_value(&self, part_multiplier: f64, weakpoint_rate: f64) -> f64 {
        match self.headshot_multiplier {
            Some(m) => m,
            None => part_multiplier + weakpoint_rate * self.weakpoint_damage,
        }
    }
}

/// The ability windows a reader sees: the fixed set, or a run's live one.
pub enum AbilitiesNow<'a> {
    Fixed(&'a [crate::data::abilities::ActiveAbility]),
    Live(std::sync::MutexGuard<'a, Vec<crate::data::abilities::ActiveAbility>>),
}

#[wfsim_gas_macro::metered]
impl std::ops::Deref for AbilitiesNow<'_> {
    type Target = [crate::data::abilities::ActiveAbility];
    fn deref(&self) -> &Self::Target {
        match self {
            AbilitiesNow::Fixed(s) => s,
            AbilitiesNow::Live(g) => g,
        }
    }
}

#[wfsim_gas_macro::metered]
impl FightParams {
    /// DamageProc::GetMaxStacks adds WEAPON_PROC_MAX_STACK to the handler's own limit.
    pub(super) fn corrosion_cap(&self, general: Option<usize>) -> usize {
        general.unwrap_or(TEN_STACK_CAP) + self.squad.cap_bonus("corrosion")
    }

    pub(super) fn player_melee(&self, seat: crate::record::Seat) -> bool {
        use crate::model::FormKind;
        seat == crate::record::Seat::WIELDER && !matches!(self.form, FormKind::TapCast | FormKind::HoldCast)
            && (self.is_melee_weapon || self.form.is_melee())
    }

    #[inline(always)]
    pub(super) fn has_any_abilities(&self) -> bool {
        !self.abilities.is_empty() || self.abilities_live.is_some()
    }

    #[inline(always)]
    pub(super) fn spends_ammo_pool(&self) -> bool {
        self.has_reserve && self.battery.is_none() && self.ammo_efficiency_applies
    }

    pub(super) fn melee_fields(&self) -> bool {
        self.arcane.contagion > 0. || self.arcane.epidemic > 0.
            || self.bespoke.as_ref().is_some_and(|b| b.slide_orb)
            || self.arcane.force > 0.
    }

    #[inline(always)]
    pub(super) fn kill_entities(&self) -> bool {
        self.arcane.residual.is_some() || self.arcane.seeker_count > 0
            || self.bespoke.as_deref().is_some_and(|b| b.kill_oversphere)
    }

    #[inline(always)]
    fn panel_spawns_entities(&self) -> bool {
        self.melee_fields() || self.kill_entities()
            || self.lingering.is_some()
            || self.blob.is_some()
            || self.orb.is_some()
            || self.meter.is_some()
            || self.spectral_dagger.is_some()
            || self.toxin_death_burst_part.is_some()
            || self.attractor_seconds.is_some()
            || self.reload_grenade.is_some()
            || self.reload_cold_radius_per_round_m.is_some()
            || self.cold_trail.is_some()
            || self.embed.is_some()
            || self.simulor_parts.is_some()
            || self.mutalist_parts.is_some()
            || self.max_live_projectiles.is_some()
            || self
                .bespoke
                .as_deref()
                .is_some_and(|b| b.shootable_cube.is_some() || b.detonates_live_cubes)
    }

    #[inline]
    pub(super) fn spawns_entities(&self) -> bool {
        self.panel_spawns_entities()
            || self.cycle.as_ref().is_some_and(|c| c.base_form.spawns_entities())
            || self.melee_heavy.as_deref().is_some_and(Self::spawns_entities)
            || self.melee_profiles.values().any(Self::panel_spawns_entities)
    }

    #[inline(always)]
    pub(super) fn has_live_elements(&self, t: f64, w: &CardWindows) -> bool {
        self.has_any_abilities()
            || !self.arcane.added_elements.is_empty()
            || (self.on_weakpoint.is_some() && t < w.weakpoint_buff)
    }

    /// **EVERY ABILITY WINDOW, AS THIS RUN HAS IT** — the live set a frame casts
    /// into, or the fixed one when nothing in the fight casts.
    #[inline(always)]
    pub fn abilities_now(&self) -> AbilitiesNow<'_> {
        match &self.abilities_live {
            Some(l) => AbilitiesNow::Live(l.lock().expect("one run, one thread")),
            None => AbilitiesNow::Fixed(&self.abilities),
        }
    }
}

/// ONE SPECTRAL DAGGER'S TWO PARTS in the timed-instance shape, plus the rules
/// that say when one is made and where it goes.
#[derive(Debug, Clone, Copy)]
pub struct SpectralDaggerParams {
    pub strike: crate::build::loadout::ResolvedLingering,
    pub blast: crate::build::loadout::ResolvedLingering,
    pub speed_mps: f64,
    pub rules: crate::model::SpectralDaggerRules,
}
