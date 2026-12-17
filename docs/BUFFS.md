# wfsim — Buff System Architecture

How the simulator models **buffs** — the runtime states you *gain* during a
fight (arcane stacks, weapon passives like Frenzy, ability effects, conditional
mods, combo). There are many and some are complex (stacking, resets, durations,
rate caps, feedback loops). Terminology follows [`GLOSSARY.md`](GLOSSARY.md).

## The model: you gain a buff, overlaid on a target

A **buff** is not a static weapon property. When a trigger condition fires, you
**gain a buff** — a live overlay with stacks and (optionally) a duration, shown
in the HUD **buff bar**. Examples: landing a headshot grants Dual Toxocyst's
**Frenzy** buff on that weapon; hitting with Secondary Enervate equipped grows
its **stacking** buff. The arcane and the passive are both *sources* that grant
buffs.

Three concepts, kept distinct:

- **Buff** — the runtime overlay: `{ id, scope, stacks, expiry, contributions }`.
  It is what the buff bar displays.
- **Buff bar** (`BuffBar`) — the single container of all active buffs, mirroring
  the player's HUD. A buff appears here regardless of scope.
- **Perk** (`Perk`) — the held/equipped grantor (arcane / weapon passive /
  Incarnon evolution) that, on a trigger event, applies / refreshes / resets its
  buff in the bar. Holding the perk is what enables the buff. The perk keeps
  private bookkeeping (rate-limit timers, counters) the UI does not show; the
  buff holds the visible stacks/duration.

**Scope.** A buff's `BuffScope` (Weapon / Warframe / Companion / Companion
weapon / Squad — extensible) decides where its contributions actually apply. The
HUD shows every buff regardless of scope, so "shown in the UI" ≠ "applies to this
weapon". We track the precise target and can display **more finely than the game
HUD**. Frenzy and Secondary Enervate are `Weapon`-scoped.

**Same name, two things.** A perk and the buff it grants often share a name — the
*Frenzy perk* (Dual Toxocyst's passive) grants the *Frenzy buff*. Keep them
distinct in speech and code.

## Debuffs: the same machinery, pointed at the target

Status effects (procs) are **not** a separate system. Per the core
philosophy: *a proc is only a trigger event; the entity is a
**debuff** applied onto the target*, symmetric to perks granting buffs:

```
player side:  Perk   --trigger-->  Buff    in the player's BuffBar
enemy  side:  proc   --trigger-->  Debuff  in the target's DebuffBar
```

The container on the target is named **`DebuffBar`**
— same machinery as `BuffBar` (stack tracking, per-stack expiry,
contribution snapshots), rendered in the arena UI as the enemy's status
icon row.

**Every actor carries both bars** — the structure is
symmetric across sides; only the contents differ:

|            | BuffBar (gained boons)                          | DebuffBar (suffered afflictions) |
|------------|--------------------------------------------------|----------------------------------|
| player     | arcane stacks, Frenzy, ability buffs             | enemy procs on the player (Magnetic drain, Toxin DoT, Heat armor strip) |
| enemy      | Ancient Healer 90% DR aura, Guardian Eximus overguard regrant, Shield Osprey shields, Eximus auras | our procs: Stagger, Corrosive strip, Viral, DoTs |

Mitigation and damage layers on *either* side read the same two snapshots:
the attacker's `BuffBar` and the defender's `DebuffBar` (+ the defender's
`BuffBar` for protective auras like the Healer's DR).

- A **debuff** has the same shape as a buff: stacks, per-stack duration,
  overflow policy (e.g. Stagger: 5 stacks, 6 s each, 6th proc replaces the
  oldest), per-stack modifiers, caps, conditions. Stored in
  `data/debuffs/` as standalone files — unlike player-side buffs (inlined at
  their granting item), a debuff is shared by EVERY source of its status
  type, so it keeps its own file.
- The target-side pipeline layers read a **contribution snapshot from the
  target's `DebuffBar`** exactly like the weapon pipeline reads the player's
  `BuffBar`:
  armor reduction (Corrosive), damage-taken multipliers per pool (Viral →
  health, Magnetic → shields/overguard), slow / crit-received (Cold),
  Parazon threshold (Impact/Stagger), etc.
- **DoT debuffs** (Heat, Toxin, Slash, Gas, ...) are debuffs whose stacks
  emit damage events on the timeline (layer [8]) — each stack ticking on
  its own clock.
- **The provenance principle**: *every trigger has a
  source, and every debuff instance records its full applier context.*
  A stack = `{ application timestamp (the FIFO key), applier context
  snapshot (the hit-formula inputs), expiry, payload values }`. This is
  what keeps 4 players × 100 weapons on one target coherent: each Bleed
  ticks at its own value, and FIFO replacement swaps whole instances with
  their provenance. Magnetic break reads the current count and the breaking
  hit's context (M8). System-issued effects derive their context from instances
  (Blast's per-stack sum) or from a designated trigger instance
  (Frozen's reset stacks), never from thin
  air. Heat's singleton accumulator is the lone exception with a single
  shared context slot (locked to its first proc).
- CC components (stagger, knockdown) are debuff properties with per-unit
  immunities (Ospreys/Bosses/Tenno ignore Stagger's CC while still
  carrying its stacks); Overguard grants blanket CC immunity.

## The core split

The 8-layer damage pipeline ([`CORE.md`](CORE.md) §3) is a **pure function**:
given a snapshot of the current modifier state, it computes one Hit's damage.
Statefulness lives in the timeline (layer [8]):

```
timeline loop (layer [8]) — stateful, single seeded RNG, fixed tick rate
   │  emits typed Events (Hit{big_crit}, Kill, Headshot, Reload, Tick, ...)
   ▼
Perks react → apply/refresh/reset their Buff in the BuffBar
   │  (BuffBar also expires duration-based buffs as time advances)
   ▼
BuffBar.total_contributions() → a modifier-state snapshot
   │
   ▼
pure pipeline [1]–[7] computes this Hit from the snapshot (never mutates buffs)
```

## `Perk` and `Buff`

```rust
trait Perk {
    fn id(&self) -> &str;
    fn on_event(&mut self, event: &Event, t_secs: f64, bar: &mut BuffBar);
}

struct Buff { id, scope, stacks, expiry_secs: Option<f64>, contributions }
```

`Contributions` has one field per **additive** bucket (currently
`flat_crit_chance`; grows as buffs land). Multiplicative buckets (e.g. an
independent fire-rate multiplier) are *not* summed here — the mod-resolution
layer (layer [1]) combines buckets by their real rules. `expiry_secs = None`
means "until reset/removed" (Secondary Enervate); `Some(t)` means a timed buff
(Frenzy's 3 s).

## Declarative first, coded escape-hatch second

Most perks reduce to a small set of primitives:

```
trigger    (OnHit / OnKill / OnHeadshot / OnBigCrit / Periodic / ...)
accumulator(per-stack value / max stacks / duration / refresh / decay /
            rate cap Hz / reset condition)
contribution(which bucket: flat crit chance / crit chance multiplier /
            fire-rate multiplier / injected element / ...)
scope      (Weapon / Warframe / Squad)
```

**Where the data lives: INLINE at the source.** A
perk+buff pair is written as ONE `kind: buff` block inside the yaml of the
thing that grants it — the mod, the arcane, the weapon (its `passives:`).
There are no standalone `data/perks/` / `data/buffs/` files: a triggered
buff is 1:1 with its granter, so the pair is declared together (the block's
trigger/condition IS the perk; the rest IS the buff). The block may carry a
`perk: <id>` field when the mechanic needs a hand-written stateful
implementation (`engine::rules::perks::<id>` behind the `impl Perk` trait) — the
data still records the trigger, values, and wiki-verified boundary notes;
the code implements the state machine (Enervate's ramp/reset, Frenzy's
multiplicative fire rate + injection). A buff would GRADUATE back to a
standalone file only when it stops being 1:1 — shared by several granters,
or granted by a non-item source (abilities, team buffs) — neither exists in
the pool today.

## Mod data: triggered effects are `kind: buff`

A mod's conditional/triggered effect is written as one declarative buff (the mod
is the perk that grants it). UNCONDITIONAL modifiers stay as their plain bucket
(`base_damage_bonus`, `multishot_bonus`, …); only triggered ones use `buff`.
A "permanent + triggered" mod (the Galvanized family) is simply BOTH — a plain
bucket effect **and** a `kind: buff` effect.

```yaml
- kind: buff
  trigger: on_kill        # on_kill | on_headshot | on_headshot_kill | on_ability_cast | on_reload | on_hit | passive
  condition: aiming # optional
  grants: multishot       # the bucket it feeds (multishot | condition_overload | crit_chance | crit_damage | status_chance | fire_rate | accuracy | …)
  rank0: 0.027            # per-stack value at rank 0
  rankMax: 0.30           # per-stack value at max rank
  max_stacks: 4           # 1 for a non-stacking triggered buff
  duration: 20            # seconds; omit = until reset
  decay: lose_one_and_reset   # lose_one_and_reset | per_stack_expiry | all_drop

### The decay families, and which are real

`lose_one_and_reset` is the Galvanized rule; `all_drop` is the on-status
arcane family (Cascadia Flare). A stacking buff decays by ITS OWN rule, never by
whichever one happens to be implemented.

`per_stack_expiry` means each stack keeps its OWN clock and expires on it,
oldest first; at the cap a new stack evicts the oldest rather than being
dropped. Stormburst is the perk that needed it, and Galvanized Scope /
Crosshairs' KILL half is the mod that does — a list of expiries
(`windows.crit_on_headshot_stacks`) rather than the Galvanized family's one
clock, which is why that mod's two halves decay differently from each other.

`all_at_once` is carried by a MOD rather than a perk. Split
Flights states both halves of it in consecutive lines — *"Subsequent hits
refresh all stacks' duration"* and *"Stacks expire all at once after 2 seconds
without a hit"* — so it shares `lose_one_and_reset`'s single clock and differs
only in what falls due: the pile, not one stack.

**The difference is not cosmetic.** Under `lose_one_and_reset` a single hit
inside the window refreshes the whole pile, so one hit every 2 s holds three
stacks. Under `per_stack_expiry` that same hit holds exactly one — sustaining
three needs three hits per window. On the Furis that moved Stormburst's extra
pellets from 11 to 7 over the same engagement. `all_at_once` is identical to
the Galvanized rule while you keep hitting and four times harsher the moment you
stop — a full pile drains over four windows there and vanishes in one here,
which is why the choice has to be data rather than a default nobody re-read.

### A WEAK-POINT KILL IS THE ROUND'S KILL

One definition, in `fight::pellet::weakpoint_kill`, and everything that reads
the trigger reads it there: an eligible direct instance entered a weak point
and killed that body, or an Electricity/Gas tick killed with its latest
application's weak-point flag (M100). Stug's declared area direct explosion qualifies (M127).
A WEAK POINT, not a head (`is_weak_point`, MECHANICS
§Body parts): Update 44.0 converted both Deadheads and Galvanized Scope /
Crosshairs from "On Headshot" to "On Weakpoint". The wire id stays
`headshot_kill`. A bleed that kills afterwards, an ordinary radial kill and a
bounce's assumed head do not qualify. Stug's attached ticks still grant normal
kill effects, but no direct-hit or weak-point events.

It is paid once per body the round killed that way — the aimed one, and each
one behind it the round punched through (MEASUREMENTS M103). Two things read
it: Galvanized Scope / Crosshairs' kill stacks and Primary and Secondary
Deadhead (`ArcTrigger::HeadshotKill`). The kill-gated instant reloads (Exact
Penance, Executioner's Fortune) were not converted and still roll on a HEAD
(`head_direct`).

### A MOD can grant one too

Every stacking buff before Split Flights came from an EVOLUTION or an ARCANE,
so `WeaponBase::stacking_buffs` was the only door and a mod that stacked on a
trigger had to invent a bespoke `ModEffect` — `OnKillMultishot`,
`OnHeadshotKillCritChance`, `ConditionOverload`, three variants for one idea.
Split Flights is a trigger already in `BuffTrigger` (a hit) feeding a grant
already in `BuffGrant` (the multishot percentage bracket), so a fourth would
have been absurd.

`ModEffect::GrantsStackingBuff` carries the whole spec and `resolve` hands it to
the panel beside the weapon's own. Everything downstream — the buff card, the
replay curve, the stack config, the sampler — walks that list by construction
and keys on `id`, so **a second mod on any trigger/grant pair in those two
vocabularies costs no engine code at all**. The yaml is
`kind: stacking_buff` with `trigger:` / `grants:` / `max_stacks:` /
`duration:` / `decay:`, and the buff's id is the MOD's, leaked once — which is
what stops those four readers from drifting.

It is a separate `kind:` from `kind: buff` deliberately. That one contributes
at the ASSUMED MAX through `CondBucket`, which is the right answer for a card
whose trigger the sim has no event for and the wrong one the moment it does — so
a card opts in per mod rather than being moved by a change to the family.
  one_stack_per_instance: true  # optional, arcanes: cap the GRANT (see below)
```

### `one_stack_per_instance:` — capping the grant, not the decay

`decay:` says how stacks LEAVE; this says how fast they ARRIVE. Default false =
one stack per trigger event, so a status-triggered buff gains one per PROC, and
a multishot volley that procs on five pellets grants five.

Cascadia Flare states otherwise and is the only entry in its family that does —
verbatim: *"Only one stack can be added per damage instance; applying multiple
Heat status effects, such as via Multishot or Archon Vitality in a single hit
will not generate multiple stacks."* So the instance is the **trigger pull**,
not the pellet and not the proc: `ArcRuntime::next_instance` opens one per pull,
and separately one per lingering-field tick and per syndicate blast, because
those are their own instances at their own times.

Measured on a 2.8x-multishot Laetum Incarnon: 40 stacks in **3.0 s** per proc
against **4.8 s** per pull. Over a 120 s benchmark the DPS barely moves — the
ceiling is reached either way and then held — so this is a RAMP correction, and
it is worth having exactly where a fight is short or a build is thin.

The three other 40-stack on-status arcanes (Primary Blight, Primary Frostbite,
Conjunction Voltage) do NOT carry the flag: their pages do not state the rule,
and absence is not evidence of it. `data::arcanes` asserts them false so a
copy-paste cannot spread it quietly.

### `condition:` — the state that has to hold

`condition:` gates ANY effect, not only a `kind: buff` one: put it on a plain
bucket and the bucket only counts while the state holds.

Every value names a state of the fight's TENNO (`data/tenno/`), and they all
resolve to `ModEffect::WhileTenno(TennoCondition, …)`, which
`build::loadout::resolve_for` evaluates against the Tenno it was handed:

| value | `TennoState` field | means |
|---|---|---|
| `aiming` | `aiming` | aiming down sights — Galvanized Crosshairs / Scope, Argon Scope, … |
| `invisible` | `invisible` | Spectral Serration's "+330% Damage while Invisible" |
| `airborne` | `airborne` | the Aero set |
| `aim_gliding` | `aim_gliding` | Aero Agility's reload bonus; jumping or sliding alone does not qualify |

`aiming` is one of these rather than a case beside them: it was a bool
threaded through the resolver while the other states lived on the Tenno, which
is two homes for one kind of fact.

The neutral Tenno is aiming and doing nothing else, so a while-Invisible mod
contributes nothing until a scenario says otherwise — and the panel labels the
row with the condition rather than hiding it. An unrecognised `condition:`
gates NOTHING, which `data::mods`'s card-vs-model test catches as "the card
states a condition and the model has none".

## Arcane data: a Warframe stat is `kind: tenno_scaled`

An arcane whose value comes from the PLAYER rather than from anything the
weapon does reads it off the fight's Tenno:

```yaml
- kind: tenno_scaled
  stat: armor           # armor | max_energy
  above: 1000           # the first N units pay nothing (default 0)
  per_unit: 0.01        # bonus per unit past `above`
  min_energy_pct: 0.9   # optional gate: at or above this fraction of the pool
  grants: base_damage   # base_damage | multishot — the bucket it joins
  rank0: 2.5            # the CAP at rank 0
  rankMax: 5.0          # the CAP at max rank
```

It resolves to a passive one-stack `ArcBuffSpec` (`ArcTrigger::Passive`,
pinned): a Warframe stat does not decay mid-fight and no event grants it, so it
rides the grant machinery the on-kill arcanes already feed correctly instead of
adding a static bucket to the damage path. A bonus of zero produces NO buff at
all — a zero-value stack would still list in the picker and invite someone to
turn it up.

`engine::data::mods` maps the modeled `(trigger, grants)` combos to the buff
`ModEffect` variants at max rank (`OnKillMultishot`, `ConditionOverload`,
`OnHeadshotCritChance`, `OnHeadshotKillCritChance`); triggers not yet modeled
keep their uniform data and resolve to a no-op until the generic interpreter
below lands. Replaces the old ad-hoc `stacking_buff` / `on_headshot_*` kinds.

### Takedown

`BryskoHound.lua` (R79, protos 6, 9, 11, 12 and 13) sets the max-rank
contribution to half the caster's Ability Strength, capped at one. The
affected set uses the card's range scaled by Ability Range. The window
comes from the ability pick or its live cast. OnDamaged reads each
calculated health and shield amount separately, including lethal overkill.
Overguard contributes neither. Other casters, damage links and Takedown's
own packets cannot feed the buffer.

Trace, projectile and DoT callbacks accumulate individually. A melee hit
shares a group with any accepted melee or radial hit by the same caster and
source object in the preceding 0.5 s. A radial hit also requires origins
less than 0.1 m apart in float32 XYZ. The first accepted hit supplies the
amount, and rejected hits do not extend the window. History survives a flush.

The first continuing frame strictly over one second after the reference
flushes both channels into one shared packet. Pending field hits and status
ticks advance on the fight clock even when the caster stops firing. A hit
after the flush contributes to the next packet, including during the beam
delay. Each surviving member, including the contributor, receives the
full packet after a 0.1 to 0.35 s beam delay. A contributor's death preserves
its accumulated damage. A replacement body cannot inherit membership.
Beams read the shared packet at delivery and cleanup clears it. Shield
drain cannot damage health. In the R83 layer controls, health drain
(component 20) goes through the recipient's armor and Viral multipliers,
then rounds positive halves up. At 100% contribution, a 100-unit input
against 300 NPC armor contributes 70. A recipient with 300 armor takes 49.
With one Viral stack on each body, the amounts are 140 and 196.
Neither channel rolls intrinsic status. See `UNMODELLED.md` for scene limits.

### Kinbound

`PistolAllianceModA` and `PistolAllianceModB` grant the same faction bonus
against Sentient, TauSentient and RainMad. A target matches one filter.
RainMad identifies Hive-Drowned Sentients and has its own faction key so
other Sentient bonuses keep their own scope.

### Shotgun Chipflip

`ShotgunMultiPelletHit.lua` counts weak-point and other pellets separately.
Each victim and condition starts a 0.25 s window on its first hit. A hit exactly
at the boundary still counts. A new shot clears both streaks, and a late
pellet starts a fresh window for its condition. A shot shares one identity
across different 3D arrival times. The ranked conditions exclude script,
link, DoT and proc-sourced hits. `UpgradeOnMultiHitThreshold.lua` accumulates
the hit count of each matching packet across shots, preserving the
remainder after a grant. At rank five, five individual hits on one body
grant once. A single packet containing three hits also grants once.
The scene supplies one count per individual contact. `ShotgunBuffWeakpointHit` grants +150% Critical Chance and
`ShotgunBuffBodyHit` grants +150% Critical Damage. Both use the relative
mod buckets for five seconds. Each bonus refreshes independently. Eligible
ricochets count toward the streaks.

## Activation policy: what a buff is worth at t = 0

A conditional/stacking buff can be evaluated under three policies
(see [`OPTIMIZER.md`](OPTIMIZER.md) §3):

1. **`assumed_max`** — full stacks, 100% uptime. What the **PANEL** shows: a
   build's ceiling, which is the question the panel answers.
2. **`configured`** — explicit per-buff stack counts/uptimes (the buff cards).
3. **`emergent`** — the timeline grants and decays stacks itself. What the
   **SIM** runs.

The policy changes results, so it is part of any evaluation cache key.

### "No timeout" OVERWRITES the duration

The buff card carries two knobs, and they answer different questions:

- **stacks** — what the count is at t = 0;
- **no timeout** — whether a stack can ever expire.

Locking removes the **expiry and nothing else**. The count
still starts where the card sets it and still climbs on every trigger.

**It is not a flag. It is the duration**. `apply_buff_config`
writes `build::loadout::NO_TIMEOUT` (`f64::INFINITY`) into the buff's own `duration`,
and that is the entire implementation — every clock in the sim is
`expiry = now + duration`, so an infinite duration is a buff that earns
normally and never falls off. Nothing downstream knows the concept exists:
there is no `pinned`/`locked` field on any buff spec any more, and no read site
has a branch for it.

That shape is the point. A separate flag has to be honoured wherever a stack
count is read, and one missed read site makes "no timeout" mean its own
opposite — the stacks decay while the trigger is skipped, so a locked buff
decays to zero and never comes back. A duration cannot be forgotten, because it
is the thing the clocks already read.

Two consequences worth knowing:

- **`AssumedMax` is `initial_stacks = max` plus `NO_TIMEOUT`** — "full, and
  nothing can take it away", said once instead of as a second flag.
- **A buff with no clock states it as `NO_TIMEOUT`, never as `0.0`.** The
  `tenno_scaled` arcanes (a Warframe stat does not decay mid-fight) carried
  `duration: 0.0` beside the flag; a zero duration in a decay loop is an
  infinite loop waiting for a reader.

### Melee combo points

The Melee Combo Counter card stores `buffs.melee_combo: {stacks, locked}`.
Its count is opening combo points, with the weapon's normal expiry and heavy
attack spending. Its Maintain throughout option keeps at least that count
through expiry and spending; hits can still build above it. It is independent
of the build's refilling Initial Combo stat. Other buff cards retain their
ordinary no-timeout behavior.

### A buff whose end is an EVENT, not a clock

`NO_TIMEOUT` removes expiry from timed buffs. The **Ocucor's tendrils** (`tendrils`) are gained
on a kill and cleared by a MAGAZINE EVENT: "Tendrils disappear upon reloading
or emptying the magazine." There is no duration to overwrite, so the card's two
knobs land where the same sentences point:

- **stacks** → `FightParams::tendrils_initial`, the count the run opens with,
  spent by the same event that clears an earned one;
- **no timeout** → `tendrils_held`, i.e. that event no longer clears them.
  Same statement as everywhere else — *nothing takes it away* — pointed at the
  thing that actually ends this buff.

It is a buff by every test that matters (a trigger grants it, a trigger takes
it, it has a cap), so it has a card. That is not cosmetic: a tendril costs a
kill, so at a level where kills are slow — and against a target that does not
die at all — without a stack count **the Ocucor's only augment measures as
nothing**. The count is rostered only when a mod READS it: the tendrils' own
damage is cosmetic on the beam's target and is deliberately not modelled, so
without Sentient Surge a card for them would move no number.

The cap is the WEAPON's (`data/weapons/.../ocucor.yaml` `tendrils.max`), never
the mod's — the mod states only the rate, and a card carrying its own maximum
would be free to disagree with the passive that produces it.

### A buff card is THREE lists, and they have to agree

- `FightParams::buff_roster` — what exists in the run;
- `enumerate_buffs` / `evo_buffs` (webapi) — what is drawn as a card;
- `FightParams::apply_buff_config` — what the run actually OBEYS.

Deadly Efficiency was in the first two and missing from the third, so its card
was drawn, set, and dropped — for as long as it had existed. Nothing in the UI
could show that: a knob that does nothing looks exactly like a knob whose buff
is not currently up. Its clock was seeded from a literal `0.0` too, where its
three siblings seed from their card.

`every_buff_the_roster_offers_is_actually_read` now closes it generically: it
sets one roster id at a time and asserts the params CHANGED, so a buff added
later is covered without anyone remembering this note. The one exemption is
`frenzy`, applied outside these params (the api builds a `locked_buffs` entry).

### …AND A FIGHT CAN SWITCH OFF A TRIGGER

"Earned, at zero" describes a player who has been in contact and is between
bursts, banking every trigger the build carries. It does not describe the other
engagement anybody can name: the one where the enemies arrive already on you and
have to die *now*, where a build is worth what it is worth without a stack of
anything. The app scored that fight as if the stacks were always coming.

**IT SWITCHES OFF A TRIGGER, NOT AN EVENT — and reading it the other way is the
mistake the first wording invited.** The run still kills, still hits weak points,
still procs and still reloads; the score still counts every kill. What stops is
the BUFF those would have granted. A ruler that suppressed the events themselves
would be a different arena and a number nobody could compare; this one is the
same fight, scored without the ramp.

**THE VOCABULARY IS THE DATA'S OWN, one switch per TRIGGER.** A buff already
declares what fires it, so nothing has to be classified and nothing can be
conflated. A coarse set of seven came first and collapsed exactly the
distinctions the data draws: `on_headshot` and `on_headshot_kill` became one
"weak-point" event, and there was no way to switch off Galvanized Scope's kill
half while its hit half kept paying.

Nineteen, in `engine::data::buff_events::ALL`, each with the GROUP the panel draws it
under — killing, hitting, status effects, reloading, firing. **A group is
presentation and the switches are the truth**: a header ticks its members and
stores nothing of its own, so a ruler says `kill`, or names `headshot_kill`
alone. Measured on a Braton Prime carrying Galvanized Scope and Galvanized
Chamber: 514.0 kpm open, 287.1 with `kill` off, 403.1 with `headshot_kill` off,
224.6 with the whole killing group off.

**NOTHING IS CLASSIFIED BY HAND** except the buffs whose trigger is baked into
their IDENTITY — a named field on `FightParams`, or a card id the engine derives
FROM a trigger the card does not carry — which is what `of_builtin` holds.
`trigger_id` is exhaustive with no `_` arm, so a trigger added to `BuffTrigger`
cannot compile until it is named and listed.

**ONE CARD ID IS NOT ALWAYS ONE MECHANIC**, and Condition Overload is the case:
melee's card is the original and is earned by NOTHING — it reads the target's
status count on every swing — while Galvanized Shot, Aptitude and Savvy spell the
same payload as a buff earned ON A KILL. A hand-written answer for that id is
wrong for one of them whichever it names, so the mod carries it
(`StackSpec::earned_on`) and both the page's greying and the run's denial read
that. A fight denying kills takes the Galvanized half of the CO bracket with it —
about a third of a Braton Prime's damage on a Galvanized Aptitude build — and
leaves melee's alone.

**A KILL'S PAYLOAD IS DENIED; A KILL'S ECONOMY IS NOT.** Three cards hand over
something that is not a buff and has no card to be greyed — a magazine back
(Sentient Surge), a free reload (Exact Penance), armour off a radius (Jahu
Canticle) — and a fight that grants nothing for a kill grants none of them. What
stays is what the fight does with the corpse: affinity, ammo on the floor, an
Incarnon gauge filling. The run still kills, so those still happen.

**ONE ON-KILL GRANT IS STILL OUT OF REACH**: an INDIRECT one, where the trigger
is dropped at load and the value is folded into a panel number before the fight
exists. Galvanized Acceleration is the whole of it today — its on-kill
projectile speed and beam range are read at assumed max (the mod's own comment
argues why) and no switch can take them back. Reaching them means handing the
denied set to `build::loadout::resolve`, which is where a mod bucket is still a bucket.

**IT IS THE FIGHT'S, NOT THE BUILD'S**, so it rides the scenario as
`buff_triggers_off: [headshot_kill]` beside `aiming` and `headshot_pct` — which is what
lets `data/benchmarks/*.yaml` state it once and rank the whole submission
library under a new ruler on the day it lands (`docs/BOARD.md`). A per-buff map
could not: a ruler cannot name buff ids for weapons it has never seen.

**A DENIED BUFF IS REMOVED, NOT ZEROED.** `FightParams::deny_buff_triggers` sets
each `Option` to `None` — the same argument `NO_TIMEOUT` makes one section up:
a flag saying "ignore this one" has to be honoured at every read site, and this
file records what happened the last time one was missed at three of them.
Nothing downstream learns the concept exists. It runs AFTER the cards, because
the cards say where a run OPENS and this says what it can EARN.

Two generic ratchets, both run against the broken code:
`every_buff_the_roster_offers_can_be_denied` denies every trigger and asserts the
roster comes back holding only the buffs that ask for nothing, and
`every_buff_card_says_what_triggers_it` sweeps the whole roster for a card that
resolves to no trigger — one the page could not grey and the run would
not deny, which are opposite claims that look identical from outside.

### Every timed buff starts EARNED, at zero

**A buff starts at 0 unless the player earned it before the fight** (§"Before
the fight" below). Two kinds are never earned there:

- **timed** — it has a duration, so a lull empties it;
- **consumable** — it is SPENT by being used, whatever its duration says. A
  "next shot deals X" buff is the clear case, and DEACTIVATION counts as
  consumption. An infinite duration does not save it: the
  question is whether the fight can hand it to you at t = 0, and a buff you
  have already spent is not one you are holding.

**Secondary Enervate (次要·失活) is the worked example of the consumable half.**
Untimed and UNCAPPED — a hit adds a stack of +10 flat crit chance with no
ceiling — but a big crit wipes the pile, so it starts at 0 like everything else
that can be spent. It lives in a PERK rather than in `arcane.buffs`, and it has a card all the
same: the arcane whose entire point is a stack count has to be settable.
`BuffMeta.uncapped` says there is no
maximum, the card shows `/ ∞` and its input takes no `max`, and
`FightParams::enervate_stacks` carries the configured pile into the run.

Its gain and big-crit reset counters have independent 30/s gates. One AoE
event earns one stack; simultaneous big crits advance reset once, including
when the first victim did not big-crit. Stug's contact is its entity's creation
tick, with no separate contact stack. Attached ticks and main explosions
submit their own events and read the live ramp, including between shots (M127).

The modelled fight is therefore: *you have been at it a while, but you have not
been in contact for the last few seconds and are about to be.* Whatever
survives a lull is up; whatever expires in one is not.

The buff cards are uniform, and they open at zero rather than full, because a
full start asserts stacks the fight could not produce:

| target | full-start | zero-start | apart |
|---|---|---|---|
| Lv 30 | 524.80 | 520.00 | **0.9%** |
| Lv 100 | 58.81 | 49.94 | 15% |
| Lv 300 | 38.82 | 28.63 | 26% |
| Lv 1000 | 22.80 | 7.95 | **65%** |
| Lv 9999 SP | 4.87 | 1.95 | **60%** |

(Torid, Galvanized Chamber + Galvanized Aptitude + Primary Deadhead, 300 s,
60 runs, KPM.) Where kills are fast the seed is irrelevant — the fight rebuilds
the stacks in seconds and the two answers converge to under a percent. Where
kills are slow it is *everything*: at Lv 9999 you kill twice a minute, so
on-kill stacks never accumulate, and seeding them full handed the build a buff
it can never earn and then held it there for five minutes. Zero-start is not a
more pessimistic guess in that case; it is the correct one.

Everything else — every Galvanized
mod, every on-kill/on-status arcane, Argon Scope, Sharpened Bullets, and the
Dual Toxocyst's own **Frenzy** passive — has a 3–30 s timer and is earned.

### Before the fight

**A BUFF OPENS ABOVE ZERO ONLY BECAUSE THE PLAYER EARNED IT BEFORE THE FIGHT.**
The precombat list (`data::apl::Precombat`, SimC's `actions.precombat`) runs
once, top to bottom, before the first shot. Every line of it is free: no time
passes and no enemy is in reach. So only what a player does alone can be on it
(`BuffTrigger::is_precombat`):

- `switch_mode,form=<form>` — the weapon is put in the form the fight plays
  (the same word inside the fight is a switch that costs the weapon's
  `mode_switch_seconds` on the reload clock, `FightParams::toggle`);
- `cast` — an ability, any one;
- `reload_from_empty` / `reload` — a magazine emptied and reloaded, or topped up.

A pile earned by a hit, a kill or a burst at a target is earned in the fight
and never here. `precombat_only_on_a_trigger_a_player_performs_alone` fails on a
file that says otherwise, and on a rolled trigger, since the opening would then
be a draw.

**THE PRESSES ARE PERFORMED, NOT ASSUMED** (`fight::open::precombat`). At the
fight's open each line is pressed until its pile holds the count it names, as
the same event the fight makes: an empty reload pays the shells, the completed
reload and the reload from empty, and grows a magazine that grows on one. So
EVERY pile on that trigger takes what the presses earn — two empty reloads for
Fresh Havoc are two for anything else that pays on one. A clock starts at
t = 0, so a timed pile opens with its whole window. A roll a press makes is
drawn from its own stream and moves no draw of the fight's.

| buff | where | the line |
|---|---|---|
| **Fevered Frenzy** | Dual Toxocyst | `cast,until=buff.evo_multishot.stack>=20` |
| **Reified Bane** | both Boars, the three Latos | `reload_from_empty,until=buff.evo_reload_damage.stack>=1` |
| **Fresh Havoc** | both Somas | `reload_from_empty,until=buff.on_empty_reload_damage.stack>=2` |

All three are live piles the fight keeps earning: every ability the frame casts
in the fight is a Fevered Frenzy stack (`FrameRuntime::take_casts`), and every
empty reload a Reified Bane and a Fresh Havoc one. A pile's base damage is the
buff's, so it never feeds the Condition Overload term (M88).

**THE CARD IS THE TARGET.** For a precombat buff the stack stepper sets how far
the list builds it; with no card configured — a ruler sends no buff map — the
list builds it to its cap, which is the card's default. So the page and the
board fight one fight. The run's response carries the list it performed
(`precombat`), and the Simulator prints it above the action priority list.

**THE PANEL COUNTS IT.** A pile the list earns is up before the first shot, so
the stat panel (`StackPolicy::AssumedMax`) folds its multishot and its flat base
damage in at the card's count — the flat add at the share of the base-damage
bucket it is worth, so the CO term never reads it — and names it "earned before
the fight". Folded there, it leaves that policy's live list, so nothing is
counted twice.

**A CLOSED SET BY RULE, NOT BY NAME.** Twenty stacking buffs in
`data/evolutions/` have no clock and nothing that clears them, because that is
the default for a card stating neither; none of them opens full unless a
player can earn it alone and the file says the player does.
`a_card_opens_full_exactly_when_the_precombat_list_earns_it` holds the cards to
the list.

Two things carry no duration but are NOT permanent, and must never be treated
as such by inferring the rule from `duration == 0`: **Secondary Enervate** (a
ramp/reset perk) and **Secondary Surge** (affects the next shot only). They end
by their own rule, not by a timer.

`tenno_scaled` arcanes (Primary Bulwark, Primary Overcharge) are not buff cards
at all. Their value is a Warframe stat, not a stack anyone earns or loses; they
ride the buff machinery to reach their bucket and that is an implementation
detail. Their control is WF Armor / WF Energy in the Tenno block.

## What actually guarantees correctness

The architecture does not "prove" a buff right — it makes each perk
**isolated, deterministic, and individually testable** so tests can pin a bug to
one perk. Correctness comes from tests at two levels:

1. **Perk state-machine tests** — pure logic, no game needed: e.g. "buff resets
   after N big crits", "stack gain capped at 30/s", "duration buff expires".
2. **Golden tests vs Simulacrum** — the north star. Full sim with the buff active
   vs a recorded in-game damage-vs-time trace, matched within rounding. A
   mismatch means the data or engine gets corrected in place.

Supporting rules:

- **Determinism** — one seed per engagement, fixed tick rate, no ambient
  randomness. Makes Monte Carlo reproducible and golden tests stable. (Critical
  here because random big crits can *feed back* into a buff's own reset.)

  The seed drives THREE streams rather than one (`rules::rng::Draws`):
  `spine` (multishot, crit tier, promotion, body part), `status` (whether a hit
  procs and with what), `extra` (buff triggers, arcane rolls). One stream made
  the sim answer "what does this mod change?" much more loudly than the mod: a
  status chance high enough to land one more proc drew one more number to pick
  its element, and every crit after it was a different draw, so two builds that
  differed in nothing that pays came back differing anyway. Splitting them is
  what makes a paired comparison mean something — a status-only change now
  leaves the damage decisions bit-identical.
- **Trace output** — the sim can emit a per-event log (buff bar over time, crit
  tiers, per-bucket contributions) to diff against an in-game trace and localize
  any mismatch. You cannot align what you cannot inspect.

## Three questions about a buff are not three copies of it

A buff is asked three things, in three places, and it is tempting to read that
as duplication to be collapsed:

| where | question |
| --- | --- |
| `FightParams::buff_roster` | does this build have it, and how big does it get? |
| `FightParams::apply_buff_config` | what does the card's setting do to it? |
| `sample_stacks` | what is its live count at this instant? |

Plus `enumerate_buffs` in `webapi`, which asks what card to draw for it.

**The evolution-granted family really is one shape** and is derived: a
`StackingBuff` declares its trigger, grant, decay, cap and duration, and all
four sites loop over the vector. A perk added to `data/evolutions/` needs no
line in any of them.

**The mod-granted ones are not, and folding them in was tried and rejected
.** They do not share a scaling rule, and the differences are the
mechanics rather than an accident of where the code was written:

- `cc_on_headshot` and `cc_stack` feed the RELATIVE crit bucket — a fraction of
  the UNMODDED base (`ap.unmodded_crit_chance * cc_rel`), beside Pistol Gambit;
- `fr_on_reload` adds to the live fire rate and is then multiplied by the buff
  bar, and a LOCKED fire rate bypasses it entirely;
- `bd_on_reload` is a live share of the BASE-DAMAGE bucket;
- `StackingBuff`'s own `FireRate` grant is an ABSOLUTE rate, converted per form
  at resolve time.

Giving `StackingBuff` a "which bucket, at what scaling, and how does a lock see
it" field would put every one of those differences back inside the type, and a
type that is a union of unlike things is worse than three honest lists.

What DOES have to be guaranteed is that the lists agree, and that is done by
check rather than by construction — three derived tests, each of which walks
the roster instead of naming buffs:

- `every_buff_the_roster_offers_is_actually_read` — roster ↔ config;
- `no_rostered_buff_draws_a_flat_zero_it_did_not_earn` — roster ↔ replay
  (`sample_stacks` ends in `_ => 0`, so a missing arm draws a flat line rather
  than failing);
- `card_and_sim_agree` in `webapi` — card ↔ roster, over every weapon-mod and
  weapon-arcane pair.

Each was verified to FAIL when its arm is deleted. Adding a buff to one place
and forgetting another is therefore a red test, not a silent wrong number —
which is the property the collapse was wanted for.

## A WARFRAME ABILITY is a buff nobody in this repo grants

Roar, Eclipse, Nourish, Xata's Whisper and the four elemental augments
(`data/abilities/`) are
buffs in the ordinary English sense and **not** `Buff`s in the sense the rest of
this document uses. Nothing here grants them: there is no perk holding them, no
trigger that fires them, no bar they appear in. They are a property of the
FIGHT — a thing another actor, or your own frame, is doing to this weapon for a
while — and they arrive on [`Arena`] beside the target and the duration.

That is the whole design, and everything else follows from it:

- **The optimizer gets them for free.** `parse_fight` is the one module both the
  simulator and the search read, so a candidate is scored under the same Roar
  the replay will run. No optimizer code mentions abilities.
- **A build never carries one.** Two builds compared under the same Roar is a
  comparison; one of them getting it is not.
- **The board sends none.** A ruler that cast Roar would make its board a
  statement about Rhino. `check_wf_buffs.mjs` asserts it as a negative control.
- **They are not in the buff bar**, and should not be: the bar shows what this
  build gained during the run. An ability you cast is an input to the run.

Arcane Crepuscular, Reinforced Bond and Tenacious Bond are scenario buffs.
Selecting one assumes its condition holds for the fight. Reinforced Bond adds
60% fire rate to the owner's firearms when the companion's maximum shields or
current shields (including overshields) exceed 1200. Tenacious Bond adds 1.2
to the final critical multiplier when the companion's critical chance exceeds
50%. The two bonds can run together. All three buffs have fixed values and
no duration of their own.

### The effect kinds — multipliers, an INSTANCE, and one that buys no damage

Each is a different BUCKET, and the differences are quoted rather than assumed
(`data/abilities/*.yaml` carries the sentence and the page it came off):

| kind | example | where it lands | on a status tick |
|---|---|---|---|
| `faction_damage` | Roar +50% | the bracket a Bane mod is in | **twice** — the bracket double-dips |
| `final_damage` | Eclipse +200% | its own multiplier | once |
| `add_element` | Shock Trooper +100% Electricity | the FINISHED vector | its own element's DoT, **re-read at every tick** |
| `extra_hit` | Xata's Whisper +26% Void | **nowhere — it fires a second instance** | rolls its own, independently |
| `fire_rate` | Warcry +50% attack speed | the sum a fire-rate MOD is in | **nothing — it buys no damage** |
| `final_crit_damage` | Tenacious Bond +1.2x | added to the finished crit multiplier, after the mods and before the tier | whatever the crit that made it carried |

### Cast, or assumed up

**A TICKED ABILITY IS ASSUMED UP AND NOBODY PAID FOR IT.** That is the reading
every stored scenario and every board row was measured under, and it stays the
default. It is also what a fight whose ACTION PRIORITY LIST never names the
ability means — casting is an action, so the list that says when you act is the
one that says you cast at all, and no switch sits beside it.

Name it in the list (`apl`, `data::apl`) and the fight plans the casting
instead: it is cast at the start and RECAST the moment its window lapses (or
`N` seconds before, for `if=buff.X.remains<N`). A fight's request carries the
rules the player INSERTED and the engine puts them above the mode's own. The
response carries back the whole list it ran.

**THE FRAME ACTS BETWEEN SHOTS** (`data::casting::FrameRuntime::act`). Every
cast, the summoning of an Exalted weapon and every Operator trip is asked, top
down, whether it acts now — at the buzzer and after every shot — because what
decides them happens in the fight: a melee kill lengthens Warcry, a kill adds a
Molt Augmented stack. The shot loop's own scan skips these rules
(`Apl::between_shots`), so a held condition on a cast never stops a reload.

- **WHEN IT ACTS.** `if=always` — when its buff is DOWN; `buff.X.remains<N` —
  that many seconds before; `if=once`; and `if=strength_gain` — when down, or
  when a cast now would snapshot more than the running one AND every stacking
  source the frame carries (Molt Augmented, Power Ramp) is full, since a recast
  one stack in throws a window away. A recast replaces the running window.
- **A CAST LASTS THE CARD'S DURATION × THE FRAME'S**, not a typed one. A buff
  the list does not cast keeps the pick's own seconds.
- **ONE THING AT A TIME.** Actions due together go back to back, and a cast that
  roots the frame (`interrupts_fire`, true where nothing says otherwise) is time
  the weapon is not attacking. A list that opens at the buzzer delays the first
  attack.
- **EACH RUN HAS ITS OWN WINDOWS**: a run copies the params and casts into its
  own `abilities_live`; every reader goes through `FightParams::abilities_now`.
- **A WARFRAME BUFF IS A SNAPSHOT** (M105). A cast reads Ability Strength at its instant
  and keeps that number for its window: each cast is its own entry, resolved at
  its own strength. A strength window that lapses later does not reach back.
- **AN EXALTED WEAPON IS ITS SUMMONING CAST'S SNAPSHOT** (M105). `summoned_by` on the
  weapon names the ability; casting it in the list summons the weapon once, at
  the strength of that instant (`Tenno::summon_strength`). Not named, the weapon
  was out before the fight at the frame's own strength.
- **ENERGY IS UNLIMITED** until regeneration is modelled, so nothing a list names
  ever lapses for want of it. Efficiency is resolved and not yet spent.
- **EFFICIENCY, CASTING SPEED, DURATION AND STRENGTH ALL COME OFF THE BUILD**
  (`abilities::Caster`).
- **WHAT IT DOES NOT MODEL, and says so**: the cast time is one unmeasured second
  for every ability (`CAST_SECONDS_UNMEASURED`) until each is measured — the
  builder's CASTING SPEED divides it. Seven buffs belong to frames the builder
  does not seat and no page states their energy cost: those are never cast and
  keep the assumed-up reading.

### The Operator's actions

**A FOCUS NODE CONDITIONED ON AN OPERATOR ACTION IS EARNED BY DOING IT.** The
list's `operator` action is ONE TRIP — Transference out, any combination of
Chained Sling (`sling`), Ability 1 (`ability`), Ability 2 (`ability2`),
Operator Slam (`slam`), Operator Finisher (`finisher`), or a Tauron Strike
(`tauron`), and Transference back — timed by the school's action durations in
`data::casting`. A node with a `trigger` (`data/focus/<school>.yaml`) names
what earns it:

- **Operator return:** Madurai Power Transfer (+50% additive Warframe Casting
  Speed for 20 s).
- **Void Sling (`sling`):** Madurai Sling Strength (+40% Ability Strength for
  20 s), and `Zid-an Osbok` (strips 30% of current Overguard directly, without
  triggering a Magnetic break).
- **Ability 1 (`ability`):** Madurai Void Strike (+1000% additive weapon damage
  and Void Fuel +40% additive Ammo Efficiency for 8 s on a 40 s cooldown),
  Unairu Magnetic Flare (strips current enemy shields within 16 m while
  Overguard is 0), Zenurik Hardened Wellspring (+20% Ability Strength for
  20 s), and Molt Vigor (+45% Ability Strength on the next cast).
- **Ability 2 (`ability2`):** Naramon Lethal Levitation (+50%/stack up to 4
  stacks = +200% additive weapon damage for 60 s), Unairu Caustic Strike
  (permanent -100% Armor strip within 8 m), and Zenurik Temporal Shot
  (separate `×2.00` headshot multiplier for 10 s after modded headshot
  multipliers, propagating into status DoT base damage).
- **Slam / Finisher (`slam`, `finisher`):** Naramon Opening Slam (+100%
  additive combo count chance for 20 s) and Killer's Rush (+50% modded melee
  Critical Chance for 40 s).
- **Tauron Strike (`tauron`):** Madurai Overwhelming Power (+50% Ability
  Strength for 30 s), Zenurik Spectral Pages (4 sequential single-cast pages
  of +50% Ability Strength, Duration and Casting Speed with Boundless Energy),
  and Tektolyst Artifact Arcanes (`Zid-an Asheir` +6%/hit modded Status Chance
  up to +300% for 30 s, `Zid-an Haras` +48% additive Ammo Efficiency for 30 s
  starting 5 s after cast, `Zid-an Sek-eel` 30 s cloak enabling stealth melee
  and Arcane Crepuscular, `Zid-an Uskos` permanent uncombined Heat on Secondary
  weapons scaling Heat DoTs additively with modded Heat).

- All nodes of the active school and all ten Waybounds across every school are
  unlocked at max rank; there are no static assumed-up ticks on Operator builds.
- Earning a timed window again refreshes it; it never stacks. A trip that earns
  nothing still costs its time, once.

### The wielder's arcanes

**A WARFRAME ARCANE IS RUN WHERE ITS CONDITION IS KNOWN** (`ArcaneRule`):

| rule | arcane | where it is spent |
| --- | --- | --- |
| `ability_strength_per_max_health` | Bellicose | the build's resolve, off the finished Max Health |
| `energy_per_armor` | Battery | the build's resolve, off the finished Armor (including Unairu Stone Skin), capped at +1000 Max Energy |
| `ability_strength_per_kill` | Molt Augmented | the resolve, at the stacks the Warframe build opens with (`SlotPick::stacks`, 0 by default); the frame, a stack a kill |
| `ability_strength_after_operator_ability` | Molt Vigor | the plan: the first cast after a trip with `ability` — Void Sling is not an Operator ability |
| `ability_strength_per_cast_stack` | Power Ramp | the plan: a stack per cast, spent by the next; the same ability twice running drops it to zero and arms nothing (M105) |
| `weapon_buff` | Fury, Strike | the weapon's fight, as a mod's `StackingBuff` on the named slot — one stack, refreshed |

Molt Augmented opens at its stacks and every kill in the fight adds one to what
the action list casts after it.

### A melee kill grows the window it lands in

Eternal War *"extends Warcry's duration for each melee kill"* — +2s a kill,
*"affected by Ability Duration"*, *"up to a maximum of double the ability's
duration after mods"*. It is declared on the ability (`augment: {id,
seconds_per_melee_kill, cap_multiple}`) and pays only when the frame casting it
carries the card (`Resolved::augments` → `Tenno::augments`). The frame moves the
live window's end itself (`FrameRuntime::grow`), so every reader sees it, and a
recast waits for the longer window to lapse. A fight with such a window has a
frame whether or not its list casts anything.

**[Seek](https://wiki.warframe.com/w/Seek)** grants 75% Weak Point Damage
at 100% Ability Strength. While the buff is active, the selected combatant
treats targets as scanned. The bonus adds to Acuity before the target's weak
point rate is applied (MECHANICS §5). A 3× head weak point becomes 4.125×
at base strength or 5.25× at 200% strength, before headshot bonuses. A
non-head weak point gains the bonus at 1×. Ordinary hits gain nothing.
An explicit cast uses the antenna's 35-second base window. The buff picker
can also specify its own window or keep the buff active for the whole fight.
Antenna placement, scan pulses and punch through are outside this model.

**ONE OF THEM BUYS NO DAMAGE AT ALL.** `fire_rate` is attack speed, and Warcry
states both the bracket and the worked example: *"Attack Speed bonus is additive
to mods (e.g., Fury)"*, `Attack Speed Mods + Warcry Modifier × (1 + Strength
Mods)` = `0.3 + 0.5 × (1 + 0.3)`. So the strength knob is spent on the ability's
own share and the result joins `fr_add` beside the mods — which is why the test
asserts it against a build whose MODS alone came to the same sum, rather than
against a shot count.

**AN ELEMENT BUFF IS A MOD WITH A CLOCK ON IT, AND THERE IS ONE PATH FOR BOTH.**
Shock Trooper, Lavos's imbue and a weapon augment that grants one (Leaded Gas)
are the same sentence — "+X% <element>", *additive with elemental mods* — so
they are read in one place, `FightParams::element_at`, at the instant the
damage is dealt. A MOD's own share sits in a DoT's frozen bracket because a mod
is never not equipped; everything with a clock is read AT THE TICK, which is
the only way to be right about a cloud that starts burning before the buff
lands and is still burning after it lapses. What differs between the sources is
only when the term is non-zero — an ability's is a schedule, a weapon's window
is an event (`CardWindows`), and the tick loop is handed both.

**The split that matters is three-and-one, not four.** The first three are
multipliers: whoever needs one reads it at the point in the pipeline where it
belongs, and no caller has to know the ability exists. An `extra_hit` is a
damage INSTANCE, so something has to FIRE it, and that something has to know
what triggered it — which body part was struck, how many faction layers the
trigger already carried, whether it was a weapon hit at all. `fire_extra_hits`
takes those as arguments for exactly that reason, and MECHANICS §7 §"Extra Hit"
is where the rules live. Expect the next `extra_hit` (Toxic Lash, Silken Stride,
Resupply) to be a data file and nothing else.

The first two differ by one wiki sentence and it is worth stating twice:
*"Unlike faction damage, which double dips for status effects, the one from
Eclipse is applied once."* Getting that wrong is a factor of three on a DoT
weapon, and `roar_is_used_twice_on_a_status_tick_and_eclipse_once` is the test.

`add_element` is the one with a shape of its own. **It does not combine**
 — every one of the four augment pages says so — so it is
added AFTER `rules::elements::combine` has run: a weapon whose mods make Radiation,
under Volt, deals Radiation *and* pure Electricity. It is still **sized** like
an elemental mod ("additive with elemental mods"): a percentage of that attack
part's own ModifiedBase, which is why an explosion's share differs from the
direct hit's, and why it also raises that element's DoT bracket.

### Strength, duration, and per-buff overrides

`data::abilities::resolve(picks, strength)` takes the fight's fallback Ability
Strength alongside each row's own optional `AbilityPick::strength`. In the
Simulator's `+ add a buff` list, leaving a row's Ability Strength blank inherits
the fight's Ability Strength (which itself defaults to the linked Warframe
build's Ability Strength), while typing a percentage on a row overrides it for
that buff alone — so squad buffs from different frames (such as a 100%-strength
Roar alongside a 200%-strength Toxic Lash) run at their own strengths in the
same fight. Abilities with `scales_with_strength: false` ignore both knobs.

### Multiple instances and family resolution

Users may add any number of buff rows, including duplicates. Across different
`family` values every added buff runs simultaneously; within the same `family`,
multiple instances never stack. The wiki states the rule on Freeze Force —
*"Multiple Freeze Forces do not stack; the buff with the highest Ability Strength
will take effect"* — and it holds across every family in `data/abilities/`
(including Roar vs Helminth Roar, or ten Roars added together). `resolve`
settles each family once by RESOLVED value (ties keep the first row in list
order), so a 200%-strength Helminth Roar beats an unbuffed Rhino's, and the page
draws every superseded or duplicate row dimmed with a line explaining why it adds
nothing.

---

## What the Warframe brings — the squad's auras, the wielder's shards

**THE SQUAD'S AURAS ARE THE FIGHT'S; THE WIELDER'S SHARDS ARE ITS BUILD'S.** A
squad AURA (`data/auras/`) belongs to neither the weapon nor the build, so it
rides on the fight's `Tenno` exactly as `data/abilities/` does — carried into
both modules through `parse_fight` alone. An ARCHON SHARD (`data/shards/`) and
the wielder's own aura come with the Warframe build the weapon's wielder links
(docs/WARFRAMES.md §A weapon's wielder). Neither reaches the BOARD, which is
scored in the Prototype's hands.

Squad Shield aura reductions enter every target's final integer maximum-Shield
query after level writeback. Spawn pools, Magnetic break sources and the
simulator's reported Shield maximum read that same resolved value (M8).

THEY ARE OFFERED, NEVER TYPED. The Extra stats grid accepts any number into
any bucket; what it cannot do is say WHERE the number came from. Three of its
entries are not buckets and say so in their unit: Final Critical Damage (a
multiplier added after every relative bonus, Arcane Crepuscular's layer) and
Flat Base Damage twice — once into the base Condition Overload counts and once
outside it (`WeaponBase::add_flat_base_damage`'s `into_co`). A named shard
has a source that can be checked against the wiki; a typed +45% has nothing
behind it.

THE AMP FAMILY DOES NOT SHARE ONE GATE, which is why `AuraDef::pays` is a
function: Rifle Amp asks a MOD POOL — *"also affects bows, sniper rifles and
launchers"* — while Dead Eye asks a CLASS and is narrower than any pool:
*"only affects actual sniper rifles … even though bows and launchers draw from
the sniper ammo pool, they are not affected"*. The ENGINE decides and
`/api/meta` states the CONSEQUENCE per weapon (`auras: [id]`), which is
`evo_forbids`' own pattern.

THE AMPS LAND IN SERRATION'S BUCKET, where their own page puts them: *"adds to
the base damage as Serration and Heavy Caliber do"*. So an amp is worth LESS
the more Serration is already in the sum, and a reader wants to see it in
there.

AN EFFECT IS APPLIED OR IT SAYS WHY NOT, never neither and never both.
`ShardEffect::unmodelled_reason` is the one answer and the page prints it; the
test that holds it is DERIVED from the roster. What a shard pays, and where:

- **A mod bucket** (`Tenno::shard_bonuses`): Crimson's Primary Status Chance,
  Secondary Critical Chance and Melee Critical Damage, and Violet's Melee
  Critical Damage, which doubles with Max Energy over 500 (*"you must have 501
  or more"*). Each is *"additive with similar buffs"* and paid to its slot only.
- **An element placed LAST** (`Tenno::shard_elements`): Violet's Primary
  Electricity, 30% plus 10% per Crimson, Azure or Violet socket, itself
  included. It *"will combine with Mods"*: it enters the hierarchy after the
  innate elements as Frenzy's injection does (docs/MECHANICS.md §3 rule 8), and
  raises Electricity's DoT bracket as Stormbringer does.
- **One element's status damage** (`Tenno::shard_status_damage_of_type`):
  Emerald's Toxin, added to the global sum for Toxin ticks only.
- **The wielder's resolved stats**: strength, duration, casting speed, health,
  shields, armor and energy reach the fight through the wielder build.
- **Nothing**: the pickups, regeneration and kill rewards of a fight nobody
  shoots back in, Ability Damage (no ability deals damage here), and Topaz's
  crit per Heat-affected kill, because a kill does not yet say which statuses
  the body carried.

A LOCALE'S TABLES ARE NO LONGER A HAND LIST: `LocaleSpec::merge` is tested by
serializing the merged spec and asking the question of every field there is.

## Retention classes and scoped trigger switches (`BuffLifetime`)

Every buff card and event-triggered effect resolves deterministically to one of
four retention classes (`engine::model::BuffLifetime`), derived from its clock
(`duration`) and reset boundary (`cleared_by`):

- **`timed`** — finite clock (`duration < NO_TIMEOUT` or combo/rage decay):
  Galvanized stacks, Merciless/Deadhead/Dexterity/Flare/Frostbite/Blight/Crux,
  Frenzy, Biotic Rounds, Argon Scope, Bladed Rounds, timed evolutions and
  weapon passives. Lapses during a long traversal with no combat.
- **`magazine`** — no clock (`duration >= NO_TIMEOUT`), cleared on reload,
  empty magazine, next shot, or critical discharge (`ClearedBy::Reload |
  EmptyMagazine | MagazineRefilled`, Ocucor tendrils, Hata-Satya, Secondary
  Enervate, Clip Delegation, Mounting Momentum, Reaver's Rapture, Longbow
  Sharpshot).
- **`persistent`** — no clock and retained across normal reloads
  (`ClearedBy::Nothing | PartialReload`, Critical Mutation, Reified Bane, Fresh
  Havoc, Mauler's Magazine, Sequential Skullbuster, Resonant Restore, Fevered
  Frenzy, melee Condition Overload).
- **`instant`** — fires at the moment of the event with no stored window or
  pile (Sentient Surge magazine refill, Exact Penance / Executioner's Fortune
  instant reload, Acid Shells / Combustion Beam corpse blast, Jahu Canticle
  strip, Secondary Cryogenic burst, Galvanic Reload).

`buff_triggers_off` supports a four-form denial algebra shared identically by
the Simulator and the Optimizer (`engine::data::buff_events::is_effect_denied`):

1. **Bare trigger** (`"kill"`): disables all four retention classes under `"kill"`.
2. **Lifetime-scoped trigger** (`"kill:timed"`, `"headshot_kill:timed"`,
   `"kill:magazine"`, `"kill:persistent"`, `"kill:instant"`): disables only
   clauses matching both the trigger and the retention class.
3. **Atomic named effect clause** (`"ef:mod:<id>#<idx>"`, `"ef:arc:<id>#<idx>"`,
   `"ef:evo:<id>#<idx>"`, `"ef:wfarc:<id>#0"`, `"ef:pas:<key>#<idx>"`): disables
   one specific effect clause by name and 0-based index while leaving every
   other clause on the same card active (e.g. `"ef:mod:sentient_surge#0"` blocks
   20% magazine refill on kill while `"ef:mod:sentient_surge#1"` keeps the
   per-tendril critical and status bonus).
4. **Atomic allow exception** (`"!ef:<kind>:<id>#<idx>"`): overrides a broad
   `<trigger>` or `<trigger>:<lifetime>` rule so a single chosen clause stays
   active inside a denied bucket.

`/api/meta.triggered_effects` enumerates every triggered effect clause across
all Mods, Weapon Arcanes, Incarnon Evolutions, Warframe Weapon-Buff Arcanes, and
Weapon/Warframe Passives, and each buff card in `/api/panel` and `/api/opt-buffs`
carries `effect_ids` linking the card to the exact atomic clause(s) feeding it.
