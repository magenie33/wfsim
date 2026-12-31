# wfsim — Damage Mechanics Reference

This document records **how every number is actually computed**: elemental
combination, damage modifiers, critical hits, status/procs, armor and shields,
faction resistances, and time-based effects.

It is the authoritative specification the `engine/` crate implements. The engine
and this document must agree; when they disagree, a golden test decides which is
wrong (see [`CORE.md`](CORE.md) §2, §5).

## Conventions

Every mechanic below is recorded with a fixed structure:

- **Definition** — what the mechanic is, in one or two sentences.
- **Formula** — the exact math, with variables defined.
- **Source** — where it comes from: `wiki`, `datamine`, or `measured`
  (in-game Simulacrum). Per [`CORE.md`](CORE.md) §4 (principle 4), every rule in
  code must carry a comment pointing back to its source here.
- **Status** — `unverified` (transcribed, not yet checked against measurement),
  `verified` (a golden test confirms it), or `disputed` (sources disagree).

> ⚠️ Everything below starts as **`unverified`** and is a working transcription.
> Nothing here is "correct" until a golden test in `tests/golden/` confirms it
> against in-game measurement. Do not treat this file as ground truth yet.

Notation: `IPS` = Impact / Puncture / Slash (the physical types). `⊕` denotes
elemental combination. All percentages are expressed as fractions unless noted.

---

## 1. Damage types

**Definition.** Every hit is a vector over damage types, not a scalar.

- **Physical:** Impact, Puncture, Slash.
- **Primary elemental:** Cold, Electricity, Heat, Toxin.
- **Secondary (combined) elemental:** Blast (Heat⊕Cold), Corrosive (Electricity⊕Toxin),
  Gas (Heat⊕Toxin), Magnetic (Cold⊕Electricity), Radiation (Heat⊕Electricity),
  Viral (Cold⊕Toxin).
- **Special:** Void, Tau (context-specific; enumerate as encountered);
  **True** (wiki `Damage/True_Damage`) and **Cinematic**
  (`DT_CINEMATIC_DAMAGE`, wiki `Damage/Cinematic_Damage`) — functional
  twins: hidden, no faction modifiers, bypass **armor** DR only (never
  other DR sources), unaffected by physical/elemental bonuses, no procs,
  excluded from Sentient adaptation. Distinct internal types with **disjoint
  sources**: True = Finisher attacks, many Warframe abilities, Basmu's
  pulse (never moddable onto weapons); Cinematic = Bleed ticks only.
  Keep them separate — finisher-damage effects touch neither Bleed nor
  Cinematic. (Community formerly called Cinematic "Finishing Damage".)

**Source:** wiki. **Status:** unverified.

---

## 2. Mod resolution (pipeline layer [1])

Weapon-declared `physical_mods` multiplies physical MOD bonuses, including riven
lines, before physical components are built. Each component floors at zero;
the multiplier does not change the base total used by elemental mods. Its
physical-type stat grants use the shared resolver (MELEE §2, physical-mod
passives). Coda Motovore compares the normal attack's unrounded float32
Impact, Puncture and Slash fractions after valence and sixfold physical mods.
Slash wins any tie for first place, then Puncture wins a tie with Impact.
Source: U45 `InfLichMeleeHammer.lua` PROTO 0 and M131 panel measurements.

**Definition.** Collect every active bonus and sort each into the correct
*multiplicative bucket*. Bonuses of the same bucket add together; buckets
multiply against each other.

**Buckets (draft — to be confirmed):** base damage, per-element, multishot,
critical chance, critical damage, status chance, status duration, fire rate,
faction damage, plus conditional buckets (combo, arcanes, weapon-specific).

**Formula (shape).**
```
final_stat = base * (1 + Σ bonuses_in_bucket_A) * (1 + Σ bonuses_in_bucket_B) * …
```
The hard part is **which bonuses share a bucket** vs form an independent
multiplier. Getting this wrong changes results substantially. Examples where the
distinction matters (see [`GLOSSARY.md`](GLOSSARY.md)):
- **Crit chance:** flat crit chance (additive absolute) vs crit chance multiplier.
- **Fire rate:** fire-rate mod bonus (one additive bucket) vs an independent
  fire-rate multiplier (e.g. Dual Toxocyst Frenzy "+150%" is really ×2.5 applied
  on its own):
  `effective_fire_rate = base × (1 + Σ mod_bonuses) × Π multipliers`.

Audited native base/semi profiles keep two rate bounds separate. With the
default weapon override and a configured input of at least 3 RPM, the weapon
query floors its result at 3 RPM. The state getter independently floors that
result at 1 RPM before float32 multiplication by 1/60. The resulting ordinary
3-RPM interval is float32 19.999998 seconds. Positive runtime overrides and
scalar queries with input 1 are different branches; their complete lifecycle
is not inferred. `RefireRule::weapon_rate` retains the configured rate and
applies the default branch after static and live bonuses join their raw bucket.
Semi-auto wait limits, explicit bypasses and fixed assumed intervals remain
separate. Other rate rules retain a numerical positive guard.

The reload denominator is at least float32(0.01); its independently modified
reload-time numerator is separate. Generic weapon charge uses a minimum
float32(0.1) for the selected speed query. An optional Charge Rate query
replaces that query; it does not multiply another tenfold limit into it.
The draw's raw scalar is retained for live bonuses rather than reconstructed
from the separately bounded absolute refire rate. Burst intershot speed uses
its scalar query with a minimum of 1, independently of the between-pull timer.
Projectile initial speed retains at least float32(base initial speed * 0.1).

These branches do not establish complete animation, trajectory or
action-acceptance timing. Nock, mode-transition and complete-cast proxies
retain their own numerical guard where unverified. Heavy charge keeps its
explicit limitation. Raw negative bonuses remain available for later buffs to
offset them; a numerical guard is not an inferred game-speed cap.

**Mod capacity & polarity** (wiki `Polarity`; `engine::rules::capacity`). Capacity =
weapon rank (max 30), doubled by an Orokin Catalyst (60). Slot drain:
**matching polarity −50% rounded UP** (11 → 6); **mismatched +25% rounded
half-UP** (11 → 14; measured 2026-07-26: 10 → 12.5 → 13); unpolarized = full drain. Aura/Stance slots
instead scale the capacity BONUS they grant (×2 matched, −20%
mismatched) — melee-relevant later. Forma adds/changes one slot polarity
at rank 30 (resets rank). An over-capacity loadout is an impossible
combination → hard error. The weapon data's `polarities` /
`exilus_polarity` fields (from the wiki data module) are the source of a
weapon's innate layout.

**The condition_overload (CO) bucket** (wiki
`Condition_Overload_(Mechanic)` — community-documented, bug-riddled but
stable for years). Bonuses of the form "+X% per Status Type on the
target": the melee CO mod, Galvanized Aptitude/Shot/Savvy, Secondary
Shiver, Cedo, and the Incarnon "Carnage Reign / Fatal Affliction"
family (DT: +33%).
- **Counting**: distinct status TYPES present (not stacks) — every
  damage-type proc counts (incl. Void/Tau) plus the hidden Lifted /
  Knockdown (mutually exclusive) / Microwave.
- **All CO sources stack additively with each other** in one bracket.
- **Direct damage only**: hitscan, projectiles, beams, direct hits of
  explosions, and **hitscan ricochets** benefit; radial/AoE components
  and non-directly-hit targets do not (instance classes again).
- **Two stacking behaviors vs other damage bonuses** (per attack,
  catalogued): "Multiplying" (rare, mostly projectiles — a true separate
  multiplier) vs "Adding" (common): `final = base × [(dmg bonuses ×
  other mults) + CO]` — the CO chunk additively joins the base-damage
  bracket and **ignores** final multipliers (falloff, Eclipse-type) and
  **Incarnon Evolution base-damage increases**.
- Worked entry for Dual Toxocyst Incarnon (official catalog): behavior
  Adding, CO base = 75 even with Carnage Reign's 135 panel — the perk's
  own +60 is excluded from its own CO term (effective 56% per type
  relative to the boosted panel).

**The Incarnon base-stat layer.** Evolution effects phrased "Increase Base
X" modify the weapon's BASE stat before all mods: `flat_base_damage` adds
to the base total **distributed pro-rata across the damage vector**
(Dual Toxocyst 75 → 135 keeps the 10/80/10 split — equivalent to scaling
the vector ×1.8), and therefore flows into DoT ModdedBase;
`flat_base_crit_chance` adds percentage points to base CC before
crit-chance mods (same layer as Critical Parallel's flat CD).

**Mod order matters.** Mods are an **ordered list**, not a set — elemental
combination (§3) depends on the order. An Effect can inject a modifier at a
defined position (Frenzy appends "+100% Toxin" at the **end** of the order).

**Ammo efficiency.** `shots_per_ammo = 1 / (1 - e)`; sources add (except
Energized Munitions, multiplicative) and the combined stat is capped at 75%.
A free shot is **infinite ammo**, its own state, which the cap does not reach.

**Mod restrictions & conditional-buff activation** (`build::loadout::resolve`).
- **`requires: <trait>`** (ModDef): a mod whose required weapon trait
  (`WeaponBase.traits`, e.g. `semi_auto`/`beam`) is absent is INERT — all its
  effects/locks are skipped. Calc-layer, NOT an equip gate. Declared only when a
  general effect would otherwise be misapplied (Semi-Pistol Cannonade needs
  `semi_auto`); self-gating effects (beam range) declare nothing.
- **`disables: [stat]`**: a mod that LOCKS a stat (Pistol/Primary Acuity →
  multishot, the Cannonades → fire_rate) pins it at the WEAPON'S DEFAULT.
  "Equipping this mod will set weapon's `<stat>` to its default ignoring other
  bonuses, **even negative effects**" (wiki, both families) — so it is not a
  mod-bucket cleanup: the mod bucket, the conditional stacks, an evolution's
  permanent bonus, an arcane's live stacks and the weapon's own Frenzy passive
  all go. `resolve` handles what it can see and states the lock on
  `ResolvedPanel::locked`; the sim reads it back through `FightParams::locks()`
  for the live sources it owns. See MEASUREMENTS M30.
- **Conditional buffs** (`ModEffect::CondBuff`): triggered-buff mods whose
  trigger isn't event-modeled (on_ability_cast / on_reload / on_hit / …)
  contribute their assumed-max total (per_stack × max_stacks) ONLY under
  `StackPolicy::AssumedMax` (the panel/optimizer's optimistic 100%-uptime view);
  the emergent sim leaves them to the timeline. The `configured` policy (per-buff
  stacks/uptime — a future "test build") will sit between the two (BUFFS.md).

**Physical (IPS) damage mods vs elemental mods — DIFFERENT math** (wiki
`Damage/Calculation`; engine `build::loadout::resolve`). A physical mod (+X%
Impact/Puncture/Slash, e.g. Rupture) scales the BASE of THAT physical type and
is a SEPARATE multiplier, multiplicative with base damage, and NEVER enters the
elemental hierarchy:
```
type_final = base_of_type × (1 + Σ physical_mods_for_type) × (1 + Σ base_damage)
```
An elemental mod instead adds `modified_base × Σ` of that element and combines
via the hierarchy (§3). Two consequences: a physical mod does NOTHING to a type
the weapon lacks (base 0 → 0), and it never forms a combined element. Worked
(30 base Impact, +120% Impact, +90% Serration): `30 × 2.2 × 1.9 = 125.4`
(before per-type quantization, which rounds the `30 × 2.2` step). Modeled as
`ModEffect::Physical(type, v)` — data kind `physical_damage_bonus` (the loader
also routes an `elemental_damage_bonus` with an IPS element here).

**Utility / indirect mod buckets** (`data/mods/pistol/`). The declarative pool records these kinds; each carries
the REAL mechanic even where the engine does not consume it yet (the loader
ignores unknown `kind`s, so the mod still loads). Wiki-sourced calc:
- **Faction damage** (`faction_damage_bonus`; Expel/Bane/Cleanse/Smite —
  wiki `Faction_Damage_Bonus`): regular **+30% at max** (×1.05/rank →
  ×1.30), **Primed +55%** (×1.55), same across weapon classes. It is its
  own MULTIPLICATIVE bucket, but **additive with every other faction-bonus
  source** (Bane and Roar share one bracket): `… × (1 + Σ faction_bonuses)`.
  Worked (wiki): `100 × (1 + 1.65 Serration) × (1 + 0.30 Bane + 0.50 Roar)
  = 477`. Keyed by the enemy's **Faction**, strict match (Grineer mods do
  NOT hit Corrupted/Narmer Lancer), and **double-dips on DoT ticks** (the
  bonus is applied twice) — full treatment in §8 System A, including the
  distinction between `Sentient` and `TauSentient`.
- **Status duration** (`status_duration_bonus`): scales status-effect DoT
  **duration only** (→ more ticks, ~linear DoT total) and **slows Heat's
  armor-strip ramp** (+100% dur → 1 s steps); no effect on instant procs
  (§6). At −100% or below no duration status lands (§6).
- **Punch through** (`punch_through_bonus`, **meters** — wiki `Punch_Through`):
  pierces enemies/geometry up to the meter budget; each pierced target
  subtracts remaining potential; **every pierced target takes FULL damage**
  (no per-hit loss). Hitscan pierces instantly; single-target sim = no-op
  (§7). *Engine: not modeled yet.*
- **Magazine capacity** (`magazine_capacity_bonus`): +% of the BASE magazine
  (additive bucket, rounded to the nearest whole round: a one-round Tonkor
  under Primed Magazine Warp holds 2; never below 1); feeds reload cadence /
  sustain (§9), not per-hit damage. Bows keep one nocked arrow regardless of
  magazine bonuses; crossbows use the ordinary magazine rule. Incarnon charge
  pools retain their fixed capacities. [DE Update 38.5](https://www.warframe.com/en/patch-notes/pc/38-5-0)
  states that bows cannot have their magazine increased.
- **Zoom** (`zoom_bonus`): pistol zoom is pure FOV — **no damage** (unlike
  sniper zoom's additive headshot-damage bonus). Correctly a no-op.
- **Ammo mutation / conversion**: converts the other class's packs at its
  share of this weapon's Ammo Pickup (§"THE AMMO ECONOMY"). No damage of its
  own, and worth nothing while the reserve is infinite.
- **Accuracy / recoil / on-equip handling**: aim inputs for the future
  shooter model (recoil is already an `Indirect` bucket, §data::mods); no
  theoretical-DPS effect (Magnum Force −55% accuracy downside, Reflex Draw
  on-equip, …).

**Source:** wiki + measured. **Status:** unverified. **High-risk** (CORE.md §3).

---

## 3. Elemental combination (pipeline layer [2])

**Definition.** Primary elements combine into secondary elements based on the
**order mods appear in the configuration**, not a fixed priority.

**The hierarchy algorithm** (wiki `Damage` §Modding / §Load Order — the
authoritative rules):
1. **Hierarchy = mod layout order**, top-left slot first → bottom-right
   last. Adjacent-in-hierarchy uncombined primaries merge pairwise into
   secondaries.
2. **Innate weapon elements come LAST** in the hierarchy — not first.
   Exception: Kuva/Tenet weapons with two
   innate elements (weapon + progenitor): whichever comes first in
   **HCET order (Heat > Cold > Electricity > Toxin)** sits second-to-last,
   the other last.
3. **An innate element is pulled FORWARD** if any equipped mod shares its
   element: it adopts that mod's position (e.g. Stormbringer in slot 1
   moves Amprex's innate Electricity to first).
4. **Multiple mods of one element**: the FIRST placement establishes the
   element's position; later same-element mods just add damage there.
5. The innate element joins a combination established earlier in the
   hierarchy, or combines with the last uncombined mod element.
6. **Rivens with two elements**: the LAST-listed stat gets hierarchy
   priority (combines with mods higher up); the first-listed combines
   lower; with no other elemental mods the two combine with each other.
   Implemented by pushing a mod's own elements in REVERSE of its card
   order; only a riven carries two, so it reaches nothing else. Verified
   against an in-game reading — MEASUREMENTS **M31**.
7. **Innate secondary elements** (Ogris Blast, Nukor Radiation, ...) are
   permanent and never combine; mod primaries combine independently
   alongside; a Kuva/Tenet progenitor element does NOT fold into an
   innate secondary. Likewise combined-element MODS (Magnetic Might
   family) add their secondary directly, outside the primary hierarchy —
   so their SLOT decides nothing. **That last half is contradicted by one
   in-game reading** (M31): moving a Magnetic Strafe past a Cold mod
   changed which elements paired, which nothing here allows. The rival
   model is that a combined element sits in the hierarchy and FLUSHES the
   pending primary above it. Unverified, not implemented; M31 states the
   three-mod experiment that decides it.
8. Elements **injected by a buff** enter at their defined position —
   Frenzy's "+100% Toxin" appends at the END of the mod order, additive
   with Toxin mods, joining an existing Toxin-bearing combination if one
   formed (wiki, Dual Toxocyst). Neurotoxin's "+70% Toxin" joins the same
   injection (M111). It is a BUFF's element: the fight resolves the hit
   with and without it (`ResolvedPanel::resting`) and each shot takes the
   one Frenzy's clock says, and a DoT reads it per tick (`element_at`).
   A Violet Archon Shard's Primary Electricity enters the same way, after
   any buff's, on every hit (docs/BUFFS.md §What the Warframe brings).
   A companion's **Fired Up** pile enters last of all: +5% Heat a landed hit
   (rank 5), 20 hits to its +100% ceiling, emptied by 5 s with no hit
   (W`Fired_Up`). The wiki says the Heat "will combine with elements on the
   weapon" and gives no order; **after every element on the weapon,
   pooling into a Heat mod's position, is the owner's rule pending an
   in-game reading** (MEASUREMENTS §The queue). So a bare Verglas reads
   Blast, behind Stormbringer it reads Magnetic and pure Heat, and beside
   Hellfire one Blast with the pile in it. The fight resolves the hit at
   every count (`ResolvedPanel::per_hit_element`) and each shot takes the
   one its pile has reached at its start; the explosion beside the hit takes
   it too, and a Heat DoT reads it per tick (`element_at`).

Worked example (Load Order): Prova/Lecta (innate Electricity) + Cold(1)
Toxin(2) Heat(3) → Cold+Toxin = **Viral**, then Heat pairs with the
innate-last Electricity = **Radiation**.

**Source:** wiki (Damage §Modding). **Status:** unverified. **High-risk** —
order dependence remains a top calibration target (CORE.md §3).

---

### Tau-physical coalescing

Added `Tau` elemental mods (`Sensate Rounds` / `Shell` / `Shot` / `Strike` /
`Claws` / `Barrel`) stay out of the primary elemental hierarchy and sit at the
tail of the weapon's coalescing order. When at least one physical (`Impact`,
`Puncture`, `Slash`) mod is equipped (or a damage-conversion mod sets physical
element priority, as on `Venari Claws` and `Venari Prime Claws`) and that
physical channel is strictly positive on the weapon, the first such physical
mod in slot order (`slot 0 -> slot 7`) absorbs the entire `Tau` channel into
its composite damage and status type (`TauImpact`, `TauPuncture`, or
`TauSlash`), invariant to where the `Sensate` mod is placed; any second
equipped physical mod remains pure physical, and without an equipped positive
physical mod `Tau` remains pure `Tau`.

`TauImpact`, `TauPuncture`, and `TauSlash` have `1.0x` neutral faction
multipliers across all enemy vulnerability columns and count alongside pure
`Tau` as four distinct status types (`8.0 s` base duration; `10 / 8 / 10`
normal stack caps, `4 / 4 / 4` on VIPs) for Condition Overload. `TauPuncture`
(`DamageLink`) redirects `15% + 5% × (stacks - 1)` per linked enemy (capped at
`80%` total across all linked enemies, scaled proportionally above `80%`) of
incoming unblocked player damage onto the linked targets. The player keeps
`1 − min(sum of shares, 0.8)` before personal mitigation. Each link copies
the incoming channel proportions, including scheduled status ticks. An
`incoming_hits` entry can supply relative weights in `damage_types`, e.g.
`{"impact":20,"puncture":20}` for equal shares of its `damage`. Omitting
the field retains the neutral TauPuncture channel.

The linked packet hits the torso without a hit proxy, bypasses head armor
and carries no critical tier, procs, Xata's Whisper, Toxic Lash or Secondary
Irradiate. Roar applies once. The recipient's resistances, armor and Viral
apply before rounding each pool sum half up. Toxin bypasses shields and
Cinematic ignores armor. Non-Toxin damage cannot overflow a shield break
or leak through the ensuing 0.1 s gate. Source: U45 `BaseDamageLinkProc`,
`VipDamageLinkProc` and `LotusDamageController::ApplyDamage` (issue #65).

### Melee Influence

Each victim spreads to other enemies within 20 m at max rank, measured
between simulation positions in three dimensions, with no sight check.
Only procced elemental channels carry direct damage. Condition Overload
and the original body part apply once, faction applies twice on the spread
and three times on its DoT. The script packet has no hit proxy and follows
the same shield-gate rule as a link. Source: `SpreadStatusOnCondition.lua`
and [M74](measurements/M74-melee-influence-attribution.md).

### Target-selected elemental damage

Sentient Incision adds `ModifiedBase × rank bonus` to the finished attack
vector, outside the elemental hierarchy. Its explicit damage-column map lives
in the mod's YAML; it is not an argmax over damage vulnerabilities. The enemy's
`FactionDamageOverride ?? Faction` selects the map entry, independently of the
combat faction used by Bane. While the struck body has Overguard, the bonus
selects Corrosive. Each contact reads that body's current pools, including
follow-through contacts and repeated hits. An element chosen for a contact
stays on that instance when damage spills through a broken pool.

The added component participates in direct damage and status weighting, and
its status effects use the ordinary Melee Influence path. It does not increase
ModifiedBase or the corresponding element's DoT bracket. Slam components do
not receive it. For target columns without a named binding, the live resistance column selects
the most vulnerable of the thirteen ordinary types. Ties use the last type in
native order (AbilitiesLib.GetElementalWeakness). AdaptiveDamageMod writes its
damage percentage to the victim packet. Toxic Lash and Xata rebuild their
elemental brackets from weapon attack data before that callback. See the
[Extra Hit accounting](EXTRA_HIT.md).

Source: [Sentient Incision](https://wiki.warframe.com/w/Sentient_Incision),
Stats, Notes and Bugs. Status: unverified. ModifiedBase sizing, additive
same-element stacking and the contact-time Overguard choice follow the
ordinary elemental-bonus pipeline; the measurement queue records the cases
that still need an in-game reading.

### Continuous ammo cost — the 0.5 rule does NOT reach a charge pool

Continuous weapons "consume 0.5 ammo per tick of damage", and the patch note
the wiki quotes says it plainly: "To help with ammo economy, Beam Weapons
consume 0.5 ammo per trace — unless they are Flamethrowers." Chained beams
consume nothing extra.

`ammo_cost` is spent per shot or continuous damage tick, after ammo efficiency.
Primary calibration reads positive native `ammoRequirement` values; a scripted
zero requirement does not establish the final resource debit. Such entries retain
their declared convention and an explicit limitation. Incremented pellet stages
retain their declared spool cost. The resource receipt is in `DATA_SOURCES.md`.

**A charge pool is not ammo, and spends 1 per tick**. The Torid page had already put the Incarnon outside the
ammo economy — "instead of drawing ammunition from its reserves, the Torid's
Incarnon Form uses a separate 'magazine'", and it "is not affected by Ammo
Efficiency" — and the 0.5 rule exists to help that economy, so it stops at the
boundary. 170 charges is therefore 170 ticks, which is what
`pseudo_reload.magazine` states.

That was worth checking rather than assuming: doubling the window to 340 over
a 60 s run took DPS 3634 → 3919 (**+7.8%**) and transforms 4 → 2, because a
longer window spends proportionally less time in the two transitions. The
number we ship is the measured one.

**The ammo-pool half is now IMPLEMENTED**. It stopped being
unreachable the moment the Larkspur Prime and Verglas Prime joined the roster:
both are beams with real magazines, and the Larkspur page states its own
numbers — "0.5 per primary tick" against "Alt-fire consumes 10 ammo per shot".
`attack.ammo_cost` is read at last, and it multiplies the MAGAZINE spend, so it
changes reload cadence even where the reserve is infinite. See MEASUREMENTS
**M18(b)** for what it moved and what would confirm it.

---

### Slash on critical (Hunter Munitions / Internal Bleeding)

A CRITICAL hit rolls its own chance to apply a Slash status. The roll is
**independent**: wiki, "not affected by the weapon's Status Chance, or damage
type distribution, besides being indirectly affected by its Critical Chance".
It is per PELLET, and a weapon with no Slash anywhere in its vector still gets
one — that is the entire mod.

Modeled by pushing `Slash` onto that pellet's proc list, next to whatever the
status roll produced, rather than applying a bleed directly. That is what
makes the damage right by construction: a Slash proc is already
`0.35 x ModdedBase` per tick, armour ignored, scaled by **the proccing hit's**
crit and body-part multipliers, and lengthened by status-duration mods. So the
wiki's "Headshots, orange and red Critical Hits will greatly increase the
damage dealt" and Hunter Track's longer bleed both follow from the existing
bleed, with nothing restated.

It never fires on a non-crit, and a Slash-immune target is skipped before the
roll rather than after.

**Every DoT has a PARENT** — that is the design this follows, in the game and
in the engine. A bleed is not an independent damage source: it belongs to the
hit that caused it and reads that hit's multipliers off a provenance snapshot.
So "a critical hit's privilege" is the whole description of Hunter Munitions:
the TRIGGER changed from a status roll to a crit, and nothing else did.

That is verified, not asserted. `a_hunter_munitions_bleed_is_indistinguishable_from_any_other_slash`
runs the mod's bleed against a FORCED Slash proc under identical conditions —
plain, a 3x crit multiplier, a 3x body part, a tier-2 red crit, 1.9x status
duration, 1.5x status damage, and a Vigilante-promoted parent — and the two
agree in all seven. They agree to ~0.06% rather than exactly, and that gap is
not mechanical: the mod's roll consumes an RNG draw per pellet, so the builds
walk different random streams. It shrinks with runs (1.6% at 200, 0.06% at
6000), which is what sampling noise does and a real difference does not.

**Internal Bleeding / Hemorrhage is the same mechanic with a different
trigger** — an Impact status instead of a crit — and it has always fed the
same per-pellet proc list, so it has always had the same parent
(`an_internal_bleeding_bleed_is_indistinguishable_from_any_other_slash`).

Each direct hit, radial contact, chain link and pierced victim owns a packet.
Hunter Munitions rolls once for a positive crit tier, independently of
ordinary and forced Slash. Internal Bleeding and Hemorrhage then test for
Impact (PT_KNOCKBACK) and absence of Slash. Stagger and big stagger do not
qualify. Multiple Impact stacks still give one draw. A Slash already present
skips that draw. The chance doubles strictly below 2.5 live shots per second.

That exclusion reproduces a number the wiki publishes. On a shot that both
crits and applies an Impact status the Slash chance is 54.5% at fire rate
>= 2.5 and 79% below it — the union `1 - (1-0.30)(1-0.35)` and
`1 - (1-0.30)(1-0.70)`. The engine hits both from the two rolls
(`hunter_munitions_and_internal_bleeding_union_to_the_wikis_numbers`), which
is what shows the exclusion is modeled as an exclusion rather than as a second
bleed quietly going missing.

**Which attack parts roll it.** Hunter Munitions rolls on every SHOT instance
that crits — the direct hit and, off its own crit roll, the explosion. It does
NOT roll on lingering-FIELD ticks. That is a deliberate omission, not an
oversight: a field ticking several times a second would mint bleeds at a rate
nothing in the sources supports, and no source says whether it should. The
Vigilante promotion, which only raises a crit that already happened, does
reach all three.

**Status:** the mechanic is wiki-sourced; the resulting DPS is not measured.
On a 5-mod crit Torid vs a Thrax Centurion @9999 Steel Path it is worth
+20.5% DPS (21,092 -> 25,414), which is the shape expected of an
armour-bypassing bleed on a 64%-crit build — but it wants a measurement.

---

## 4. Per-hit damage vector (pipeline layer [3])

**Definition.** After mods and elements, a single projectile has a concrete
damage vector `{Impact, Puncture, Slash, Cold, …, Corrosive, …}`.

**Formula.** Output of §2 applied over the base IPS distribution, plus the
elements produced by §3. Multishot pellets each carry this vector (see §7).

**Source:** derived. **Status:** unverified.

---

## 5. Critical hits (pipeline layer [4])

**Definition.** Critical chance can exceed 100%, producing **tiered** crits.
Terminology per [`GLOSSARY.md`](GLOSSARY.md): **crit tier** (0 white / 1 yellow /
2 orange / 3+ red), **big crit** = tier ≥ 2.

**Two crit-chance buckets — do not conflate.** The word "+crit chance" hides two
different operations:
- **Crit chance multiplier** (e.g. Point Strike +150%) scales the base.
- **Flat crit chance** (e.g. Secondary Enervate +10/stack) adds absolute
  percentage points, not scaled by base.

**Effective crit chance (draft).**
```
effective_cc = base_cc × (1 + Σ crit_chance_multipliers) + Σ flat_crit_chance
```
The native attribute query preserves negative effective values. The ordinary
critical consumer returns tier0 without a draw when chance is nonpositive;
positive integral chances also consume no fractional draw. A fractional
positive chance uses the native discrete LCG sample and inclusive comparison.
A supplied positive packet tier bypasses this roll. Scene stream installation
and special forced-critical consumers have separate bindings.
Crit chance is **location-independent** — headshots do not raise the roll
(ability exceptions like Covenant's ×4-on-headshot aside); the head only
multiplies the outcome (location ×3, and cd doubled in the tier formula
on a crit), so crits on the head carry a larger premium at unchanged rate.

**A perk can READ `effective_cc`, not just feed it** — Prelude of Might, the
Furis and Braton Incarnon Genesis tier-4 option: "With Critical Chance below
40%: Increase Base Critical Damage Multiplier by +3x" (50% and +3.0–3.4x on the
Braton family). The wiki attaches a note to that same row in both families:

> Condition is affected by the critical chance increase effect of Puncture
> status.

So the threshold is tested against the crit chance **the hit has**, not the one
the arsenal prints — the whole of `effective_cc`, a target-side source included.
Puncture's Weakened is +5% flat crit chance received per stack to +25% at five
(§6), which means a build under the line walks over it on its own procs and gets
the perk back as they expire. Puncture is simply the source the wiki bothered to
name: it is the only one that raises your crit chance without your own panel
moving.

Consequences worth stating, because they are what the model has to reproduce:
- The check is **per shot**, and the value is the weapon's — not a pellet's. A
  weak-point-only crit chance (Pistol Acuity) or a SET one (Gotva Prime) is a
  property of where a projectile landed, not of the weapon being asked about.
- "Below" is **strict**: exactly at the threshold the perk is off.
- On a two-form weapon it is resolved **per form**, which is the Furis's whole
  interaction — its base form is 70% Puncture and its Incarnon form is pure Heat
  at 26% crit, so the form that generates the stacks turns the perk off in the
  form that was carrying it (26% + 3 stacks = 41%), while the base form's own 5%
  never crosses the line.

Implemented in two halves, deliberately: `build::loadout::resolve` GRANTS it against
the panel (`ResolvedPanel::crit_mult_below_cc` records what it granted) and the
sim takes it back on any hit whose `effective_cc` has reached the threshold.
The panel test remains sound as a short-circuit because every live source is a
bonus — a build already over the line on the panel alone can never come back
under it.

**The CD bucket has three layers** (insertion points differ — official
wording never distinguishes them):
```
cd_total = (base_cd + Σ weapon_flat_cd)           ← Critical Parallel-type
           × (1 + Σ relative_cd_mods)             ← Vital Sense-type
           + Σ receiver_flat_cd                   ← Cold stacks / Frozen, from
                                                     the target's DebuffBar, last
```
(Evidence: §Quantization ordering for the first two layers' relative
positions; the Cold page's Kunai example `1.6 × 2.1 + 0.5` for the
receiver layer.) The receiver layer reaches no Area of Effect damage — an
explosion, a field: Cold "does not apply to Area of Effect damage" (wiki
`Damage/Cold_Damage`), measured on the Vectis Prime Incarnon's embed and
explosion and the Akarius Prime's explosion (M117). The first layer is quantized —
`quantize(base_cd + Σ weapon_flat_cd)`, see §Quantization below. The tier
and headshot formulas below consume `cd_total`.

**Tiers.** For `effective_cc` (wiki `Critical_Hit` §Critical Tiers):
- Guaranteed tier `t = floor(effective_cc)`.
- Chance of tier `t+1` = `effective_cc - floor(effective_cc)`.
- A tier-`k` hit multiplies damage by `1 + k*(cd - 1)`, where `cd` is the
  critical damage multiplier ("Critical Tier Multiplier").
- Colors: tier 1 yellow, tier 2 orange (= "big crit"), tier 3+ red; each tier
  above 3 adds an exclamation mark (up to three), the color stays red.
- Red crits carry no hidden bonus beyond the formula. The ordinary roll
  narrows its guaranteed integer component to a byte before its fractional
  increment; a preset tier uses its separate input. In the native critical
  consumer, subtraction, multiplication and addition are binary32, and the
  resulting factor is floored at zero. A positive-tier hit can be weaker
  than a noncritical hit when its final multiplier is below1.

**Quantization** (wiki `Critical_Hit` §Quantization). With F denoting a
separate binary32 operation:
```
index = int(F(F(clamp(base_cd, 0, 32) × 127.96875) + 0.5))
quantized_base_cd = F(F(index) × F(32/4095))
```
Nominal 0.5 becomes 0.5001221299171448; tier 2 then has factor
0.0002442598342895508. Order matters: **flat/absolute** CD bonuses (e.g.
Incarnon "Critical Parallel" +0.4) add into `base_cd` **before** quantization;
**relative** (%) mods (e.g. Vital Sense) multiply **after**. Required for
shot-by-shot parity with in-game numbers.

> **Decision: quantization is ALIVE and implemented.**
> Reasoning: (a) `Damage/Calculation` §Quantization gives the engineering
> rationale — it is a **network serialization scheme** (one total integer
> + per-type 1/32 multiples), which does not obsolete with better tech;
> (b) the U40 change (1/16 → 1/32) is a *refinement* of the mechanism,
> not a removal; (c) the effect is material (the 30/30/40 example deals
> 103.125 off a 100 panel — +3.1%, far beyond our matching tolerance).
> Implemented: `DamageVector::quantized_against(modded_base)` (per-hit
> vector, BEFORE crits/type-modifiers/faction multipliers — those
> multiply quantized values) and `rules::damage::quantize_base_crit_damage`
> (wired into the CD bucket in `build::loadout::resolve`; M117 matched it to
> the digit on three crits). The page's
> flagged "conflicting info" is a mathematical pseudo-conflict: for pure
> multipliers, `Round(v/s)·s·k ≡ Round(kv/ks)·ks` — the two descriptions
> differ only when elemental mods change the vector's composition.

**THE SCALE'S DENOMINATOR IS `ModdedBase`, NOT THE VECTOR'S TOTAL** (measured,
2026-08-23, M57). The page states it twice as formulas — `Scale = ModdedBase/32`
and `x = TypeValue/ModdedBase` — where ModdedBase is `base × (1 + damage mods)`
with elemental portions EXCLUDED. Elements are in the NUMERATOR only, which is
what makes the note above true: a non-elemental bonus scales numerator and
denominator alike and cancels, an elemental one does not.

It was the vector's own total here for months, and the paragraph above is the
one that should have caught it — *"the two descriptions differ only when
elemental mods change the vector's composition"* names the exact case, and the
only test on the function is the 30/30/40 example, which carries no mods at all
and therefore has `ModdedBase == total`. A Braton Prime with Infected Clip and
Hellfire tells them apart: base 35, Gas 63, and the wrong denominator snaps four
components to 33 units instead of 32 — **101.06 against a measured 98**. Four
builds were measured and the right denominator reproduces all four to the digit.

One visible consequence: a MONO-TYPE vector is not automatically lossless. It
is however many units of ModdedBase it happens to be, so a pure 63 Gas on a base
of 35 is 57.6 units and snaps to 58.

Related: per-shot **damage** quantization also exists and was changed from
1/16 to 1/32 steps in Update 40 (undocumented, per the wiki `Damage` patch
history). Exact mechanics not yet transcribed — same recorded-only status.

**A STATUS TICK'S ACCUMULATOR STARTS AT 1** (wiki `Damage/Calculation` §Damage
Over Time; measured, M58).

```
Unrounded Tick Damage = (Σ Sᵢ + 1) × C × M
```

`Sᵢ` is each stored damage seed (ModifiedBase with the applying hit's crit, body
part and faction in it), `C` is 0.5 for Heat / Electricity / Toxin / Gas and
0.35 for Slash, and `M` is the elemental, faction and status-damage bonuses.
`Dot::accumulator_unit` is the `1`.

Electricity and Gas retain a binary32 seed before their 0.5 coefficient.
Their reducer starts at binary32 1, adds each retained seed in visitation
order, then computes `max(1, f32(0.5 * accumulator))` before multiplying by
`f32(1 + own_element_percentage)`. The local minimum precedes recipient
mitigation. Status damage belongs to the stored seed query; it does not scale
the initial 1 in this reducer. `rules/status/radial.rs` binds the original
packet-context group and transfer vectors. Other DoT families retain their
separate measured policy.

- **Once per tick group** (U45-FLOOR-ROUNDING-DOT-BATCH-01). Toxin and
  Slash each have ten rotating buckets. Applications at one simulation
  instant share a bucket. The next occupied update advances one position
  modulo ten, reusing the timer phase of a still-active bucket. Within
  each bucket, source type, attack behavior, extra flag, weapon and
  instigator identify a packet. Hit part and duration stay on the stack.
  A firing group folds its live seeds before removing expired stacks.
  Staggered buckets can fire simultaneously and still pay separately.
  Stack caps and Condition Overload read statuses before grouping.
  Heat refreshes one burn and adds each seed to that burn.
- **Five statuses only.** Blast is not among them, and the capture confirms it
  independently — a detonation reads exactly `0.3 × base` at every tier.
- **One faction layer, not two.** The page's Toxin example is
  `(40 × 1.55 + 1) × 0.5 × 3.25 × 1.55`, with the `1` added between the seed's
  layer and `M`'s. So a Roar'd bleed is `f²` only in the limit where the seed
  dwarfs the 1. A FINAL multiplier (Eclipse) scales both and stays exact.
- **DoT ticks take no 1/32 quantization**, stated in the same section: "A proc
  is calculated from the attack's modded base damage rather than from the sum
  of its quantized damage-type values."
- **Electricity and Gas ticks land on a part of their own** (M100). On a head
  the whole tick, accumulator included, is multiplied by the headshot-damage
  brackets over a 1x base, acuity left out: wiki `Enemy_Body_Parts` §Notes,
  "always defaulting to the 1x multiplier, unaffected by acuity-like bonuses
  but affected by deadhead-like bonuses: … Electricity and Gas status procs".
  So a head hit's tick on the struck body is `S × 5.4 × 1.8` at +80%, where
  Heat, Toxin and Blast stop at `S × 5.4` (`lands_on_a_part`, `Dot::landing`).
  Each Electricity/Gas stack retains its applying hit's seed. The latest
  application selects the landing of the whole consolidated tick and its
  lethal weak-point flag: head/head/body gives 2834, body/head/head 5100 in
  M100's +80% headshot, +200% element setup. A later body application keeps
  the older head and critical seeds while changing the tick's landing.

It is worth 0.5 damage before multipliers — 2.9% of a tick on a base-35 rifle
and 0.25% on a base of 400, which is why it took a small gun to see.

**Critical headshots** (wiki `Critical_Hit` §Critical Headshots). A critical hit
on a head/weak-point location gets an **additional 2.0x** bonus on top of the
location multiplier and the crit damage multiplier, folded into the tier
formula by doubling `cd`:
```
headshot_crit_tier_mult = hs_mult × (1 + k*(2*cd - 1))
```
Exceptions:
- Locations with a **1x** multiplier get **no** critical-headshot bonus (even if
  the multiplier is later raised by buffs).
- **Corpus humanoids** (helmeted) take only the plain 3.0x headshot damage — no
  critical-headshot bonus.
- Some parts take location damage but no crit bonus at all (e.g. MOA "fanny
  pack": 3.0x, no crit interaction).
- Some weak points raise a hit's crit tier by one (Rogue Culverin's canisters,
  Scaldra backpacks, much of Techrot). Not modelled: an enemy that has one says
  so in its `unmodeled`.

**Where a pellet lands** is rolled **per pellet**, not per trigger pull: the
sim's `headshot_pct` is a per-pellet aim weight, because aiming at the head
does not put every pellet of a spread on it. It follows
that the Incarnon gauge charges per headshot *pellet* (multishot fills it
faster), on-headshot buffs trigger from any one pellet of a pull, and the
reported headshot rate is pellets/pellets. Mean headshot rate is identical
under either model; the per-pellet roll gives lower variance.

### The order inside one trigger pull

A volley leaves the muzzle at one instant and **does not settle at one
instant**. Measured (MEASUREMENTS M62):

1. A pellet resolves its own **explosion** before the next pellet's collision —
   `P1 direct, P1 blast, P2 direct, P2 blast`, not every collision and then
   every explosion.
2. **Every instance re-reads the target**, not every shot and not even every
   pellet: pellet 1's explosion already reads the stack pellet 1's collision
   left one instant earlier.
3. **An instance does not amplify itself.** Its own forced proc lands after it
   has been settled, so the first collision of a volley reads whatever was on
   the target before the trigger was pulled.

The measurement that pins all three is a Laetum forcing a Viral proc on both
halves of every pellet, into an unmitigated body: `200 / 1,200 / 450 / 1,500`,
which is the Viral ladder read at 0 / 1 / 2 / 3 stacks and is the only
assignment of those four numbers that has a stack count climbing.

It matters wherever a proc a volley applies changes what the rest of the volley
does — Viral and Disrupt amps, an armour strip, Condition Overload's type
count — which is most status builds. In the engine, `DebuffState::amps` is read
inside the stage loop for exactly this reason; `prune` stays once per pellet,
since the whole volley is at one instant and pruning again is a no-op.

### Gauge-fed attacks

`WeaponSpec::has_gauge` reads an entry's `gauge_form` or recharge meter.
`FormKind::is_adapter_form` identifies an Incarnon adapter; a gauge alone does
not imply an adapter or an evolution unlock.

A gauge with `single_shot: true` buys one alternate attack, then returns to
primary fire. The primary declares its cycle in `modes` with `cycle_with`
naming the alternate entry. Its two modes are primary-only and the full-charge
cycle. The gauge starts empty; every full gauge buys one shot. Each attack uses
its own damage, charge time, fire rate and ammunition cost. Changing attacks
preserves the ordinary magazine and grants no reload or reload-triggered buff.
The selected attack pays its draw before firing.

These modes declare their complete APL: reload when unable to fire, attempt the
alternate, then use the primary input. An earned alternate is executable only
with a full gauge; an unavailable action is skipped before testing its written
condition. A free alternate remains executable without a gauge, so an
unconditional rule for it outranks the primary until the list says otherwise.
Single-shot alternates do not add Incarnon transformation rules. A declared
primary fallback completes the list without another generated fallback.

Incarnon charge magazines instead last until their separate ammunition is
spent and retain their own transform/refill rules.

`ChargeOn` accepts weak-point hits, direct hits, kills, or weighted body and
weak-point hits. Multishot and punch-through contacts count separately.
Kill-fed gauges read a mark between attacks so primary-fire status kills can
charge them.

**Nunchasa** uses ten half-charge units: one per body contact and two per
weak-point contact. Primary-fire Blast hits contribute; death detonations and
Extra Hits do not. The full-charge arrow uses its own 1.5 s draw, 1,000 base
damage, 36% crit/status, 3.0x crit multiplier and 85 m/s speed, versus the
primary's 0.6 s draw, 400 base damage and 70 m/s speed. Its 2 m width and
infinite body punch through are independent of Firestorm. The projectile
forces one Cold proc: the page names Cold's status Freeze, distinct from the
ten-stack Frozen state. Its path applies one Cold proc per second for 10 s
from passage at each static body. Trails keep separate clocks.

**Status: unverified.** These values follow the
[Nunchasa page](https://wiki.warframe.com/w/Nunchasa); the proc count and trail
stacking need in-game confirmation.

### Independent procs

Status effects that come from a specific weapon rather than from the damage-type
draw (`data/debuffs/independent_procs.yaml`, wiki `Status_Effect` §"Independent
from Damage"). They never compete for the roll and never renormalise anyone
else's — and the ones flagged `counts_for_condition_overload` add a status
**type** while they hold.

A weapon declares them by id (`independent_procs: [lifted]`); the engine owns
the duration, the same way it owns every other proc's. Implemented so far:

- **Lifted**, 1 s — the Mausolon alt-fire's explosion. Its
  crowd control (the target is suspended) is not modelled and cannot be: this
  arena has no movement. What is modelled is the count.

**Microwave** refreshes one six-second status on direct and chained Nukor
contacts, independent of the ordinary status roll. Each recipient contributes
one additional type to Condition Overload starting on the following hit.
Ordinary Overguard permits the status. Full status immunity and explicit
Overguard Microwave immunity block it.

[Prototype Shock Coils](https://wiki.warframe.com/w/Prototype_Shock_Coils)
uses a separate Electricity roll per damage instance. Its 20% base chance
at every rank receives status chance bonuses. Combining Electricity with
another element changes the ordinary draw and leaves this roll available.

### Secondary hit and status callbacks

- Cascadia Flare counts each Heat application, up to 40 stacks on one
  refreshable ten-second timer. Linked damage and DoT ticks grant no stacks.
- Each Puncture on a surviving victim triggers Secondary Cryogenic at that
  victim's position. The source and every susceptible neighbor within 10–15 m
  receive 1/1/2/2/3/3 Cold stacks, independent of cover and distance falloff.
- Secondary Enervate reads the firing behavior at launch. Azima disc traces
  remain alternate fire after a mode change and grant no stacks.
- Uncharged Epitaph and Epitaph Prime contacts add four seconds before status
  duration scaling, including Hemorrhage bleeds. Their explosions force Cold
  and use ordinary duration. Onos power shots force Heat and big stagger,
  which supplies no Impact for Hemorrhage.
- Stormburst checks each victim after status application. Fresh Electricity
  qualifies immediately. Each stack grants 0.4 multishot for two seconds,
  up to three stacks.
- Dual Coda Torxica assists qualify through five seconds. A surviving hit
  on an infected host empowers it for ten seconds. Death transfers three
  spores from an empowered or unmarked host and one from an ordinary infected
  host. Concurrent transfers alternate among nearby uninfected recipients.

Melee **combo** raises effective crit chance/damage; interaction with tiers is a
high-risk area.

**Source:** wiki + measured. **Status:** unverified (flat-vs-multiplier
distinction, big-crit definition, tier and critical-headshot formulas sourced
from wiki; all need measurement). **High-risk** (CORE.md §3).

---

## 6. Status / procs (pipeline layer [5])

**Definition.** Each hit may inflict status effects; probability and which
element procs are weighted, not uniform.

**Rules** (wiki `Status_Effect` §Status Chance / §Damage Distribution /
§Forced Procs / §Multishot).
- **Per-projectile roll**: the listed status chance `SC` is the probability
  that **each pellet individually** procs (multishot multiplies
  opportunities, not the per-hit chance). Each enemy touched by one attack
  rolls separately.
- **Type is drawn only after a roll succeeds**, weighted by damage share of
  the hit's modded, **quantized** vector:
  `P(type) = quantized_damage_type / total_quantized_damage`.
  A component quantized to zero has no random draw weight; there is no
  minimum-one-quantum floor. Each attack part owns its composition, including
  projectile variants, stance multipliers, live elemental additions, spread
  targets and field ticks. The selected handler graph determines eligibility;
  the final immunity mask does not enter ordinary generation (N07A below).
  The unquantized vector remains the input to quantization and the ledger's
  breakdown; measured pre-quantization Extra Hit brackets also read it (M40).
  It is not a second source of status weights.
  [M130](measurements/M130-status-weights-before-quantization.md) records the
  Focus-controlled observations and their limits; no exact proc frequency was
  measured.
- **Ordinary generation (N07A)** uses binary32 packet chance and an inclusive
  chance test on every attempted unit, including guaranteed units. While
  local `p > 0`, draw native U24 and stop if `u > p`. On success, draw another
  U24, select a type and subtract float32 one from local `p`. Stored packet
  chance is unchanged. The first successful chance lazily evaluates weights;
  every success draws a type even when all weights are zero. Selection is
  with replacement. Byte counters saturate at 255. The packet bypass flag
  skips both the sampler and the origin check. NumHits does not scale the roll.
  `ordinary-proc-2026-10-28.json` pins 1895 original-client vectors, including
  all-immunity complete-return controls and nine late target117 query controls.
  These bound generation, rather than the subsequent handler applications.
- **ProcEvaluator weights (N07A)** sum selected positive binary32 damage
  components in native index order, then multiply by `WeightMultiplier`.
  `DamageTypes` combines explicit components with physical/base/compound/any
  selectors, adding a matching component once. A handler takes the maximum
  evaluator result from positive zero; an absent handler contributes zero.
  Total and cumulative weights fold in proc-id order, with selection at the
  first positive weight whose cumulative sum is at least `U24 × total`.
  The engine's scene adapter accepts an explicit handler selection. Unbound
  enemies retain the wiki eligibility fallback, excluding scene-immune types
  from that selection. This policy does not recover native installation or
  establish that a final immunity bit removes a handler. Void uses PT_RADIANT
  (13), followed by Tau and its three physical types (14 through 17).
- **Native upgrade indices** follow the R83 reflected table (`upgrade-ids.json`).
  The weak-point and non-weak-point chance queries use 370 and 369.
  Secondary Encumber reads 373. The extra draw operates on the selected
  status counters independently of the late chance additions.
- **Proc origin (R78)** uses 33 counters and 23 damage components. After
  selection, a candidate whose proc id equals the origin loses its entire
  count, including forced counts, if every evaluator rejects its own proc.
  The default graph applies this veto only to Blast and the three Tau physical
  types. There is no replacement draw. An empty list leaves the count intact. A
  fresh attack or Proliferation transfer has no origin (sentinel 33).
  Magnetic break has origin 10 and retains forced Electricity (5).
  A bypassed packet retains its counts. At a matched style-0 or keyed entry
  the separate merge check still suppresses same-origin payload addition and
  duration refresh. The uncapped style-2 append has no such merge check.
- **Stack pools are SHARED per target** (high-confidence model): the pool and its cap live on the target — 10 players'
  Magnetic procs compete for the same 10 slots, FIFO across all sources;
  effect magnitudes (armor strip %, shields amp) read the target's total
  count while payloads read each slot's own provenance. Evidence: the
  strip formulas use a single stack count; Hydroid's passive applies to
  Corrosive "from any source"; the UI shows one counter. Corollary: fast
  low-quality procs from teammates flush high-quality stacks out (FIFO
  is owner-blind). No explicit wiki sentence — verifiable in co-op.
- **Stack overflow is universally replace-oldest, FIFO by application
  time**: every capped stacking debuff (Stagger 5,
  Weakened 5, Corrosion 10, Confusion 10, Gas Cloud 10) replaces the
  stack with the EARLIEST application timestamp — remaining duration is
  irrelevant (a stack applied at t=1 with 10,000 s left is replaced
  before a t=2 stack with 1 s left). The Weakened page states this
  explicitly ("even if the oldest stack has a longer remaining
  duration"); generalized to all. Uncapped debuffs (Bleed, Poison, Tesla
  Chain) never overflow; Freeze's and Detonate's caps trigger state
  transitions instead (Frozen / detonation).
- **Status damage never procs status** (universal rule, confirmed
  by contradiction: Heat ticks proccing Heat would self-stack
  forever). No damage instance originating from a status effect — DoT
  ticks, Detonate bursts, Tesla Chain hits, Gas Clouds — ever rolls a
  status proc. Proc rolls happen only on weapon/ability source instances.
- **Forced procs** are guaranteed effects independent of both `SC` and the
  damage distribution, and occur **alongside** rolled procs ("not the same
  as 100% status chance"; DE-internal term, never shown in-game). They are
  **weapon-data attributes declared per attack part** (e.g. Astilla:
  direct hit forces Impact; the radial part does not). Evensong clears Weakened on each quick or charged direct
  hit and each charged explosion, then fills the new cap. Normal and VIP
  targets receive 7 and 5 stacks respectively, or 5 and 3 while Overguard
  blocks cap bonuses. A kill grants the wielder and allies within 50 m
  +35% multishot for 30 seconds. Further kills refresh the duration.
- Per-hit proc set = `forced_list + N typed draws`, where N follows the
  ordinary loop above. The statistical approximation for average procs per
  trigger pull is `Multishot × (forced_count + SC)` (official formula).
  Example (Astilla-like, forced Impact on direct, impact share `w`,
  `SC ≤ 1`): P(1 Stagger stack) = `1 − SC·w`, P(2 stacks) = `SC·w`,
  P(1 stack + another proc type) = `SC·(1−w)`; the explosion instance
  rolls independently with its own vector.
- **Final status immunity** filters applications after generation. It does
  not renormalize weights or erase raw counters (N07A). Missing handlers are
  distinct from final immunity. Landed-status buffs, records and Melee
  Influence use the application filter; Primary Debilitate reads raw presence.
  M87 confirms Radiation cannot land, without measuring its generated weight.
- **Independent procs** exist outside the damage-type system (Knockdown,
  Lifted, Ragdoll, Stun, Sleep, Silence, Slow, Disarmed, Big Stagger,
  Microwave — see `data/debuffs/independent_procs.yaml`); Knockdown /
  Lifted / Microwave count toward Condition Overload's status-type count.
  ⚠️ Generic Stagger (PT_STAGGERED) ≠ Impact's Stagger (PT_KNOCKBACK).
- **GunCO family = ONE machinery** (wiki `Condition_Overload_(Mechanic)`): every source contributes `rate × target-counter` into
  ONE shared bracket — computed on the ORIGINAL base (evolution flat
  damage excluded, the `co_base_fraction`), combined per the weapon's
  CoBehavior class (additive-with-base-damage / independent / inert),
  direct hits only, and all sources ADDITIVE with each other. Sources
  differ only in their counter: Condition Overload (Galvanized Shot,
  Carnage Reign innate) counts distinct status TYPES on the target;
  Secondary Shiver counts Cold STACKS (Frozen counts as the full 10).
  `engine::fight` folds them through one `gunco_sources` list.
- **Negative-duration per-type detail** (outdated-flagged wiki table):
  no-delay DoTs still land their t=0 tick (Tesla Chain "occurs"), Heat's
  panic animation plays flameless, Blast expiry damage occurs with the
  explosion only on a killing trigger — consistent with duration→0
  semantics rather than blanket nullification.
- **Status-damage bucket, official semantics**: additive within the
  bucket (Emerald shard + Elementalist add), multiplicative against
  other buckets; **type-scoped members exist** (Ash passive = Slash
  status only, Emerald shard = Toxin only, Conductive Sphere =
  Electricity only) — the bucket carries an optional damage-type scope.
- **Continuous weapons** proc as if their multishot pellets were real
  (merged beam visuals notwithstanding) — multishot boosts status
  opportunities normally.
- **Status Chance Vulnerability** (the proc of Tau damage, M122 and wiki
  `Damage/Tau_Damage`): each stack multiplies the status chance the body
  receives by `1 + 0.10 × stacks`, ten at most, 8 s each on its own clock,
  the eleventh replacing the oldest. Every rolled chance aimed at the body
  takes it, a forced proc does not, and the hit that lands a stack rolls
  without it (`DebuffState::received_proc_chance`). The scene selects Tau's
  `AVATAR_PROC_CHANCE_VULNERABILITY` entries; the native late query folds them
  in binary32 before ordinary generation. Source365 is not queried again.
- **Negative status duration** (Riven, past −100%): all duration/DoT procs
  are nullified; instant procs still occur.
- **DoT** effects are DebuffBar entries with a `dot` sub-block whose stacks
  tick on the timeline (feeds §9). See the dedicated subsection below.

**Damage over Time** (wiki `Damage_over_Time`). The five status DoTs:
| type | proc | duration | delay | ticks at | refreshable |
|---|---|---|---|---|---|
| Slash | Bleed | 6 s | 1 s | 1..6 s (6 ticks) | no |
| Heat | Ignite | 6 s | 1 s | 1..6 s | **yes** (only one) |
| Toxin | Poison | 6 s | 1 s | 1..6 s | no |
| Electricity | Tesla Chain | 6 s | none | 0..5 s (last tick no damage) | no |
| Gas | Gas Cloud | 6 s | none | 0..5 s (last tick no damage) | no |
- `total_ticks = floor(tick_rate × (duration − delay)) + 1`; status DoTs
  tick at 1/s (ability DoTs often 2/s).
- **Stack lifetimes and tick clocks**. Slash and Toxin retain individual
  expiries and share a bucket clock. Electricity and Gas retain individual
  expiries on their family clock. **Heat is a
  `singleton_accumulator`**: ONE DoT entity per target — each proc adds
  its contribution into the single tick value and refreshes the one
  shared clock ("Heat Inherit"); the entity's Heat%/faction modifier
  context is fixed by the **first** proc (status-damage mods excepted),
  enabling indefinite linear ramp while refreshed. **Measured 2026-07-24:
  the context sync is bidirectional** — a strong first proc
  elevates later unmodded contributions just as a weak one drags modded
  ones down.
- **Snapshot scaling** — a tick inherits from its proccing hit: total
  damage buffs and base-damage mods, **faction bonuses applied a second
  time** (effective `(1+f)²`), status-damage bonuses, the hit's crit
  multiplier, body-part multiplier, stealth bonus, combo counter.
  NOT inherited: Sonar-style weakspot multipliers, physical-type mods.
- **Elemental DoT buffing**: elemental mods buff their own element's DoT
  (Hellfire → Ignite ticks); **combined-element DoTs (Gas, Blast) are NOT
  buffed by component mods** — only by literal matching-element damage;
  conversely Toxin mods DO buff a forced Toxin DoT even when combined
  into Corrosive on the panel.
- **Snapshot vs live — the boundary rule**: a DoT
  stack is a *replay of its proccing hit* — a tick is that hit's deferred
  damage. The dividing line is **not** attacker-vs-defender state but:
  **whatever fed the HIT's damage formula is snapshotted** (mods, buffs,
  crit tier — including receiver-side inputs the formula read, like the
  Cold cd bonus at hit time), while **whatever belongs to the tick-time
  MITIGATION pipeline is evaluated live** (current armor — hence strips
  grow Heat ticks while Bleed ignores armor entirely; current pool the
  tick lands in; damage-taken multipliers like Viral stacks; DR auras
  active at tick time). Corollary: Cold rides into tick snapshots, and
  Cold applied after the proc does not change existing ticks.
  **Officially confirmed for Viral** (the Viral page's worked example):
  DoT damage is computed by whether Viral is active *when the tick
  deals damage* — 35/s bleed doubles to 70/s while Viral is up and
  drops back when it expires; explicitly NOT double-dipped ("unlike
  faction damage multipliers"). Implementation: the proc stores a frozen attacker
  contribution template in the DebuffBar; each tick runs that template
  through the defender's *current* mitigation pipeline. Open question:
  the wiki lists enemy debuffs (Molecular Prime) among snapshot-inherited
  factors — whether they are also (or instead) applied live per tick
  needs measurement.
- **Duration mods** (Continuous Misery, Lasting Sting, ... and negative:
  Rapid Resilience) affect **status-effect DoTs only**. Sickening Pulse
  duplicates active stacks with fresh timers.
- **DoT Detonation** (Expedite Suffering, Tragedy, Divine Retribution,
  Harmony heavy attack): ends stacks early, dealing all remaining ticks
  in one instance.
- Bleed specifics (wiki `Damage/Slash_Damage`): tick =
  `0.35 × [base × (1+base_dmg)(1+faction)] × (1+faction) × (1+status_dmg)
  × crit_mult × part_mult`, as **Cinematic** damage → ignores armor
  entirely (armor strips don't change ticks). Enemy-inflicted Bleeds use
  **10%**, not 35%. Some melee types force Bleed on Heavy Attacks.

### Condition Overload — the GunCO family, in full

Source: wiki `Condition_Overload_(Mechanic)` (transcribed 2026-07-29). This is
the authority for the bracket the engine implements as `CoBehavior` +
`gunco_sources`; the summary bullet above is the short form.

**The counter.** Distinct status **TYPES** on the target, each counted once no
matter how many stacks: the three physical procs, the four primary elements,
every combined element (Blast, Corrosive, Gas, Magnetic, Radiation, Viral,
Void, Tau) and the active independent procs that set `mIsActive = 1` in
`EvalConditionOverload` (Lifted, Microwave; `PT_KNOCKED_DOWN`, `PT_RAGDOLL`,
and standard-enemy `PT_BIG_STAGGER` contribute 0 stacks). Whether another player's statuses feed *your*
counter is **not stated** by the wiki.

**The two stacking classes** (the wiki's five ranked behaviours collapse to
these, plus a null case):

| class | formula | who |
|---|---|---|
| **Multiplying** | `base × most damage bonuses × CO × other multipliers` | the rarer case, mostly projectile weapons |
| **Adding** | `base × [(most damage bonuses × other multipliers) + CO]` | the common case — hitscan and many projectiles |
| **Inert** | no bonus at all | radial/AoE components |

"Adding" is *additive with every +% damage source* — Serration-likes, Vex
Armor, Arcane Fury and other CO-like bonuses all share the bracket.

**What the bonus reaches.** Hitscan, direct projectile hits, hitscan ricochet,
homing / bouncing / punch-through / wave projectiles, embedded clouds on the
directly-embedded target, beams (including AoE / chain / multi-beam), and the
Blast / Electricity / Gas **proc** damage generated on the initial target
(which then carries to that proc's radius).

**What it never reaches** — this is the rule §7's radial part obeys: projectile
explosion radii (Ogris), hitscan explosion radii on non-directly-hit targets,
embedded-cloud radii on non-directly-hit targets, and pure radial weapons
(Balefire Charger, Stug, Sonicor, Azima turret). Weapon-specific exclusions
exist too (Proboscis Cernos tendrils, Vadarya Prime lightning).

**Multipliers the additive recalculation OMITS** (they are outside the
bracket): Extinguished Dragon Key, range-based damage falloff, Longbow
Sharpshot / Primary Compression, Warframe ability buffs (Furious Javelin,
Equinox Duality …), and a bow's charge multiplier — a charged shot's CO is
computed off the UNCHARGED base. The engine spends range falloff, Compression
and Sharpshot as ONE product on everything but the CO share
(`fight::scale::beside_adding_co`), and Eclipse by the same arithmetic on its
own (M79).

**Evolution exclusion — a per-PERK anomaly, not a law.** The line *"CO-bonus
does not use base damage increase Evolution"* reads like a general rule and is
not one: scaling every flat-damage evolution's CO term by
`co_base_fraction = original_base / evolved_base` is **wrong**, and reading the
catalog's columns is what settles it:

| column | Dual Toxocyst, Incarnon Mode |
| --- | --- |
| Attack Unmodded Damage | 75 **or 135 (with Evolution II Perk 1)** |
| **Actual CO Damage Bonus at +100%** | **75** |
| CO Damage Bonus Relative To Base Damage | 100% **or 56%** |
| Math/Behavior Type | Adding |
| Notes | CO-bonus does not use base damage increase Evolution |

A +100% CO adds **75**, never 135 — so the CO term is computed on the *unevolved*
base and the "56%" is just 75/135 restated. Crucially the row names **Perk 1**
(Carnage Reign), and the table's own preamble says it is *"listing only
discrepant attacks. Anything not listed should be assumed to be Additive with
+100% bonus"*. So:

- **Perk 2 (Fevered Frenzy) feeds CO in full**, even though it also raises base
  damage (+50). It is not in the table, therefore not discrepant.
- **Every Torid perk feeds CO in full** — its two rows sit at 100%, and they stay
  there with Final Fusillade or Plentiful Mayhem equipped.

The flag therefore lives on the **evolution** (`co_base_excludes_this_evolution`
on `carnage_reign.yaml`), which is the granularity the catalog names. Keying it
off the weapon would have docked Perk 2; keying it off the Adding behaviour
class would have docked the Torid's Incarnon form as well. `co_base_fraction` is
1.0 everywhere except Dual Toxocyst + Carnage Reign.

**The catalog is AUTHORITATIVE, and absence is a positive statement.** An attack
missing from the table is not an attack nobody checked — it is an attack that
behaves *normally*: Additive, +100% bonus, exactly what the mods say on the tin.
The table's job is to enumerate the exceptions, so "not listed" carries as much
information as a row does.

**And the exceptions are individual quirks, not a law.** Two independent tells,
both the same shape — a weapon family split down the middle:

- **Lato Vandal has a row, Lato Prime does not**, same family, same Genesis.
- **Zylok Prime's Incarnon Mode has a row** (*"500 or 530 (with Evolution II)"*,
  CO base 500, so 100% or 94%) **while the base Zylok's does not** — the plain
  Zylok takes CO in full, the Prime does not.

Nothing mechanical separates two Latos or two Zyloks. That asymmetry is what a
per-entry slip in DE's code looks like — careless or deliberate, attached to one
entry rather than derived from a rule. No general mechanical law could produce
it, which is exactly why none of this may be modelled as one.

**The decisive tell: the table HAS a vocabulary for "these variants are alike",
and uses it.** A row names every entry it covers, so sameness is written down
rather than assumed:

- *"Braton / Mk1-Braton / Prime / Vandal"* — one row, four variants.
- *"Burston/Burston Prime"* — one row, two.
- *"Paris / Paris Prime / Mk1-Paris"* — one row, three, for the charged attack.

And the SAME Paris family splits two rows later: its **Incarnon** row reads
*"Paris / Paris Prime"* and the Mk1-Paris is not on it — the same weapons, the
same table, spanned in one row and separated in the next. So a row naming ONE
variant is naming one variant on purpose; it is not shorthand for the family.

That is what settles the Furis. Its row reads *"Furis"* alone where the
Burston's reads *"Burston/Burston Prime"*, so the MK1-Furis is absent by the
table's own grammar, not by an oversight — and the owner confirms it: DE treats
the two as separate weapons internally, and the table has already shown
Prime-vs-base splits. The Furis excludes Evolution II's flat
damage from its CO base (100 of 128, the row's own 78%); the MK1-Furis does not,
and its +34 feeds CO in full. `furis_haven_foray` / `furis_stormburst` carry
`co_base_excludes_this_evolution`; the `mk1_furis_*` pair must not, and
`furis_co_split_tests` pins BOTH halves — the failure mode here is a tidy-up
that aligns them, which a test checking only one half would let through.

The Zylok's second row is worth reading for a different reason: *"Zylok / Zylok
Prime | Incarnon Form Radial Attack | AoE | 776 | 700 | 90% | Adding — Radial
hit only receives CO bonus on target directly hit by bullet. AoE does not scale
off multishot."* An AoE part receiving CO **at all** is an exception (the normal
rule is direct hits only), and it arrives with its own base fraction (90%) that
has nothing to do with an evolution. Three unrelated discrepancies in two rows
of one weapon.

**So AoE parts carry their own CO eligibility, defaulting to NO.** Both the
explosion and the lingering field take a `takes_condition_overload` flag from
weapon data. The engine deliberately supports what the mods forbid, because the
game does it: the Torid's cloud declares it (its own catalog row), the
Burston/Burston Prime Incarnon radial declares it (its own catalog row, and the
roster's first explosion to take CO), the Zylok's Incarnon radial takes CO only on
the target directly struck by the bullet, and every unlisted AoE part gets
nothing. The Zylok uses the radial damage base for this bonus (CATALOGS §1).

That is the evidence FOR modelling this per entry rather than per weapon or per
behaviour class, and it is what makes the Dual Toxocyst reading exact rather
than cautious: **Evolution II Perk 1 ⇒ GunCO computes on the unevolved base
(56%); Perk 2 ⇒ GunCO computes on the full base (100%)**. Perk 2 is absent from
the table, and absence means normal.

**Sources and rates.** Melee Condition Overload +80%/status; Galvanized
Aptitude +40%/status ×2 stacks (rifle); **Galvanized Shot +40%/status ×3
stacks** (pistol); Galvanized Savvy +40%/status ×2 (shotgun); Secondary Shiver
+45% per Freeze stack (its counter is stacks, not types); innates such as Cedo
+60%/status and assorted Incarnon perks at +30–100%; the Shattering Frost
decree (+80% vs Frozen, up to +240%).

**Source:** wiki. **Status:** unverified (the class per weapon and the exact
bracket arithmetic need Simulacrum measurement).

**Source:** wiki + measured. **Status:** unverified. **High-risk** — status
weighting and multishot interaction are top calibration targets (CORE.md §3).

---

## 7. Hit resolution (pipeline layer [6])

**Definition.** How shots actually land — the "hardcore" differentiator.

**A DoT's BASE IS WHATEVER APPLIED IT.** Two rules, and which one you are under
depends on the applier. A WEAPON's own hit applies statuses off `ModifiedBase` —
"unmodded x (1 + BaseDamageBonuses)", which EXCLUDES the elemental portions
(wiki, Toxin_Damage). An ABILITY or a damage INSTANCE applies them off its own
damage number, elements included: Toxic Lash on a 200-damage weapon deals 78 and
its proc ticks for 39, half of 78; a syndicate blast's Gas cloud burns off the
blast's own damage, not the weapon's. Which of the two Primary Debilitate's
split falls under is OPEN and is the whole of MEASUREMENTS **M33** — it reads
`ModifiedBase` here.

Primary Debilitate's [callback contract](PRIMARY_DEBILITATE.md) visits each
qualifying compound type once per submitted status packet. Its incoming counter
tests presence, so multiple procs of the same compound type in one packet give
one selection. Chosen basic types coalesce in one fresh scalar-copy packet.
Fresh body landing is independent of the inherited scalar factors and M37's
additional Attrition roll.

**A RADIAL BELONGS TO THE FORM THAT DECLARES ONE.** An Incarnon cycle fires two
weapons in turn, and every per-shot property is read off the ACTIVE form — the
explosion included. A weapon whose Incarnon detonates does NOT detonate in its
base form, and the two lines that read the outer params instead gave it that
explosion on every base-form shot: +42% on a Burston Prime that never
transformed, all of it Heat the base form does not have. See MEASUREMENTS
**M32**.

**Mechanics.** Multishot pellet count and its probabilistic split;
range/damage falloff; ballistics/projectile travel; hit chance; AoE radius and
falloff; headshot multiplier; punch-through. AoE self-damage/falloff and whether
headshots can crit are known edge cases.

**Body parts / location multipliers** (wiki `Enemy_Body_Parts`, `Headshot`).
Targets are made of **body parts**, each with its own damage multiplier. A
part carries four independent properties:
1. **Location multiplier** — humanoid head 3.0x (almost all Grineer / Corpus /
   Infested), body 1x; the Murmur and Techrot sit nearer 1.5x. Outliers: Nox
   helmet 2x / exposed head 3x, Machinist head 1x, Drahk head 1.875x, MOA
   "fanny pack" 3x, Bursa riot shield 0x / front
   0.4x, boss weak points on a 0x body (Sargas Ruk vents 1x, Lephantis
   mouths 1x, Jordas engines 1x).
2. **Head** (`is_head`) — **what the hit is WORTH.** The part's own
   multiplier, the additive headshot-damage bracket (Primary/Secondary
   Deadhead, Prowl, Target Acquired, a sniper's zoom), and the **1.5x rate** a
   head takes Weak Point Damage at.
3. **Weak point** (`is_weak_point`) — **what the hit TRIGGERS.** Every "on weak
   point hit" and "on weak point kill" effect, the weak-point critical-chance
   bracket, Weak Point Damage itself, and the Incarnon gauge.

   THE TWO ARE NOT SYNONYMS. The wiki calls them "distinct, but mostly
   overlapping categories": every Bursa's and MOA's rear is a weak point that
   is not a head, and the Ropalolyst's head and the H-09 Efervon Tank's
   proboscises are heads that are not weak points. A card's own text is not
   the test either — "Despite the description specifying headshots, the effect
   can be trigger on weak-point hits".

   **Weak Point Damage is added at a rate the pair decides** (`target::
   weak_point_damage_rate`), and the wiki's own examples pin it:

   ```
   head weak point, 3x, Seek + Primed Acuity:  (3 + 1.5 x (3.5 + 0.75)) = 9.375x
   weak point, not a head, same:               (3 + 1.0 x (3.5 + 0.75)) = 7.25x
   neither:                                     the multiplier, and no more
   ```

   A file that states no `weak_point:` means "the same as `is_head`", which is
   true of every body whose weak points are all heads — most of them.
4. **Critical-location eligibility** (`crit_bonus`) — whether a crit on this
   part gets the `2*cd` fold-in of §5. The narrowest of the three: ineligible
   even at >1x on helmeted Corpus heads, most of the Murmur and much of
   Techrot. 1x locations are never eligible.

Weapon-side exceptions: some weapons always hit at 1x (beams like Ignis,
launchers like Kuva Bramma); the **radial** part of AoE damage is always 1x
and **cannot trigger headshot conditions** (the direct projectile can).
Headshot-damage bonuses (e.g. sniper zoom) stack additively with each other.

**A weak-point bonus is conditional on WHERE THE BULLET LANDS, and no stack
policy can change that** — `AssumedMax` is about a buff's stack COUNT, not
about aim. Both halves of Acuity (Primary / Pistol) live in their own buckets
(`weakpoint_damage`, `weakpoint_cc_rel`), which the sim gates on `is_head` per
pellet, and Cascadia Accuracy's weak-point crit joins them there. Folding the
crit half into the plain crit bucket under `AssumedMax` splits one mod down the
middle — its Weak Point Damage conditional, its Weak Point Crit Chance not — and
on the panel, which is always `AssumedMax`, reads the Burston Prime Incarnon's
28% as **126% on every shot**, handing the same 126% to the RADIAL, which can
never weak-point-hit at all. Both halves state themselves as their own rows next
to the plain ones, on the direct part only. The sim runs `Emergent` and is
unaffected either way.

**Aiming is a SCENARIO input, not an assumption.** A pile of mods only pay out
`while aiming` — Galvanized Crosshairs and Galvanized Scope, Hydraulic
Crosshairs, Argon Scope, Sharpened Bullets, Bladed Rounds, Pressurized
Magazine, Embedded Catalyzer and Catalyzer Link. Satisfying that condition
silently flatters every build carrying one: a Dual Toxocyst with Galvanized
Crosshairs measures **52.33% crit rate / 203,591 DPS** aiming against **36.92% /
150,041 DPS** hip-firing — a quarter of the DPS handed over for free. So it is
`aiming` on the Sim and Optimizer scenario (default ON), gating
`ModEffect::WhileAiming` in `build::loadout::resolve_with`. The optimizer reads the
same flag: scoring a build with aim assumed and replaying it without would rank
a buff the replay never grants.

Aiming does more in-game than gate buffs (zoom, spread, some weapons' fire
behaviour, movement speed) — none of that is modeled yet, and the flag makes no
claim about it.

**Multishot** (wiki `Multishot`). `total_projectiles = base_count ×
(1 + Σ multishot bonuses)`; the integer part is guaranteed, the fraction
is a chance of one more, rolled per trigger pull. Each projectile is an
independent damage instance (own crit roll, own status roll). No effect
on speargun throws or on continuous weapons' blast radii; the Arsenal
shows the summed damage (spread can waste pellets); accuracy interacts.

**The rolling unit is the DAMAGE INSTANCE, and the instance is per attack
part PER ENEMY.** Two wiki statements pin this, and together they settle
every multi-target case:

> "Each damage instance has its own chance to apply Critical Hits or
> Status Effects." — `Multishot`

> "If a single attack hits multiple enemies, each enemy gets their own
> status roll to determine if they will receive a status effect from the
> attack and which status effect they will receive." — `Status_Effect`

So a shot that reaches three enemies is not one roll shared three ways —
it is three instances, each rolling for itself. This holds for every way
an attack reaches more than one target:

| reaching multiple enemies via | instances | each rolls |
| --- | --- | --- |
| **Multishot** | one per projectile | own crit, own status |
| **Punch through** | one per pierced enemy | own crit, own status |
| **Radial (AoE)** | one per enemy in radius | own crit, own status |
| **Ricochet** | one per redirected hit | own crit, own status |
| **Direct + radial on the SAME enemy** | two (§7) | own crit, own status |

Punch through has weapon-page corroboration: Sagek Prime's on-hit effect
"is triggered separately for each bullet when using Multishot, as well as
each enemy hit with Punch Through" — per victim, not per trigger pull.

Crit granularity is stated per attack/pellet on `Critical_Hit` ("Each
attack, or each pellet in the case of most shotguns and weapons with
Multishot, rolls its own chance to critically hit") and is **not**
spelled out per enemy anywhere. The per-enemy reading follows from the
damage-instance rule above rather than from a sentence naming punch
through — flagged as such: **status per enemy is verbatim; crit per enemy
is inferred.**

The one documented EXCEPTION is beam merging, below: on-target beams
collapse into ONE instance whose status chance SUMS but whose crit
chance stays single-beam. That exception is what makes the general rule
legible — merging is called out precisely because instances are normally
independent.

**Single-target consequence.** Our arena has one enemy, so punch through,
AoE spread and ricochet all currently resolve to zero extra instances and
the rule costs nothing to honour. It is recorded now because the
multi-target model must not "optimise" it into one shared roll.

**Continuous (beam) weapons** (wiki `Continuous_Weapon` + `Multishot`
§Continuous Weapons) — three big deviations:
- **Damage ramp**: ticks start at ~20% damage and ramp to 100% over
  0.6 s of hitting a target; after 0.8 s off-target it decays back over
  2 s. Held trigger, hitscan ticks, typically 0.5 ammo/tick, no recoil,
  limited base range (Sinister Reach / Ruinous Extension).
- **Multishot MERGES on-target beams into ONE damage instance per tick**:
  merged damage AND status chance = the SUM of beams (SC 40% × roll 3 =
  120% → multiple procs per tick), but **crit chance stays single-beam**
  (one roll, unscaled). Consequences: damaging status DoTs benefit from
  multishot **twice** (proc chance × merged ModdedBase); **forced procs
  apply once per tick AFTER the merge** (Hunter Munitions on beams ≈ one
  proc per interval, not per pellet). Innate multi-beam weapons (Quanta)
  keep one instance per base beam, each rolling its multishot bonus
  independently.
- **Beam chaining** (Amprex/Kuva Nukor family): chains hit secondary
  targets at decreasing damage; Firestorm-type mods extend the LINK
  range (Beam Length bonuses do not); punch-through redistributes chains
  without adding damage; chain beams consume no ammo.

**Ricochet** (wiki `Ricochet` — hitscan only; projectiles use the separate
Bounce mechanic). A hit on an ENEMY instantly redirects to other enemies
within the weapon's ricochet range. Triggers **per hit, not per shot**:
each multishot pellet ricochets once, and each punch-through victim
spawns its own ricochets. Terrain hits never ricochet; **corpse hits DO**
(exception: Neutralizer). Per-weapon ranges (DT Incarnon 5 m, Lato
Incarnon 10-12 m, ...); Neutralizer's range scales with Ability Range and
prioritizes weak points. DT-specific: ricochets can headshot (20% of
arrivals, M111) and trigger Frenzy; ragdolled enemies cannot be ricochet
targets. **A ricochet does not punch through** (the owner's in-game
observation on the DT Incarnon): its damage area is a slightly thicker line,
not a field, so Ripper Rounds' metres reach the aimed line and never a bounce.

**Bounce** (wiki `Bounce` — the PROJECTILE half, and a different mechanic
from Ricochet above however often the community uses one word for both:
*"Bounce, sometimes unofficially referred to as 'ricochet' by the community,
is a property of Projectiles… Unlike true Ricochet, bouncing only happens with
projectiles, not with hitscan weapons."*).

**IT IS GEOMETRY, NOT TARGET-SEEKING**, and that is the whole difference:
*"Bouncing projectiles will **reflect off surfaces at the same angle of
incidence** (i.e. the angle at which a projectile moves away from a surface
equals the angle at which they enter). Bouncing projectiles will also lose
velocity after collisions."* A ricochet REDIRECTS to an enemy inside a stated
range; a bounce keeps flying in a direction the impact decided, and whatever
that line meets next is what it hits. Neither page gives the other's rule —
Ricochet publishes a RANGE per weapon and no direction, Bounce publishes a
DIRECTION and no range.

A rebound landing is a full hit, not a fraction of one: `Hit Mechanic`
§"Rebound and Bouncing Hits" — *"ReboundPtr counts as a MainPtr"*, and it
*"inherits the Extra Hit bonuses of its MainPtr"*.

The wiki's Bounce tables name the counts: the Latron family's Incarnon Form 6
(**three bounces measured** — M103, and its page counts explosions),
Miter 5, Panthera 5 (Prime 3), Mutalist Quanta / Quanta / Quanta Vandal
alt-fire 12, Trumna alt-fire 7, the Tetra family with Kinetic Ricochet 6,
Drakgoon 2/3 (6/7 with Fomorian Accelerant), Tenet Arca Plasmor 4, Azima
alt-fire 100, Angstrum Incarnon 1, Cyanex 1, Sporelacer 3, Mandonel 2,
Velocitus ∞ (Archwing only), and twelve throwing melees at 3.

**WHAT THIS ENGINE DOES, AND THE TWO ASSUMPTIONS IN IT.** Both mechanics run
through one `ricochet:` block and `rules::chain::bounce_path`, which walks to the
NEAREST body not yet hit.

- For a true RICOCHET that is the mechanic: it seeks enemies, and `range_m`
  is the published bound.
- For a BOUNCE it is an **APPROXIMATION AND A GENEROUS ONE**. Nearest-first
  keeps the projectile inside the crowd it started in, so on a dense
  formation every bounce lands near the last one and a weapon that explodes
  per bounce stacks its spheres on one cluster. A reflection does the
  opposite: it leaves at the angle it arrived, which spreads the landings
  along a line and, off a body that has just fallen over, out of the fight
  altogether (MEASUREMENTS M103). **A WEAPON WHOSE BOUNCE IS MEASURED AS A
  REFLECTION THEREFORE DECLARES NONE** — the Latron family's three Incarnon
  forms carry it as an admission — and what is left on `ricochet:` is the
  true ricochets, which seek.
- **`headshot_chance` IS AN OWNER ASSUMPTION, NOT A TRANSCRIPTION**. A rebound hit CAN headshot — it counts
  as a MainPtr — but where it lands is geometry this arena does not model, and
  **no source states a rate**, so **0.5** is what an entry takes when it takes
  one at all. The one published
  remark anywhere near it is the Neutralizer's *"Ricochets prioritize Weak
  Points"*, which is written as that weapon's NOTE and so is evidence that
  prioritising is the exception rather than the rule. One entry takes it (the
  Dual Toxocyst); the Drakgoon leaves it at zero, its page publishing none.

**Damage instance classes.** Every damage instance carries a source class —
**direct** (projectile/hitscan contact), **aoe_radial** (the explosion), or
**ability** — because several rules key off it:
| rule | direct | aoe_radial | ability |
|---|---|---|---|
| body-part multiplier | yes | always 1x | n/a |
| triggers headshot conditions | yes | never | never |
| Weakened's crit-received bonus | yes | **no** | **no** |
| enemy shield gate | 5% (weakspot bypass) | some instances fully blocked | rider instances pass |

**Area of Effect** (wiki `Area_of_Effect`). One trigger pull on an AoE
weapon = a **direct** instance (the projectile, full body-part rules) plus
an **aoe_radial** instance (the explosion):
- The explosion **bypasses Line of Sight** — hits through cover and walls.
- **Linear damage falloff** from epicenter to sphere edge (per-weapon
  floor; exact falloff numbers live on `Damage_Falloff` — not yet
  transcribed).
- Zone shapes: sphere / cylinder / cone — **not modelled**. The sim fights
  ONE target, which is either in the blast or is the blast's origin, so a
  zone has nothing to intersect. This becomes real with multi-target, and
  the geometry decisions it inherits are in [`UI.md`](UI.md) §Core decisions
  (top-down plane, actors as circles of radius 0.25 m).
- **Each enemy caught rolls its own status** (and its own proc type).
- Explosions **self-stagger** the user (closer = harder knockback).
- Radius mods: Firestorm / Fulmination (+ primed variants) increase;
  Static Alacrity / Primary Compression decrease. Blast's Detonate
  mini-explosion radius is unaffected by them.

**Radius mods are `ModEffect::BlastRadius`, and the name is a trap.** All four
read *"Improves the Blast Radius of weapons with Radial Attacks. +X% Blast
Range"* — **Blast RANGE, not Blast damage**. A generated skeleton that reads the
word "Blast" as an element hands every AoE weapon +44% Blast DAMAGE and drags a
whole element into its damage vector, which is exactly the bug these four
carried. They scale every part that HAS a radius — the radial explosion and the
lingering field alike (*"Firestorm mods will now affect Torid gas clouds"*, and
the Torid Incarnon page says its 2.3 m beam radius takes it too). The falloff
FLOOR is untouched: *"Only mods that increase the explosion radius change how far
the falloff reaches; they do not change the floor."* No single-target damage
consequence — a stuck grenade puts the target at the epicentre either way — but
it is what the panel states, and Primary Compression reads the MODDED radius
(below).

**Projectile SPEED is a range stat, and a different one.** VERBATIM (wiki
`Range`): *"Some weapons that shoot projectiles may have a projectile lifetime
associated and not an explicit maximum range stat. For these weapons, the only
way to increase their maximum range is to use Projectile Speed bonuses instead
of range ones."* So **max range = projectile speed × projectile lifetime**,
which the page works out: *"Arca Plasmor shoots a projectile that travels at
60m/s with a 0.5s duration, meaning that its maximum range is 30m. Applying a
Fatal Acceleration, will increase the projectile's speed to 84m/s, meaning its
new maximum range will be 42m."* A projectile-speed bonus (Terminal Velocity,
Torid's Swift Deliverance evolution) is therefore a real capability change, not
cosmetics.

It does **not** touch AoE radius — the two are independent stats, which Static
Alacrity proves by carrying both at once (*"+50% Projectile Speed"* AND *"-50%
Blast Radius"*, scaling independently across ranks). What it does also scale is
travel-distance falloff: *"Mods including Rivens that have positive or negative
Projectile speeds will affect a weapon's entire Damage Falloff range
accordingly, making them more or less effective at longer ranges."*

**Returning missiles.** [Vondar](https://wiki.warframe.com/w/Vondar) fires six
missiles on alternate fire (`IgnoreFireIterations=1`; multishot scales damage
linearly). Each missile caps total contacts at three (`BryskoShotgun.lua`
`_maxProjectileHits`), rolling critical chance and status independently per
contact. In 3D fights, contact deflects the missile from its launch speed
(`125 m/s`) to its `25 m/s` return speed (`ForwardVel`) and schedules up to two
turnaround passes (`0.6 s` base turnaround for `ReacquireTargetTimeout = 0.2 s`
plus U-turn, capped by `MaxLife = 5.0 s`) onto the struck target's torso
(`AvatarTargetPart = TORSO`), or onto the nearest living target within `100 m`
if the locked target dies. Falloff on every pass uses Euclidean distance from
the launch origin (`mSpawnPos`). Planar fights resolve remaining contacts on
the locked body at impact time.

**Kill overspheres.** Both [Corecracker](https://wiki.warframe.com/w/Corecracker)
modes and their damaging statuses can create an orb. Its ability card supplies
the beam count, damage and range. Strength scales damage, Range scales reach,
and the simulation applies the live multishot factor to beam count with a
fractional roll. Each beam forces ten Tau procs on a surviving target. Orb
kills cannot spawn more orbs. The simulation resolves a single volley at the
kill position and time, selecting the nearest living neighbour for each beam.
The rise time, beam spacing and target priority are script details.

**Projectile flight — the hit lands `gap / speed` after the pull.** VERBATIM
(wiki `Projectile Speed`): the stat *"defines how quickly a weapon's ammunition
travels to a target after leaving the weapon"*, *"Hitscan weapons simply strike
at the aimed point instantly"*, and the mods *"increase their flight speeds,
reduce their travel times"*. So an attack whose `shot_type` is `projectile` and
which states `projectile_speed_mps` arrives `gap / (speed × (1 + Projectile
Speed))` seconds after it is fired, where the gap is the aimed body's,
surface to surface (`rules::space::gap`). The bonus is the same bracket the
falloff window reads — mods, rivens, evolutions, gated grants.

How the sim runs it (`engine::fight::flight`):

- **THE PULL AND THE HIT ARE TWO MOMENTS.** The pull spends the round, rolls
  the shot's numbers and sets the clock to the next pull, which does not wait
  for the round. Everything that keys off contact happens at the LANDING: the
  damage and its procs, on-hit and on-headshot buffs, kills and what a kill
  grants, the gauge, every spread to the bodies around it, and
  the record's timestamps. Stats are rolled when the round is fired; the live
  state it lands into is read when it lands.
- **A LIVE PUNCH-THROUGH GRANT IS THE ROUND'S, set as it is fired.** Ripper
  Rounds' kill window reaches the rounds pulled after the kill LANDS; one
  pulled while the killing round flew leaves without the metres.
- **ONE LANDING PER SHOT, timed to the aimed body.** A punched body behind it
  and an explosion's neighbours are struck at the same instant — the extra
  metres to them are not flown.
- **A KILL'S TIME IS ITS LANDING.** `first_kill_at` is stamped by the hit that
  made it, so a time to kill includes the last round's flight.
- **A ROUND STILL IN THE AIR WHEN THE ENGAGEMENT ENDS NEVER LANDS**, the same
  rule a blob pile whose fuse runs past the end follows.
- **A SHOT THAT DOES NOT FLY** — hit-scan, a beam, a melee swing, an orb (which
  flies at its own `OrbSpec::speed_mps`), or an entry with no transcribed speed
  — lands inside its own pull. So does any projectile at contact, where the gap
  is 0, which is the distance both official rulers pin.

The other half of the stat — **max range = speed × lifetime** — is still
unmodelled: Steflos states a lifetime and extends it on contact, but the
engine applies no lifetime cutoff (`docs/UNMODELLED.md` §2).

The critical-headshot damage interaction is specified in §5.

**How many Hits a Shot produces (source: wiki).** A **Hit** (the on-hit-effect
trigger, per [`GLOSSARY.md`](GLOSSARY.md)) is not the same as a Multishot
instance or an enemy touched, and the count is weapon-archetype dependent:
- Hitscan hitting multiple enemies at once (Multishot / Punch Through) → 1 Hit.
- Projectile / non-chained beam hitting multiple enemies at once → multiple Hits.
- AoE explosion → 1 Hit.
- Shotgun-sidearm pellets (tied to Multishot) → not separate Hits.

This governs how many `Hit` events the timeline emits per Shot, which drives
on-hit effects (e.g. Secondary Enervate).

### Radial (AoE) attack parts

A shot can carry **more than one damage instance**: the *direct* hit and a
*radial* explosion are **separate attack parts** with their own damage vector,
crit chance/multiplier and status chance (the weapon data declares each part —
e.g. Laetum Incarnon: direct 100 Impact, radial 300 Radiation). The
directly-hit enemy takes **both**.

**Falloff from the epicenter is linear**, between a `start` and an `end`
distance, down to a floor set by `reduction` — the fraction of damage
*removed* at maximum distance:

```
radial_mult(d) = 1 − reduction × clamp((d − start) / (end − start), 0, 1)
```

`end` is the blast radius. Laetum: `start 0, end 2 m, reduction 0.2` → 300 at
the centre, 240 (80%) at 2 m and beyond. Cross-check (wiki AoE table):
Acceltra, 50% max reduction, base 44 → minimum 22. ✔

Rules the radial part follows, each differing from the direct part:

- **Nearest-`HitProxy` body-part rollback and surviving headshot-source modifiers.**
  In 3D scenes, radial attacks select the victim's nearest ray-enabled `HitProxy`
  to the detonation center (`FindClosestHitProxy`). Source-side
  `WEAPON_HEADSHOT_MULTIPLIER` bonuses (Deadhead +30%, Caput Mortuum +50%,
  Target Acquired, zoom headshot bonuses) apply before the hit-proxy snapshot
  when the nearest proxy is `HEAD`, and `WEAPON_NON_HEADSHOT_MULTIPLIER` applies
  otherwise. The radial rollback then restores the pre-hit-proxy base amount,
  stripping the `HitProxy` damage attenuation (e.g. `2×`), universal `1.5×` head
  multiplier, `2×` critical-headshot fold-in, and Acuity weakpoint damage
  addition (`266`), while preserving `WEAPON_HEADSHOT_MULTIPLIER`,
  `WEAPON_NON_HEADSHOT_MULTIPLIER`, weakpoint critical-chance upgrades
  (`WEAPON_CRIT_CHANCE_WEAKPOINT`, e.g. Acuity CC / Cascadia Accuracy), and the
  `HEAD` proc landing part on radial Electricity/Gas ticks. Radial hits still
  cannot trigger headshot/weakpoint-kill conditions (`IgnoreHitTypes = { DHT_RADIAL }`)
  or charge weakpoint-gated Incarnon gauges.
  Stug's declared area direct explosion is an exception: weak-point hit/kill
  events and weak-point crit chance apply, with a critical-headshot fold-in,
  but no Acuity weak-point damage addition (M127, §7.3).
- **Radial impulse and 3D enemy reaction poses.** `World::ExecuteRadialAttack`
  never converts horizontal or vertical impulse into `Stagger`, `BigStagger`,
  `Knockdown`, or `Ragdoll` on surviving enemies (`ForcedSourceProcs` apply to
  self-damage only); surviving Grineer stagger at 0% Impact status only when
  health crosses an integer-division `floor(max_hp × 0.2)` bucket
  (`GrineerStaggerEvaluator`). Dynamic 3D `HitProxy` poses for benchmark rigs
  replay client `format132` per-bone trajectories (`hitreact_3d_atlas.bin`)
  under the strict CC priority chain (`Ragdoll > Knockdown > Lifted > Sleep >
  BigStagger > HeatPanic > ElecStun > Blind > Stagger > Standing`), with
  wall-clock timers (`InjuryHandlerEx` cooldowns, Knockdown `10 s` failsafe,
  `6 s` DoTs, `3 s` `FrozenSolid`, `1.5 s` `Lifted`, `Sleep`, `Petrify`)
  separated from multiplicative `animSpeed`-scaled animation playback and
  Knockdown prone duration (`Cold × ability slows`, no global floor clamp).
  Direct, radial, and DoT damage wake sleeping enemies once the HP or shield
  wake threshold is crossed.
- **It can crit** — the part carries its own crit chance/multiplier in the
  weapon data (Laetum radial: 22% / 2.2×). And crit BUFFS reach it, scaled
  against **that part's** base. The rule is the same one mods already follow —
  a relative bonus joins the crit bucket, and a bucket multiplies whichever
  base it is applied to (`r.base_crit_damage × (1 + Σ)`) — so a buff in that
  bucket cannot be direct-only. The distinction that matters is *relative vs
  absolute*, not direct vs radial:
  - **relative** (Galvanized Crosshairs/Scope, Primary Blight/Frostbite's
    stacks, Sharpened Bullets, Overcharge, Outburst) → each part multiplies
    its **own** unmodded base. Resolving one of these against the direct
    part's base and storing the absolute result is a trap: it silently
    excludes the explosion, *and* it makes the same mod behave differently
    under `AssumedMax` (where the bonus arrives inside the resolved part stat
    through the bucket) than under `Emergent`. Two policies disagreeing about
    one mod is the tell.
  - **absolute** (Cold's flat crit damage *received*, a flat crit-chance
    grant like Enervate's, the Weakened debuff) → lands identically on every
    part; nothing to rescale.

  The only crit thing a radial genuinely loses is the body-part layer: the
  crit-headshot `2×cd` fold-in needs a hit location, and an explosion has
  none.
- **Status rolls independently**, per enemy: "If one AoE hits multiple enemies,
  each enemy gets their own status roll." Forced procs are declared per part
  (Astilla: the direct hit forces Impact, the radial does not — §6).
  Independently of the DIRECT hit, too, on the very enemy that took both —
  wiki (Laetum): *"Initial hit and explosion apply status separately."* The
  explosion draws from its **own** damage vector, so a Laetum shot can proc
  Impact/Slash off the direct hit and Radiation off the blast in the same
  instant. Those radial procs then feed Condition Overload on subsequent
  direct hits, even though the radial itself gets no CO bonus.
- **No Condition Overload — unless the entry says otherwise.** CO is
  direct-damage only; radial/AoE components and non-directly-hit targets are
  excluded (§2). CO also ignores falloff as a final multiplier. Careful: CO is
  the *only* thing the radial loses here — weapon-wide damage buckets still
  reach it. The arcane base-damage stacks (Merciless & co) share a bracket with
  CO in the direct-hit formula, so the radial takes that ratio **without** the
  CO term.

  The exclusion is the RULE and not a law: an AoE part carries its own
  `takes_condition_overload`, defaulting to no, and the CO catalog names the
  entries that have it one at a time (§6). The roster's live example is the
  **Burston / Burston Prime Incarnon radial**, whose row reads *"55 | 13 | 24%
  | Adding — Radial hit only receives CO bonus on target directly hit by
  bullet. AoE does not scale off multishot."* Three separate facts: the
  explosion takes CO (on the directly-hit enemy, which a single-target arena
  always is), it computes on its own **unevolved** 13 base while the tier-2
  evolution's +42 raises its damage to 55 — 13/55 is the printed 24% — and it
  fires once per trigger pull rather than once per pellet. Because "direct hits
  only" is false on such a weapon, the panel builds that phrase from the entry
  instead of asserting it, and the explosion states its own CO row.
- **Self-stagger, never self-damage** (post-U29): "The explosion inflicts
  self-stagger to the user."
- Only mods that increase the **explosion radius** change how far the falloff
  reaches; they do not change the floor.

**Single-target consequence.** In our arena the projectile detonates on the
target, so `d = 0` and the radial lands at full value; falloff only matters
once multiple targets exist. The data still records `start/end/reduction` so
the multi-target model has it.

**Radius is worth DAMAGE, and only one thing buys it** — Primary Compression,
which shrinks the blast while aiming and pays for the lost metres:

```
radius_lost  = radius_MODDED × (1 − 0.2)          # continuous, not per whole metre
damage_bonus = damage_per_metre(rank) × radius_lost   # ×1.0/m at max rank
ammo_eff     = eff_per_metre(rank)    × radius_lost   # ×0.055/m at max rank
```

Verbatim on the continuity: *"Despite the description stating 'per meter
lost,' the bonuses smoothly scale between whole number radius values … a loss
of 6.5 meters of radius gives +650% Damage and +35.75% Ammo Efficiency."* The
formula reproduces the wiki's whole per-weapon table at max rank (0.8 × radius
× 100%): Acceltra 4.0 m → +320%, Kuva Bramma 8.3 m → +664%, Miter 0.2 m →
+16%, Vectis 0.1 m → +8%.

It reads the **modded** radius — the table's Primed Firestorm column is
exactly 1.44× its base column on every row — which is why the engine cannot
run it yet: `ResolvedRadial.radius_m` is carried through UNMODDED and there is
no blast-radius bucket. Two further inputs are **per weapon attack**, from
that table rather than from the arcane (the same shape as `CoBehavior`):
whether the bonus **Multiplies, Adds or Both** (projectile weapons multiply,
but Ambassador/Battacor/Ferrox/Opticor/Trumna and the Braton/Burston
Incarnons add), and whether it works at all — *"Does not work on Continuous
Weapons or beam attacks with an AoE component"*, plus a long tail of 0% rows.

Torid is the cautionary pair: its normal **Toxin Cloud** is 100% effective and
multiplies off a 3.0 m reference radius (+240% at max rank) while *"cloud
radius is not reduced"* — it pays nothing and collects anyway — and its
**Incarnon form AoE is a flat 0%, "Doesn't Work."** So on one weapon the same
arcane is a top-tier multiplier in the base form and literally inert in the
transformed one.

**How the sim runs it** (`engine::fight`): each landed projectile walks a
short list of ATTACK STAGES — the direct hit, then the radial when the weapon
declares one. A stage is one damage instance: it rolls its own crit tier, its
own status draw, and reports into its own damage source. The direct stage
alone carries the body-part multiplier, the forced procs and the CO bucket. A
weapon with no radial has a one-stage list, which is why adding the stage loop
left every non-AoE golden bit-identical.

**Per-instance is the granularity for "on hit" perks too** — ✅ **measured**
(MEASUREMENTS M11). Overwhelming Attrition ("On Hit that is neither Critical
nor applies a Status Effect") is judged per damage instance, not per trigger
pull: fired into a crowd, ONE Laetum shot takes the buff from empty to its
3-stack cap, which is only possible if each instance the shot produced armed
it separately.

The single-target case is measured too, and directly: one shot at a **lone**
target grants exactly **2** stacks — the direct hit and the explosion each arm
it. Two (not the cap of 3) is the tell: the count tracks instances. So two
attack parts on the SAME enemy are two instances, which corroborates the
verbatim separate-status rule above from the perk side.

### Cluster bomblets — the third layer

Some attacks throw **bomblets**: the shell detonates, and its detonation
releases child projectiles that each land a **contact hit** and an **explosion
of their own**. It is a third damage layer under the attack's own, declared as
`cluster:` beside `radial:` (`data::weapons::ClusterSpec`), with independent critical and status rolls.

| entry | count | contact | explosion |
| --- | --- | --- | --- |
| Phantasma, Phantasma Prime (alt fire) | 5 | 3 Impact | 18 Radiation, 2 m, **no falloff** |
| Zarr (cannon) | 6 | 15 Impact | 50 Blast, 3 m |
| Kuva Zarr (cannon) | 3 | 15 Impact | 50 Blast, 3 m |
| Kuva Bramma | 3 | 49 Impact | 57 Blast, 3.5 m |
| Kulstar | 3 | 75 Impact | 90 Blast, 4 m |
| Sporelacer secondary | 3 | 9 Impact | 33 Toxin, 1.9 m |

1. **Spatial emission.** A declared `cluster_flight` spawns each child from
   the parent impact. The incoming horizontal direction sets the axis of
   the outgoing fan. The initial host is excluded from child contacts but
   can be caught by any blast. Each child sweeps its own gravity arc until
   contact or expiry. Only a body contact generates a contact packet.
   Planar simulations and entries without child geometry use the parent center.
   Client `GrnTorpedoProjectile` and `GrnTorpedoClusterProjectile` declare
   8 m/s, 5 s, direction (0,1,1), 180° arc and 25° offset.
   `EggClusterProjectile` and `EggClusterMiniProjectile` declare 3 m/s,
   2 ± 0.25 s, direction (0,0.5,1) and 45° offset. Its parent has no direct
   distance falloff (WEAPON-CLOSURE-LUA-EDGES, projectile impact behavior).
2. **Contact and blast.** Both use the radial packet machinery. The contact
   is restricted to the struck body. Each blast queries its own center.
3. **MULTISHOT DOES NOT RAISE THE COUNT**, and two pages say so in words:
   *"each main projectile will always produce 6 cluster bombs"* (Zarr) and
   *"the number of bomblets generated per rocket will always be 3"* (Kulstar).
   The module's `Multishot` on a cluster attack IS that per-parent count.
   Blast-radius mods DO reach the bomblet's explosion, like any other AoE part.
4. **NO BOMBLETS WITHOUT THE DETONATION THAT THREW THEM.** A pellet that never detonates releases none.

**CONDITION OVERLOAD ON BOMBLETS.** A bomblet's direct contact stage resolves
Condition Overload from `cluster.contact_co_behavior` and
`cluster.contact_co_base_fraction` (unclamped when a child bomb reads its
parent projectile's base; `docs/CATALOGS.md` §1); its radial blast takes none.

### Reload Cold wave

`attack.reload_cold_radius_per_round_m` declares an instant, zero-damage Cold
wave at reload start (M128), centred on the wielder. Each whole round spent
adds one Cold proc and the declared metres of radius; Fulmination multiplies
that radius. Partial reloads read only the rounds spent. Passive magazine
refills do not produce a wave. Reloads run to completion in this arena, so a
reload cannot be cancelled to re-arm it.

Each body in reach receives Cold through the normal Cold/Frozen state machine,
with its own immunities, stack cap and Overguard. Status duration scales both
clocks. There is no lingering field and no hit, Frostbite, Empowered or
Shivering Contagion trigger. Encumber retains its simultaneous-proc limit;
its bonus is a normal weapon status using the weapon's modified base and live
base-damage and status-damage buffs. The wave has no crit or body-part multiplier.
Line of sight is unobstructed in this arena. Arcane Ice Storm's ability bonuses
remain unmodelled.

**Status: unverified** except for reload-start timing (M128). Range, proc count,
scaling and trigger exclusions follow the [Aksondol page](https://wiki.warframe.com/w/Aksondol).

### Reload grenades — the magazine, thrown (§7.2)

The Catabolyst family throws its magazine when it reloads: a reload from empty
throws the big grenade, any other reload a weaker one. Declared as
`reload_grenade:` in the attack (`data::weapons::ReloadGrenadeSpec`, a
`from_empty:` and a `partial:` throw), resolved through the same buckets as the
beam (`ResolvedReloadGrenade`), and landed by `fight::grenades`.

| entry | grenades | throw | contact | explosion |
| --- | --- | --- | --- | --- |
| Catabolyst | 1 | from empty | 11 Impact, 31% crit, 59% status | 1,997 Corrosive, 7 m |
| | | partial | 11 Impact, 11% crit, 43% status | 203 Corrosive, 5 m |
| Coda Catabolyst | 3, a 30° fan | from empty | 11 Impact, 31% crit, 59% status | 658 Corrosive, 5 m |
| | | partial | 11 Impact, 11% crit, 43% status | 74 Corrosive, 3 m |

Every explosion falls off 100% to 50% from where it landed.

1. **FROM EMPTY IS A READING, NOT AN ASSUMPTION.** The reload asks the magazine
   before it refills it — fewer than one whole round is empty, the Incarnon
   transmute's own reading — and every "on reload from empty" rule reads that
   one answer: which grenade flies, the innate **-20% reload speed**
   (`reload_from_empty_speed`, *"additive with Quickdraw"*: 1.7 s becomes
   2.125 s), Resonant Restore, Renewed Horror, and a pile an empty magazine
   clears. The default list reloads only when it cannot fire, so its reloads
   are all from empty; `reload,if=magazine.pct<=N` inserted above it reloads
   early and throws the partial grenade. A full magazine cannot be reloaded,
   so a reload rule is passed over while it is.
2. **SEPARATE RELEASE AND FLIGHT CLOCKS.** The throw rides the reload animation
   and releases at the normalized marker (`from_empty_release_share = 0.50275803`,
   `partial_release_share = 0.34999999`), scaled by reload speed. Each released
   grenade flies at `33 m/s` under `KinematicGravity = 1` (`-9.8 m/s²`) and
   queues its own landing event (`Entity::ReloadGrenade`) on its arrival clock.
   At base reload speed the empty grenade releases at 1.06836 s, the refill
   marker is at 2.01875 s, and uninterrupted firing resumes at 2.125 s. The
   partial throw releases at 0.595 s in a 1.7 s reload.
3. **WHERE IT LANDS IS GEOMETRY.** The Coda's three grenades fan `30°` edge to
   edge (`-15°`, `0°`, `+15°`) about the aim direction. In the standing 3D pose the fan starts at the hand and aims at the reticle endpoint. Each grenade traces its
   ballistic arc until hitting a body or surface; its blast falls off from the
   detonation point, takes no headshot, and ignores Fulmination. The contact
   hits a body only on direct collision.
4. **MULTISHOT DOES NOT RAISE THE COUNT** — *"Multishot does not affect the
   reload grenade"* is on the page's Bugs list, which is to say it is the game.
5. **Synth Charge** scales ModifiedBase on the beam tick that empties the
   magazine (tick 74 on a 37-round Coda at 0.5 ammo/tick), the empty grenade's
   contact and blast, and the statuses those hits apply. The partial grenade
   uses its ordinary base. Progenitor damage applies separately to each part.

**CONDITION OVERLOAD REACHES THE CONTACT, MULTIPLYING, AND NOTHING ELSE OF THE
THROW.** The catalog names exactly the contact — *"Catabolyst | Partial Reload
Impact | Projectile | 11 | 11 | 100% | Multiplying"* and the same for *"Reload
From Empty Impact"* — so the contact carries a class of its own
(`contact_co_behavior`, the part's `ResolvedLingering::co_behavior`), the
explosion takes none as every AoE part does, and the beam, absent from the
table, is the ordinary Adding. The Coda carries the family's rows.

**CRITICAL MUTATION IS A GLOBAL BUFF** (M107): the beam takes it as well as the
grenade. Each kill — the beam's or a grenade's — adds +30% crit chance and crit
damage at once, relative and in the crit mods' buckets, capped at 300%; every
crit roll the weapon makes reads the pile as it stands. The first grenade death to observe a new weapon fire-group byte schedules
one check for the next simulation update. At that update the script counts
different enemy avatars hit by explosions and clears the shooter's list.
Fewer than three costs one stack, 30 percentage points at max rank. Three or
more preserve the current bonus. Later explosions cannot change a completed
check. The byte advances on weapon fire and wraps after 256 emissions.

### Blobs — the Stug's pile (§7.3)

A blob is an entity attached to a body part. Contact only creates or feeds it;
there is no direct damage instance. Its first attached tick lands on creation,
then once per second on its original clock. Each addition refreshes the 1.5 s
fuse without moving that clock. Expiry explodes immediately, with no fractional
tick or tick at the expiry instant (M127).

| entry | cap | attached base per stack | explosion base per stack | maximum explosion radius |
| --- | --- | --- | --- | --- |
| Stug | 10 | 4 Corrosive | 75 Corrosive | 2.8 m |
| Stug (Incarnon Form) | 5 | 50 Corrosive | 200 Corrosive | 2.8 m |

1. **Multishot rolls integer stacks**, using the ordinary multishot draw:
   1.6 supplies one or two, never a fixed floor. One projectile carries them.
2. **Flat evolution damage is paid once** per tick or explosion, before the
   mod buckets: with Overcharge Blast and Hornet Strike, attached damage is
   `(per_stack * stacks + 300) * 3.2`. Evolution IV reaches both parts.
3. **Birth and merging differ** (M109). A blob born full bypasses the stack
   callback and waits for expiry. A growing merge to the cap detonates at once
   and discards excess stacks; feeding a blob already full only refreshes it.
   Spawn quantities beyond the first capped blob are not fully traced.
4. **The head's explosion takes the additive headshot bracket over a 1x base**
   and carries it to every victim (M127). Attached ticks take no head multiplier.
   Both parts use AoE crit/status rules through `field_tick`.
   The main explosion is declared `explosion_direct_events`: it takes
   weak-point hit/kill triggers and conditional weak-point crit chance, and
   eligible headcrits double crit damage inside the tier formula. Acuity's
   weak-point damage addition does not reach it (M127: 4681 yellow, 7802 orange).
   Attached ticks roll crits independently and take no such direct events or
   Acuity bonuses; their ordinary kill triggers remain active.
   Cold's received crit damage reaches the explosion, not attached ticks.
   Puncture's received crit chance follows the same direct-hit class rule.
   Both parts exclude Galvanized Shot's per-status damage payload (M127).
   This is Stug's measured per-part GunCO rule; other weapons follow their
   own catalog entries (CATALOGS.md). It does not establish an area-tag rule.
   Radius, direct-hit crit/events and Acuity damage are separate properties.
5. **Contact and an enemy-attached explosion each charge once** in the base
   phase, independently of multishot and explosion victim count. Attached ticks
   and ground damage do not charge. Each charge buys four Incarnon rounds.
6. **The two forms never combine piles.** Identity includes owner, form, body
   generation and body part. Multiple attachment patches within one body part
   are not represented. A dead body's pile stays at its position but cannot
   charge from a replacement individual.

Attached ticks use a 2 m radius and 100% falloff. One stack explodes at
0.3 m. Merged stacks use `0.25 + (2.8 − 0.25) × stacks / cap` metres
(GUN-3D-PHYSICS-CLOSURE-01, StackableProjectile). In 3D the child script
(PROTO 5) limits each launch to five and the live population to 70.
For at least two available slots, scale the launch limit by the stack
fraction, round down and emit at least two. Zero or one slot yields that
many children. With five slots the counts are 2, 2, 3, 4, 5.
Each travels at 7.5–15 m/s with 15–75° launch pitch, gravity multiplier
1.25 and restitution 0.75. Avatar crossings spend no bounce and deal no
damage. Each surface explosion, including the third hit or 4 s expiry,
deals 200 Corrosive in 1.5 m. The contact callback sets the terminal
multiplier to 1. Each explosion reads the live Enervate bonus and submits
one hit across all recipients, counting any tier-two or higher crit.

Declared in `blob:` (`BlobSpec`), carried through `BlobBase` and
`ResolvedBlob`, and scheduled by `fight::entities`. Blob events can fill the
gauge and start a transform between shots. Blazing Barrel stacks on firing in
either form without a timer; reload or either transform clears it (M126).
Installing the adapter removes charged alternate fire, outside this model.

### Entities — one list, one order (§7.4)

An ENTITY is what an attack or an event puts into the fight to act on a clock
of its own: a Torid's cloud, a Stug's pile, a Grimoire's orb, an Okina's
spectral dagger, a Catabolyst's reload volley, a Vectis Incarnon's embedded
orb. `fight::entities` holds them in ONE list and settles them in ONE order:
whatever is due first acts first, whatever its kind, ties in the order they
were made, because each event changes what the next one sees.

- **What each deals** goes through `field_tick`, the one settlement for a timed
  damage instance — its own crit and status roll, Area of Effect rules where it
  is one.
- **How each exists and what it does** is its kind's own step: a cloud ticks on
  the body it is stuck to and everyone standing in it; a pile waits for its
  fuse; an orb flies and strikes one body in reach; a dagger orbits, seeks and
  strikes; a volley lands where it was thrown; an embedded orb follows the
  timeline below.
- **Whose it is.** Each carries the seat that made it and is settled under that
  seat's live windows.
- **When it is settled.** Before every landing and every pull of its seat, and
  at the end of the engagement — so a pile whose fuse ran out goes off before
  the round that would have fed it lands. Nothing acts at or after the end.

### The embedded orb — the Vectis Incarnon's (§7.5)

Every landed Incarnon round leaves an orb in the body it hit (wiki
`Vectis_Incarnon_Genesis`; measured M117). Declared as `embed:` in the attack
(`data::weapons::EmbedSpec`: a `hit:`, what it does in a body, what it does in
a head, and an `explosion:`).

| landed in | what the orb does | +200 base, Serration, x1 combo |
| --- | --- | --- |
| a body | hits at once, then twice more a second apart | 596, 596, 596 |
| a head | hits at once, then 0.4 s later explodes in two simultaneous hits | 596; 1484 + 1484 scoped |

1. **IT CARRIES THE SHOT** to every hit: the chamber's first round and the shot
   combo counter as they stood when it was fired (835 x 3 off a first round,
   1193 at x2).
2. **THE EXPLOSION TAKES THE HEADSHOT BRACKET, NOT THE HEAD.** It reads `1 +`
   the additive headshot bonuses — the scope's +60%, Deadhead — and not the
   head's location multiplier: 1484 = 927.5 x 1.6 scoped, 1762 with Deadhead,
   927.5 from the hip.
3. **IT IS AREA OF EFFECT DAMAGE**: no Cold crit damage, no Puncture crit
   chance, its own crit roll per hit (5195 beside 1484 off one headshot).
4. **ONE ORB PER LANDED ROUND**, each its own; several in one body never merge.

### Continuous (beam) weapons

Trigger "Held". Two rules differ from a gun, both from wiki Continuous_Weapon
and Multishot, and both are implemented (`WeaponBase::continuous`, set from the
data module's trigger).

**`fire_rate` is TICKS per second**, not shots. Torid Incarnon: 8.

**Multishot MERGES.** VERBATIM (Multishot, Continuous Weapons): *"additional
beams that hit the same target instead merge into a singular damage tick. This
combined tick has damage **and** Status Chance equal to the **sum** of the
individual beams, but the Critical Chance is still equal to that of a single
beam."* The multiplier is the ROLLED integer, which the page works out
explicitly (*"When multishot rolls a value of 2, the status chance of that
damage instance would be 2 x 40% = 80%"*). Three consequences the page names,
and all three fall out of merging rather than needing their own code:

- Damaging status effects are *"affected **twice** by multishot"* — the summed
  status chance produces more procs AND the merged instance's ModifiedBase makes
  each payload bigger.
- *"Forced status effects … are applied after the damage instances are merged"*,
  so one forced proc per tick instead of one per beam — *"the number of forced
  procs being lower than expected"*.
- Crit chance is unchanged, so a beam gains nothing from multishot on the crit
  roll — only one roll happens.

**THE EXPONENT.** "Affected twice" means the DoT goes as multishot **squared**,
and it is the one number about beams that is routinely misremembered. The usual
guess is that a beam trades proc COUNT for proc SIZE and comes out even — a fair reading of "multishot cannot add a beam", and
the reason it is worth writing the table out. It does not trade: the merge sums
BOTH halves, so nothing is given up.

| at multishot `M` | procs per tick | payload each | DoT total |
| --- | --- | --- | --- |
| gun | `M × SC` | 1× | `M` |
| beam, ROLLED status | `M × SC` | `M×` | **`M²`** |
| beam, FORCED proc | 1 | `M×` | `M` |

The forced row is the exception the wiki states in the same breath, and it is
what the "even trade" intuition actually describes: *"their damage output is
not affected twice by multishot, instead being equivalent to use on standard
weapons."* One proc a tick carrying `M×` = the gun's `M` procs carrying 1×.
Hunter Munitions on a beam is therefore linear; the weapon's own status chance
is not. DIRECT damage is linear either way — `M` instances of 1× on a gun, one
instance of `M×` on a beam — which is the half the intuition gets right.

What a beam pays for all this is the crit roll: one per tick, not `M`.

`a_beams_dot_scales_with_multishot_squared` asserts every row of that table
exactly (status chance pinned at 1.0 so the proc counts are not sample means).

**Central-beam multishot exclusion.** Innate multi-beam weapons with a fixed
central beam (Phantasma, Phantasma Prime: `5 + 1`; Phage: `6 + 1`) declare
`has_central_beam: true`. Multishot mods and live relative multishot grants
scale the outer beams only: `1 + (base - 1) × (1 + MS)`.

**Damage RAMP.** Continuous beams initialize a fresh target's countdown to
`1 / fire_rate` and advance elapsed ramp time before sampling the damage
factor. Each tick therefore samples `progress = min(1, elapsed / rise_seconds)`
after adding its tick period `1 / fire_rate`, so higher fire rate emits an
earlier first tick at a lower first-tick share
(`floor + (1 - floor) * min(1, 1 / (fire_rate * rise))`). Idle gaps past
`cooldown_delay_seconds` decay elapsed time by `rise_seconds * cooldown_divisor`.

Every held beam declares its ramp floor, rise time, cooldown delay, cooldown
divisor, and per-target flag (`beam_ramp_floor` and `attack.beam_ramp` /
`attack.beam.ramp`). The ramp multiplies BOTH the direct hit and the status DoT
`ModifiedBase` (MEASUREMENTS **M133**: Phantasma Prime ramp floor `0.02` at
`12/s` gives `15.61%` on tick 1 -> `14.05`, matching measured `14`, and
669–690 at 10 Heat stacks over the ramp window).

**Source:** measured **M133**. **Status:** verified.

#### A beam's GEOMETRY — sphere and chain (Torid Incarnon)

Shape, not a damage part. It lives in `attack.beam` and is deliberately **not**
a `radial:`, because in this engine that word means *a second damage instance*
and the wiki forbids that reading: *"The damage radius is not a separate damage
instance from the beam, so a target that is directly struck by the beam is still
only hit once."* Adding a radial here would double-count the one target the
arena has.

| field | Torid Incarnon | |
| --- | --- | --- |
| `range_m` | 37 | Punch Through *"has no effect on the behavior of the beam"* |
| `damage_radius_m` | 2.3 | the impact sphere; **Firestorm (Primed) enlarges it** |
| `radius_takes_multishot` | false | *"only targets directly hit by the beam benefit"* |
| `chain.hops` / `range_m` / `damage_per_hop` | 5 / 7 m / ×0.75 | a SEQUENCE of hops, each 75% of the one before — not five simultaneous targets |
| `chain.origin` | `radius_targets` | *"chain independently to 5 additional enemies starting from **each** target hit by the initial damage radius"* |
| `chain.takes_multishot` | false | chains from sphere-only targets inherit the sphere's rule |

**Why the sphere is worth so much more than its own damage.** Every enemy it
catches becomes a chain origin, so the instance count grows as `1 + 5·Y` in the
number of enemies inside it. That, not the sphere's damage, is what Firestorm
buys — and it is why the community describes Primed Firestorm as *"more enemies
hit and more beams spawned"* rather than a damage increase.

**Multishot is asymmetric here, and it is easy to get backwards.** The merged
beam multiplier reaches the **directly struck** target and nothing else: not the
sphere, and not chains that start from a sphere-only target. Chains starting
from the directly struck target are not excluded by the wiki's wording and so do
take it.

**`chain.nodes_have_radius` is `false`, on an argument rather than a citation.**
The sphere is **not an explosion** — it is the beam's hit-detection volume. An
explosion here is a separate damage instance with linear falloff (§Area of
Effect above), and every `radial:` in `data/` carries one; this sphere carries
none, because the wiki denies it the thing falloff attaches to: *"The damage
radius is not a separate damage instance from the beam."* That is also why a
directly struck target *"is still only hit once"* — one instance, and the sphere
only widens who receives it.

A sphere at a chain node could not belong to the beam, whose contact point is
elsewhere, so it would have to be the node's own damage instance — an explosion
needing a falloff nothing documents. Hence `false`, on this argument. It also
explains the datamined asymmetry: no radius on the Incarnon attack, a falloff on
the Poison Cloud, because only one of the two is a damage instance.

**An argument is not a measurement.** MEASUREMENTS **M15** stays open; its Y=1
protocol is what settles this, and it also explains why counting damage numbers
in a clump cannot.

**Single-target impact: none.** Nothing in this block feeds a damage number
today; the arena has one enemy and the sphere cannot hit it twice. The panel
states the (mod-scaled) radius so an equipped Firestorm is not invisible, and
the rest is the multi-target model's input.

**Source:** wiki Torid Incarnon Genesis (verbatim throughout) + user
 for `nodes_have_radius`. **Status:** geometry transcribed; the
node-sphere question is **unverified** (M15), and the 37 / 2.3 / 7 values
themselves have a SOURCE-SPLIT recorded in DATA_SOURCES.

### Multishot rides the weapon's own rounds (M119)

A shot's physical pattern is the weapon's own: one round for a rifle, a
shotgun's base pellet count for a shotgun, two independent shots for a duplex
trigger. Multishot adds no round. It adds INSTANCES to a round, each its own
number with its own crit and status roll, settled in order (round 1 direct,
round 1 blast, round 2 …, M62) and landing where that round lands — the same
body, the same part, the same hit or miss. `resolve::Rounds` holds the layout;
each round rolls its own share of the multishot, so seven pellets at x1.9 are
seven draws of 1 or 2.

**A body the shot killed takes nothing more of it** (`Body::fallen`). The rest
of its instances there are swallowed: no damage, no status, no combo point, no
Extra Hit. A blast from any of the shot's rounds still reaches the bodies left
standing. The body stands back up when the shot is settled, and a BURST is one
shot for this — a Burston's three rounds kill one body. Anything on its own
clock (a round in flight from an earlier shot, an orb, a cloud, a DoT) reaches
the body that stood up.

**Only the round punches through.** At every body it reaches it rolls the
multishot again, each instance its own crit (two bodies punched read five
numbers), and a body it killed in front of it stops nothing behind.
Each body's rolls apply to the round's damage before critical and noncritical
bonuses. A zero or negative factor on the aimed hit cannot amplify or erase
the independently rolled hit behind it.

### Multishot perks that are not a flat bonus

Two Torid evolutions grant multishot without being a number the resolver can
fold into `panel.multishot`. Both are conditional on something only the sim
knows, so both stay separate fields the shot loop evaluates.

**Final Fusillade — `+3 Multishot on last shot in magazine`.** A FLAT add (the
evolution grants multishot outright, not a percentage of base), gated on the
pull being the magazine's last round. On the base form's 5-round magazine that
is one pull in five firing four grenades instead of one — roughly +60% average
multishot, not a rounding error.

**BASE FORM ONLY**: it does not fire in Incarnon Form, whose
magazine is the charge pool rather than a reloaded magazine, so there is no
"last shot in magazine" to gate on. Both forms load the *same* evolution id, so
the engine gates on the form's own charge-backed marker (`incarnon.is_some()`)
rather than on a weapon id — `engine::data::evolutions::apply` drops it there.

### The two ends of a magazine, and why only one of them is "the magazine was full"

Two mod families read a magazine COUNTER rather than a stat, and they are not
mirror images.

**Synth Charge** reads the ammunition remaining after the shot's cost.
A clip-fed beam can empty its magazine on a half-ammo tick. A burst that
pays one round per bullet activates the bonus on the bullet that empties
the clip. Charge-pool Incarnon fire bypasses the last-shot query.
Final Fusillade and Forceful Finality use the final burst (M116).

**THE CHAMBER FAMILY — the FIRST round, read AFTER.** Charged Chamber and Primed
Chamber both print *"+X% Damage on first shot in Magazine"*, and both pages
define it the same way: the bonus lands *"as long as the magazine counter is at
Max Magazine − 1 **after** a shot is fired"*, with the consequence spelled out —
*"when used alongside 100% ammo efficiency, make sure one shot is missing from
the magazine, since the buff doesn't apply on a completely full one"*.

On an ordinary weapon that IS the first shot out of a fresh magazine (full goes
to full − 1) and the distinction never surfaces. **AMMO EFFICIENCY is what makes
the wording load-bearing**: a free shot leaves the counter where it was, so a
full magazine pays nothing however often you fire it and one sitting at max − 1
pays every single shot. `mag_left == mag_max` at the top of the pull would have
inverted both cases — and that is the same bug DE fixed on the Vectis Incarnon
in ver 43.5 (*"Fixed the Vectis Incarnon Form benefitting from Primed Chamber on
every shot"*), which is also why the Incarnon form is NOT exempted here the way
Synth Charge's own card exempts it.

**ONE BRACKET, TWO CARDS.** Charged Chamber is *"multiplicative with other
damage mods"*, Primed Chamber *"is applied multiplicatively after all other
modifiers from mods and abilities"*, and they *"stack additively with each other
for up to 140% bonus damage"* — so the two sum and the sum is one factor beside
Double Tap's and Synth Charge's. They are deliberately NOT a mod family:
*"Despite its name … it is not the 'Primed version' of Charged Chamber, and thus
can be equipped alongside it."*

**AND IT REACHES STATUS DAMAGE** — *"The damage bonus applies to all Multishot
hits and to Status Damage"* — so the factor multiplies `mb_live` as well as the
instance. Synth Charge likewise scales the last shot’s ModifiedBase.

**A charge that eats the MAGAZINE — the Phantasma's alt fire.** Three of the
weapon's numbers are derived from one another rather than stated, and the field
that says so is `charge_ammo_per_second`:

    charge time = magazine / 11 s      the shot costs = magazine
    damage      = listed x magazine / 11

Wiki Notes, verbatim: *"Charging consumes ammo, up to a full magazine on full
charge"*, *"Damage dealt by the plasma bomb is directly proportional to the
amount of ammo consumed during the charge"*, and *"Charge rate consumes a set 11
ammo per second. Modding to increase magazine capacity will allow a longer total
charge, and thus more damage."* Confirmed in play.

**This makes Magazine Capacity a DAMAGE stat, on the only weapon in the roster
where it is one.** A magazine mod lengthens the charge, raises its price and
raises the bomb — direct hit and explosion alike — in one ratio.

WHAT THE LISTED NUMBERS ARE is the one thing the wiki never says outright, and
three of its own figures answer it between them: the listed charge time is
1.00 s, the rate is 11 ammo/s, and the magazine is 11. One second at eleven a
second IS the magazine, so the listed time is a FULL charge and the listed
15 + 73 is a full charge of the unmodded magazine. At stock nothing moves; what
changes is that the shot now costs what it spends. A full charge dealing 15 + 73
*with a magazine mod on* would falsify it.

**Plentiful Mayhem — `Multishot consumes ammo … and increases Damage by +60%`.**
Four rules, all wiki, and the per-form split is the interesting one:

- *"Damage bonus from multishot consuming ammo is multiplicative to base damage
  bonuses like Serration"* — an INDEPENDENT final multiplier, not a member of
  the base-damage bucket. Same bracket as the beam ramp and Devouring
  Attrition; it multiplies the finished instance, and the status payloads are
  left out of it (unsourced, recorded as a choice). **Attrition no longer sits
  here**: measured, its roll travels into the statuses that instance applied
  (MEASUREMENTS M37), which is what a per-instance multiplier does — this bullet
  is the reading that has NOT been measured, kept only because nothing has
  tested it.
- *"…only applies to projectiles **generated by** multishot"* — the weapon's own
  projectile never takes it. With no multishot source there is no generated
  projectile and the perk is worth **exactly nothing**.
- *"Affects both modes. In the case of Incarnon Form, it pools directly from its
  magazine"* — the extra projectiles cost a round each: from reserve Capacity on
  a magazine-fed form, from the charge pool on a charge-backed one, which
  SHORTENS the Incarnon window. The magazine round itself is never part of this;
  it comes from the magazine and always takes ammo efficiency, perk or no. The
  surcharge bills the RAW rolled multishot, not the 60%-scaled figure — the bonus is paid in damage, not billed again in ammo. **Ammo
  efficiency does not reach the surcharge at all** (✅ measured, user
  2026-07-30): the magazine round keeps its discount, every generated
  projectile pays full price, and even a 100% efficiency source does not make
  multishot free. The two ammo paths are genuinely separate systems.
- **The extras can STARVE**. Projectiles are produced in
  order, each paying its round as it goes, and one that cannot pay **is not
  fired at all** — the same rule as running dry normally. With 3 charges left
  and a 4-multishot pull: the round is spent, two extras fire, the third does
  not exist. So the perk degrades as the pool empties instead of holding a flat
  value, and a starved pull is cheaper AND weaker rather than being clamped
  while every projectile still flies. On a beam the merge means starvation shows
  up as a smaller merge multiplier, not as fewer instances. Pinned by
  `plentiful_mayhem_drops_the_pellets_the_reserve_cannot_pay_for`.
- *"In the Incarnon form, instead of increasing the damage of additional
  projectiles created by multishot, all multishot bonuses are increased by 60%"*
  — because a merged beam has no separable generated projectile to scale.

**The two branches agree in expectation**, which is the tell that this is one
perk stated twice rather than two perks. With multishot `M` and base multishot
1, in units of one un-bonused projectile:

| form | mechanism | expected damage |
| --- | --- | --- |
| base | 1 original + (M−1) generated, only the generated ×1.6 | `1 + 1.6(M−1)` |
| Incarnon | multishot bonus (M−1) scaled ×1.6; merged beam's damage ∝ multishot | `1 + 1.6(M−1)` |

Identical. Note the identity **needs base multishot = 1.0** — both Torid forms
are, but a weapon with innate multishot > 1 would split `1 + 1.6(M−1)` from
`base_ms × (1 + 1.6·bonus)`, and this code would need the distinction.

The +60% follows a generated grenade into the **cloud** it leaves. That is where the perk's value is on this weapon: the cloud is most
of the Torid's damage, so a version that stopped at the impact would make
Plentiful Mayhem near-worthless.

**Source:** wiki Torid Incarnon Genesis + user for the two rules
the page does not state (the base-form gate, and the cloud inheriting the
bonus). **Status:** implemented and unit-tested; the ammo-surcharge basis and
the status-payload exclusion are recorded modeling choices.

### THE SNIPER RIFLE — a combo counter and a scope

**Reference:** [`Sniper Rifle`](https://wiki.warframe.com/w/Sniper_Rifle)
(§Shot Combo Counter, §Zoom Buffs), cached at `vendor/wiki/sniper_rifle.wiki`.
Both mechanics belong to the WEAPON rather than the build, the counter is
built only while scoped in and the zoom buff paid only there, and neither is a
stat on the panel — which is why they are stated on the weapon's card.

**The Shot Combo Counter.** Every sniper rifle has a *Minimum Combo*, the number
of landing hits before the counter pays anything:

> "Each Sniper Rifle requires a minimum number of shots, referred to as
> *Minimum Combo*, before the Shot Combo Counter activates, starting with a
> damage bonus of 1.5x. Another 0.5x damage is added to the counter each time
> the Shot Combo Counter reaches a number of hits three times the amount needed
> for the previous damage bonus milestone."

    threshold(k) = min x 3^k        multiplier(k) = 1.5 + 0.5k        (k >= 0)

Below `min` the multiplier is 1.0. `SniperCombo::multiplier` WALKS that ladder
rather than evaluating `1.5 + 0.5*floor(log3(hits/min))`: `log3` of an exact
power of three is not exactly an integer in binary, and the floor lands one
short wherever the division rounds down — which is every tier boundary, the
only place the answer changes.

The Vectis Prime page's own table diverges from the page's own formula at tier
7 (it prints 3675 and 11025 where `5 x 3^k` gives 3645 and 10935). The formula
is implemented; the divergence is recorded in
`data::weapons::sniper_tests::the_combo_ladder_is_the_wikis` and is unreachable
in any fight this sim runs.

**What builds it.** One per LANDING hit — *"weapons with Multishot will count
each successful hit from the same shot as multiple shot instances"*, and per
enemy under Punch Through or ricochet. *"Area-of-effect and damage over time do
not affect the Shot Combo Counter"*, so only the direct part of a shot counts,
while the multiplier applies to the whole shot (the wiki calls it a bonus to
"total damage"; the Vectis Prime page's column header calls it a "Total Base
Damage Multiplier"). It is read AFTER the hit is counted (M118): at 4 on the
Vectis Prime, the hit that takes it to its Minimum Combo of 5 already pays
x1.5. A hit that does not build it — from the hip — pays the count as it
stands.

**What takes it.** *"Reduced by 1 after a short period of time that no
successful hits have been made, or if the player misses a shot. All sniper
rifles have a 2 second combo duration, with the exception of the Lanka, which
has a 6 second combo duration."* Decay is by ONE and never a reset, which is
why a sniper that keeps firing never loses it. A miss takes one point too, and
only while scoped in: a miss from the hip takes nothing (M117). A shot misses
only past point blank (docs/UNMODELLED.md), and a sniper that cannot miss says
on its card that its counter is the ceiling.

**Where the gate is.** Measured (M117): only a scoped hit BUILDS the counter,
and the multiplier is paid scoped or not — the wiki's "building combo and
benefiting from its multiplier requires being scoped in" holds for the first
half only. `build::loadout::resolve` carries `sniper_combo` either way and sets
`sniper_combo_builds` from the Tenno's aiming, the one place that decides, so
the simulator and the optimizer agree without either knowing what a sniper is.

**In an Incarnon cycle** the counter is the WEAPON's. `FightParams` for a cycle
is built from the INCARNON panel with the base form hung off `cycle.base_form`,
so the loop reads the SPEC from whichever form declares one and reads whether a
hit counts and pays off the ACTIVE form. Measured on the Vectis Prime (M117):
the count carries across the transform both ways, the Incarnon form builds it
with its direct hits only, and every part of its shot pays it — so both Vectis
Incarnon forms declare the counter and the scope their base forms carry.

**The scope.** Each zoom level carries a buff — crit chance, critical
multiplier or headshot damage depending on the weapon — and *"these zoom buffs,
which are intrinsic to the weapon and cannot be modified, generally stack
additively with similar buffs from mods"*. The Vectis Incarnon Genesis table
confirms the bracket from the other side, calling Sharpshooter's +25% headshot
damage "additive with Target Acquired, Vectis's Scope bonus, and similar
bonuses". A scope declares every level, lowest first (`ScopeSpec`), each with
the one kind it grants — headshot damage, a relative crit chance or multiplier,
or the Lanka's flat crit chance applied after mods.

**The level is a play mode.** *"Sniper Rifles can adjust the magnification of
their zoom by tapping the alt fire key"*, so every multi-zoom scope exposes
each magnification as an explicit play mode (`data::weapons::play_modes`),
highest zoom first (`zoom_2`/`zoom_1`, `zoom_3`/`zoom_2`/`zoom_1`, and matching
`<mode>_zoom_<n>` ids for alternate, cycle and transformed modes). Retired bare
mode ids on multi-zoom snipers fall back to that mode kind's highest zoom.
`resolve` applies that mode's zoom buff while `aiming` is true and ignores
scope bonuses when hip-firing, keeping the scenario setting purely on aiming
on/off.

**Roster:** every sniper's levels from the wiki's Zoom and Minimum Combo table —
the Vectis 3x / +30% and 4.5x / +50%, the Vectis Prime 3.5x / +40% and 6x / +60%.

**Status:** implemented and unit-tested against the wiki. NOT yet confirmed by
an in-game measurement — see docs/MEASUREMENTS.md.

### EXTRA HITS — a second instance, not a multiplier

**Reference:** [`Extra_Hit`](https://wiki.warframe.com/w/Extra_Hit). Read that
page before touching anything in this section; it is the only place the rule is
written down in general form, and every ability and arcane that grants one
inherits from it.

> **Extra Hit** is a unique buff that adds an additional hit to the target,
> dealing a percentage of the original damage value and independently rolling
> Status Effects. An Extra Hit may have different damage type distribution than
> the original hit; this is unlike Multishot, which always inherits the original
> hit's stats.

```
Extra Hit Damage = Weapon Hit Damage × Extra Hit Percentage
                   × (1 + Faction Damage Bonuses)

Weapon Hit Damage = Base Damage
                    × [ 1 + Elemental Bonuses
                        + Unmodded Impact Distribution   × Impact Bonuses
                        + Unmodded Puncture Distribution × Puncture Bonuses
                        + Unmodded Slash Distribution    × Slash Bonuses ]
                    × (1 + Damage Bonuses)
                    × (1 + Faction Damage Bonuses)
                    × Additional Multipliers
```

`Additional Multipliers` are the crit multiplier on a critical hit, the enemy
body-part multiplier, and "external weapon buffs that do not fit into other
bonus categories".

**Everything surprising about it falls out of `Weapon Hit Damage` already
containing a faction layer.** The bonus appears twice in the pair of formulas,
so an extra hit is worth `pct × (1 + faction)` of the hit rather than `pct` —
26% on the card is ×0.40 of the hit at a Primed Bane's +55%. The engine never
writes a 2: it multiplies the finished instance and applies
`faction_at_time` once more, and the layer count follows from what triggered it.

**And the body part twice ON XATA'S WHISPER ONLY**, which the `Extra_Hit`
formula does not show and the ability's own page states outright — *"The
ability double dips on faction damage, and body part weaknesses"*. A
3× headshot is 3× on the hit and 3× again on Xata's extra hit off it. Every
other member's instance is a forced 1× weak point — Xata's is *"the only extra
hit that does not have a forced 1x weakpoint multiplier"* — so Toxic Lash and
Resupply carry the part once, inside the hit (`body_part_again`).
`fight::fire_extra_hits` takes the part as `part_again` from the caller,
because only the caller knows whether its instance struck a body part at all.

**And the hit before quantization**: the extra hit copies the unquantized
`Weapon Hit Damage` (`FightParams::extra_hit_bracket`; M40's 135 and 63 tell
the two readings apart).

**The percentage's bracket is the BASE ATTACK's, not the triggering
instance's.** `Unmodded Impact Distribution` is the phrase that says so: a
Heliocor slam whose own damage is 100% Impact still scales its extra hit by
`1 + 0.6 + 1.2×0.85 + 1.2×0.1`, the IPS shares of the ORDINARY attack. `FightParams::extra_hit_bracket` is that number, and each
call site passes the ratio between it and its own instance's bracket — exactly
1 on a direct hit, and the whole correction on an explosion or a detonation.

**What triggers one, and what does not.** A WEAPON damage instance does: the
direct hit, each multishot pellet separately, the explosion, "most non-standard
weapon hits ... including Acid Shells and Concealed Explosives". A status
payload does NOT — with one exception, filed by the wiki under Bugs:

> Only Xata's Whisper will be triggered by blast Detonations, no other extra hit
> will.

`triggered_by_blast_detonation` is that member's flag; `fire_extra_hits` skips
every other member off a detonation.

That detonation case is where three layers of faction stack up (the detonation
is already at `faction_at(f, DEPTH_PROC)`) and where the extra hit takes a full
elemental bracket the detonation itself is denied. **Measured** — MEASUREMENTS
**M40** decodes a supplied capture line by line.

Two more rules the engine follows from the same page:

- *"If a hit that would trigger an Extra Hit kills the enemy, the Extra Hit will
  not be triggered."* The call sits after the kill check, so this costs a line
  of placement rather than a condition.
- *"Damage over Time status effects created by an Extra Hit will use the Extra
  Hit Damage as Modded Base Damage"*, and they take faction a third time. No
  extra hit in the roster grants a DAMAGING element yet (Xata's is Void, whose
  proc is a Bullet Attractor), so this is a claim nothing collects on — it is
  written as `InstanceScale { mb_live: raw, .. }` and `DEPTH_DERIVED_PROC` so
  that the first one that does is right without an edit.

**Void status (`RadiantBulletAttractor`)** counts as one Condition Overload
status type and, in 3D fights, spawns a single `2.0 m` spherical bullet
attractor (`Strength = 1.0`, `EnforceMinSpeed = false`) on the struck target
for `3.0 s × status duration` (rank-dependent, up to `2.0 s` unscaled for
`Point Attraction`). First spawn locks `AutoTargetPart` (`HEAD` for a head proc
or `Point Attraction`'s `SetHitPart(1)` script packet when the target has a
`HEAD` hit proxy, `TORSO` for a body proc, `ANY_PART` when no matching hit
proxy or contact token exists). Standard reapplication extends the expiry to
`max(old, incoming)` while preserving the existing `AutoTargetPart`; `Point
Attraction` keeps equal or longer windows untouched and otherwise removes slot
13 and spawns a fresh `HEAD` attractor. Bone-attached `HEAD`/`TORSO` attractors
center the capture sphere and `GetAimPoint` on the matching proxy; `ANY_PART`
(or missing proxy) attaches the capture sphere to the victim root while
`GetAimPoint` falls back to the bounds midpoint. Incoming hitscan traces and
continuous beams capture once (`0 <= t < L` or midpoint when starting inside)
and reissue a single secondary ray toward `GetAimPoint` with punch-through and
trace width preserved. Physical projectiles (except `CanBeAttracted = 0`
opt-outs loaded from `data/geometry/ballistics-runtime.yaml`) steer tick-by-tick
(`InstantTurn` vs gradual angle cap and speed decay), with `WaveProjectile`
duplicate-target suppression (`ClearHitEntitesOnContact` resets hit history on
bounce for Tenet Arca Plasmor) and base projectile primary-hit retention across
re-capture. Scourge's thrown field spawns a separate `1.0 m` `HEAD` attractor
(`EnforceMinSpeed = true`, `5.0 s` lifespan) on enemies within `14 m`.

**Sources of extra hits, from the wiki's table** (Xata's Whisper, Toxic Lash
and Resupply are implemented — docs/EXTRA_HIT.md §"The members"): Toxic Lash
20–30% Toxin, Xata's Whisper 17–26% Void, Silken Stride 10–40% Toxin, Resupply
10–25% selectable, Uriel's Demonium Rune 30% Heat; Reconifex's Active Reload
25% Heat; Melee Duplicate 100%; Primary Debilitate's 0-damage status application
— which this engine already models, from the other end, as MEASUREMENTS M33/M37.

**Source:** wiki `Extra_Hit` + `Xata's Whisper` (M40) + a supplied player
capture. **Status:**
implemented and unit-tested; the Blast chain is measured, the lingering-field
trigger is an open question stated in M40.

### Lingering damage FIELDS (zones)

A third kind of attack part: an area that **persists and ticks**, rather than
landing once. The Torid's grenade is the reference — it disperses a cloud that
keeps damaging whatever stands in it.

Torid's Poison Cloud, from the weapon data module: **40 Toxin, 1 tick per
second, 10 s, 3 m radius**, its own **15% / 2.0×** crit and **25%** status,
falloff `start 0, end 3, reduction 1.0` — note `reduction 1.0` means the
damage falls to **zero** at the rim, unlike the Laetum radial's 0.2.

The field belongs to the weapon's BASE state. Read the data module's attack
list as the two STATES of a transform weapon, not as parallel attacks: Torid's
`Grenade Impact` + `Poison Cloud` are the two parts of one base-state shot
(direct + field, the same shape as the Laetum's direct + radial), while
`Incarnon Form` is the other state entirely — a beam, which the wiki gives a
2.3 m radius and a 5-target chain the module's summary does not enumerate.

A zone follows the radial's rules (no body-part multiplier — "headshot
multiplier of 1x and cannot trigger headshot conditions"; its own crit and
status rolls — "initial hit and explosion apply status separately"), plus:

- **The direct hit and the field both apply.** Grenades *stick* to whatever
  they hit, so a directly-hit enemy takes the impact AND cannot leave the
  cloud: the wiki calls this out as guaranteeing "the maximum possible
  damage". In a single-target arena that is the normal case — the target
  takes every tick.
- **Ticks are weapon damage, not a status DoT.** They roll crit per tick and
  scale with the weapon's mods; they are not a Toxin *proc* and do not share
  the status DoT's coefficients.
- **No self-damage, no self-stagger** for this one (self-damage was removed in
  Update 27.4.3; the page states the explosion "does not inflict
  self-stagger").

**Condition Overload: the field DOES take it — on the attached target only.**
This reverses an earlier inference here (that the CO catalog's "no radial/AoE"
exclusion covered zones). The catalog has a category for exactly this shape,
and Torid is its named example on the excluded side:

> applies: "**Embedded Cloud** — *(e.g., Pox)* only on directly-embedded
> target."
> does not: "**Embedded Cloud Radius** — *(e.g., Torid primary fire)* on every
> non-directly hit target."

The Torid page says the same thing from the weapon side: *"Galvanized Aptitude
is multiplicative to base damage sources on direct hits and resulting clouds of
regular form. Clouds receive the multiplicative bonus **only on the attached
target**."* And the catalog row gives the class outright:

| weapon | attack | type | base | CO base | % | behavior |
| --- | --- | --- | --- | --- | --- | --- |
| Torid | Main-fire | Projectile | 100 | 100 | 100% | **Multiplying** |
| Torid | Toxin AoE Cloud | AoE | 40 | 40 | 100% | **Multiplying** |
| Pox | DoT Cloud | AoE | 20 | 50 | 250% | Adding |

**The class is per FORM, and the Torid proves it.** Those two rows are the BASE
form. The Incarnon form has **no row**, and that absence is a POSITIVE statement
rather than a gap: the table enumerates exceptions, so an attack it does not
name is ordinary — **Adding at +100%**, joining the base-damage bucket like
Hornet Strike (confirmed,). Inferring the class from a sibling
form would get it exactly backwards. Both halves of the Incarnon form's CO
behaviour follow from that one absence: the class *and* the 100% base.

So one weapon runs both classes depending on which form is out — Multiplying
listed for the base form, Adding by omission for the Incarnon — which is why
`co_behavior` is per-form weapon data rather than a weapon-wide property. Note
the 100% in the two listed rows likewise holds *with evolutions equipped*: the
Torid takes no exclusion, that being Dual Toxocyst Perk 1's alone (§6).

So a grenade that STICKS to an enemy makes that enemy the directly-embedded
target, and every tick it takes carries CO. In a single-target arena that is
always the case. Pox's row adds the timing rule: *"Damage recalculates on every
tick"* — the CO bonus is read LIVE per tick from the target's current status
count, not snapshotted when the cloud is created.

**Ticks are full damage instances, and mods reach them.** Three patch notes
settle it:
- *"Fixed Torid gas clouds not receiving damage buffs from mods."* — the tick
  takes the weapon's damage buckets.
- *"Changed Critical Chance logic by allowing it to occur on Radial Explosions
  … This fixes an issue with the Torid's gas cloud not allowing for
  criticals."* — a tick rolls its own crit.
- Firestorm-family radius mods *do* enlarge the cloud (per-weapon: the Torid
  page says so explicitly).

And status is per tick, not per cloud: *"Toxin clouds can proc Hunter Munitions
on each tick of damage."* A forced-proc mod firing once per tick is only
possible if each tick is its own instance — the same damage-instance rule §7
opens with.

**The first tick lands WITH the impact** — ✅ measured (MEASUREMENTS M13): one
grenade shows the direct-hit number and the cloud's first number together, then
nine more over the remaining nine seconds. So **ticks = duration × tick rate**,
ten for a 10 s cloud at 1/s. The wiki's *"Clouds do not instantly do damage, so
enemies that are quick may run through the cloud without taking any damage"*
describes the grenade ARMING; reading it as a delayed first tick cost a full
tenth of the field's damage.

**How the sim runs it** (`engine::fight`): every landed direct pellet spawns a
cloud entity — per PELLET, since each multishot projectile is its own grenade
and its own cloud — whose first tick is due immediately. Ticks are settled
on the entity clock (§7.4), INTERLEAVED with the status settlement so that each
tick sees the statuses its predecessors applied (that is what makes the live CO
read meaningful) and its own procs still burn afterwards. Each tick runs
`settle_procs`, the same status machinery a pellet and a radial stage use — one
function, not three copies. A field carries the resolved part of the form that
SPAWNED it: a cloud outlives a transmute, and only one form of a transform group
has a field at all.

**A base-stat EVOLUTION reaches every attack part.** Commodore's Fortune,
Survivor's Edge and Elemental Balance all say "Increase Base Critical/Status
Chance", and that base-stat layer is a WEAPON stat change — the same reading
already applied to Elemental Excess's post-mod layer above, and the base layer is
the more clearly weapon-wide of the two. So the Torid's cloud takes them, which
matters: the cloud is most of that weapon's damage, and Survivor's Edge would be
nearly worthless on it otherwise. **INFERENCE, not a citation** — no source
states it either way. Nothing else in the roster is affected (only Dual
Toxocyst, which has neither a radial nor a field, and the Torid carry base-stat
evolutions at all).

Known approximation, recorded rather than hidden: the MOD-side buff state a tick
reads (Galvanized Scope's crit buff, Overwhelming Attrition's stacks) is
snapshotted at the most recent shot, not re-read at the tick. At 1.5 shots/s
that is under a second of staleness on buffs measured in seconds. Condition
Overload and the arcane runtime — the ones that matter — ARE read live.

**Overlapping fields STACK** — ✅ measured (MEASUREMENTS M13): several grenades
on ONE target run as N concurrent tick streams, not one refreshed field. That is
what makes the cloud the weapon's main damage — a 5-round magazine at 1.5
shots/s can have all five attached at once, worth up to ~5× sustained
single-target DPS over the refresh reading.

It stays a two-branch DATA field, `lingering.stacking` (`stack` | `refresh`),
selected per weapon and with **both branches unit-tested**. The Torid stacks;
the branch is not a global rule, and a future weapon may well refresh.

**Duration can be bought conditionally.** The Torid's Renewed Horror evolution
(*"On Reload from Empty: Lingering damage field duration doubles on first
shot"*) is modeled as `field_duration_on_empty_reload`, a multiplier the sim
applies to the field spawned by the first shot after an empty reload — measured
at ×2, i.e. 20 ticks instead of 10 (M13). One cloud in five on a 5-round
magazine, so under `stack` semantics a flat +20% of the cloud's total ticks.
Reverting out of an Incarnon form also refills the base magazine but is NOT a
reload from empty, so it does not arm the buff — a modeling choice, recorded in
M13.

**Source:** wiki Torid + Condition Overload (Mechanic) catalog + patch history
+ the weapon data module + MEASUREMENTS M13. **Status:** implemented; CO
eligibility and mod scaling are sourced, per-tick crit/status sourced, and the
tick clock, stacking and the Renewed Horror multiplier are **measured** (M13).

**Source:** wiki (Area of Effect, Damage Falloff) + the weapon data modules.
**Status:** unverified (needs Simulacrum measurement of direct+radial totals).

**Source:** wiki + measured. **Status:** unverified (hit-counting rules sourced
from wiki; falloff/ballistics/AoE math need measurement). **High-risk**
(CORE.md §3).

---

## 8. Target mitigation (pipeline layer [7])

> **A fight has TWO actors.** This section is about the target because the
> target is the one that takes damage — but it is no longer the only one on the
> field. `engine::arena::Arena` is the engagement: a Tenno, a `TargetParams`
> with its hitboxes, and how long they are at it. The web api and the optimizer
> each build one from the same scenario and hand it to the same constructor,
> which is what makes a search's winner scored under the fight the replay runs.
>
> The **Tenno** (`data/tenno/`, `engine::data::tenno`) is shaped like a
> WARFRAME: health, shield, overguard, armor, energy, sprint — the wiki's own
> `Module:Warframes/data` field names, so a transcribed frame fills these in
> rather than needing a second vocabulary — plus a `state` block for what the
> player is DOING. `data/tenno/default.yaml` is the NEUTRAL player: aiming, no
> frame chosen, nothing running, energy full.
>
> **Player STATE gates mods.** One wrapper covers all of it:
> `condition: aiming | invisible | airborne` in a mod file
> resolves to `ModEffect::WhileTenno(TennoCondition, …)`, which
> `build::loadout::resolve_for` asks of the fight's Tenno. All of them live there,
> aiming included — one home for one kind of fact. A gated
> effect whose
> condition is false is absent from the static buckets AND from the emergent
> specs, so the buff never arms; the panel still lists the row, tagged with the
> condition, rather than folding a number in or hiding the mod.
>
> **Player STATS scale arcanes.** `kind: tenno_scaled` reads one Warframe stat:
> `per_unit × (stat − above)`, capped at the rank's value, optionally gated on
> how full the energy pool is. Two arcanes use it, and both were `unmodeled`
> until there was a player to ask:
>
> | arcane | reads | pays |
> |---|---|---|
> | Primary Bulwark | `armor` | +1% base damage per point past 1,000, cap +500% |
> | Primary Overcharge | `energy` | 35% of max energy as multishot at ≥90% energy, cap +350% |
>
> Both resolve to a passive one-stack buff on the bucket their family already
> feeds, so there is no new damage path to get wrong — checked by construction:
> Primary Overcharge at 257 energy and Split Chamber at rank 5 give the
> identical DPS, because +90% multishot is +90% multishot. **The BRACKET each
> joins is assumed, not measured** — see MEASUREMENTS M26.
>
> The neutral Tenno has no frame, so both contribute nothing until a scenario
> says what is behind the gun. That is the honest answer to "no frame chosen",
> not a zero invented to dodge the question.
>
> What still waits on a player who can be SHOT AT, all recorded as unmodelled:
> Secondary Fortifier's Overguard gain, Secondary Surge's remaining-energy
> scaling, the Warframe abilities in §6's GunCO omission list, and self-stagger.
> `health`/`shield` are placeholders at 1; no frame has 1 health, and nothing
> may treat the value as meaningful.
>
> **The third actor: the COMPANION.** A sentinel weapon does not belong to the
> Tenno — it belongs to a companion standing beside them, and that distinction
> is load-bearing for the Galvanized mods. Their trigger is the TENNO's: the
> on-kill roll comes from the Tenno's own weapons. The buff it grants then
> applies to the Tenno **and** the companion.
>
> So `StackPolicy::BaseOnly` is not "a companion is excluded". It is "this
> arena fires ONE weapon, so when that weapon is the companion's there is
> nothing on the field to generate the stacks, and only the unconditional base
> is honest". Measured: Galvanized Chamber on Verglas Prime resolves to
> multishot x1.8 (base +80% alone); the same mod on the Torid gives x3.3
> (+80% and five on-kill stacks of +30%).
>
> That answer becomes WRONG the day a Tenno weapon and a companion weapon are
> simulated side by side — the companion would then receive the Tenno's stacks
> and the base-only rule would be understating it. The companion has no entity
> of its own yet; when it gets one it belongs next to `data/tenno/`, and this
> policy is the first thing that has to change.

**Definition.** How the target reduces incoming damage.

**Faction damage modifiers (post-U36 system).** As of **Update 36** ("Jade
Shadows", 2024-06, "Simplified Faction Resistances") the Damage-2.0
health/armor/shield **classes no longer exist**: every enemy has plain
Health / Armor / Shield, and damage-type vulnerabilities/resistances are
**faction-wide**, always active regardless of armor/shield presence:
```
vulnerable -> x1.5 incoming    resistant -> x0.5 incoming
```
Full table in `data/factions/damage_modifiers.yaml` (e.g. Grineer: +Impact
+Corrosive; Corpus: +Puncture +Magnetic; Zariman: +Void only). Special
layers: **Object** health takes no crits/status/modifiers; **Overguard** is
neutral except x1.5 Void, blocks status spillover, and grants CC immunity.

*Engine: modeled — `engine::data::factions` loads the table,
`EnemySpec::target_params` resolves the one column (`FactionDamageOverride ??
Faction`) plus the Overguard column onto `TargetParams::type_mods`, and
`TargetState::apply` scales each component by the column the POOL it lands in
reads. A hit's per-type shape travels as `TypeShares` — the same value that
answers Toxin's shield bypass. Factions absent from the table, including
Stalker and Unknown, take each damage type at its base value. Cinematic
(bleed) is exempt everywhere, as the type's own definition says. Not modeled:
the Object pool (no object target exists yet).*

**Two independent faction systems — different keys** (wiki `Faction Damage
Bonus` + enemy-module schema):
- **System A — faction damage mods** (Bane/Cleanse/Expel/Smite, x1.30 /
  x1.55 Primed): keyed by the enemy's **`Faction`**. Total-damage
  multiplier, applied a **second time to DoT ticks** ("double dipping").
  The filter requires an exact match. Grineer bonuses exclude Corrupted
  and Narmer units, and Infested bonuses exclude Techrot.
- **System B — the vulnerability column above** (x1.5/x0.5 per damage
  type): keyed by **`FactionDamageOverride ?? Faction`**. The override
  only redirects this column (schema: "faction resistance value").
- They **stack multiplicatively** when both apply (Lancer: Bane of
  Grineer x1.55 × Impact x1.5). They can also point at *different*
  factions on one enemy (a Corrupted unit with override "Corpus" takes
  Bane of Orokin but the Corpus column). **Thrax**: Faction "Unknown" →
  no faction mod ever applies; override "Zariman" → Void x1.5 column.

**A unit may carry its own multiplier INSIDE system A**
(`EnemySpec::faction_bracket_multiplier`, default 1.0; measured on the
Demolisher at 0.8 — MEASUREMENTS M89). It multiplies the finished bracket
rather than joining its sum, so it is **squared on a DoT tick with everything
else in there** (×0.8 on a hit, ×0.64 on the status that hit applied) and a
Roar stays inside it. A file states the per-hit figure and the depth does the
rest. It is **neither** attenuation (which caps an instance and a second
against Max Health) **nor** a vulnerability column (which is per component and
applied once) — a patch note removing either leaves it standing.
```
per-component = damage × bane_mult(faction match; ×2 dip on DoT ticks)
                        × column(override ?? faction, type) × pool math
```

**Independence of the type-modifier zone** (wiki `Damage_Type_Modifier`):
it is a clean per-component multiplier — no shared additive bucket, no
dilution in the bucket sense. Multiple sources of type modifiers stack
**multiplicatively** with each other; the zone is **independent** of
Damage Reduction and Damage Vulnerability systems; external buffs/debuffs
can push a modifier down to the floor of **−100% (0x)**. The only
"dilution" is compositional: ×1.5 applies to that type's *share* of the
vector (Impact at 20% of panel → ×1.5 on it = ×1.1 total).

**Toxin shield-bypass exceptions**: some enemies (e.g. **Treasurer**,
**Hounds**) cannot have their shields bypassed by Toxin at all.

**Tau Hokra Brothers**

The five brothers use the `TauSentient` combat faction. A `SymbolFilter`
matches the current faction exactly. A `Sentient`-only Bane gives no bonus
against them. Sacrificial Pressure gives +33% alone or +41.25% with the set.
The independent `RK_TAU_SENTIENT_FACTION` column applies to shields and
health. Cold and Electricity deal ×1.5, Toxin deals ×0.5 and bypasses
shields, and other types deal ×1.

| Spawn route | Health multiplier for 1 / 2 / 3 / 4 players | Incoming damage | Viral status |
| --- | --- | --- | --- |
| A · Steel Path persistent | 0.75 / 1.25 / 2 / 3 after Steel Path scaling | `PersistentEnemyResistance` ×0.25 except `DT_FINISHER`, plus ×0.5 for player melee weapons | Immune |
| B · Normal AI Director | 1 / 1 / 1 / 1 | Both route multipliers are 1 | ×2 / 2.25 / 2.5 / 2.75 health damage at 1–4 stacks |

The VIP Corrosive cap starts at four. `WEAPON_PROC_MAX_STACK` adds to it,
so +2 permits six stacks and +10 permits fourteen for full strip. The empty
`PT_RADIANT` handler suppresses the Void bullet attractor.

**Health gates and adaptation.** `SentientDamageController` stops a packet
that crosses the next health threshold at
`floor(max_health × threshold + 0.5) − 1` HP. The thresholds are 90%, 75%,
65% and 45%, each consumed once when health falls strictly below it.
Pellets resolve separately. There is no peak damage or DPS cap.

The controller accumulates 17 damage types (mask `0x0003dfff`) after type
modifiers and applicable adaptation, before armor. Shields contribute to
the totals and take no adaptation reduction. At each gate the largest
positive total wins, with ties going to the lowest damage type ID. The
controller appends the winner in chronological order (`push_back`) and
clears the totals on a new type. Slots 0–3 reduce health damage by 95%,
95%, 90% and 90% respectively. A proc uses the unadapted hit as its base,
so each tick encounters adaptation once. Bleed (`DT_FINISHER`) bypasses
both adaptation and persistent resistance.

`PT_VOID` (28) clears the slots and accumulated damage before the gate
check. Rank 40 Paracesis emits it on hit. Xata's Whisper rolls against
the weapon's base status chance. Void damage alone cannot clear the slots.
The reset preserves `mCurrentThresholdIndex`. After a reset at 50% health,
healing cannot rearm the first three gates. Crossing 45% fills slot 0
with 95% resistance.

**Hit proxies.** Both targets qualify for weakpoint effects. The
`Weakpoint` proxy (`ANY_PART`, weakness 1) adds 100 percentage points of
critical chance after mods and doubles critical damage. It receives no
headshot multiplier and keeps these bonuses on radial hits. The `Face`
proxy (`HEAD`, weakness 0) gives ×2 `DamageAtten` ×1.5 head damage for
×3 direct damage, doubles critical damage and accepts headshot bonuses.
Radial hits roll back the face's headshot modifiers. See
[standing geometry](GEOMETRY.md#aim-and-actors) for occlusion.

**Armor → damage reduction (post-U36 formula — wiki `Damage/Calculation`
§Armored Enemies).**
```
DR = 0.9 × √(armor / 2700)          armor ≤ 2700
DR = armor / (armor + 300)          armor > 2700
channel_before_armor = incoming × (1 + type_modifier) × damage_taken
```
`armor` is the value **after** all strips/debuffs (Corrosive −26%/stack to
−80%, Heat −50%, Corrosive Projection, Terrify).

**NPC armor and integer pool losses** (U45-FLOOR-ROUNDING-DOT-BATCH-01).
For each active health channel, compute `x` after the packet multiplier,
pool share, shield gate, faction resistance and damage-taken modifiers
including Viral and aura reduction. Only when `x > 1` and `DR > 0` does
armor replace it with `max(1, x × (1 − DR))`. Cinematic damage (including
bleeds) and True finishers ignore armor. A channel of 0.4 stays 0.4.
Shield gate, adaptation, aura reduction and attenuation have no minimum.

Sum the channels and write each of Overguard, Shield and Health separately
with binary32 `max(0, floor(v + 0.5))`, capped at 2147483520. Fractions
expire on each packet. The next pool receives the original packet scaled
by integer overflow divided by the rounded incoming damage. Thus 120.4
into 120 Shield stops there. At 120.6 the remaining fraction is 1/121,
worth 1 Health ungated or 0 on a gated body. Positive hits can roll primary
status at zero loss. Conditional extra hits require damage to a defense
layer, including a destructible helmet. A negative damage multiplier drops
an unforced hit and cannot heal a pool.

**90% is where the two branches MEET, not a ceiling on the reduction** —
`2700/3000 = 0.9 = 0.9·√1`. Past the cap the curve changes rather than
stopping, and DR keeps climbing (10,000 armor → 97.1%). The two facts get
told as one and are not one.

The cap is on the armor **VALUE**: level scaling clamps an enemy's initial
armor to [200, 2700]. Nothing in the model can lift it past that — Steel
Path is +100 levels and ×2.5 health/shields (*"Steel Path no longer
increases Armor values"*, Ver 36), and every mitigation factor is a
`1 − strip`, the only armor aura being Corrosive Projection. So the second
branch is written because the RULE has it, not because a fight reaches it;
`nothing_in_the_model_lifts_armor_past_the_cap` is what keeps that true.

**Armor stripping — three semantic classes** (wiki `Armor` §Removing):
1. **Percentage of TOTAL armor** (Warframe abilities, Corrosive
   Projection 18%/aura additive to 72%, Sharpened Claws, Vicious Bond):
   accumulates additively against the total — a 50% ability fully strips
   in two casts.
2. **Percentage of CURRENT armor** (Heat 50% ramped, Corrosive 20%+6%/
   stack): multiplicative factors, diminishing returns.
3. **Flat off BASE armor** (Shattering Impact −6, Amalgam Argonak −6):
   permanently subtracts from the *base* value **before level scaling**
   (so each point removes `level_multiplier` points of total armor); can
   reach full strip.
```
net_armor = (base − Σ flat_base_strips, ≥0) × level_multiplier
            × (1 − Σ total_pct_strips)         [class 1, additive within]
            × Π (1 − current_pct_stripᵢ)       [class 2: heat, corrosive]
e.g.      = armor × (1 − 0.5_heat) × [1 − (0.20 + 0.06·corr_stacks)]
                  × (1 − 0.18 · corrosive_projections)
```
Heat's strip ramps 15/30/40/50% in 0.5 s steps (2 s to max; re-procs don't
hasten it) and ramps back down 1.5 s-stepwise over 6 s after expiry;
**status-duration mods slow the ramp** (+100% duration → 1 s steps).
⚠️ The often-quoted
`armor/(armor+300)` is the **pre-U36** curve — both agree exactly at the
2,700 cap (90%), which hides the difference; at 300 armor the old curve
gives 50% DR, the new one **30%** (the U36 goal: make partial strip
worthwhile). Shields are never mitigated by armor.

**Shields vs health** (wiki `Shield`). Resolution is **per damage-type
component** of the hit vector:
- Every component except Toxin damages shields first. **Toxin (and its DoT)
  completely ignores shields** and hits health directly — but still passes
  armor DR (Toxin bypasses shields, not armor).
- **Enemy shield gate** — a **0.1 s** time window (`dt < 0.100 s`, expiring at
  exact `dt = 0.100 s`) on controllers with `EnableShieldGating = 1` (e.g.
  Crewman and Nullifier Crewman; disabled on Acolytes and Hokra Brothers):
  - **Weakpoint hits** (`Spaceman/Head` `Weakness = 1`), **Toxin** (`DT_POISON`,
    including direct Toxin, Toxin DoTs, Toxic Lash, and Toxin Elemental Ammo),
    and **True Finisher damage** (`DT_FINISHER`) bypass both shields and the
    0.1 s gate window at **100%**.
  - **HitProxy-bearing body attacks** (hitscan/projectile gunfire, beams, gun
    radials/explosions, direct melee swings, melee slams, Electricity/Gas radial
    proc ticks, Blast 10-stack/death radials, Secondary Irradiate) leak **5%**
    (`0.05`) on both the breaking hit's overflow and follow-up hits inside
    `dt < 0.100 s`.
  - **Null-HitProxy packets** (`*pkt->mHitProxy == NULL`: Heat DoT ticks, Slash
    `DT_CINEMATIC` DoT ticks, Blast 1.5 s single-target expiry, non-Toxin body
    Lua `AddDamage` extra hits) take **0%** while the gate is active.
  - Partial shield recharge (`+1` shield) re-arms the full `0.1 s` gate on NPCs.
- **Destructible `ArmourGroup` helmets** — `RifleSpacemanDamageController`
  (Crewman) carries a flat `100` HP `HEAD` `ArmourGroup` (`ScaleHealth = 0`,
  `AllowCarryOverDamage = 1`, `ProtectedByShields = 1`, `ProtectedByOverguard = 0`).
  After shield split, shield-gate, NPC armor DR, and `floorf(x + 0.5f)` rounding,
  headshots deduct up to the remaining 100 HP from the helmet before carrying
  excess damage over to Health (`RemoveProcs = 0`, `NotifyWeaponOnDamaged = 1`).
- Natural enemy shield recharge uses each body's own DamageController. Ordinary
  Crewmen and Techrot Babau start at 10% of maximum shield per second. The six
  Acolytes use the flat controller rate of 50 shield per second. Their shared
  Lotus controller supplies the acceleration of 1.5% of maximum shield,
  scaled by the NPC recharge-rate curve. The delay curve scales the 3 s and
  5 s endpoints down to floors of 0.5 s and 3 s. Losing shield consumes the
  remaining two bars of shield exhaustion. Partial hits interpolate the delay
  by the remaining fraction; depletion starts the maximum delay. A fresh
  individual starts at full shield with fresh exhaustion and timers.
  WFSim advances recharge at a deterministic 60 Hz. Each frame advances the
  active recharge clock, queries the current rate, retains fractional shield
  points, and credits whole points up to the maximum. Magnetic and Frozen
  suppress recharge. Overguard has its own pool and does not recharge here.
  Native bindings: M8, DamageController shield setter 0x29d0e0, delay
  0x9e2980, rate 0xc94500, per-frame updates 0x159ef7f and 0x123a980,
  fractional credit 0xc1df00. [Enemy shield adjustments](https://www.warframe.com/en/patch-notes/pc/36-0-0).
- Magnetic status: +100% damage to shields/Overguard on the first stack,
  +25%/stack after (max +325%), and blocks natural shield regen. A shield or
  Overguard break snapshots the current Magnetic count. Its Electric damage
  source uses the two BaseMagneticDamageProc coefficients. Multiply each
  broken maximum by 0.0005 for Shield or 0.005 for Overguard, then by the
  count (capped at 10). Sum in float32 and truncate once (M8). Simultaneous Shield and
  Overguard depletion produces one packet and one forced proc attempt. The body-applied damage packet
  forces ordinary Electricity; the breaking weapon supplies its context.
  Status damage scales the packet's source and then the child proc, so the
  child receives it twice. Electricity modifiers and duration follow the
  ordinary proc path. The proc joins the common clock, accumulator and
  landing: its body application resets a head pile's anchor; a subsequent
  head Electricity application restores it without changing stored seeds.
  The first greatest-positive target proxy weakness selects a generic modifier.
  The source is divided by `1 + max(weapon_weakness_bonus,0) * proxy_weakness`,
  rounded in float32, then multiplied by that proxy's generic damage factor.
  This precedes the HEAD-only gate and leaves the packet's body anchor intact
  (M8). Missing inputs retain the pool/count source; coverage is in
  `UNMODELLED.md` §Magnetic break source inputs.
- Faction vulnerability/resistance (×1.5/×0.5) applies **per component at
  all times** — the same multiplier whether the component lands on shields
  or health (post-U36).

**Damage Reduction framework** (wiki `Damage_Reduction`). All DR sources
stack **multiplicatively**; the full per-component chain on either side:
```
received = dealt × Π(1 − DRᵢ) × armor_factor × Π(1 + type_modifierᵢ)
```
- **Two armor formulas coexist**: players/Warframes use
  `net_armor/(net_armor+300)` (300 armor = 50% DR, still current);
  enemies post-U36 use `0.9·√(armor/2700)` (§ above). ⚠️ The DR page's
  enemy example still shows the old 300-curve with 100 armor (below the
  200 spawn floor) — stale pre-U36 content; `Damage/Calculation` wins
  for enemies.
- **Armor reduces health damage only** (never shields). Pure DR
  (ability-granted) reduces both. **DR of any kind does NOT apply to
  Overguard, Object health, or absorb effects** (Iron Skin, Snow Globe —
  though some absorbs scale their pool with armor).
- Type-modifier pool scoping: modifiers from mods/effects apply to both
  health and shields; modifiers innate to a pool apply to that pool only;
  modifiers on armor apply to health but not shields.
- Quick Thinking "energy as health": `DR = 1 − 100/net_efficiency`,
  efficiency sources additive; multiplicative with everything else.
- **Damage Attenuation** (bosses): DPS-adaptive reduction on enemy
  health, multiplicative with other types — recorded-only for now, a
  major future transcription target (per-boss formulas).

**Level scaling** (wiki `Enemy_Level_Scaling`; community-derived, DE has not
confirmed — treat as unverified). Common structure, with `Δ = current level −
base level` and per-stat/per-faction coefficient & exponent:
```
current = base × [f1(Δ)·(1−S(Δ)) + f2(Δ)·S(Δ)]
f1/f2 = 1 + c·Δ^e   (low-level / high-level curves)
S = smoothstep between the transition bounds:
    S(Δ) = 3T² − 2T³,  T = (Δ − lo) / (hi − lo), clamped to [0,1]
```
- Resolved wiki self-contradiction (M4): the Murmur tab's
  text also listed Anarchs, but the Commandeered Ash Prime @L1000 stat
  block matches the **Corrupted curves to the cent** — Anarchs = Corrupted
  (health `2.1/0.685`, shields `2.0/0.75`); the tab text is a typo.
- **Health** (transition 70–80): Grineer/Scaldra `f1: 0.015·Δ^2.12`,
  `f2: 10.7332·Δ^0.72`; Corpus `0.015·Δ^2.12` / `13.4165·Δ^0.55`; Infested
  `0.0225·Δ^2.12` / `16.0998·Δ^0.72`; Anarchs+Corrupted `0.015·Δ^2.1` /
  `10.7332·Δ^0.685`; Murmur/Sentient/**Unaffiliated** `0.015·Δ^2` /
  `10.7332·Δ^0.5`; Techrot `0.02·Δ^2.12` / `15.0998·Δ^0.7`.
- **Shields** (70–80): Corpus `0.02·Δ^1.76` / `2·Δ^0.76`; Corrupted+Anarchs
  `0.02·Δ^1.75` / `2·Δ^0.75`; Grineer/Sentient `0.02·Δ^1.75` / `1.6·Δ^0.75`;
  Techrot `0.02·Δ^1.76` / `3.5·Δ^0.76`.
  Shield curves evaluate in binary32, using `f1 + (f2-f1)*smoothstep`.
  The maximum query rounds to an integer before level scaling, level scaling
  writes back an integer, and the subsequent maximum query rounds again (M8).
  With `R(x)=floor(f32(x+0.5))`, mode/Steel operations `A`, and the player
  Shield aura factor `P`, the chain is `initial=R(base*A)`,
  `stored=R(initial*curve)`, `maximum=R(stored*A*P)`. Each multiplication is
  binary32 in operation order. Player auras enter only the final query;
  squad Shield reductions add in their bucket, bounded at zero capacity.
- **Armor** (70–80, all factions): `0.005·Δ^1.75` / `0.4·Δ^0.75` (then the
  2,700 cap).
- **Overguard** (transition **45–50**, uses `x−1` not Δ): `0.0015·(x−1)^4` /
  `260·(x−1)^0.9`. All Eximus have base Overguard 12.
- **Damage** (dealt by enemies): default `1 + 0.015·Δ^1.55`; Grineer / Corpus
  / Techrot use a smoothstepped pair (`0.015·Δ^1.75` below Δ=1, `0.0075·Δ^1.55`
  above Δ=25) **and** a flat 2x on attacks (Infested: 3x).
- **Affinity**: `1 + 0.1425·level^0.5` (×3 base for Eximus) — uses **current
  level**, not Δ, and the result is floored.
- Eximus units additionally replace base health/shields with level-dependent
  boosted values (piecewise formulas in the wiki page §Health/§Shields tabs).
- **Endless-mission spawn-level progression** (Survival/Defense ramp,
  Disruption `L(x) = 2.59·e^{0.139·round}`) is scenario-side spawn logic,
  recorded-only for now (wiki §Level Scaling During Endless Gameplay).

**Parazon Mercy windows** (wiki `Parazon` §Mercy — the authoritative,
complete rule set; the Impact page's list is a subset).
- Mercy prompts appear only on **mercy-eligible units** (a per-unit flag in
  enemy data; full list on the Parazon page: humanoid Eximus + Rogue
  Arcocanid/Culverin Eximus, Heavy Gunners, Bombards, Bailiffs, Nox,
  Scrambus/Comba, Nullifiers, Derivator, Amalgam Heqet/Machinist/MOA,
  Crawlers, all four Ancients incl. Protector, Mutalist MOAs, Deimos
  Carnis, and the 1999 heavies: Hollow Vein, Severed Warden, Anatomizer,
  Unseeing Herald, Fragments, Scaldra Dedicant/Eradicator, Techrot
  Obsolyte, Anarch Libritor).
- **Hard gates (before any window math)** — measured/wiki-confirmed
  2026-07-24: **shields must be fully depleted** (in-game test: 1 HP behind
  10k shields shows no prompt — the Corpus "shields removed" wording is a
  gate, not a bonus condition) and **Overguard must be gone** (wiki
  Overguard patch history: "you cannot Mercy Kill enemies with Overguard
  active").
- **Base window**: 40% of total health; **60%** on Corpus (shields are
  necessarily at zero past the gate); **80%** on Eximus.
- **Impact (Stagger) stacks**: +8% per proc, cap **80%** (**100%** on
  Corpus and Eximus; measured 2026-07-24 — the cap is reached, and the
  shields question is settled by the gate above).
- **Level decay**: above level **150** the window shrinks **1% per 5
  levels**, floor **10%**.
- The Mercy kill itself deals armor- and shield-bypassing damage equal to
  total hitpoints; the player (+companion) is invulnerable during the
  animation; the prompt expires after 10 s. Secret/Requiem Mercy
  (Larvlings, Thralls, Hounds, Liches, Sisters) is a separate flow.

**Level cap.** Enemy levels cap at **9999**; only Void Fissure missions exceed
it. Implemented in `engine::rules::scaling` with regression tests at the cap.

**Eximus** (wiki `Eximus`, `Eximus/Compatibilities`). Eximus are empowered
variants of normal units: Overguard (base **12**, scaled by the overguard
curve), a **replaced base health** (the piecewise formulas above: factor 0.25
with shields/armor, 0.375 without, ×g(level), floored at 1.1× base), +1,000
base affinity (affinity multiplier ×3), and a type-specific aura/ability
(Arson, Arctic, Shock, ... — not yet modeled). **Eligibility is per-unit**:
the compatibility table covers Grineer / Corpus / Infested / Corrupted /
Sentient / Murmur units only, and even there not every unit × type combination
exists. **Zariman Thrax units have no Eximus variant** (their overguard is
innate). Engine rule: enemy data carries `can_be_eximus`; building an Eximus
target from a unit without one is an **error**, never a silent acceptance.

**Steel Path** (wiki `The_Steel_Path`). Enemy level **+100** (+50 in
Archwing/Railjack, +20 in Duviri with no stat bonus), health **×2.5**. Shield
maximum queries each apply `f32(1.58114)` around level writeback, approximately
×2.5 before the integer boundaries above. **Armor is NOT increased** (removed
in U36). M8 verifies the Shield chain at levels 80/100/120 and the late Shield
Disruption aura at level 80. The Simulacrum's "The Steel Path" toggle was
described at introduction (U33.5) as "+250% Health, Armor, and Shields" —
whether its armor bonus also went away with U36 must be **measured**.

**Empowered Enemies** (wiki `Empowered_Enemies`; Update 44.1.0 notes) — a
mission's own multiplier, and **not Steel Path**: *"Missions with Empowered
Enemies are not considered Steel Path"*; stacking the two at Netracell's release
*"was recognized as a bug and was fixed later"*. So a fight has ONE
EMPOWERMENT: the field `empowered` names it — `steel_path`, `archimedea` or
`icebind` — and `squad_size` sizes a mission's (`rules::scaling::Empowered`).
Absent, the fight's `steel_path` flag decides, which is how every saved fight
and link has always said Steel Path; a mission switches Steel Path off whatever
the flag says (webapi `empowerment_from`). The page offers one Empowerment
choice. Switching to None or Steel Path selects one player, Archimedea
selects four and Icebind selects six. An explicit size overrides the switch
default. Target previews and fight requests share a limit of four players
except in Icebind, which allows six. An omitted count on the wire means solo.
The Acolytes' Steel Path persistent spawn reads the same count.

| mission | health multiplier / Shield stat operation | armor |
| --- | --- | --- |
| `archimedea` — Deep and Temporal Archimedea, Netracells, Archon Hunts | 2 + 0.5n | untouched |
| `icebind` — The Icebind | 3 + n | ×(3 + n), then the 2,700 cap |

Empowered modes apply these full Shield MULTIPLY values before and after level
scaling (assuming the same ordering as Steel Path), without an extra count
clamp. This ordering is assumed and lacks a mode-specific gameplay control.
Mission squad limits and health/armor paths are separate.

Armor is multiplied on the scaled value and still ends at 2,700, which no
source raises. Overguard is untouched: no source says the modifier reaches it.
A UNIT'S OWN SQUAD BONUS IS ITS OWN, and stacks: a Demolisher's Disruption
health ladder (`squad_health_bonus`) reads the same `squad_size` and multiplies
with the mission's. Past four players neither table has a column, and the
four-player one is read — for the Demolisher an unmeasured admission.

**Simulacrum limits** (for golden-test planning): enemy level can only be set
up to `5 × Mastery Rank + 30` (+25 in some Simulacrum variants) — nowhere
near 9999, so level-cap behavior is only verifiable in endless missions.
The Simulacrum has **no** enemy-invincibility or instant-respawn toggle; the
engine's `TargetMode::{InfiniteHealth, InstantRespawn}` are simulator
conveniences, and **on-death transformations are
not modeled** (a respawned Thrax is always the physical form — the spectral
form is skipped).

**Source:** wiki + measured. **Status:** unverified. **High-risk** (CORE.md §3).

---

### Capped melee contact spheres

An attack's `melee_radius` declares a hit sphere and a distinct-target limit.
Range additions enlarge that sphere; additional targets raise the limit.
The aimed body is first, then nearest intersecting bodies up to the cap, each
taking one direct hit through the ordinary damage and status pipeline. This
does not add damage to a lone target or schedule another action.

The pet is assumed to have approached the aimed target, and the sphere is
centered on that target. Intersections use the arena's body footprint.
Bone motion, visibility, in-game selection order and range details are
unverified; these placement and ordering assumptions require calibration.

### Beast Postures

**Status: unverified in game.**
At rank `r` (0..3), Assassin adds `0.75 × (r + 1)` to the damage-to-Overguard
stat. The shared pool-capped Overguard consumer applies this to every direct
hit and DoT recipient; bonus damage does not spill beyond that pool. Its
consumer ordering follows M120 and still needs a Posture measurement.
Persistent adds `float32(0.1f × (r + 1))` of total base damage as Impact,
through the ordinary added-element calculation, even with zero innate Impact.
Frenzied adds `float32(0.2f × (r + 1))` status duration. Protector forces
`r + 1` Puncture procs on each surviving direct-hit recipient, separately from
ordinary status rolls.

Target intent is evaluated before each attack: Assassin prefers Eximus,
Persistent retains a living individual, Frenzied prefers another individual,
Protector prefers enemies within 15m of the arena player position, Balanced
acts freely, and Elusive disables ordinary attacks. Ties use distance from
the previous contact and then body index; respawns are new individuals.
Contact is assumed after approach, with no travel time. The chosen body is
first in the claw sphere and nearby bodies fill its target cap. In-game score
weights, other VIP classifications, pathfinding and retaliation are not
replayed. Balanced's moving stagger and Elusive's incoming-fire evasion are
outside the static offensive arena and remain explicit unsupported clauses.

## 9. Temporal integration (pipeline layer [8])

**Definition.** Advance along the time axis to produce a damage-vs-time series.

**Mechanics.** Fire cadence, magazine depletion and reload, combo build/decay,
DoT stacking, buff duration and refresh. Steady DPS, burst DPS, and TTK are
**statistics derived from this series**, not primary inputs (CORE.md §2).

### Fire cadence on a CHARGE weapon — bows have their own formula

The shot interval follows the attack's declared `refire` rule. Ordinary
automatic states use `1 / current effective fire rate`, including spool and
live buffs. Semi-auto states use `max(1 / rate, 0.1f32)` and retain their
declared empty-clip bypass. This constrains cadence without rewriting the
fire-rate stat or applying a cap to other weapon classes. Frame scheduling
and a universal FPS ceiling are not modelled. An uncalibrated attack may
declare an `assumed_seconds` family proxy under `assumed_interval`; that
attack's timing is automatic and does not establish runtime AI completion or
attack-speed scaling. A charge weapon pays a
DRAW instead, and the wiki (`Fire Rate`) states two different formulas for
what that costs — VERBATIM, with the exception spelled out in the second:

```
Effective Fire Rate = 1 / (Modded Charge Time + Modded Reload Time)   ← BOWS
Effective Fire Rate = 1 / (Modded Charge Time + 1 / Modded Fire Rate) ← "charge
    weapons with the exception of bows, Epitaph, and Lanka"
```

So **a bow's cadence contains no fire-rate term at all**: draw + nock. What a
fire-rate bonus does instead is shorten the draw — *"Charge Time = Base Charge
Time / (1 + Mod Bonus)"* — and on a bow the bonus is doubled first, because
every fire-rate mod card prints "(x2 for Bows)". Cernos Prime unmodded:
`0.5 + 0.65 = 1.15 s` a shot (0.87/s), where the fire-rate stat alone would
have said 1.0/s; with Shred (+30% → +60%) the draw is `0.5 / 1.6 = 0.31 s` and
the cycle 0.96 s.

The fire-rate STAT is still the stat — it is what fire-rate gates read
(Hemorrhage's below-2.5 doubling), which is why the engine keeps both:
`base_fire_rate` and `charge_seconds` (`engine::build::loadout::WeaponBase`).

A tapped bow shot pays no draw, so the nock alone paces it (`charge_seconds:
0.0` → 1.54 volleys/s on Cernos Prime). This is the same bow formula with its
draw term set to zero (**MEASUREMENTS M16**). A non-bow charge weapon
(Tombfinger's primary) takes the second formula, `1 / (Modded Charge Time + 1 /
Modded Fire Rate)` — `data::weapons::ChargeCadence::DrawThenRate`.
Epitaph is on the wiki's exception list for its RELOAD, not its draw: it takes
this second formula and never reloads (`no_magazine`, **MEASUREMENTS M114**).

An explicit `attack.charge_cadence` overrides the class default. Lanka's native
refire is zero, so both its full and minimum draws use `draw_only`; the positive
`fire_rate` anchor does not add a second wait. Parsed timing adoption and source
bindings are in `DATA_SOURCES.md` §Whole-primary calibration. This source-backed
cadence is not a new in-game measurement.

### Ammo mechanics attached to impact and reload

A base-form Braton projectile with punch through rolls Gunsmoke Pick Up on its
first hit and on subsequent hits. The finite-reserve model credits 10% of
reserve capacity rounded up, limited by available space. The inventory query
in `RestoreAmmoMod.OnUpgradeApplied` is treated as maximum reserve for the
projectile's ammo type. It never refills the magazine.

The holstered refill policy waits for whole one-second intervals while the
weapon is put away. Each interval draws the holstered-reload stat's share of
magazine capacity from reserve. It assumes immediate switching and no attack
from the other weapon. It produces no conventional reload event. Manual
Felarx reloads alternate the chamber's punch-through and velocity upgrades.

Health Ammo uses the fraction of the magazine actually restored. A full
reload costs 5% of maximum health, bounded to leave one health. Headshots
restore 5% of damage dealt to health up to the holder's missing health.
The simulator reports the actual amounts paid and restored in `incoming_damage`.

The Purgator player's projectile declares a forced Gas death proc. The
3D direct kill retains its killing hit as the cloud seed, giving Gas its own
tick multiplier, status modifiers and faction layer. Its impact decoration
is independent of damage. A surviving target does not spawn a death cloud.

### Headshot-triggered ammo and signature reserve

The Perigale family's innate mod grants four seconds of free ammo on either
a direct headshot kill or four head contacts within 0.4 s. A new trigger
refreshes the expiry. The client declares both conditions in
`TnQuadSniperInnateMod` and the count and time in `OnFourHeadshotsCondition`.
`TnQuadSniperSignatureMod` supplies 24 extra reserve rounds when carried by
Voruna. Prime inherits those mods from the same weapon resource.

### Bow supply and the nock are independent of charge

A bow opens with an arrow nocked and pays the selected attack's draw before
its first release. Every release starts a nock; the next draw starts when
that nock finishes. `model::BowCycle` carries the nock separately from
`charge_seconds`. A tapped shot has a zero draw, while a full or perfect shot
uses its own attack data. The tapped cycle is the modded nock time.

Cinta and Nataruk expose quick, perfect and fully drawn releases as separate
firing policies. The unmodified Cinta draw lasts 1.5 s and its perfect window
runs from 70% to 90% of the draw. Nataruk takes 1 s and its perfect window
begins at 70% and ends at full draw. The perfect policy releases when the
window opens. The full-draw policy fires the ordinary charged projectile.
The client records these fractions in `PerfectChargeRange` on the two player
bows. The selected policy assumes the player hits that release consistently.

Ordinary arrows draw directly from reserve. Magazine bonuses do not add
arrows to the string. Ammo efficiency reduces the fractional reserve cost,
while every release still pays a nock. Nataruk's innate infinite ammo changes
the supply, not its action cycle. Reload-speed bonuses shorten the nock;
fire-rate bonuses shorten the draw. A nock emits no reload event and cannot
arm reload-triggered buffs.

An Incarnon bow spends its separate charge pool and nocks between arrows.
Its nock reads the base weapon's published reload time; the pool's
`pseudo_reload` describes the transformation downtime, not a nock. Returning
to the base form resumes the same reserve supply. Earned single arrows, such
as Nunchasa's alternate, retain the ordinary arrow cost.

Charge alone does not imply this cycle. Ballistica and its variants retain
their magazine, charge-plus-rate cadence and real reload. Crossbows use
their declared trigger and magazine rules.

Sources: [Bow](https://wiki.warframe.com/w/Bow),
[Fire Rate](https://wiki.warframe.com/w/Fire_Rate),
[Energized Munitions](https://wiki.warframe.com/w/Energized_Munitions),
[Nataruk](https://wiki.warframe.com/w/Nataruk),
[Primary Plated Round](https://wiki.warframe.com/w/Primary_Plated_Round),
[Paris](https://wiki.warframe.com/w/Paris),
[Ballistica](https://wiki.warframe.com/w/Ballistica).

### Fire rate that MOVES while the trigger is held — the spool

Six weapons in the roster do not fire at one rate, and five of them go UP.
VERBATIM (wiki `Phenmor`, of the Incarnon form):

> Fire rate decreases from **100%** to **60%** over **51** shots as the trigger
> is held, reducing its effectiveness from prolonged periods of firing.
>
> Spool resets once the player stops firing, encouraging brief bursts of fire
> rather than sustained fire.

It is the **opposite of the beam ramp** and the two never meet: a continuous
weapon climbs to full damage and stays there, this one only ever falls, and it
falls in SHOTS rather than in seconds. The fall is linear — the page gives the
two ends and the count and nothing in between — so after `n` held shots the
cadence runs at `1 − 0.4 · min(n, 51)/51` of the live rate.

Three consequences, and the first is why this is not a footnote:

1. **51 shots is 3.8 s of a 408-round magazine.** A held Incarnon dump spends
   87% of its rounds at the floor, so reading the printed 13.33 rounds/s flat
   overstates the form's sustained output by **51%** — measured here at 9 275
   DPS against 6 140 on the same build once the spool was implemented.
2. **It scales with the live rate, not the listed one.** Rapid Wrath's +20% is
   worth +20% at the floor as well as at the ceiling; a fire-rate mod raises
   both ends and never buys its way out of the spool.
3. **The reset is derived, not declared.** The sim resets the count whenever a
   shot lands later than the moment the previous one made it due — which is
   what releasing the trigger IS, and what every reload, transform, dry
   magazine and dry-reserve stall already looks like. Clearing it branch by
   branch would have missed the plain reload path, which does not `continue`:
   it falls through and fires in the same iteration.

The stat itself is untouched, exactly as on a charge weapon: `fire_rate` stays
what the panel prints and what fire-rate gates read, and the spool multiplies
the CADENCE. Data: `attack.sustained_fire_rate: { floor, over_shots }`.

#### The five that climb

The same field pointed the other way. Each page states its spool TWICE — a
percentage per shot and a count of shots to optimal — and on all five the two
reconcile exactly, which is the strongest check available without a measurement:

| weapon | starts at | span | full from | the page's % per shot |
| --- | --- | --- | --- | --- |
| Gorgon | 20% | 7.5 | shot 9 | 10.667% |
| Gorgon Wraith | 20% | 5 | shot 6 | 16% |
| Prisma Gorgon | 20% | 6 | shot 7 | 13.33% |
| Soma | 25% | 5 | shot 6 | 15% |
| Soma Prime | 25% | 2.5 | shot 4 | 30% |

`over_shots` carries the span because it is the exact half — the Gorgon's
"10.667% per shot" IS 0.8/7.5 — and the test re-derives BOTH published figures
from it, so a mistyped span would have to be wrong in a way that keeps two
independent sentences true.

A climb costs TIME rather than rounds, and it is paid once per magazine: the
Gorgon's 90 rounds take 7.99 s instead of 7.20 s, +11%. None of their Incarnon
forms spool — those are Auto Charge, and their pages say so.

**One rule for both directions, including the reset.** The Gorgon family's pages
say *"Burst firing maintains spool-up"* while the Phenmor's says the spool
*"resets once the player stops firing"*, and it would be easy to read that as two
mechanics needing two flags. It is not worth one: this sim holds the trigger, so
the only pauses in it are the reloads the weapon forces, and no play pattern is
invented by treating those the same way everywhere (owner — taken
to the limit, exempting a spool means firing one round at a time).

**What is not modelled is the play pattern that dodges it** — on the faller, a
player who taps rather than holds; on the risers, one whose pauses are short
enough to keep the spool through a reload. Both are on the weapon's card
(`unmodeled:`) and in docs/UNMODELLED.md, beside the reload-interruption ruling
they are the same shape as.

### Pellet spool and reloads

For weapons with `pellet_spool`, the native pellet count determines the
base ammo debit before efficiency. Preview the whole part of the running
cost for the magazine check and commit its fractional remainder once per
shot. Modded multishot leaves the cost unchanged. If a continuous trigger
cannot pay for its next shot, allow one more refire interval before reload
and keep that shot's native count for the first affordable shot on refill.
Cadence and per-pellet status still follow the decaying spool. See
[the PC45 traces](MEASUREMENTS.md#u45-pellet-spool-ammo-01).

### THE AMMO ECONOMY — what a body drops, and what a pack is worth

`engine::rules::ammo` is the whole of it, and it is two halves: what falls, and what
this weapon can do with it. Both bite only when the reserve is finite — with
`infinite_ammo` on (every ruler) the weapon already has everything.

**WHAT FALLS.** The rate is a property of the SQUAD and the place rather than of
the enemy: *"Chance to drop Primary or Secondary Ammo scales with squad size"* —
solo 45% (60% in a Landscape), falling to 22.5% (37.5%) at four players — and
*"each roll of their drop table will only result in a maximum of one Ammo
Pickup"* (wiki `Ammo`). An **Eximus** is *"guaranteed to drop either a Primary
or Secondary Ammo … This does not overwrite the enemies normal chance"*, so its
expected drop is 1.45 rather than 1. Which of the two classes falls is half and
half — stated for the Eximus guarantee, assumed for the ordinary roll
(`rules::ammo::SECONDARY_SHARE`). **Post-Update-32 there are three ammo classes**
(Primary, Secondary, Heavy) and one Primary pack serves every primary weapon,
shotguns and snipers included. Heavy is the one per-enemy rate and is not
modelled; nor are health and energy ORBS (`docs/UNMODELLED.md`).

**WHERE IT FALLS.** On the body, at the body's own place in the arena, and it is
collected by a player within `pickup_range_m` of it — infinite by default,
because this arena's Tenno never walks, which makes a finite reach a wall rather
than a delay. The game's own numbers are a 3 m innate radius and 13.5 m with a
maxed Vacuum or Fetch. Collection is instant: no flight time.

**WHAT A PACK IS WORTH** (`rules::ammo::credit`), and only the first of these is stated
by the wiki as prose:

1. The amount is the WEAPON's own *"Ammo Pickup"* — a Phantasma's 15 against an
   ordinary rifle's 80, and DE publishes a per-weapon override list.
2. A FULL reserve refuses it and it stays on the floor. Implied three times
   (the *"Primary Weapon Ammo full"* notification, a Vacuum that pulled ammo in
   at maximum being fixed as a bug) and stated nowhere.
3. The WHOLE pack is consumed: a reserve one round short takes one round and
   loses the rest. **Unmeasured** — the pessimistic of the two readings.
4. The other class converts only through a mutation mod, at its share of this
   weapon's pickup: *"Converts Secondary ammo pickups to X% of Ammo Pick Up"*
   (50% maxed, 92% Primed). The card's gate — *"as long as the other ammo pool
   is full"* — is met by construction: this arena fires one weapon, so the other
   slot's pool never leaves full.

### Ammo Efficiency — a FRACTIONAL ammo cost

Not a chance to save a round. VERBATIM (wiki `Ammo`): *"Ammo Efficiency
determines the number of shots that occur before consuming ammo… if a weapon has
75% ammo efficiency and each shot originally costs one ammo, every four shots
will use one ammo"*, with

```
shots per ammo consumed = 1 / (1 − efficiency)
```

The implementation is a **divided cost with the remainder kept**, which the
Energized Munitions page states outright: *"The way this works is by dividing
the ammo cost so each shot consumes a quarter of the original, and keeps track
of the fractions as well."* So the per-shot cost is `ammo_cost × (1 −
efficiency)` and the magazine carries a fractional value — which is exactly what
`engine::fight` does (`magazine -= 1.0 - efficiency`, evaluated live per shot so
a decaying buff is read at the moment of firing).

**A partial round still fires.** The single-round-magazine case proves the gate
is "anything left", not "a whole round left": *"For weapons with a single-round
magazine like the Exergis, the round gets consumed after the 4th shot"* — at
0.25 cost the magazine reads 0.75 / 0.50 / 0.25 / 0, and all four shots happen.
The sim's gate is the same (`magazine < 1e-9` triggers the reload, so any
positive remainder fires).

**Stacking is ADDITIVE, with one named exception.** *"Sources of ammo efficiency
stack additively with each other except for Energized Munitions, which stacks
multiplicatively."* `engine::fight::ammo_efficiency` sums the additive sources
(mods, a spliced riven, Akimbo Slip Shot, Primary Crux, a card's timed buff)
and multiplies the COST by Energized Munitions' share: 75% on top of 50% is
`1 − 0.5 × 0.25` = 87.5% before the cap.

**The combined stat is CAPPED AT 75%** (`rules::ammo::EFFICIENCY_CAP`) — one
shot in four pays, however much is stacked: *"Ammo Efficiency is capped at 75%
… This applies to Ammo Efficiency increases from multiple sources"* (DE, Dev
Workshop "Ammo Efficiency Changes"; `data/notes.yaml` `ammo_efficiency_cap`).
Energized Munitions is capped with the rest. So the per-shot cost is
`ammo_cost × (1 − min(0.75, combined))`, and efficiency never makes a shot free
or starts *refunding* — the magazine cannot climb while the weapon fires.

**INFINITE AMMO is its own state**, and the cap does not reach it: while it is
up a shot costs nothing. The engine's sources are Frenzy (Dual Toxocyst, on the
buff bar), Death Knell (`weakpoint_stacks.infinite_ammo`, while any stack is
up), and the `infinite_ammo` stacking-buff grant — Brain Storm and Skull Shots,
a 40% chance on a headshot for 2 s at max rank (10% and 0.5 s unranked,
linear between). Skull Shots requires direct HEAD contact. Other weak points and radial hits do not qualify. Arcane Pistoleer applies a 12 s zero-cost ceiling on a
qualifying pistol weak-point kill. See `WARFRAMES.md` for the trigger.
The fractional magazine keeps its remainder during free shots. The
attribute evaluator applies SET_MAX after SET_MIN, while SET overrides both
(R83 ammo and magazine controls).

**Charge-backed magazines are exempt**, per weapon data
(`unaffected_by_ammo_efficiency`): *"Incarnon Form is not affected by Ammo
Efficiency (such as Energized Munitions)"*. So Primary Crux's efficiency grant
goes inert in an Incarnon form while its status-chance grant keeps working.

**A reload draws WHOLE rounds** — ✅ measured (M14). Reserve is spent in whole
rounds only, so a reload adds `floor(capacity − current)` and a magazine sitting
on a fraction keeps it: on a 5-round magazine 1.5 → **4.5**, 3.25 → **4.25**,
and 4.25 → **refused**, because the draw would be zero (in game that reads as an
already-full magazine, the HUD having ceilinged it to 5). One function,
`engine::fight::reload_draw`, and it is the **global** rule — the auto-reload an
Incarnon transform performs runs on it too, not a separate fill-to-full.

**An overdraw's DEBT survives the reload** — ✅ measured (M14). When the
efficiency source lapses mid-magazine, the next shot costs a full round out of
whatever fraction is left and the counter goes NEGATIVE. Measured on a 5-round
magazine: 3 buffed shots leave 4.25, five full-cost shots take that to −0.75,
and the reload returns **4.25, not 5.00**.

This is the *same* rule as the one above rather than a second one, which is why
the engine needs no special case for it: a shot cannot overdraw by a whole
round, so after running dry the counter sits in (−1, 0] and
`floor(capacity − current)` comes out to a full magazine. The reload therefore
**adds** to the counter instead of assigning to it — assigning would forgive the
debt and hand back a free fraction of a round. All of it is a no-op without an
efficiency source, since a 1.0 cost lands the magazine exactly on 0.

**Reloading is gated on "can I fire", not on "is the magazine empty"**
(`engine::fight::can_fire`). Two rules meet there and each rules out the naive
test in one direction: the magazine gate is *anything left* rather than *enough
to pay* (M14 — a 0.25 remainder fires a full-cost shot), and a shot that costs
**nothing** needs no round at all. The Dual Toxocyst hits the
second exactly: its last round headshots, the magazine lands on 0, and that same
kill arms Frenzy's infinite ammo — so the next shot is free and fires instead
of forcing a reload. A charge-backed magazine can never take that branch, since
it is exempt from efficiency and infinite ammo alike.

**The question is asked before each shot, not after the last one** — measured
in game. The last round is followed by the ordinary fire interval, and that
delay shortens with fire rate; only when the next shot is due and cannot fire
does the reload begin. So a 12-round magazine at 2.5 shots/s fires its last
round at 4.4 s and starts reloading at 4.8 s. `engine::fight` asks at the top of
the shot loop, after the previous shot's interval; moving the check to the end
of a shot would start every reload one interval early.

**The in-game HUD shows the CEILING** of that fractional counter, which is how
M14 was readable at all: from 4.25 a single 0.25 shot moves the readout 5 → 4,
where a clean 5.00 magazine would have stayed at 5. Worth knowing before
comparing any sim ammo number against a screenshot — and if the UI ever displays
a live magazine, it must ceil, not round or truncate.

**Source:** wiki `Ammo` + `Ammo Efficiency` + `Energized Munitions` + DE's Dev
Workshop + MEASUREMENTS M14. **Status:** formula, fraction-keeping, the
partial-round gate, the stacking rule and the 75% cap are sourced, the cap
**unverified** in game (MEASUREMENTS queue); the overdraw debt, its survival
across a reload, and the ceiling display are **measured** (M14).

---

## 10b. THE ORIGINAL BASE — what a GunCO term computes on

A weapon has an ORIGINAL BASE, and some things add to it while others only add
to what its panel prints. `WeaponBase::co_base` is the first, `base_vector` is
the second, and the GunCO term reads the first.

```
gunco_bonus = rate x stacks x status_types x (co_base / panel)
```

**IT IS AN ABSOLUTE, NOT A FRACTION.** The engine held `co_base_fraction`, a
ratio recomputed as `original / evolved` wherever something raised the panel,
and the ratio was the wrong noun: it described the ARITHMETIC of one loadout
instead of the FACT underneath. Two things it could not say:

* **TWO SOURCES THAT DISAGREE.** A build carrying a flat-damage perk that feeds
  the term and one that does not has no single ratio. The catalog says the
  Despair is exactly that pair — Stalker's Vendetta excluded, Fatal Affliction
  not — and it only ever worked because they are tier-mates and you pick one.
* **A MECHANIC THAT DOES NOT EXIST YET.** Anything raising base damage now
  states whether it feeds this, and the GunCO code does not change. Under the
  ratio, a new source meant a new site recomputing `original / evolved`, which
  is the shape that kept producing the same bug.

`add_flat_base_damage(flat, into_co)` takes both amounts rather than a flag, so
the disagreeing case is expressible at the one site that folds base damage in.

**WHO FEEDS IT TODAY**

| source | panel | co_base |
|---|---|---|
| the weapon's own base | yes | yes |
| an Incarnon evolution, `Adding` entry | yes | **no** (M49, M50) |
| an Incarnon evolution, `Multiplying` entry | yes | **yes** (M51) |
| a perk the player's state gates | yes | yes — preserved, never measured |
| a base-damage MOD (Serration, Hornet Strike) | no, it is a multiplier | no |
| an explosion's own base | its own | its own, and it never grows |

The last row is behaviour preserved rather than chosen: the old code excluded a
radial's flat add from its CO base unconditionally while the direct hit's
followed the perk's flag, so the two halves of one weapon could disagree about
the same +42. They agree for every `Adding` entry now, and differ only on a
`Multiplying` entry with an EXPLOSION, which M51 did not reach: the second part
it measured is the Torid's lingering FIELD, which takes the weapon's own
fraction (`gunco_bucket` is handed `ap.co_base_fraction` for a field and the
radial's own for an explosion). What M51 does say about a second part is that
the +51 fed the cloud's term in full at its own evolved base of 91 — the same
answer as the direct hit's 151, on a different number, which is the reading's
sharpest half.

A weapon may also DECLARE a starting value below its own base (`co_base_fraction`
in the yaml, 0.5 on a bow's charged entry). That is the only place a fraction is
still written, because it is how the catalog prints it.

## 10c. THE UNSWUNG BASE — what an attack's own multiplier leaves alone

A stance's combo multiplier, a slam's and a heavy's are the WEAPON's, and a flat
base-damage add rides beside them rather than inside them (MEASUREMENTS M79,
four readings on a Magistar):

```
damage = mods x (weapon base x attack multiplier + flat)
```

`WeaponBase::unswung_base` is the flat half as an ABSOLUTE, for the reason
[`co_base`](#10b-the-original-base--what-a-gunco-term-computes-on) is one, and
`unswung_fraction` is the share of the vector it survives as: a base-damage mod
and an elemental mod scale both halves by the same factor, so the share does not
move once it is set. The fold spends `(1 - f)·k + f` where it spent `k`.

**THE EXPLOSION ALREADY DID THIS.** A radial takes the add as an absolute, on a
base its slam multiplier has already been spent on (M69) — the direct hit was
the half that folded it in, and the readings say the explosion's was right.

**WHAT THE FLAT PACKET TAKES, AND WHAT IT DOES NOT**

| | flat packet |
|---|---|
| base-damage mods, elemental mods | yes |
| a Warframe ability's bonus | yes |
| the attack's own multiplier (stance / slam / heavy) | **no** |
| Condition Overload | **no** (which `co_base` already said) |

The GunCO bracket therefore follows the weapon's half of the fold rather than
the whole of it — `co_base_fraction x k / ((1 - f)k + f)` — and the two are the
same number on every weapon with no flat add, which is all but the Incarnon
Genesis perks.

**QUANTIZATION DOES NOT NEED TO SPLIT.** Snapping the two packets on their own
grids (`base / 32` and `flat / 32`) and snapping the sum against the sum give
the same total: both carry the weapon's composition, so their unit counts are
identical. A fraction is enough; a second snap is not needed.

## 11. THE ARENA'S GEOMETRY — where a shot leaves, and what counts as a hit

The fight is two circles on a floor (`engine::rules::space`). Everything below falls
out of three facts, and none of it is a special case.

**A BODY HAS A RADIUS: 0.25 m**, so two of them touch at 0.5 m centre to
centre — which is what every ruler's `target_at` pins and the floor
`parse_fight` will not let a fight start inside. The punch-through table below
is what brackets it: a diameter of 0.4 is EXCLUDED there and 0.5 is exactly
allowed, which is the paragraph that amends M47's 0.2. One number, and only
`BODY_MATERIAL_M` — the diameter — derives from it.

**A SHOT LEAVES THE MUZZLE, not the centre**. The muzzle is
a point on the shooter's own circumference facing what they are aiming at. The
facing is DERIVED rather than stored — you are looking at what you are shooting
at — so aiming at a second target turns the shooter and there is no third piece
of state to keep in sync.

The body proxy has a circular cross-section of radius `r`. Its centre is on
the arena plane; the shot retains a three-dimensional direction. When aimed
at that centre, a pellet leaving θ degrees off the aim line passes

```
miss = range · sin(θ)           hit ⟺ miss ≤ r
range = |player − target| − r                       (muzzle to the CENTRE)
```

from the target's centre. `range` is NOT how far the shot flies — the
perpendicular is dropped from the circle's centre, so that is the leg the
formula needs. A bullet vanishes at the SURFACE it hits, so what it flies is the
gap below, one radius shorter, and zero at contact. `|player − target| · tan(θ)`
is wrong twice — measured from the centre rather than from the muzzle, and
`tan` rather than `sin`, so a wide cone's deviation runs off toward infinity
instead of being bounded by the distance it has to cover.

**CONTACT IS THEN UNMISSABLE, AT ANY CONE WIDTH**, and that is a property of the
geometry rather than a rule written into it: at contact the muzzle sits one
radius from the target's centre, so the closest approach is `r · sin(θ) ≤ r` for
every θ. Under the old formula a 60 degree cone dropped more than half its
pellets pressed against an enemy, which nothing in the game does — the Mandonel's
uncharged form and the Cryotra were both being simulated that way.
`space::no_weapon_in_the_roster_can_miss_at_contact` asserts it over the whole
roster, so a weapon added tomorrow with a wider cone is covered.

**A DISTANCE IS THE GAP, SURFACE TO SURFACE — zero at contact.** That is what
"how far apart are we" means once bodies have a size, it is what the arena shows
and what its quick sets set, and it is what point blank has always meant to a
player. The 0.5 m between the two centres is the model's business and nobody
should have to subtract it.

**THE GAP IS ALSO THE FLIGHT**, and that is why damage falloff reads it with
nothing to reconcile. A bullet vanishes when it reaches the target's surface
rather than carrying on to its centre, so muzzle-to-surface is at once what a
player calls the distance, what the projectile covers, and the key a published
window is quoted in — one quantity wearing three hats rather than three numbers
that have to be argued into agreement. Exactly, for a shot down the middle; a
grazing one lands further around the circle and covers up to one radius more,
which is under the resolution of any window DE prints.

It also gives CONTACT-CANNOT-MISS a one-step proof: a flight of zero leaves a
cone no distance to widen over. The ray-circle test reaches the same answer
from the other side, which is the check that the two halves agree.

**THE EXPLOSION IS THE THIRD DISTANCE** and is neither: it reads from its own
epicentre, wherever the pellet actually crossed. Each distance is chosen by
what is asking, which is why the model is not "one distance for everything".

Accuracy scales each base spread endpoint by `1 − accuracy_bonus`.
Flat spread modifiers add degrees before the endpoint is clamped at zero. Heavy Caliber at rank 10 adds 2.97°
to compatible weapons and a further 33° to both Torid forms. Its damage
bonus enters the base damage calculation separately. The resulting spread
sets emission directions. Distance and the geometry of the first contact,
cloud or chained beam determine damage to each target. [Heavy Caliber](https://wiki.warframe.com/w/Heavy_Caliber)

Configured `spread.sampling` profiles use elliptical disk emission geometry:
randomize `A = clamp(u0 * S, 0, 179)`, sample azimuth and square-root disk
radius, then scale the two axes by `horizontal_ratio` and its complement.
The disk's radius is `tan(A * pi / 360)`. Uniform multi-iteration emission
uses azimuth `2*pi*index/count` and unit radial input. Each round still draws
its own cone parameter. Ordinary multishot copies retain that direction (M119).
The simulator supplies its own deterministic random stream.

Forms select their hip or aimed profile. `WEAPON_SPREAD` upgrades scale
the endpoints before flat spread is added.
Attuned Accuracy requires aiming. Hit-triggered Accuracy starts on landing
and affects later emissions. Every round in a release uses the same
pre-emission Accuracy state, including projectiles that land later.

A stationary 3D fight starts with the selected firing form's settled spread
at its idle endpoint. The shooting channel grows on each release, recovers
after its frame-based delay, and feeds the critically damped spread consumed
by the next release. Inverse profiles widen toward the idle bound during
recovery. The default reticle stays on its selected point and compensates
camera recoil. The Coda Bubonico primary uses independent fixed-cone disk
samples and a minimum spread for added multishot. Declared projectile fans
use per-slot angles with spread jitter, and bound charge forms use their
release or full-charge spread attenuation.

## 12. BEAM CHAINING — the mechanic a second target turns on

`engine::rules::chain` implements this section: given where the bodies are and where
the shot landed, it answers which of them takes an instance, at what share of
the direct hit, and under which rules. What each instance then DOES is the
ordinary damage pipeline's, because a chain hop is not a special kind of hit —
it is *"a beam with a smaller base damage"*, so its crit, its status, its procs
and their DoTs fall out of the share.

The Torid Incarnon carries all THREE ways a shot reaches a second body at once,
which is why it is the weapon the model is written against. The Amprex
(3 hops / 10 m / 0.5) and the Kuva Nukor (2 / 9 m / 0.5) are the same shape with
other constants, so nothing in the module is named after a weapon.

### The three paths to a second target

| separation | what reaches it | strength |
| --- | --- | --- |
| within the damage radius (2.3 m on the Torid, from the point of impact) | the beam's own instance — **not a second one**: *"a target that is directly struck by the beam is still only hit once"* | full |
| within the chain range (7 m) of a target that was hit | a chain hop | 75% of the hop before it |
| beyond both | nothing | — |

### Seeds and paths

**EVERY TARGET IN THE DAMAGE RADIUS IS A SEED.** Verbatim: *"The beam will
chain independently to 5 additional enemies starting from EACH target hit by
the initial damage radius. Each chain chooses targets independently, and an
enemy can be struck by multiple chains."*

**A PATH VISITS NOBODY TWICE**. "Struck by multiple chains"
means the repeats come from DISTINCT paths — one per seed — rather than from a
path looping back on itself. That reading is what makes the arithmetic
well-defined, and it separates from the alternative at three targets:

| targets, all mutually in range | seeds + paths | "each seed links every other at 75%" |
| --- | --- | --- |
| 2 | 100% + 0.75 = **175%** | 175% — the same, so a two-enemy test cannot tell them apart |
| 3 | 100% + 0.75 + 0.75² = **231%** | 100% + 2 x 0.75 = 250% |

The 75% COMPOUNDS ALONG A PATH, so the difference grows with the crowd.

### Settled measured

* **THE NEXT HOP IS THE NEAREST VIABLE TARGET.**
* **NO LINE OF SIGHT** — a hop is a distance test and nothing else.
* **FIRESTORM DOES NOT WIDEN THE CHAIN RANGE.** It scales the damage radius and
  that is all. Two wiki pages disagreed and the weapon's own page is the one
  followed.
* **ONLY THE DIRECTLY STRUCK TARGET MAY BE HEADSHOT.** Everything the splash
  catches and everything a chain reaches lands on the body.
* **A HOP IS A BEAM WITH A SMALLER BASE DAMAGE** — nothing else about it
  changes. Its crit and status are rolled at full chance, and the procs it
  leaves scale with its own damage the way any hit's do, so no clause of the
  damage pipeline needs to know a chain exists.

`engine::rules::chain` is the model. It answers the geometric half — which bodies take
an instance, at what share, whether multishot reaches it, whether it may
headshot — and hands each instance to the ordinary pipeline.

### What that adds up to

Take the owner's fixture: a **3 x 3 formation at 3 m**, aimed at the front
row's middle body, because the centre of a formation is behind it and cannot be
aimed at.

| | seeds | instances | total damage | headshot-eligible |
| --- | --- | --- | --- | --- |
| one enemy | 1 | 1 | 1.00 | 100% |
| no Firestorm | 1 | 6 | 3.29 | 30.4% |
| **Primed Firestorm** | **4** | **24** | **13.15** | **7.6%** |

**A PATH'S WHOLE OUTPUT IS A CONSTANT** once the formation is dense enough that
five hops never run out of bodies: `1 + f + … + f⁵` = **3.2881** for the Torid.
So the total is `seeds x 3.2881`, and neither the aim point nor the tie-breaking
moves it — ties redistribute and never add. `engine::rules::chain` asserts that over
500 random tie-breaks.

**A RADIUS MOD BUYS SEEDS, and that is the whole of what it buys.** Primed
Firestorm's +44% takes the radius from 2.3 m to 3.31 m, which at 3 m spacing
reaches the three neighbours and not the two diagonals at 4.24 m: one seed
becomes four, and the shot deals four times as much. Its value is therefore a
STEP FUNCTION of the enemy spacing, with both edges pure geometry:

| spacing | seeds bare | seeds primed | worth |
| --- | --- | --- | --- |
| 1.5 m | 6 | 7 | 1.2x — the bare radius already covers the crowd |
| 2.0–2.3 m | 4 | 6 | 1.5x |
| 2.34 m | 1 | 6 | **6.0x** — the peak, at `3.31 / √2` |
| 2.5–3.31 m | 1 | 4 | 4.0x |
| 3.5 m and out | 1 | 1 | 1.0x — nothing is in reach either way |

**AND THE HEADSHOT CLAUSE REORDERS BUILDS.** One instance of twenty-four may
headshot and it carries 7.6% of the damage, so a build leaning on a head
multiplier keeps almost none of it in a crowd — while a status build collects
all 24 rolls at full chance. The same weapon, the same formation, and the two
builds rank in opposite orders from how they rank against one target. That
reordering is the reason a multi-target model is worth building rather than
approximating.

### A BLAST MEETS A BODY AT ITS NEAREST SURFACE

Three rulings, and they are one idea: a body is a CIRCLE, so a blast touches it
before it reaches its centre. `engine::rules::space` owns all three.

| | rule |
| --- | --- |
| **where it goes off** | on the body's surface FACING the shooter, one radius nearer than its centre — a round detonates where it touches (`detonation_point`) |
| **who is caught** | ANY part of a body touching the sphere is enough, so the reach is `radius + body radius` (`caught_by_blast`) |
| **how far it fell off** | to the body's NEAREST point, because a body across a gradient takes the best number on it and nothing in the game falls off the other way (`blast_reach`) |

The third is a rule rather than an average on purpose: an average would need a
shape integral to defend, and this needs only *"the round found the best part of
it"*, which is what a blast does.

**IT MOVES NO EXISTING NUMBER** (`one_fight`: every answer unchanged), because
at contact a pellet cannot miss, so the reach into a body is zero either way.
It bites at RANGE and in a FORMATION, which is where it was always going to.

### AN EXPLOSION HAS ONE EPICENTRE

The rulings above say where a blast goes off *on a body*. When the pellet **hit
nothing** it goes off at ONE point, and every body reads its distance from it:

- The **aimed** body reads its falloff from how far the pellet passed it — the
  reason the miss distance is computed at all.
- Every **other** body reads its distance from that same point, never from the
  aimed body's SURFACE, which would blast the crowd as though every shot landed
  perfectly. With ONE body the two readings coincide, so only a crowd tells
  them apart.

`space::detonation_of_miss` places the miss at the closest point on the actual
three-dimensional ray. For muzzle `M`, target centre `T` and unit direction `D`:

```
t = max(dot(T - M, D), 0)
Q = M + t * D
miss = length(T - Q)
```

The direction is formed in a fixed basis: forward along the aim line,
horizontal perpendicular to it, and vertical. Testing a body on either side
does not rotate that basis. `Q` is retained as a plane point plus height above
the target-centre plane. Every blast distance includes that height; dropping
it would let vertical misses hit bodies on their floor projection.

When aimed at the target, the miss distance reduces to `range * sin(theta)`.
Off axis, the same projected point supplies both the direct-hit distance and
the missed blast's position, using the actual muzzle-to-target vector. The
nonnegative ray parameter prevents a shot from approaching a target behind
its origin. Native Cartesian vectors and analytic ray cases pin this mapping.

Closest approach is the arena's convention for missed explosive placement.
Terrain collisions and ballistic ground impacts are unmodelled. Landed hits
retain the facing-surface convention; the body is a shared radius proxy and
head/body-part sampling remains a separate input, without a 3D silhouette.

**The stage runs whenever the blast reaches ANYBODY**, not only the aimed body,
so the bodies standing where it actually landed take it. Its gate compares
`blast_reach(aim_offset)`, as the damage does; comparing `aim_offset` would fire
it one body radius early.

WHICH WAY the pellet went is drawn whenever there is a crowd, not only when
the weapon points away — against one body only the magnitude decides anything,
which is why it was gated that way, and a crowd makes the side decide who is in
the blast. It comes off `rules::rng::Draws::blast_dir`, a stream of its own, so adding
the draw shifts no other roll.

### What a radius mod is worth — and the reach is what decides it

`cargo run --release --bin formation_value -- [cols] [rows] [spacing]`. At 3 m:

| radius mod | radius | REACH | seeds | total | vs bare |
| --- | --- | --- | --- | --- | --- |
| nothing | 2.30 m | 2.50 m | 1 | 3.29 | 1.00x |
| Firestorm | 2.85 m | **3.05 m** | 4 | 13.15 | **4.00x** |
| Primed Firestorm | 3.31 m | 3.51 m | 4 | 13.15 | 4.00x |

**THE REACH IS THE NUMBER TO READ, not the radius**, and it corrected a headline
finding written a day earlier: with the radius alone, Firestorm's 2.85 m fell
short of a 3 m neighbour and this table said the mod was worth EXACTLY NOTHING
while its primed twin quadrupled the shot. With the reach it clears 3.00 m by
five centimetres, so both take four seeds — and **Primed Firestorm is worth
nothing OVER the ordinary one at exactly this spacing**. The step is real either
way; it just sits one body-radius further out than it looked.

That is the argument for the tool rather than for a rule of thumb: the answer
turns on centimetres, and it turns on the formation you are actually shooting
into.

### What the engine does with it now

The run loop consumes `rules::chain::resolve`, so a formation takes the damage a chain
spreads into it — through the ORDINARY pipeline, one instance at a time. Each
body computes its own Condition Overload bucket (exact, not approximated: the
bucket is one multiplicative factor of `raw`, so `raw x share x bucket_here /
bucket_there` is the whole correction), its own half-health term off its own
health line, its own mitigation, its own procs and its own death.

**WHERE THE LINE BETWEEN A SOURCE AND A BODY IS**: a counter
belongs to whoever it counts on. The pools, the procs, the DoTs and the armour a
hit strips are the BODY's. The buff bar, the Galvanized stacks, the arcane
runtime and the damage-instance number are the SHOOTER's, shared by every body
because one weapon is firing at all of them. That is also the shape a second
TENNO slots into — the loop's player-side locals become one source's, a list of
them, and nothing on the body side changes.

**MULTISHOT SPLITS THE WORK IN TWO PLACES**, which is the wiki's own rule made
structural. Chains launched from the body the beam STRUCK fire inside the pellet
loop, so they fire once per landing pellet — a merged beam's multishot IS its
pellet count. Chains launched from a body the RADIUS caught fire once for the
shot. `rules::chain::Instance::multishot` is the flag that sorts them.

**AND NOBODY IS PROMOTED**, because nobody stays dead: `TargetState::apply`
respawns a body instantly where it stood, so a formation is N streams of targets
rather than N corpses — which is what a room-clear measurement wants and what
the single-target arena has always been. `formation::Formation::retarget` is the
aim policy for the day respawn becomes a setting; it is written, tested, and
called by nothing.

### Four ways a shot reaches a body that is not the aimed one

A weapon may carry more than one. The Torid carries three of them across its
cycle, which is why it is the weapon this was built against.

| mechanism | who it reaches | what it deals |
| --- | --- | --- |
| **the chain** | a path of up to `hops` bodies, one path per seed | `falloff^k` along the path |
| **the explosion** | every body the sphere touches | that body's own falloff, at its nearest point |
| **the lingering cloud** | every body standing in it, every tick | the same, for as long as the cloud lasts |
| **tendrils** | one body each, nearest the RETICLE, inside a cone and a reach | a WHOLE instance — they are extra beams, not a spread |
| **an echo** | other bodies near the body that was hit | queried source seed × configured coefficient × consumed notification count; [scene binding](SECONDARY_IRRADIATE.md) |

The fourth is the odd one and the Ocucor is its only member. A tendril is not a
share of the shot: *"their base damage equals the primary beam's, and they roll
their own crits and status"*. It is worth EXACTLY NOTHING against one body —
*"tendrils homing in on the main beam's target are only cosmetic"* — so the
weapon's file modelled the COUNT and refused the damage, correctly, for as long
as the arena held one target. Four tendrils on four bodies are four more beams.

**A KILL IS WORTH SOMETHING BEYOND ITSELF**, and that is where a crowd
compounds. Two mechanics read the kill count and both now see the whole
formation: Sentient Surge draws whole rounds from reserve, truncating the
single-precision product of capacity and rank fraction per kill and limiting
the draw to missing ammunition. The refill postpones the reload,
and a reload is what clears the Ocucor's tendrils — so more bodies means more
kills, more refills, fewer reloads, longer-lived tendrils, and more damage
again. Nothing was added for it; it fell out of spread damage counting toward
`RunResult::kills`.

**A STREAK IS READ OFF THE SAME COUNTER.** Pyrana Prime's second gun
(`kill_streak_summon`) wants three kills each inside 2 s of the last. BOTH
HALVES ARE BUFFS ON THE BAR, so both have a card and a replay row: `kill_streak`
is a stack per kill on one clock the next kill restarts, which makes a lapse
drop the whole streak, and its third kill becomes the gun. A kill is timed at
the shot boundary where the counter is read, so a status tick that kills
between two shots is dated to the next one. The gun's x1.4 rides
`fire_rate_multiplier` beside Frenzy's, and the magazine reads whether it is up
at one site: it arrives with a modded magazine of rounds and leaves the magazine
clamped to that size. Kills while it is up start nothing.

**EXCEPT A TENDRIL'S OWN KILL**, which spawns nothing — *"a kill by the primary
beam, or by a status effect from any source (including one a tendril applied),
spawns a tendril; a DIRECT kill by a tendril does NOT spawn another."* It is the
only kind of kill in this engine worth less than another, and `SpreadBy` is the
enum that carries which mechanism landed an instance so the difference can be
made. It was a `bool` for an hour and the hour was spent on a flipped argument.

### The chaining roster

Seven entries, and their constants are the whole of what differs between them.
| entry | hops | range | per hop | compounds |
| --- | --- | --- | --- | --- |
| Torid, Incarnon form | 5 | 7 m | 75% | yes |
| Atomos | 3 | 7 m | 75% | yes |
| Larkspur / Prime | 3 | **6 m** | 80% | yes |
| Boar / Prime, Incarnon form | 2 | 10 m | 80% | yes |
| **Kuva Nukor** | 2 | 9 m | 50% | yes |
| Vermisplicer primary | 3 | 7 m | 75% | yes |

**Link origins.** A serial chain measures each link from the previous body.
A fan measures every link from its seed. The [Tenet Cycron](https://wiki.warframe.com/w/Tenet_Cycron)
starts a fan at each direct contact, including targets pierced by the beam.
The Vermisplicer primary starts its fan at the final direct contact. Both
planar and 3D selection exclude bodies already taken by a fan. Link origin
and damage compounding are independent.

A non-sequential search can still compound damage. Each emitted link reads
the previous entry's damage while measuring range from the original victim.
The nearest three Vermisplicer links receive 75%, 56.25% and 42.1875%, and
Kuva Nukor searches within 9 m of the beam target for both links, halving
the preceding damage to yield 50% and 25%.
Spectra Vandal uses a separate ramp per target from 20% to full over
0.6 s, with 0.8 s of idle time before cooldown. Beam traces skip ricochet.

**THE LARKSPUR'S 6 m IS THE GROUND COLUMN.** *"In Atmospheric Mode, the beam
chains within 6 meters … In Archwing Mode, maximum chain distance extends to 30
meters."* This weapon is the reason AGENTS.md carries a rule about the
two-column Arch-Gun infobox: an export that took the Archwing column posted the
Larkspur Prime at half its damage. The arena is on the ground.

**NONE OF THE FIVE STATES A DAMAGE RADIUS**, so theirs is zero and only the body
the beam struck seeds a chain. The Atomos's page mentions *"a small radius of
damage around the beam"* and gives no number; a zero is the conservative reading
and a measurement is what would move it.

`cargo run --release --bin spread_audit` lists every entry that reaches a
formation and how: 62 of 224 today — 54 explosive, seven beams, one with
tendrils. The other 162 reach the body they hit and nothing else, which is not a
gap: most guns are guns.

All three read the same three blast rules, and all three hand ORDINARY damage
instances to the ordinary pipeline — each body computing its own Condition
Overload, its own half-health term, its own mitigation, its own procs and its
own death.

**SO A FULL INCARNON CYCLE IS SIMULABLE AGAINST A CROWD**:
the base form spreads through an AREA and the transformed form through a CHAIN,
and both halves now have somewhere to go. A radius mod is worth something in
both, by two different mechanisms — it widens the cloud in one and seeds more
chains in the other — and worth EXACTLY NOTHING against a lone body in either,
which is the asymmetry both tests assert as equality.

### Ties, and why they are not modelled

**MEASURED (M52): the path is fixed, and its rule is not in the formation.** Two
paths read off a 5 x 4 Simulacrum formation confirm NEAREST — all ten hops went
to an orthogonal neighbour — and refute every tie-break expressible in relative
geometry: a fixed compass priority fits 8 of 10 over all 24 orderings, a turn
preference 8 of 10 over all 96, entity-index order 4 to 7. Arriving at one body
heading `+x` the path went straight and at the next it turned.

The owner's own clue explains it: a NON-HUMANOID model changes the path while
every relative position is identical, so what the order depends on is the
COLLIDER — the game's spatial query returning bodies in world-space broadphase
order, which is not a function of the formation.

So the model does not reproduce it. `rules::chain::resolve` breaks ties by the lowest
body index: arbitrary, and STABLE, so **a formation that does not move always
chains the same way** — which is the property asked for in place of fidelity.
The unknowable part never reaches the answer, because the total is invariant to
tie-breaking; it decides which body dies first and nothing else.

### What is still not measured

Everything except the path rule above is the wiki plus the owner's rulings. The
two-enemy case is the clean first one for the DAMAGE side: both bodies take
175%, and the tie question cannot intrude because there is only one candidate.

### Settled elsewhere, and worth having here

* **Sinister Reach does NOT reach the chains** — *"Weapon Range Mods no longer
  affect the distance of chains for chainable Beam weapons. Main Beam distance
  is still affected"*. The Torid cannot equip it anyway.
* **Punch Through** *"will cause the beam to rapidly recalculate which enemies
  are chained to, spreading out on the damage, but not increasing it"* — and
  the Torid's page says punch-through has no effect on its beam at all.
* **Chains cost no ammo.**
* **MULTISHOT reaches only what the beam DIRECTLY struck** — not the radius,
  and not a chain that started from a target the radius caught rather than the
  beam.
* **The same code family** runs on other weapons with other constants: the
  Amprex chains 3 within 10 m at 0.5ⁿ, the Kuva Nukor 2 within 9 m at 0.5ⁿ.

### The reference implementation, and what it is worth

`https://malurth.github.io/AoE-simulator/` is a live top-down toy whose
parameter list is very close to the axis set a spatial model needs — entity
radius, chain radius, max chain length, beam length, multishot, enemy speed,
and a Primed Firestorm toggle. Its author disclaims the one rule that matters
most, so it is a reference for the SHAPE of the model and not a source for its
numbers.

## §13 Punch through

**It is not "how far it still flies after the first hit."** It is metres of
MATERIAL, and the wiki's own definition makes no distinction between kinds:

> "Geometry Punch Through is the total distance of material (object or enemy)
> that a weapon's projectile, bullet or beam can pass through before
> dissipating."

Each body crossed spends part of the budget; when it runs out the shot stops.
`space::struck_along` walks the aim ray and returns every body it reaches, in
the order it meets them.

### What a body costs — the CHORD the ray actually crossed

`space::traverse` walks the aim ray spending the budget body by body, and what
a body costs is what the ray actually CROSSED: `space::material_at` scales the
cost by the chord, `BODY_MATERIAL_M · sqrt(r² − perp²) / r` — the published
figure at dead centre, nothing at the rim. `space::material_through(r, perp)`
is `2·sqrt(r² − perp²)` and nothing else. `traverse` is ONE walk with two
readers, `struck_along` and `dissipation_point`.

Every scenario aims at a body's CENTRE and that case is the calibration; what
changes is the body BEHIND, and it changes a lot — a Burston Incarnon with
2.1 m reaches 5 of six bodies down their centres and all 7 when it clips them
at 0.9 of a radius, 53,619 DPS against 72,311.

**THERE IS ONE NUMBER, AND IT IS THE RADIUS.** `BODY_RADIUS_M = 0.25` for a
Tenno and an enemy alike, and `BODY_MATERIAL_M` is DERIVED from it — `2r`,
because a body is a circle and the material a shot crosses through the middle
of one IS its width.

The wiki's "Minimum Mod Ranks for Penetration" table brackets a humanoid to
`(0.4, 0.5]` — 0.4 fails on three independent mods, 0.5 works on Vigilante
Offense — thirteen cells with no exceptions, asserted by
`space::tests::a_body_costs_what_the_wiki_table_says`:

| mod | largest ✗ | smallest ✓ |
|---|---|---|
| Shred / Seeking Fury / Merciless Gunfight | 0.4 | 0.6 |
| Primed Shred | 0.4 | 0.6 |
| Vigilante Offense | 0.25 | **0.5** |
| Power Throw | 0.3 | 0.7 |
| Metal Auger / Seeker / Seeking Force | 0.4 | 0.7 |

A radius of 0.2 gives a diameter of 0.4 and is EXCLUDED by that table; 0.25
gives exactly 0.5. **This AMENDS M47**, which derived 0.2 from walking into an
enemy and stopping at 0.4 m centre to centre — a step that assumes the stop
distance is exactly two radii with no push-out margin, which nothing measured.
The hit test at contact is `r / 2r` for ANY radius, so nothing moved; what
changes is past contact, where a 2 degree cone reaches one body to about 7 m
rather than 5.7 m.

The page's other statement agrees from the other side: *"The torso hitbox of
three butchers combined adds up to over 1.2m of material"* — over 0.4 m each.
QUADRUPEDS are out of scope — the table's own rows for them disagree with each
other (Power Throw's 0.7 penetrates where Vigilante Offense's 0.75 does not),
which is that caveat showing.

### A punched body is a DIRECT hit, and it starts its own chain

The body behind takes the shot itself, at full damage — the page names no
attenuation per body and the engine invents none. It carries multishot (every
pellet punches through) and it may HEADSHOT (punch through
does not stop a shot being aimed). That makes it the opposite of a chain hop,
which does neither.

On a chaining weapon the two mechanics compose, and the wiki is explicit:

> "Each enemy hit by the main beam from Punch Through can generate a new set of
> 3 chains." — "Punch Through will cause the main beam to chain INDEPENDENTLY
> from each additional target hit, potentially doubling or tripling the total
> damage output when fired into a crowd." — "The chain from the target hit after
> the Punch Through can deal damage to the first target, and vice versa."

That last clause is the owner's own rule for two chains meeting: a
body takes a second instance only when a SECOND independent link reaches it.
`rules::chain::resolve` takes the struck bodies as its seed list and each seed keeps
its own `seen` set, so this falls out rather than being arranged.

### An AoE attack takes none of it — from its weapon or from a mod

A catalog rule, and the page states both halves:

> "With a very few exceptions, weapon projectiles with an area of effect (AoE)
> component will not Punch Through enemies or level geometry at all. Instead the
> projectile will explode on first contact." — "Projectile AoE weapons (as
> opposed to hit-scan projectiles) cannot have their Punch Through stat
> modified."

The shape rule below still locks a HITSCAN attack with a contact radial whose
impact radius is positive (`battacor_charged`, `mausolon`, `mausolon_charged`),
while terminal-explosion hitscan attacks with zero contact radius
(`ambassador_charged`, `opticor`, `opticor_quick`, `opticor_vandal`,
`opticor_vandal_quick`, `trumna`, `trumna_prime`, `vulcax`, `zylok_incarnon`,
`zylok_prime_incarnon`) accept punch-through mods (`punch_through_mods: true`),
exploding on their terminal hit or miss.

So a Shred on a grenade launcher is worth **literally nothing**. "An area of
effect component" is both shapes this engine models — a `radial` (one explosion
at impact) and a `lingering` cloud (an explosion that stays and ticks): the
Torid is the second kind and carries no `radial:` at all, so a rule naming only
radials would have let a grenade launcher take Primed Shred.

`Vulcax` combines `infinite_body_punch_through: true` alongside `2 m` innate
geometry punch through, so it pierces bodies at zero depth cost and accepts
punch-through mods for world geometry.

### …and positive splash radius locks beam punch through

`punch_through_mods:` on an attack overrules the projectile fallback, and absent
means ORDINARY — *yes, mods apply* — unless the attack is a continuous beam
carrying a positive endpoint `damage_radius_m`. A positive beam endpoint radius
suppresses both innate beam punch-through and punch-through mods on every
splashing beam (`torid_incarnon`, `catabolyst`, `coda_catabolyst`,
`glaxion_vandal`, `embolist`, `gaze_primary`, `ignis`, `ignis_wraith`,
`cortege`).

Enemy body pierce on wide flames (`ignis`, `ignis_wraith`, `cortege`,
`phantasma`, `onos_incarnon`, `athodai_alt`) is modelled as
`infinite_body_punch_through: true`, which lets the trace pass through enemy
bodies at zero depth cost while still stopping on world geometry when geometry
punch-through depth is `0`.

### …and "an AoE attack" is TWO KINDS of attack

The class rule's own sentence opens *"With a very few exceptions"* and never
says which. `data::weapons::BlastKind` is the type:

- a **`contact`** blast goes off on the first thing it touches, and is the true
  area-of-effect attack the rule means;
- a **`terminal`** one goes off where the round DISSIPATES, and takes
  punch-through mods normally (MEASUREMENTS M53).

**THE BUDGET BUYS MATERIAL.** The round crosses `space::BODY_MATERIAL_M` per
body and detonates in whichever one it cannot get out of, so in a crowd the
blast lands DEEPER in the line — a Burston Incarnon with 2.1 m strikes
`1 + floor(2.1/0.5)` = 5 bodies and detonates on the fifth, 16,566 against
53,619 DPS on a line of seven. Against a LONE enemy the blast moves back and
the damage drops (16,584 to 16,358, about 4σ). With no budget the epicentre is
the contact point.

What is left over when the round clears every body is spent as flight, because
this arena has no wall. That is the one stand-in in the model, and it is
bounded by the weapon's own punch through.

### The exception list is a real catalog, and it has an Arch-Gun section

**PUNCH THROUGH IS TWO FACTS, AND THE DATA KEEPS THEM APART.** The Exergis
states both in one line — *"Innate Infinite Body Punch Through, and 0.5 meter
punch through for surfaces"*:

- `punch_through_m` is the METRES the arsenal shows, spent on any material, and
  the number every mod adds to. Where a page gives a surface figure beside the
  body class, this is it; where it gives none, it is 0.
- `infinite_body_punch_through: true` is the class: bodies cost nothing, and
  the metres are left for everything else. No mod grants it.

`rules::space::Pierce` carries the pair into the walk. One number cannot hold
both: written as a 999 m sentinel, the class hid the weapon's own metres and
stacked every Shred onto the sentinel. `punch_through_m: infinite` is the
OTHER kind — any material, walls included — and only the Zenith's semi-auto
carries it.

**The weapon's own page beats the list.** The Velocitus is on the infinite list
unqualified, and its page says *"Infinite against bodies in Archwing Mode. 5
meters in Atmospheric Mode"*: this arena is the atmosphere, so it is 5 m. The
Fulmin's semi-auto is listed too, and its page says *"Innate 3 meter punch
through against bodies"*: 3 m.

The page carries the list per CLASS, and the Arch-Gun section is the one worth
naming because nothing else on the page hints at it: **Cortege (Primary Fire),
Corvas (Atmospheric Mode), Corvas Prime, Grattler, Kuva Grattler, Mandonel,
Velocitus** (whose page puts it in the Archwing column only). Four of those
are AoE weapons, which is what the list is FOR — they are the *"very few
exceptions"* the class rule points at.

**Read the qualifiers as written.** The page restricts where it means to —
"Cortege (Primary Fire)", "Quellor (Alt-Fire)", "Corvas (Atmospheric Mode)",
"Mandonel (Charged Shot only: 2.4m)" in the finite list — so an UNQUALIFIED
entry names the weapon and reaches both its forms. "Corvas (Atmospheric Mode)"
is the two-column Arch-Gun trap again: this arena is on the ground.

**A weapon can be on BOTH lists**, and it is not a contradiction: the finite
figure is the GEOMETRY column and the infinite one is bodies. Corvas Prime is
1.4 m and unlimited; the Lanka is 5 m and unlimited. Both halves are carried;
in this arena, which has no walls, only the second decides who is struck.

**What the audit found**:
the Fluctus read `999.0` under a comment calling it *"INFINITE"* and it is on
NEITHER infinite list — the page gives it **275 m**, a published number rather
than a word, and it reaches everything here either way, which is exactly why the
wrong one survived. The Prisma Dual Decurions had copied its sibling's 1.2 m
where the page lists it separately at **1.4 m**. And twenty-two entries that
should have been unlimited were reading 0 to 5 m.

**The Larkspur is on neither list, anywhere on the page** — so it is ORDINARY
and takes punch-through mods, which for a chaining beam means extra bodies each
starting their own chain.

### The bug it found on the way in

`raw` is multiplied by the pellet's `part_factor`, and every spread mechanism
was fed `raw / bucket` — so a chain hop, a splash and an echo all inherited the
aimed pellet's HEADSHOT on their direct damage, while `spread_hit`'s own doc
comment said *"NEVER A HEADSHOT ... `part_factor` is 1.0 here"*. It was 1.0
where that comment looks (the PROC scale) and not in the damage, so the claim
was true of half the instance. The factor now comes back off at the one site
that has it, and punch-through is the single exception that keeps it. Single
target fights are untouched: with no formation, no spread mechanism runs.

## §14 The elements whose PROC is an area

**THREE, and the audit is exhaustive**: every one of the fifteen damage types was
checked against the `Status_Effect` page for a clause naming a radius, "nearby",
"surrounding" or "other enemies". Impact, Puncture, Slash, Cold, Heat, Toxin,
Corrosive, Magnetic, Radiation, Viral and Tau affect **only the enemy hit** —
stated per type, so this is a closed list rather than the ones that came to mind.

Void status attracts projectiles in 3D fights. Its targeting and duration
rules are described under `RadiantBulletAttractor`.

Gas and Electricity are not an ordinary single-body DoT — that is right while
the arena holds one body, and half the mechanic once it holds 361. Verbatim, from each element's own page:

> **Gas** — "a gas cloud that deals a tick of damage each second to all enemies
> within a **3**-meter radius", "subsequent procs increase the radius by **0.3**
> meters up to **6** meters", "**6** second duration". "Up to **10** instances
> of the effect can stack on the same target, with each instance having its own
> timer."
>
> **Electricity** — the proc "chains between nearby enemies", hitting "all
> enemies in a **3**-meter radius", "every second for **6** seconds", and "only
> the original target will be stunned … others around it will only take damage".

**Only the radial pulse travels.** The stun, the arcane triggers (Conjunction
Voltage, Primary Blight), the Condition Overload status bit and the stack counts
all stay on the host body that was hit; what reaches neighbours is each
consolidated tick pulse emitted by the host. The gas cloud's radius grows with
the emitting group's active stacks (`3.0 + 0.3 × stacks` m, capped at 6 m).
A single stack reaches 3.3 m and four stacks reach 4.2 m.

**Host-emitted radial ticks (`DebuffState::radial_ticks`).** Every time
`process_ticks` fires a consolidated Electricity or Gas tick on a host body, it
queues a `RadialTick` carrying the tick time, pre-faction unlanded pool damage,
live radius, host origin part (from the latest proc in the group), and headshot
landing bonus. `drain_area_procs` delivers those pulses chronologically to every
physical neighbour within range without copying any `Dot` into the neighbour's
own debuff list. That keeps three rules exact at once:

1. **Host-bound Electricity lifetime vs. lingering Gas clouds:** when a host
   dies, `DebuffState::on_death` clears its Electricity DoTs immediately so
   neighbours receive no further arcs (and a same-instant lethal Magnetic break
   leaks zero ticks), while each Gas source group leaves a world cloud with the same
   tick phase and radius for the mean remaining duration of its stacks. A new
   target in the slot starts with zero Gas stacks.
2. **No phantom Condition Overload statuses:** a neighbour damaged only by a
   host's Electricity arc or Gas cloud does not gain `Electricity` or `Gas` in
   its own active status set.
3. **Independent overlapping Gas clouds:** two nearby hosts carrying 10 Gas
   stacks each emit their own radial ticks into a shared neighbour without
   evicting each other inside a neighbour's 10-stack cap.

**Seed retention and 3D nearest-proxy landing.** Both Electricity and Gas
radial pulses carry the host's consolidated seed (including head seeds). Where a
pulse lands on a neighbour is resolved deterministically from 3D geometry:
`Scene::body_part_origin` locates the host's latest proc part (`HEAD`, `TORSO`,
or AABB center for Magnetic break) and `Scene::nearest_part_to` selects the
neighbour's closest ray-enabled hit proxy. On level ground, a `HEAD`-origin
pulse lands on a neighbour's head only from angles where its head proxy is
closest, while `TORSO` and Magnetic-break origins land on non-head parts (0%
head landing). Without `scene_3d`, neighbour pulses use body landing (`1.0x`)
without any random head-landing fallback.

### What keeps an area proc affordable

A radial tick reaches every neighbour within its radius — on a 19x19 grid at
1.5 m spacing, **29 bodies per tick** — so two things bound its cost:

**The neighbour table.** `space::Neighbours` answers "who is within radius of
this body?" once per run: per body, its neighbours within `AREA_MAX_M` (a
full-stack gas cloud plus a body radius), nearest first, so a lookup at any
smaller radius is a prefix that stops at the first body out of range. Same shape
and same reason as `rules::chain::Layout` — nothing in this arena moves.

**Consolidated pulses & per-host cap.** Neighbours never store copied area
DoTs, and each host emits at most one consolidated pulse per second per family
(with Gas capped at 10 stacks per host via `dot_family_cap`, and any enemy's own
`stack_caps.general` respected on top).

### Every body ticks

The fight advances every body to the earliest pending status or area event
before a later shot, chain or field can hit it. A pulse reads the recipient's
defences at the pulse time. Damage caused immediately by that event, including
a magnetic break's first electric tick and a corpse explosion, settles before
a later timestamp. The combat record keeps the event time even when the
settlement window ends exactly at the end of the fight.

Each independently ticking stack reads its applying seat's live bonuses.
Seats share target pools and debuffs. Fields from different seats act in
deadline order. Refreshing a field at the same instant as its next ordinary
tick replaces the prior field before that tick.

A respawn clears the dead host's future electric ticks. Gas clouds retain their
own expiry. An independent kill of the replacement can trigger another corpse
explosion. Within one explosion chain, each slot can propagate at most once.

### BLAST — the third, and the one whose halves differ most

> "Each blast stack will detonate, dealing **30%** weapon base damage to the
> target" after **1.5** seconds, each stack on its own timer. Stacks detonate
> **simultaneously** when "reaching **10** blast stacks" or "the target dying",
> and then "enemies within **5** meters are dealt **300%** of base damage per
> proc". "The initial target of the blast procs is not dealt this AoE damage,
> only the single target damage."

So a stack is worth **ten times as much to a neighbour as to the body carrying
it**, and SIMULTANEOUS is the trigger rather than the fuse: a stack that simply
burns down its own 1.5 s deals the single-target hit and nothing else. The
engine had the single-target half and its comment already said the radial was
"excluded — it never hits the host"; there was no host's neighbour to hit.

**THE SHOT THAT FILLS THE PILE KEEPS NOTHING PAST TEN** (MEASUREMENTS M108).
A Boar Prime landing 8 procs a shot detonates on its second shot and the six
left over add no stack; at ~17 pellets it detonates once a shot and leaves
nothing. `DebuffState::blast_spent_by` names the shot and instant that filled
the pile, and a Blast proc from both adds no stack — ONLY the stack is lost:
16 pellets show 16 Blast icons and 16 Cascadia Empowered 750s, and the host
pops 10.

A detonation is a HIT and not a DoT, so it rides a second outbox
(`DebuffState::area_hit`) — it lands once and carries no `dtype` for the
neighbour to count as a status ("inherits no additional status effects"). A
one-tick DoT would have been both of those wrongly.

### A CLOUD IS A PLACE, AND IT OUTLIVES WHAT IT STUCK TO

Asked of the gas proc and true of both clouds:

> **Gas** — "If the host target dies, Gas will continue to tick damage on all
> enemies caught in the host's radius for its remaining duration."
>
> **The Torid's lingering cloud** — "Torid projectiles can also attach to
> corpses and will remain at their position even if they disintegrate, granting
> a fixed position mid-air and allowing a greater spread of toxin damage onto
> enemies."

`DebuffState::on_death` therefore keeps three things and drops everything else:
the pending pulse/explosion outboxes (`radial_ticks` already emitted at or
before death and `area_hit`), the GAS dots — only gas, because the page says it
of gas and of nothing else — and the blast stacks detonate on the way out.
Electricity DoTs are cleared on death, so no further arcs fire after the host
dies. The weapon-made fields also remain active across kills.

**It moves scores.** The clouds were wiped on every respawn, which on a fight
with instant respawns is most of their uptime. `one_fight`'s three shapes do not
see it because their Thrax never dies.

`a_gas_or_electric_proc_reaches_the_bodies_standing_around_it` asserts a COUNT
rather than a total — the claim is that the proc reaches bodies the shot never
touched. Bodies at 2 m take it, bodies at 12 m do not, and TOXIN reaches nobody,
which is the control that says this is the element's mechanic and not the engine
spreading every DoT it has. The fixture is a weapon with no AoE of its own: the
Torid was the first one and its lingering cloud reached the neighbours by
itself, which that control caught.

## A status has THREE models, not two

**Status clocks.** Slash and Toxin share a timer within each rotating
bucket. Heat refreshes one accumulator. Electricity and Gas join a family
clock while retaining individual expiries. Each source group pays one
packet when its clock fires.

THE CLOCK ALONE IS HALF THE RULE: an instance is the unit attenuation clamps,
a shield gate multiplies by 5%, and overkill is measured against, so ten small
ones and one large one differ on any target that has those. The merge is
tick-count neutral by arithmetic — an instance with `k` ticks joining a clock
`φ < 1` ahead fires `ceil(k − φ) = k` times.

THE HEAP GOES STALE AND THE SCAN CANNOT: `process_ticks` picks its path by
live DoT count, and advancing a whole family leaves heap keys for ticks
already paid. Without the guard a stale key advances its Dot again and BURNS a
tick, so the damage comes out LOW. A fixture proving it must be dense enough
to leave the scan path (`TICK_QUEUE_MIN`).

## A DoT’s weak-point rule is per status, and a blast is not a DoT

**A DoT'S WEAK-POINT RULE IS PER STATUS, AND A BLAST IS NOT A DoT**
(MEASUREMENTS M54). A Toxin tick does NOT inherit the weak point of the hit
that applied it — measured in game, against a wiki page that says it does — so
`dot_takes_weakpoint` names Toxin and nothing else. Every other DoT is

UNMEASURED and keeps the wiki's answer. A BLAST goes the other way and was
measured exactly: ten stacks applied by BODY hits reach a neighbour for 1050,
by HEAD hits for 3150, **3.000** with no remainder, and `1050 / 10.5 = 100`
confirms the published 10× between the radial and single-target halves. Four
mechanics that sound like one family do not share a rule; the only way to know
is to measure each.

## A volley has an order, and every instance re-reads the target

**A VOLLEY HAS AN ORDER, AND EVERY INSTANCE RE-READS THE TARGET**
(MEASUREMENTS M62). Pellets leave the muzzle at one instant and do NOT settle
at one instant: a pellet resolves its own explosion before the next pellet's
collision, and each of those four instances reads the target as the one before
it left it. A Laetum forcing a Viral proc on both halves pops
`200 / 1,200 / 450 / 1,500` — the Viral ladder read at 0 / 1 / 2 / 3 stacks —
and no other assignment of those numbers to those instances survives the
arithmetic. `DebuffState::amps` is read inside the STAGE loop; `prune` stays
once per pellet, because the whole volley is at one instant `t`. AN INSTANCE

DOES NOT AMPLIFY ITSELF: the first collision reads x1.00 because its own
forced proc lands after it has been settled. The golden test
`a_volley_settles_pellet_by_pellet_and_each_instance_re_reads_the_target` pins
the four NUMBERS rather than the rule.

## A condition about the target is simulated; one about the Tenno is assumed

**A CONDITION ABOUT THE TARGET IS SIMULATED; ONE ABOUT THE TENNO IS ASSUMED.**
`arc_condition` returns a TYPED condition and `Unknown` for anything it has
not been taught, and a test walks every arcane yaml and refuses an unknown
one. A data file stating a rule the engine does not apply is worse than one
that omits it: to anyone auditing, it reads as if the rule were being applied.

A CONDITION IS HONOURED AT RESOLVE OR AT THE HIT, and the test that says so is

DERIVED from the yaml rather than naming arcanes. A Tenno state pays NOTHING
under `Emergent`, the app's default policy — asserted against
`ArcaneFx::none()`, not against another policy of the same code, because
comparing `Emergent` to `BaseOnly` cannot see a guard removed from BOTH. A
target state sets the gate the sim reads. Both arms are verified to bite.
Secondary Kinship pays zero under BOTH policies, because a solo fight has no
allies to buff — the honest answer rather than a broken gate.

---

## Open questions

- Exact multiplicative-bucket membership for every common mod (§2).
- Armor DR constant/curve and level-scaling formulas (§8).
- Innate-vs-mod elemental combination timing on multi-innate weapons (§3).
- Proc-weight formula when 3+ elements coexist (§6).
- Incarnon-form stat/mechanic overrides (see the Dual Toxocyst prototype).

---

### Conditional buffs with no live model — OPEN

`ModEffect::CondBuff` is the catch-all for a triggered buff whose TRIGGER the
sim does not model as an event. It is applied by `resolve_with` **under
AssumedMax only**, which has a consequence worth stating plainly:

- the **Stats panel** shows its number, correctly — that panel resolves under
  AssumedMax and says "conditional buff, assumed active";
- the **Simulator** runs Emergent, where the effect contributes **nothing**;
- and there is **no buff card** to switch it on, because a card needs
  something live to toggle. The Sim's buff list is built from effects that
  carry a real window (`OnReloadFireRate`, `OnReloadDamage`, the arcane
  buffs), and `CondBuff` carries none.

So a player equips one of these, sees the Stats panel change, runs the Sim,
and sees nothing move — with no control that explains the difference.

**Scope: three mods**, all of them a trigger nothing else needs yet.

| mod | trigger | grants |
|---|---|---|
| `archgun_ace` | on headshot kill | fire rate, reload speed |
| `catalyzer_link` | on ability cast (while aiming) | status chance |
| `embedded_catalyzer` | on ability cast (while aiming) | status chance |

An ability cast is not an event this arena has at all, so those two are honest
no-ops until a Warframe model exists. **Archgun Ace is the one that is simply
missing**: on-headshot-kill IS an event the sim raises (Deadhead rides it), so
its two grants want the same treatment `OnReloadFireRate` already has — a
`TimedBuff` on the panel, a window in the sim, and a card.

**Status:** known gap, not a wrong number — the Stats panel's reading is right
for what that panel is.

## 3D combat scene

An explicit `scene_3d` request uses the shared collision and flight adapter in
[GEOMETRY](GEOMETRY.md). In this scene, headshot percentage controls reticle
intent and recoil compensation; intrinsic spread, player/enemy models and
homing determine the actual part. Player simulations use the 3D scene. The
planar path in §11 is a debugging control. A projectile with an impact pulse
queries recipients at its 3D contact point when it lands. Its delayed blast
uses its own radius and clock.

### Melee starting distance

The 3D editor specifies the initial horizontal centre distance. Repeated
swings can close it through animation displacement. A turn toward the active
target occurs at the start of an action. The sweep, controller contacts and
any explicit teleport determine where the next action starts. Simulator and
optimizer use the same movement rules in [MELEE](MELEE.md). The planar
control has no animation displacement.

### Gun-specific 3D projectile and status rules

- Zakti and Zakti Prime darts detonate one second after contact.
  Kompressa and Kompressa Prime use their Bolto projectile's embed range of
  0.6–0.8 seconds. The engine makes one binary32 uniform draw per projectile
  contact and schedules all recipients of that explosion together. The range
  and interpolation are from the projectile declarations and native embed
  timer at 0xc9c2a4. The simulator supplies its seeded extra-effect stream.
- The Arca Plasmor and Tenet variant force Impact up to 14 and 29 metres.
  Both Catchmoon chambers and Fulmin semi-auto forms use 9 metres. Projectile
  Speed scales those distances. Each direct contact uses its own travel.
- Daikyu Prime's innate upgrade adds 2.5 to the relative weak-point crit
  bracket on both releases. A 40% base chance becomes 140% on a weak point
  without mods. The bow's ordinary critical chance stays 40%.
- Interactive Simulor and Mutalist Quanta orbs deploy at the drag-model
  stopping position and use posed target volumes for field and burst reach.
  Mutalist Quanta orbs merge within 3.5 m even within one shot.
  Simulor and Synoid Simulor exclude their own firing group from merges.
  Each isolated orb detonates separately.
- Each charged Ferrox trace emits one radial packet. A throw and the Enkaus
  alternate shot ignore extra iterations. The latter excludes the struck
  body from its splash.
- RadialOnMissImpactBehavior sends the struck victim a full radial packet
  before the direct hit. Both read direct crit stats and roll separately.
  Further penetration contacts carry direct damage only. M53 governs the
  planar terminal detonation position.
- IgnoreHeadshotBonus preserves head identity for weak-point critical chance.
  It suppresses head damage, weak-point damage and headshot triggers.
  Lanka adds 15%, 25% or 50% crit chance after relative mods at 3×, 5× or 8×.
- Lasting Purity multiplies the base damage result at full aim. Projectiles
  carry the launch value through impact and detonation. Higasa Serration
  adds damage only on discharge and draws one of 13 ordinary statuses
  uniformly for each discharge packet, independent of status chance.
- Volatile Variant sets an attached barb to 4 m before radius mods.
  Terrain and penetration retain the native radius. Damage scales with
  `max(0, 1 - distance / radius)^0.1`.

### Thunderbolt

Each arrow rolls the equipped rank's explosion chance. A successful roll
retains the first direct impact and dissolves the arrow. Its fixed 250 Blast
instance reaches targets within 10 m without radial falloff. Blast-radius
mods change the radius. Elemental and ordinary weapon damage bonuses leave
the fixed seed unchanged. A floor or wall intersection can also trigger the
blast. Zhuge Prime keeps its own embedded explosion.

The close-range recovery policy assumes knockdown within the inner quarter
of the radius and a half-second stagger farther out. A successful stagger
reduction roll reduces the reaction by one tier. Multiple recoveries that
overlap wait for the latest expiry. The close-range boundary and stagger
duration are assumptions. [Thunderbolt](https://wiki.warframe.com/w/Thunderbolt)

Adhesive Blast rolls once per projectile. Accepted contact starts a four-second
fuse for a contact grenade. The collision itself lands immediately. A sticky
manually detonated Penta grenade instead retains its contact position until
the alternate-fire input. [Adhesive Blast](https://wiki.warframe.com/w/Adhesive_Blast)

### Controlled charge release

An explicit `charge_release_pct` overrides the release time for supported
charged attacks. Lanka uses the weak projectile from its minimum charge ratio
of 0.33333299 until full draw. Daikyu requires full draw. Releasing earlier
produces no projectile and spends no arrow. An omitted percentage uses the
chosen firing mode.

For Phantasma, the charge fraction selects productive rounds before ammo
efficiency. The tapped-shot cost is approximated by rounding nominal cost
times capacity divided by rounds remaining and limiting it to the remaining
magazine. This reproduces the published 22-round example (2, 2, 2, 3, 3, 4,
6). Each surplus round reduces the parent shot by one damage point before
its impact and blast settle. The curve outside the example is an assumption.
[Phantasma](https://wiki.warframe.com/w/Phantasma)

### Secondary projectile flight in 3D

The client projectile roster (PROJ-HITSCAN-01, track 2) supplies the
`step_contact` profiles. Each frame applies speed limits, acceleration
and delayed gravity before sweeping the segment against bodies and terrain.
A successful reverse exit spends penetration depth and excludes that body.
A surface can deploy a cloud even when no enemy intercepts the projectile.
`CrpAirPistolProjectile` accelerates from 50 toward 80 m/s at 10 m/s².
The [Sonicor](https://wiki.warframe.com/w/Sonicor) range fuse detonates at
15 m with the integrated flight time. The secondary fire behavior of
`GlassKunaiWeapon` uses the horizontal fan sampler with StartAngle −6°
and EndAngle 4°.

Client metadata `KunaiAltFireGuidedProj` sets HEAD, InstantTurn and
0.1 s unguided flight. Both Incarnon variants permit penetration and
clear the lock on crossing (`GuidedProjectile::ClearLock`, 0xb627e0).
The next forward target can acquire the lock independently of manual aim.
`CrpAmalgPistolProjectile` starts with SeekCone 18°, SeekDistance 18 m
and TurningSpeed 0.22. The [Cyanex](https://wiki.warframe.com/w/Cyanex) bounce uses 180° and can redirect once to a new enemy. `AngstrumGlaiveProjectile`
sets the same bounce cone with 30 m reach, two total reflections and
one avatar reflection. A non-returning shot pays hop flight time without
a recall lock. See GUN-3D-PHYSICS-CLOSURE-01 and the secondary guided
closure, track 3, `Glaive` re-acquisition at 0x1088948.

The Ballistica family uses the charged wave projectile resize keys.
Radius and axial width grow from 0.2 m to 2 m over 0.1 s, reaching full
size at 8 m at the base speed of 80 m/s (WaveProjectile::SweepAndResize).

For Angstrum and Prisma Angstrum, charging scales linearly with magazine size
at one rocket per base charge interval (`0.5 s` and `0.2 s`). A full hold
consumes the loaded magazine and fires one rocket per consumed round in a
single volley. `charge_release_pct` selects a partial volley of at least one
rocket. The remaining magazine limits both the rocket count and the draw
before ammo efficiency applies. Base rockets accelerate exponentially from `0.5 m/s` to `150 m/s`
(`velocity_acceleration = 15`) scaled by projectile speed modifiers.
[Angstrum](https://wiki.warframe.com/w/Angstrum)

Syndicate affinity discharges apply restoration and their timed stat bonus to
the firing seat. Health and shield restoration uses the enhanced modded cap.
Energy restoration uses rank-zero energy. The temporary capacity and armor
bonuses add a percentage of the bare rank-30 stat. A custom wielder without a
frame uses its declared stats as the bare values. The roster carries rank-zero energy separately.
Incoming damage consumes Overguard, shields and then armored health.

Nunchasa's charged alternate arrow lays its Cold trail along the projectile's
3D path up to its stopping point. Ground contact uses the declared downward
probe, trail width and height. A stationary body in the strip receives its
first Cold application when the arrow reaches it, then one per second.

Enkaus beam range is the client trace distance of 36 m. Its clip draws no
reserve on reload. The alternate blast stains targets for 20 s, with a 10 s
puddle at the projectile contact. Hits on stained enemies grant the beam its
0.2 s ammo-efficiency window and restore one round per three contacts. The
culling threshold uses combined health and shields. The strike has its own
Corrosive combat-record row and uses the usual death transition. Boss
attenuation and spectral phases stand in for VIP and special death states
where the encounter lacks the client's classifications.

Vinquibus occupies the rifle and melee slots. Its bayonet uses a separate melee
build. A weapon switch can select a bayonet form after two Precision stacks
or return to the rifle after four Ferocity stacks. Rifle head contacts grant
two Precision charges apiece. A connected melee attack spends one for its
250% melee damage bonus. Each bayonet kill grants four free rifle shots.
Both counters cap at sixteen. Swapping preserves the rifle magazine.

Amalgam Daikyu Target Acquired rolls recovery where each used arrow stops.
A recovered arrow within pickup range re-enters the reserve at its arrival
time. A one-handed Nikana, including a Sepfahn Nikana, can read the equipped
bow's augment through the carried primary build. The wielder heals on melee
damage up to its current health cap.

Harpoons and attraction fields move each eligible enemy's collision model.
The reel stops near the player's feet, interrupts the target and grounds it.
The Paracyst's five contact ticks stay with the grabbed individual and end on
death. The Ferrox family refreshes one thrown 10 m field. The Proboscis Cernos
has two separate tendril ticks within 9 m before the 1.7 s explosion. The
explosion queries the moved bodies at detonation. Overguard prevents movement.
Where a source gives a reach without a reel curve, the simulation assumes
constant speed. The declared speeds are 60 m/s for Harpak, 50 m/s for Paracyst,
5 m/s for Ferrox and 8 m/s for Proboscis Cernos.

A supplied 3D scene can give the wielder a world-space velocity through
`player_travel.velocity_mps`. Ground movement integrates Blight's speed bonus.
Travel with `parkour: true` integrates Truth's parkour velocity bonus. The
camera and muzzle move together, including when the active boon expires
between shots. Scenario room walls stay fixed in world space.

Coda Bassocyst alternate fire requires a target within a 25 m lock range
scaled by projectile speed. The client lock cone is 30 degrees. Up to six
distinct targets receive one attachment per pull. Each attachment follows
the current individual, forcing Impact and Magnetic each second for 10 s.
Its contact packet is 303 Blast and the separate script tick has zero base
damage. An eligible enemy directly under the reticle instead triggers the
Parazon Mercy predicate, teleports the wielder to the victim and refreshes the
20 s additive base damage and multishot bonuses.

Latron Incarnon reflections follow the posed body or room surface. When a
direct weak-point collision kills its recipient, the remaining projectile
path is rebuilt from that impact, retaining the unused rebounds and time.
The post-kill direction is approximated as vertically upward from M103.
Solid cover boxes in supplied scenes also occlude Acid Shells corpse blasts.

Penta's projectile augments are mutually exclusive. Tethers pass through standing
bodies, stick to terrain and acquire up to their rank's target limit every 0.25 s.
The anchor has a 3 m equilibrium distance. Its ground fuse lasts 10 s and early
air detonation gains 20% damage. Napalm replaces both base packets with 325 Heat.
Its separate direct ignition is 100 Heat. Detonation leaves a 5 s patch that
applies Heat on entry. The patch uses a fixed 4 m radius and status duration.

A pinning projectile can carry the killed body along its incoming direction.
The model uses a 0.35 m collision sweep and one Impact packet worth the
killing projectile's modded base per new body touched. It stops at the first
terrain surface or the arena's flight limit. Harpak and the two Mutalist
Cernos draws use their client post-collision speed factors. Other pinning
projectiles use a quarter of the projectile speed as an estimate. An embedded
spore cloud follows its carrier's corpse to the stopping point.

External Inkblot contacts are scene events in `scene_3d.inkblot_hits` with a
time in seconds and a zero-based body index. A contact stains that individual
for 10 s and halves its supplied movement while Overguard is down. Follie's
own Enkaus alternate fire applies Inkblot on top of the weapon stain. A beam
contact returns the round it paid once per tick, including a lethal hit.

Afentis primary fire throws affected bodies on the delayed explosion. The
unmeasured impulse response assumes initial horizontal and vertical speeds
of 5 and 7.5 m/s with normal gravity. A thrown spear impales a living target
for 20 s or plants a shared Ballistarii Might field on terrain. The 10 s
field covers 5 m on Afentis and 10 m on Prime. A kill inside lets the
recipient retain the buff for 40 s after departure. The recoil bonus applies
to a supplied scene recoil kick and recovery rate. Surplus reserve ammo can
be spent after the field expires.

### Primary weapon augments

- Rifle and bayonet kill windows, bow recovery, lifesteal and disarm use the
  firing seat and the individual actually hit. Amalgam Argonak's dagger
  reduction applies after each damaging packet, including status ticks.
- Biotic Rounds adds its ranked amount separately to Viral damage, Magnetic
  damage and the status-chance bucket for 15 seconds after a weak-point kill.
  Critical Precision tracks headshots during burst fire and removes up to 100%
  after a whole burst misses. Necrophagic Vigor charges half maximum health
  times the missing magazine fraction, rounded up. Insufficient health
  restores the affordable fraction of missing rounds, rounded up. Each
  full 20 health spent grants a critical bonus up to 360%.
- Flux Overdrive combines a permanent additive status chance with a
  multiplicative fluctuation while firing. The fluctuation is sampled once
  per second using the fight seed. Its within-second waveform is an estimate.
- Wild Frenzy's alternate burst uses the ranked client intervals. Two or more
  kills return the ranked share of the rounds spent to reserve. Overpressured
  Rounds reduces spread for the next buckshot and restores a share of clip
  capacity on buckshot kills. Sentient Barrage counts distinct discharge
  contacts towards the next charged discharge.
- Voltage Sequence drops a trap to floor level on a flying victim's death. It
  selects the nearest target within 4 m for each 60 Hz discharge, with a fixed
  6–7 Electricity packet. Nearest-target selection is an estimate where the
  target limit is unpublished. Trap and syndicate kills cannot spawn a new trap.
- Neutralizing Justice rolls per blade at contact with the Nullifier field.
  Ordinary projectiles deflect, hitscan fire is absorbed and a successful mod
  roll disables the projector for that individual. The Corpus Crewman pose
  and a 5 m alert field radius are used for the Nullifier Crewman. Field
  recovery uses the client's four-second damage window and growth rate.

Syndicate affinity is credited on the kill's timestamp, using the slain
enemy's level, Eximus flag and base affinity. The killing weapon receives
half. Other acting seats share three quarters across their equipped slots.
The supplied squad occupies shared affinity range. A radial killing its
recipient clears the old individual's statuses before the next spawn acts.

Sharpshooter restores the equipped rank's energy on a weak-point kill.
Mending Shot can collect a supplied `scene_3d.health_orbs` pickup by
intersecting it with a shot after its spawn time. The orb carries its healing
amount and world position. Each wielder can receive it once. The pickup
radius used for the projectile query is an estimated 0.25 m.

### Enemy starting conditions in custom scenarios

Each body opens with its configured armor reduction, remaining shield pool and
timed statuses. Shields can recharge. A fresh individual clears the opening
effects. A fixed count overrides the type count read by conditional bonuses,
and an additional count adds to distinct live types. Neither creates a proc.

External status damage is a scenario input per selected target, per stack and
per tick, before target mitigation. Its source has no weapon mods, affinity
seat or weapon on-kill triggers. Zero strength seeds the condition alone.
Slash uses Cinematic damage, Toxin retains shield bypass, and each tick enters
the common damage ledger. The configured external payload remains local to
its selected targets and retains its own expiry.

## Secondary projectile and Arsenal rules

Static compatibility tags govern Cannonade, Energizing Shot and Eject
Magazine across firing modes and Incarnon unlocks. For weapons missing a
verified semi-auto tag determination, the default trigger approximates the
tag. Synth Charge reads the last round at any magazine capacity.

Kulstar and Kompressa use `(1 − distance / radius)^exponent` inside the
blast radius. Kulstar has exponent 0.4 on the rocket and 1 on each cluster.
The secondary Sporelacer main blast uses exponent 0.5 over 4.7 m (Q95,
EggClusterProjectile). Its direct contact has no travel falloff.
Kompressa's contact divides status by four. Each embedded explosion rolls
120% status and uses exponent 0.2. Cyanex and secondary Sporelacer retain
weak-point crit inputs while suppressing headshot damage and triggers.

Pox clouds tick at seconds 0 through 4. Azima spends the clip once and
launches a disc per multishot projectile. Each disc fires four perpendicular
40 m traces per volley at 6 to 8 Hz scaled by fire rate, limited by the
original clip count and a 30 s lifetime. A surface and a body deploy the
same disc. Each rotating ray stops at its first live intersection. The
carrier uses SundialTraceProjectile HoverHeight and RotationRate, with
linear interpolation over the firing ramp (SECONDARY-154-CLOSURE-01). Quatz discharges once at 58.582401% of an empty reload.

Thermagnetic Shells emits one non-chaining Magnetic pulse per weapon kill.
At rank r the centre takes `(20 + 0.1 × maximum health) × (r + 1)`.
Damage falls linearly to zero at 10 m.

Vadarya Prime chain lightning rolls hop 1 against the struck body (weighted by
`initial_victim_weight`) and live neighbors within 10 m; continuation hops 2
and 3 exclude the body struck by the previous hop while allowing hop 3 to
return to hop 1's target. Proboscis Cernos tendril pulses land at `2/3 s` and
`4/3 s` before the `1.7 s` radial blast. Scyotid's snare projectile refuses
punch-through mods.

### Secondary target selection and recall

- `TnOraxiaFlechette.OnEmbed` (Q95 weapon closure, pillar 3) selects the
  nearest enemies within 15 m including the embedded host. One projectile
  buys a stochastically rounded `8 × multishot` links. Each delivers 320
  Toxin with 32% status chance and no critical roll. Overguard blocks
  stagger and binding. The host pauses for 3 s. Other victims travel for
  0.75 s at up to 30 m/s and pause for the remaining 2.25 s.
- `LotusLockOnBurstStateBehavior` selects five single marks for Sepulcrum
  and eight double marks for Tenet Diplos. The interval between launches
  is BurstDelay divided by the fire rate multiplier floored at one. Each
  locked round follows a body. A replacement in the same slot loses the
  lock. [Tenet Diplos](https://wiki.warframe.com/w/Tenet_Diplos) has an
  approximately 0.5 s minimum re-lock interval after the last burst.
- [Ocucor](https://wiki.warframe.com/w/Ocucor) acquires within 40 degrees.
  In a posed scene, a live tendril retains its target through 60 degrees
  unless it loses range, the main beam takes it, or the magazine resets.
- `RemoteMineStateBehavior` issues recall at reload start
  (`reload-triggered-weapons-matrix`). The fire-time last-round multiplier
  stays with each projectile. [Cantare](https://wiki.warframe.com/w/Cantare)
  returns along the segment to the shooter at 70 m/s with 300% critical
  chance. Each intersected body has its own arrival time.
  [Riot-848](https://wiki.warframe.com/w/Riot-848) detonates up to 32
  embedded rounds in individual 1.5 m spheres around their landing points.

## Secondary weapon event rules

Q95 AccumulateDmgForAltFire.lua PROTO 7 and 9 bank post-mitigation beam
damage and owned damage-over-time ticks up to 5,000 per displayed rank
(30,000 at maximum). [Vile Discharge](https://wiki.warframe.com/w/Vile_Discharge)
enables a full-bank cycle in the normal mod pool. The next firing action
spends the bank and uses 150 RPM recovery (0.4 s). The 3D sac launches at
20 m/s with 0.1 gravity. Its 5 m radius takes blast radius upgrades.
The damage is pure Toxin with one forced Toxin status, no critical roll and
no cover check. The distance multiplier is `sqrt(1 − clamp(d/R, 0, 1))`.

Q95 IncarnonReplenishAmmoOnKill.lua rolls Hunter's Rearmament on either
form. A successful 10% roll adds up to ten missing reserve rounds.
[Modular attacks](KITGUNS.md) use separate field and projectile clocks.
[Secondary Irradiate](SECONDARY_IRRADIATE.md) resumes at the next frame.
Secondary Encumber uses the same condition on each eligible beam branch
(ExtraProcOnProc, status-arcane-windows). [Secondary Enervate](https://wiki.warframe.com/w/Secondary_Enervate)
reads individual arrivals with separate 30 Hz gain and big-critical gates.
Q93 CritOnHit.lua excludes disc traces fired by the alternate behavior.

### Enemy controller limits

The ordered `attenuation.filtered_tier` list follows ScaledLotusDamageController
PoolScale (0xe28ea0, 0xe29086). Each curve matches by default, by hit mask
and optional part, or by its ability override. The first match wins. A zero
mask accepts every type. Bits 0 through 5 select trace, projectile, melee,
radial, DoT and script. Each pair in `tiers` gives an upper bound and the
fraction removed from that interval. The final slope continues indefinitely.

GolemHeads and GolemFull SubtractPools (0x189b8f0, 0x73ff50) apply
`excess_damper` to rounded health loss after PoolScale. When prior loss
per window second exceeds the threshold, scale and floor the hit. Then
scale and floor any excess above the threshold. The window restarts on the
first hit strictly beyond its duration. Each instance can empty at most
one of the equal `health_segments`, including status ticks.

A part's `melee_multiplier` replaces its location multiplier for melee.
The independent `fixed_damage_multiplier` multiplies the location result.
`flat_crit_chance` adds to modified chance before rolling and
`crit_tier_bonus` shifts the resulting tier with a floor of zero.

The aimed enemy's resolved settings supply formation defaults. Each body
then applies its own `fixed_level` over any level override. A number fixes
the level directly. A mapping resolves to `base + per_player * max(1, squad_size)`.
A named `locked_empowered` mission excludes Steel Path. Empty or `none`
disables mission empowerment. `locked_steel_path` controls Steel Path separately.
