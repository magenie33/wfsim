# Warframes — the builder's frame

A Warframe has a BUILDER. What it produces is a frame's stats and its four
abilities at those stats, and a saved build reaches a fight as a weapon's
wielder (§A weapon's wielder). `engine::data::warframes` is the whole engine side,
`/api/warframe/catalog` and `/api/warframe/panel` are its two doors, and
`/warframes/<Wiki_Name>` is the page.

## What a build is

Complete loadouts enter the public Build Library automatically after editing
settles. Warframes require eight main mods, an Exilus, an aura, two arcanes and
five shards. Companions require ten mods. No manual submission control exists.
Helminth is optional; derived equipment is not part of admission.

`engine::board::equipment` is the canonicalization and admission rule used by
the page and intake. Main mod order and arcane/shard order are canonical;
mods and arcanes use max rank, as weapon builds do. Shards become Tauforged,
retaining their colour and effect. Operator
links and conditional starting arcane stacks are excluded. Capacity assumes
full Forma, as the weapon library does. The editor retains its original state.

The page's `/api/equipment/build` check returns the canonical record and id.
Automatic submission sends that record to `/api/equipment/submit`; intake
independently checks it and derives its id. The public library displays owned
and public builds and copies a public record into an editable owned preset.

| part | count | data |
| --- | --- | --- |
| mods | 8 | `data/warframe_mods/` |
| exilus | 1 | an exilus-eligible card from the same pool |
| aura | 1 | `data/auras/` |
| arcanes | 2 | `data/warframe_arcanes/` |
| archon shards | 5 | `data/shards/` |
| Helminth | 0 or 1 | a `subsumable` card in `data/warframe_abilities/` over one of the four slots |

**AN AURA IS FILED ONCE.** `data/auras/` is read by the fight's Tenno and by
this builder; a card the fight cannot use says `kind: out_of_scope`, and
`data::auras::in_fight` keeps it off the simulator's squad list. Coaction Drift is
filed there because the fight reads it, and is seated in the EXILUS slot
(`exilus: true`).

Passive augments declare `exclusive_to` with the ids of every eligible frame
variant. Ability augments use `augments` instead, so the equipped ability
continues to decide eligibility after a Helminth infusion.

**A FRAME'S ARMOR, ENERGY AND SPRINT ARE `data/frames.yaml`'s**, the same row
the fight's Tenno reads. `data/warframes/<id>.yaml` carries only what a build
needs beyond them, and loading one whose id is not in the roster panics.

## The numbers, and where each rule comes from

- **A card at rank r** is `max × (r + 1) / (max_rank + 1)` (`at_rank`). No page
  states it; it is the rule Umbral Vitality's own table fits at every rank.
- **Health, shields, armor, energy** are `base × (1 + Σ mods) + Σ flat`
  (W`Health`, W`Shield`, W`Armor`, W`Energy_Capacity`). The base is rank 30:
  `Health + 100`, `Shield + 100` or the module's `ShieldRank30`, `Energy + 50`.
- **Ability stats** start at 100% and add (W`Ability_Duration`: "Modifiers
  combine additively"). No floor is applied to strength, duration or range,
  because no page states one.
- **Cost and drain**, W`Ability_Efficiency`:
  `cost × max(2 − efficiency, 25%)` and
  `drain × max((2 − efficiency) / duration, 25%)`.
- **Casting speed** divides a cast time: `time ÷ (1 + bonus)`.
- **Archon shards**: Crimson and Amber percentages add to their stat; each Azure
  number is "a flat value increase after all bonuses are applied". A shard line
  that is not one of those stats is an admission, not a number.
- **The Umbral set** adds a share of each card's OWN value
  (`set_bonus:` on the three cards, from W`Umbral_Set`).
- **An aura's capacity** doubles on its own polarity and is 80% rounded down on
  another (W`Aura`). W`Mod` says 75% rounded half up; the two differ only at a
  capacity of 2, 6, 10 or 14, which no max-rank aura has. The stance slot follows
  the same page (`rules::capacity::stance_capacity`).
- **Polarity** is a set without positions (the module names none) and moves
  freely between the eight slots, the exilus slot and the aura slot: the exilus
  slot's since Techrot Encore, the aura slot's since 38.5.

## Ability casts

The panel resolves each installed slot to its ability resource. A frame may
override the resource of a shared ability in a native slot. An infusion takes
the selected ability’s resource. Stable ability ids still identify builds.

`data/warframe_casts.yaml` records ordinary player activation declarations by
exact resource. The panel’s `cast_declaration` returns the declared energy,
channel rate, cooldown, recast and toggle permissions, movement exceptions
and input events. Each event keeps its input, press or release edge, and event
tag. A missing field is unknown. Input handlers and flags describe the source
ability. Their availability on a particular cast depends on script state,
augments and infusion. NPC cooldowns have a separate clock.

The panel’s resolved costs, drains, cooldowns and stat lines describe the
build. A card opts into the declared channel rate when its max-rank channel
uses that rate. Navigator’s base drain is its initial rate and Prowl’s is its
stationary rate. Alternate channel rates scale with the same Efficiency and
Duration multiplier. Cataclysmic Gate replaces Sol Gate’s channel with a
single blast. A recast delay counts between casts for Resupply and Wrathful
Advance, including casts from distinct APL rules. Lavos pays zero energy and
uses the ability’s native cooldown or the frame’s infusion cooldown. Ability
Efficiency scales energy costs independently of those timers.

The resource and slot keys follow the frame modeling receipt’s
`ability-slots.csv` and `ability-declarations.json`. Scalar rank-three stat
lines use the ability’s formula in the wiki’s
[Maximization table](https://wiki.warframe.com/w/Module:Maximization/data).
A stat line gives an input to a cast. Fight effects use their own execution
rules. Damage delivery, branch-specific input locks and accepted attack
timestamps require evidence for each execution path.

## Tags

**A FRAME'S BUILD IS READ BY WHAT IT CAN DO, NOT RANKED BY A NUMBER.** A frame
answers survival, abilities and movement at once, so no single score orders two
builds. What a build states instead is a closed set of tags
(`data::warframes::Capability`), each with every source that grants it:

| tag | means |
| --- | --- |
| `invulnerable` | takes no damage at all for a while |
| `status_cleanse` | removes status effects already on the frame |
| `status_immunity` | no new status effect lands; what is already there stays |
| `damage_cap` | damage taken has a hard ceiling, not a percentage reduction |

A tag is DATA on the item that grants it — `tags:` on a mod, arcane or ability,
`passive_tags:` on a frame — as `{tag, when}`, with the wiki sentence quoted in a
comment. An unknown tag panics at load. A CLEANSE and an IMMUNITY are two
tags because they answer two questions — one removes what landed, the other
stops what is coming — and one ability may grant both (Defy, Fire Walker).

## Shield gate

**THE SHIELD GATE IS ITS OWN ENTRY**, because every frame with shields has one
and a build only decides how long it lasts and whether casting re-opens it.

- Its length is W`Shield`'s approximation of the shields held when they break:
  `S/180 + 1/3` under 53, `(S/350)^0.65 + 1/3` to 1,150, then 2.5 s
  (`shield_gate_seconds`). No shields, no gate — Arcane Persistence is ×0.
- Catalyzing Shields is two structured lines: ×0.80…×0.20 shields and a fixed
  0.33…1.33 s gate, per rank.
- Casting re-opens it through energy converted to shields: the Augur set
  (`energy_to_shield_by_count` in `data/mod_sets/augur.yaml`) plus Brief Respite
  (`energy_to_shield` on the aura). Channelled drain converts nothing.
- Under Catalyzing Shields ANY refill re-opens the fixed gate, however small —
  measured (MEASUREMENTS M92), which settles the mod page's "upon
  recovering any amount of Shields" against the Update 34 notes' scaling.
  Without it, a refill's length is the formula at the shields it restored.

## Operator

**AN OPERATOR BUILD IS MADE ONCE AND LINKED.** `/operator` holds a Focus
school and its Tektolyst Artifact; a Warframe build
links one by the Operator build's `id` (`operator:` in its state, resolved to
`OperatorPick` when sent), so a Focus choice made once reaches every frame and a
rename cuts no link. An `operator:` holding a name becomes that build's id.

**AN OPERATOR IS LINKED EXACTLY AS A WEAPON LINKS ITS WIELDER**, though there is
one: a type control and a preset control, the read-only default (no Operator)
always the last entry, and a link whose preset was deleted landing on the default
rather than on another preset. The link's own page marks each preset with the
Warframe builds that link it. An unset link is the first preset, or the default
while there is none (docs/UI.md §The default).

- ONLY THE ACTIVE SCHOOL APPLIES: "Active and Passive ways are only usable in the
  specific focus school they belong to" (W`Focus`) — except the two WAYBOUNDS a
  school has, which apply whichever school is active.
- **A BUILD THAT LINKS NO OPERATOR IS READ AS THE FLOOR**, not as a player with
  no Focus: the choice is one-way, so "no school" is an account nobody has.
  `FLOOR_SCHOOL` is Vazarin, the school not one of whose nodes carries an
  effect, so the floor is a real choice that grants no number; the artifact
  stays empty. The page reads it from `operator_floor` rather than naming it.
- **THE TEN WAYBOUNDS ARE SHOWN AND NOT OFFERED.** Two a school, at max rank,
  no control beside them — unlocking one cannot be undone, so an account that
  has a school has them. Every one is `waybound=y|passive=y|warframe=|operator=y`
  on the wiki: the empty `warframe=` says none reaches the Warframe, which is
  why `WayboundNode` has nowhere to put an effect (`data/notes.yaml`
  `focus_waybound`).
- `always: true` counts whenever the school is active: Madurai Phoenix Talons
  (+30% normalized Physical Damage on Warframe weapons with positive IPS,
  post-coalesce, before quantization, with no effect on status DoTs or
  Companions), Naramon Power Spike (melee combo decays by 5 hits per full
  modded combo duration instead of resetting to 0), and Unairu Stone Skin
  (+200 flat Armor feeding Arcane Battery). All nodes of
  the active school and all ten Waybounds from every school are unlocked at max
  rank with no per-node toggles; action-triggered nodes with a `trigger` are
  earned only when the fight's action list performs the action
  (docs/BUFFS.md §The Operator's actions).
- A node's TAG counts whenever its school is active: the node can be used, and a
  tag says what a build can do rather than what is running.

**THE OPERATOR IS NOT A WARFRAME.** The home page lists it in a group of its
own between Warframes and Weapons, with the wiki Operator page's portrait: a
player owns many Warframes and is one Operator.

**THE PLAYER HAS ONE OPERATOR, AND ANY NUMBER OF OPERATOR BUILDS.** An Operator
build is a school (all nodes and all ten Waybounds at max rank) and that
school's Tektolyst Artifact; the Amp is not part of it yet.

- One artifact per school (`artifact:` in `data/focus/<school>.yaml`), with 5
  mod slots and 1 arcane slot (W`Tektolyst_Artifact`). Every card is at max
  rank.
- An Antique mod (`data/artifact_mods/`) is Universal with a base drain of 0, so
  an artifact has no capacity and no polarity. Any artifact seats any school's
  card, and one card is seated once.
- A card's `bonus` is its second line, paid once per thing `per` counts: a
  school id counts that school's cards; `unique_school` counts each OTHER school
  seated once, never the card's own (MEASUREMENTS M93). `/api/operator/panel`
  pays it out for what is seated.
- Nothing on an artifact moves a Warframe's own numbers: its mods are the
  Operator's and the Amp's, and its arcanes reach the Tauron Strike, Amp and
  Warframe WEAPONS (`data/artifact_arcanes/`).

## Abilities

`data/warframe_abilities/` holds the CARD of an ability — cost, description,
icon, and for a frame the builder seats, its numbers. An ability's number is
written once, at max rank and 100% of every stat, with the stat that scales it
read off the page's `{{Stat|Ability X|icon=only}}` marker; an underlined number
scales with nothing.

`data/abilities/` is a different thing: the BUFF an ability hands a weapon in a
fight (Roar's faction bracket). The two share ids by design and are joined by
them.

- `helminth_value` is the subsumed version's number where the page prints one.
- `adds_to_base: armor` is a share of the frame's BASE stat, additive with that
  stat's mods (Warcry). `channel_multiplier` multiplies it while another ability
  runs (Warcry × 3 in Hysteria). Each produces a derived line.

## The Helminth

One ability over one slot. The pool is every `subsumable: true` card — the
module's `Subsumable` flag, which covers the Helminth's own abilities too.

- **A frame is never offered its own ability.** No page states it either way,
  and infusing Valkyr with Warcry would put two copies of one ability in a
  loadout.
- **The damage-buff restriction**: Eclipse, Roar and Xata's Whisper
  (`helminth_damage_buff: true`) may only replace the frame's
  `helminth_damage_buff_slot` on the nine frames W`Helminth` §Damage buff
  restrictions names, and their Primes; anywhere else is refused, and the page
  does not offer it.
- **An augment is exclusive to a loadout carrying its ability**, the frame's
  own or an infused one, as a weapon's exclusive mod is: anywhere else it is
  refused, the page does not offer it, and an infusion that takes its ability
  away empties its slot.

## Build options

A Warframe build may carry semantic `options` (such as `emissive_element`:
`heat`, `cold`, `electricity` or `toxin`) instead of cosmetic colours. An
option is active only while the resolved loadout carries a modelled source that
reads it — `chromatic_blade` activates `emissive_element` for `exalted_blade`,
converting its base IPS damage to the chosen primary element and adding
rank-scaled Status Chance × Ability Strength (`heat` by default). Canonical
Warframe library records and Exalted weapon board identities strip inactive
options; non-default active options distinguish board identities while the
default value preserves existing keys.

## Passives

**A PASSIVE THE ENGINE DOES NOT RUN IS ADMITTED**, by `passive_unmodelled:` on
the frame: the builder lists it among what the panel does not compute. `weapon`
— it moves a number a weapon's fight reads (damage, crit, status, fire rate,
punch through, or the armor and health a perk reads) — also lists it on the
weapon page of every weapon that frame holds; `frame` is the frame's own side
(movement, pickups, survival). An ability card without `stats:` admits that
its numbers are not entered.

**A PASSIVE THAT IS SIMULATED** reaches a fight through the wielder. Valkyr's
Nimble moves none. Rage is `rage:` on both
Valkyrs, run by `engine::data::rage`:

- Every body a melee hit lands on adds 3% and every melee kill 12%, up to 300%.
  The meter sits in the base-damage bucket: "additive with mods like Pressure
  Point".
- After 5 s without building, the meter decays along the page's curve from
  where it stands on it. The page calls the rate "dependent on the amount of
  Rage".
- A kill is paid at the next swing. A Finisher's 27% is in no loop.
- The `valkyr_rage` buff card opens the meter at a percent, and its lock holds
  the meter there.

### Critical chance from confused enemies

Nyx and Nyx Prime declare `confusion_crit: true`. In `JadePassive.lua`,
`AddUpgrades` samples nearby enemies every 0.5 seconds. Each enemy with
live Radiation contributes 40% relative critical chance up to 200% across
five enemies. Multiple Radiation stacks on one enemy count once. The fight
uses the standard 50 m Affinity Range from the player and samples opening
conditions at time zero. A hit causing Radiation first contributes at the
next sample. The bonus enters `WEAPON_CRIT_CHANCE` once for the active
primary or secondary, including when only one firearm is equipped. It
does not scale with Ability Strength.

## A weapon's wielder

**A WEAPON IS ALWAYS HELD BY SOMEBODY, AND A WEAPON BUILD SAYS WHO.** The
`wielder` build axis (`board::builds::BUILD_AXES`) is a link to one of this module's
saved builds, by its preset `id`, or names none. Unset — never chosen — it is the
frame's first preset, or the **default** (`DEFAULT_PRESET_ID`) while it owns none,
and follows a preset written later; a link whose preset is gone lands on the
default: the frame's read-only, never-stored blank, which no bar lists and every
link's picker ends with. NEVER EMPTY: the floor
is the **Prototype** frame (`data/warframes/prototype.yaml`), whose five
stats are `data/tenno/default.yaml`'s — every stat the lowest any released
Warframe has at rank 30 — with no ability, no passive and no innate polarity, so
a Helminth has no slot on it. It is a frame like any other: the same builder
page, saved builds and link. With nothing written for it, it is what every ruler
scores in and is stored and sent as no wielder; a saved Prototype build is a
different wielder and never reaches the board.

- The fight's player is that build's `resolve` — health, shields, armor, energy,
  sprint — with its archon shards and its own aura (`webapi::tenno::wielder_from`).
- The FIGHT keeps what others hand the wielder: its state, its own stat bonuses,
  the squad's auras, and the ticked overrides, which replace a resolved number.
  A scenario names no frame and no shards.
- A weapon only some frames hold names its wielders (`wielders:`) — one a
  frame summons, or one that is hers alone, Garuda's Talons — and is held by the
  first when a link names any other; every Exalted-slot weapon names them.
  `wielder_names:` renames it in one frame's hands ("Valkyr Prime Talons").
- **THE BUILD'S ABILITY STRENGTH COMES WITH IT**, as the stats do: an EXALTED
  weapon's damage is its ability's taken at 100% (`WeaponBase::exalted`), so the
  frame that summons it scales it — at the strength its summoning cast
  snapshotted (docs/BUFFS.md §Cast, or assumed up). A typed `ability_strength` overrides it, as a ticked stat overrides a
  resolved one. The unbuilt Prototype resolves 100%, so no board row moves.
- The BOARD never records one: every ruler scores in the Prototype's hands.
- A share link does not carry the wielder yet (`SHARE_EXCLUDED_AXES`).

The linked Warframe contributes its seated Gladiator set cards to melee combo
critical chance, together with the weapon cards. Each member adds 10% per
combo tier above 1x, up to 60% per tier for all six.

## Companions

A companion weapon links a companion body or a weapon-scoped Prototype.
`data/companion_scopes.yaml` declares the legal carriers and default for each
weapon; [COMPANION_WEAPONS.md](COMPANION_WEAPONS.md) lists the boundaries.
The picker and the shared panel/simulation/search parser enforce the same set.
An explicit illegal host, foreign part, incompatible mod family or excessive
precept selection is refused.

`data/companions/` contains concrete bodies and scoped prototypes.
`data/companion_parts.yaml` supplies the modular families. A MOA selects model,
core, gyro and bracket; a Hound selects model, core, bracket and stabilizer.
Vulpaphyla and Predasites select mutagen and antigen. Every selected part belongs
to its family's slot; missing slots receive complete legal defaults. Gilding
selects the client gilded modifiers and grants one ordinary polarity, chosen
on the concrete body. Innate polarities come from the body and selected parts.
Mutagen resistances and inherited combinations remain unmodelled.

MOA parts with `ModifyBase` change the base before body mods multiply it.
Hound cores supply base attributes; bracket bonuses add to body-mod bonuses.
`data::companions::resolve` owns both formulas. Enhanced Vitality, Calculated
Redirection and Metal Fiber modify health, shield and armor at the seated rank.
Their native per-rank coefficient is 0.2273; the displayed +250% card rounds
the rank-10 coefficient 2.5003.

There are three companion Prototypes: Sentinel, MOA and Hound.
Each has fixed minimum base attributes from the unmodded rank-30 bodies and
gilded assemblies in its scope. It has no selectable assembly or gilding state;
body-stat mods multiply this fixed base. The source notes name the bodies and
assemblies that establish each minimum. Its mod pool is the intersection of
the represented bodies' compatible groups, and its innate polarities are their
common multiset. Helios is a concrete body; both Deconstructors default to
ordinary Helios and can also select Helios Prime. General ranged companion
weapons default to the Sentinel Prototype; MOA is an optional compatible host.
The retired generic host id resolves to Sentinel and saved presets migrate
without changing their ids.

A body has ten general mod slots, no Exilus or Arcane slot, and reactor capacity
under the reader's Forma rules. Model-specific precepts stay with their compatible
body; MOAs can seat any two MOA precepts. Hounds can seat one Audit, one Denial and
one Prospectus. Mod variants and each Link/body-stat pair are mutually exclusive.
Fired Up's per-hit Heat affects the carried weapon, and Contagious Bond spreads
active standard statuses (`0..12`) to enemies within `1.5 × (rank + 1)` m on a
companion kill (transferring `min(100, floor(count × 0.083300002 × (rank + 1) + 0.5))`
stacks per status type, pooling mean DoT bases across active DoTs, preserving
Heat Inherit on already-burning recipients, and chaining across multi-hop kills);
unsupported utility, owner links and precept AI are disclosed separately from
computed body stats.

The saved weapon link keeps `{frame, preset}`; its request resolves to
`{companion, assembly, gilded, gild_polarity, mods}`. Even an unmodded concrete
body sends its identity. Missing assembly/gilding fields preserve old presets:
parts default legally and gilding defaults on. Assembly and gilding are part of
public-library build identity; public modular builds must be gilded. A board
ruler that does not carry a wielder uses the weapon's own scoped default.

The companion page's searchable Mod catalogue includes beast-claw cards without
equipping them on the body. Claws remain separate weapons with their own mod
pool and fixed breed/variant binding. Their automatic ordinary-action interval
is a family proxy, without a manual override or assumed speed-scaling rule.
The complete AI cycle is uncalibrated. Movement, companion survival events,
precept timelines and the owner's Warframe link are not simulated. Hunter
Synergy, Mecha Overdrive and Tandem Bond require those linked actors and events.

## Adding a frame

`python scripts/wiki_warframes.py --write` writes every frame in
`data/frames.yaml` that has no file yet, and each missing ability card, from
`Module:Warframes/data` and `Module:Ability/data` (cached under `vendor/wiki/`;
`--refresh` fetches again), with the cards' zh names from DE's export. It never
rewrites a file that exists, so the steps below are how a generated frame
becomes a modelled one. The Necramechs and the Helminth are not builder frames;
Sirius and Orion are two, each with its own build.

The wiki's `Aura` polarity is Omni's: W`Polarity` lists it as "Any - O (Any
polarity except Umbra)", innate on Dante, Jade and Protea. A frame file spells
it `omni`.

1. `data/warframes/<id>.yaml`: rank-30 `health` and `shield`, the innate
   `polarities`, `aura_polarity`, `passive`, and the four ability ids.
2. Its four abilities' `stats:` in `data/warframe_abilities/` — the subsumable
   one is already there without numbers.
3. Its augments into `data/warframe_mods/` with `augments: <ability>`.
4. `python scripts/gen_assets.py --write`, then the zh names
   (`scripts/de_i18n.py fill --section warframe_mods`), then
   `python scripts/fetch_images.py`.

## Arcanes triggered by weapon damage

- **Arcane Pistoleer** uses `AmmoEfficiencyOnPistolHeadshot` and
  `OnPistolWeakPointKillNoJetPistolCondition`. A direct pistol kill on
  a weak point of at least 1.5× rolls 10% per rank step, from 10% to
  60%. The excluded source type is marked `excludes_pistoleer`. The
  12 s window cannot trigger again while active. Its SET_MAX 0 applies
  to ammo consumption and leaves the magazine and reserve unchanged.
- **Arcane Excision** uses `HealthRegenOnAbilitySlash`. A Slash component
  on an exalted weapon hit grants six seconds of regeneration, including
  when no Bleed is rolled. The native rank step is 0.02 of maximum
  health each second. R83 `regen.json` uses float32 rate, frame delta and
  fractional carry. At rank five, a 100-health frame with room to heal
  restores 71 whole units over six seconds at 60 Hz. The fight shares
  the carry with finisher regeneration and apportions simultaneous healing
  by rate. The report records the ability share in
  `incoming_damage.ability_health_restored`.
