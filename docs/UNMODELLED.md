# What is not modelled, and what would have to exist first

A catalogue of the EDGES, so that "why is this perk worth nothing" is a lookup
rather than an investigation.

It is deliberately not a list of perks — `python scripts/intake_report.py --full`
prints that, per weapon, derived from the data and therefore never stale. This
is the other half: the half-dozen REASONS behind every entry on that list, and
what each one is waiting for. A gap with no class here is a gap nobody has
thought about yet, which is itself worth knowing.

Everything here is also on the PAGE — a weapon banner, an evolution chip, a mod
line (`scripts/check_disclosure.mjs`). This file is for deciding what to build;
the page is for a player deciding whether to trust a number.

---

## Secondary status geometry

Microwave tracks status duration and Condition Overload eligibility. Visual
inflation leaves hit volumes unchanged. Explicit Overguard immunity requires
an enemy profile that declares it.

Dual Coda Torxica transfers use formation distances and alternate callbacks
within one area update. The arena omits terrain occlusion, frame delays between
transfers, and separate cyst ownership for multiple wielders.

## Warframe ability execution

The Warframe panel resolves the four equipped slots, their declared input
events and the available build-scaled stat lines. The fight executes the
ability effects registered in its casting and weapon systems. An arbitrary
slot still needs its script's target selection, payment and refund rules,
activation and effect times, hit delivery, and transitions on recast,
interruption and expiry before an APL rule can execute it. Tap, hold,
infusion and augment branches can each change those rules.

For example, Sound Quake's resource declares a channel rate, while its ordinary
cast deploys a timed zone and Gaseous Quake changes the channel over time.
Its declared rate alone cannot price either branch. A projectile resource
or animation length likewise gives neither the damage dealt nor the instant
the next weapon input is accepted. See [Warframe casts](WARFRAMES.md#ability-casts).

## Saying WHICH kind of gap it is, in the data

A perk clause declares its class rather than being sorted into one by a reader:

```yaml
  - kind: out_of_scope
    clause: "On Shield Break: Increase Base Damage by +80 for 8 seconds"
    reason: nobody_shoots_back
```

`reason:` is one of the seven slugs below (`one_target`, `no_distance`,
`no_movement`, `no_holster`, `infinite_ammo`, `nobody_shoots_back`,
`warframe_abilities`) and the engine refuses one it does not know, so a clause
cannot claim a class this file has not written down.

**It is a different admission from `unmodelled_*`, and the page says so.** An
`unmodelled_*` kind is a TODO — work someone can do, counted by the ratchet
(`the_number_of_unmodelled_evolution_effects_only_goes_down`), gold on the tile.
An `out_of_scope` is an EDGE: nothing about this engine will close it, it is off
the ratchet, and its chip is muted and reads "nothing to earn here" with the
reason in the tooltip. The mods have had this split since 2026-08-05 for the
reason it was added here on 2026-08-12: printing "not modelled yet" over both is
what makes the whole app look unfinished, and it tells a player nothing about
whether to wait.

The first one caught a real mis-reading on the way in. Hoplite Virtue's "On
Shield Break" is on **six** guns, and only the Gorgon's page says which shield:
*"This is on personal shield break, not breaking enemy shields."* The Lex's page
says nothing at all — so reading the weapon you are working on would have left
it a coin flip between a trigger this sim fires constantly (an enemy's shields
go down every fight) and one it can never fire.

## The classes

### 1. Spatial targets

The primary combat model uses posed targets. Projectile contacts, punch
through, multi-target triggers, corpse flight and room cover use the 3D scene.
A supplied formation is required to exercise effects that need several
different enemies. The planar fight remains available for diagnostics.

### 2. DISTANCE — MOSTLY MODELLED SINCE 2026-08-15

The fight has a range. The arena carries two POINTS rather than a distance
(`engine::rules::space`), the scenario's *Distance (m)* sets it, and **both official
rulers pin it at 0**, which is the fight every board row and every golden value
was measured under — so nothing moved when this landed.

What it turned on:

- **damage falloff** on the direct hit — the published window per weapon, with
  Projectile Speed scaling the window (the first thing that stat has ever been
  worth here). 23 admissions closed;
- **spread**, so a shot can MISS. The cone comes per ATTACK from the wiki's own
  weapon module (`MinSpread`/`MaxSpread`, degrees from the reticle) rather than
  from the Arsenal's derived `Accuracy` scalar, which is one rounded number per
  WEAPON and therefore cannot describe a form at all;
- **radial falloff**, because a missed projectile detonates beside the target
  and the explosion finally has an epicentre distance to read. 10 admissions;
- **the shot combo counter dropping by one on a scoped miss** (M117), the other half of a
  mechanic that otherwise only decays on its timer;
- **projectile flight**: a projectile's hit, and everything keyed off it, lands
  `gap / speed` after the pull, and a Projectile Speed bonus shortens it
  (MECHANICS §"Projectile flight"). At contact the gap is 0 and nothing moves.

What is still open here:

- **Live accuracy inputs.** Bound 3D firearms use the stationary shooting channel.
  Movement, intentional view rotation, equip-to-fire transients and native
  random stream lifecycle are outside that contract. Planar fights and profiles
  without an applicable live binding use their authored spread envelope;
- **the body proxy**, whose shared radius is `space::BODY_RADIUS_M`. Spread
  retains a three-dimensional ray and projects its closest point to plane
  coordinates plus height; vertical scatter still counts as a miss. Actual
  enemy silhouettes and vertical placement are not simulated. Where a landed
  pellet went remains `headshot_pct`'s question, pinned separately per pellet;
- **missed explosive placement** uses the ray's closest approach to the target.
  Terrain collisions and ballistic ground impacts are not simulated in planar
  fights. A landed planar hit uses the body's facing surface rather than a 3D
  silhouette intersection;
- **PROJECTILE LIFETIME, and with it a projectile's MAX RANGE** (= speed ×
  lifetime, wiki `Range`). A round with no declared hard range flies any
  distance; Steflos's stated lifetime and contact extensions are not applied.
  A Projectile Speed bonus pays through flight and the falloff window only;
- **WHERE A FLIGHT IS NOT KNOWN, IT IS ZERO.** 30 `projectile` entries carry no
  `projectile_speed_mps` (the Kuva Bramma, the Kuva Zarr, the laser rifles…),
  no kitgun chamber carries one, and the Stug states a speed under
  `shot_type: hit_scan` — each of these lands at the pull;
- **ONE FLIGHT PER SHOT.** A body behind the aimed one (punch through) or beside
  it (an explosion, a chain) is struck at the aimed body's landing, not after
  the extra metres to it;
- **Dizzying Rounds**' stun, which applies "from less than 8m" — the distance
  half is answerable now and the STUN half is not: it opens a finisher, and
  nothing here takes one. Filed under `nobody_shoots_back`'s neighbourhood
  rather than here. Its status chance is the half that pays.

**AND FIVE CLAUSES STOPPED BEING EDGES** the day the range landed, which is the
worse half of adding a mechanic: an `out_of_scope` declaration that is no longer
true tells a player to distrust a number that is now right. All five were
rewritten as real effects the same day:

| clause | was | is |
| --- | --- | --- |
| Lone Enforcer (Vectis, Vectis Prime) — *"+25% Multishot if no enemies are within 5m"* | `no_distance` | `multishot_beyond_range`, settled against the arena in `FightParams::from_panel` |
| Hunter's Mantra (Boltor, Boltor Prime, Telos Boltor) — *"With Channeled Ability active: +40% Accuracy"* | `no_distance` | `GatedGrant::Accuracy` — a narrower cone, so more pellets land |

Both are worth exactly zero at point blank, which is why no board row moved.
The OTHER half of Hunter's Mantra (Punch Through +4) is still an edge and still
says so: it needs a second body.

**AND `no_distance` IS GONE.** The last three clauses filed under it were one
perk — Moonrise Velocity's *"Increase Range by +7/+8"* on the Atomos and the two
Gammacors — and on a beam weapon the range a card means is the beam's, which is
a wall the sim reads. They are `indirect / beam_range` now, metres in the same
flat bucket Ruinous Extension lands in, and
`a_range_perk_moves_the_beam_wall_the_way_a_range_mod_does` holds both the wall
and the addition.

The reason itself was retired from `data::evolutions::Scope` rather than left
available: it said *"every shot lands at point blank, so distance changes
nothing"*, and that set's own rule is that a member must be a property of the
ARENA and not something a reader can invalidate by editing their scenario. The
Distance (m) field invalidates it.

### 3. NO MOVEMENT, NO STANCE

The wielder aims and fires. They do not slide, aim-glide, or bullet-jump along
a path.

- Agile Executor (ammo efficiency while aim gliding and sliding);
- "with sprint speed or higher" perks (evaluated from the linked Warframe's
  sprint stat rather than live path movement).

**What would have to exist first:** a wielder with a position and a state
machine. `data/tenno/` is the seam; `TennoState` already carries `aiming`,
`invisible`, `airborne` and every `condition:` reads them, so a fourth state is
cheap — the mechanics behind them are not.

### 4. NO HOLSTER, NO SECOND WEAPON — BUT THE LOADOUT IS FULL

One weapon FIRES for the whole engagement.

- Evolved Autoloader (+50% magazine per second while holstered);
- swap-speed perks, "on swap" buffs;
- anything that assumes a loadout rather than a gun.

**What would have to exist first:** a loadout and a swap policy. The policy is
the hard half — see §"Open decisions" below, it is the same problem.

**THE OTHER SLOTS ARE OCCUPIED**. What the Tenno FIRES and
what the Tenno CARRIES are two different facts, and only the first is "one
weapon". The ruling answers every clause about the other slots at once, in both
directions:

| clause | answer | why |
| --- | --- | --- |
| Lone Gun (Vasto, Vasto Prime) — *"With No Primary Equipped"* | **no** | there IS a primary |
| Stalker's Vendetta (Despair) — *"With Dread and Hate equipped"* | **no** | the slots are full but unspecified |
| Stalker's Resentment (Dread) — *"With Hate and Despair Equipped"* | **no** | same |

That makes Lone Gun's condition ANSWERED rather than unreadable, which is worth
the distinction: the sim is not declining to evaluate it, it evaluates to false.

**…AND THE ANSWER IS NOW A SETTING**. The scenario carries
`solo_weapon` — *Only this weapon* on the Technique block, off by default — and
the table above is what OFF means. It is a `TennoGate` like `overshields` and
`channeling`, so it is asked of the fight's Tenno and travels with the
scenario, the panel, the optimizer and a share link
with no code of its own anywhere.

Ticking it does NOT move this section into the modelled column; it splits it:

| clause | full loadout (default) | only this weapon |
| --- | --- | --- |
| Lone Gun — *"With No Primary Equipped"* | no | **YES** — +40 base damage, +14 base magazine |
| Stalker's Vendetta / Resentment — *"With Dread and Hate equipped"* | no (unspecified) | **no**, and now definitively |
| Deathtrap Trigger — *"On Equip From Primary"* | no (we never swap) | **no** — there is no primary to equip from |
| Evolved Autoloader and the *"while Holstered"* family | no (we never swap) | **no** — there is nothing to holster to |

So one clause becomes reachable and four become IMPOSSIBLE rather than merely
unmodelled, which is a better state for both: the second column has no swap
policy left to invent (§"Open decisions"), so those rows are edges by the
setting's own logic rather than by ours.

Lone Gun is the only card in the roster the setting turns on today, and that is
the honest scope of it — the option exists so the next one does not need a
ruling, and
`build::loadout::tests::lone_gun_pays_its_two_halves_only_with_no_other_weapon` asserts
the list is CLOSED so a card that spells the condition some other way fails
rather than paying nothing in silence.

### 5. AMMO IS INFINITE BY DEFAULT, AND THE ECONOMY BEHIND IT IS NOT

`infinite_ammo` still defaults on — it is what every ruler is scored under, so
ammo efficiency, ammo mutation and reserve size are worth ~0 in a BOARD number.
They are no longer worth 0 in a FIGHT: a custom scenario that unticks the box
gets the real economy, because the bodies now drop ammo where they fall and it
is credited to the reserve (`docs/MECHANICS.md` §"THE AMMO ECONOMY").

What the drops still do not model:

- **HEALTH AND ENERGY ORBS.** Not the drop — the POOL. The neutral Tenno has
  250 health nobody shoots at and 0 energy, so an orb would restore nothing; and
  the wiki's own rates are thin (health orbs are an Eximus-and-container drop,
  *"Non-eximus enemies have 0% chance to drop health orbs, and 9.43% chance to
  drop energy orbs"* — one 159-kill community count). What has to exist first is
  §6's other half: a Tenno who takes damage and spends energy.
- **HEAVY (Arch-Gun) ammo**, the one class whose rate is per enemy type
  (*"5.01% chance to drop from Bombards, Heavy Gunners…"*), and which an
  Arch-Gun's `no_resupply` already settles the other way.
- **THE SCAVENGER AURAS and Carrier's Ammo Case**, which are the other two
  multipliers on what a pack gives.
- **THE RECYCLE BIN.** *"New ammo/health/energy will evict old AHE"* — drops
  accumulated faster than they are collected delete each other, and the bin's
  size is unpublished. Here every pack in reach is collected instantly, so
  nothing is ever left long enough to be evicted.
- **MOST INFINITE-AMMO SOURCES.** Frenzy, Death Knell, Brain Storm and Skull
  Shots are modelled (`docs/MECHANICS.md` §"Ammo Efficiency"); Void Relic
  buffs, Chamber Cascade, Gale Force and the Vasto's Reaper's Plenty remain
  outside the model. No Necramech or Amp is in the roster, so the
  cap has nothing of theirs to reach.
- **THE WASTE RULE IS AN ASSUMPTION.** A pack collected with less headroom than
  it carries is consumed WHOLE here (a reserve one round short takes one round
  and loses fourteen). The wiki does not say whether the game tops up and leaves
  the rest; this is the pessimistic reading and it wants a measurement.
- **Pickup movement.** The 3D scene supports supplied player travel. It has no
  autonomous path planner that chases a missed pickup.

### 6. Incoming attacks

A scenario can supply incoming attacks. The wielder has health, shields,
Overguard and energy. Bhisaj-Bal restores health after status contacts, and
petrification interrupts the affected enemy. Unscheduled enemy AI attacks,
Secondary Fortifier's defensive gain and the
Dizzying Rounds finisher window still have separate coverage limits.

### 7. WARFRAME ABILITIES, BEYOND THE BUFFS

`data/abilities/` covers seven damage buffs (Roar, Eclipse, Nourish and the four
elemental augments) as an EARLY-ACCESS block on the scenario. What it does not
cover is everything else a frame does — armor strip, ability damage, energy
economy, the GunCO "Adding" omission list (Vex Armor, Furious Javelin,
Parasitic Link — MECHANICS §6).

**What would have to exist first:** a Warframe, with stats and mods of its own.
When it lands, `data::abilities::resolve`'s two inputs (strength, duration) come
from the frame and nothing about the buff definitions changes — that is why they
are arguments.

### 8. THE ENEMY'S OWN SIDE HELPS IT — TWO MEMBERS MODELLED

A body carries pools and a pile of statuses the Tenno put there. What its OWN
side gave it is a third thing, and until the Guardian aura below there was
nowhere for it to live. The two below are the two shapes it comes in: one
takes damage off, the other puts a pool in front.

**Modelled.** A **Guardian Eximus's aura**: 90% damage reduction to every ally
in range, and it does not reach Overguard (wiki `Eximus` §Guardian, quoted at
`target::GUARDIAN_AURA_DR`). `guardian_aura` on the scenario — a fact about the
FIGHT, not about the unit, because the wiki names no radius and the engine does
not invent one. It does not stack, so the flag is a boolean.

**Modelled.** An **Ancient Protector's aura**: Overguard worth 800% of the
body's own maximum health — four pulses of 200%, which is the published cap
(wiki `Ancient Protector`, quoted at `target::ANCIENT_PROTECTOR_OVERGUARD`).
`ancient_protector_aura` on the scenario, and refused to a body that has
Overguard of its own, which the wiki excludes by name — so it does nothing to
an Eximus. NOT the Ancient Healer: U38 moved this ability to the Protector and
the Healer now heals instead, so a source quoting the Healer's 9x is describing
a game that no longer exists.

**Not modelled, and each is a different shape:**

- **The Protector's pool decaying, or coming back** — 6.67% a second, 33.33%
  once the Protector dies, and topped back up to the cap while it lives. The
  modelled case is a body standing in a LIVE aura, which is the cap; the pulse
  period is not published, so a ramp or a sawtooth would be invented rather
  than read. A fight that breaks the pool keeps it broken, which is the
  player's side of the omission. All three need a Protector that is somewhere
  and can be shot.
- **Arctic / Cryonic / Frozen Eximus's barrier** — 10,000 object-based health
  for 20 s, not level-scaled, and *"not affected by critical damage"*. A
  SECOND ENTITY between the shot and the body, which is §1's gap.
- **The Guardian's own AoE reduction** — the same 90%, against area attacks
  only, and unlike the ally aura it *does* apply to the Guardian's own
  Overguard. It needs the engine to tell an area instance from a direct one at
  the pool, which it does not today.
- **Eximus auras that act on the TENNO** — Arson's 30 m Fire Blast, Venomous's
  3.5 m Toxin aura, Surge's lightning. Those are §6, not this: they are the
  target attacking.

**What would have to exist first** for the rest: the enemy's own side as
ACTORS — a Protector that stands somewhere, pulses and can be killed, and a
barrier entity in front of a body. The second is the same gap §1 wants.

## What the ratchet has left

**Four inert evolution clauses**, down from 226 in early August and 51 at the
start of this pass, and none of them is waiting on the evolution layer:

| clause | what it is actually blocked on |
|---|---|
| Dual Mode Chamber (Felarx) | an OPEN DECISION — see below. |

That shape is the useful part. A gap in this list is a pointer at a named thing
somewhere else — a DE bug, an unwritten ruling, a missing attack part, a missing
firing mode — rather than "nobody got to it", which is what the count meant when
it was in the hundreds.

**Two PLAYER STATES were added to close the biggest groups**, both declared
rather than observed, because this arena fires one weapon and casts nothing:

- `overshields` — ten cards (Haven Foray, Guardian's Might) read it. Nothing
  here takes them away, so it is a declaration; earning them mid-fight is a
  separate clause and stays out of scope under `nobody_shoots_back`.
- `channeling` — seven cards (Daring Reverie, Hunter's Mantra). The card's own
  note defines it and the control carries the definition: the ability must be
  DRAINING ENERGY over time, so Desecrate, Haven and an empty Gloom do not count.

---

## MELEE DUPLICATE'S TWO BUGS ARE NOT APPLIED

Both are listed under Bugs on its page, and both would move a number:

- **Beside Toxic Lash or Xata's Whisper it duplicates their extra hit, not the
  swing** — *"a critical hit creates two Xata's Whisper or Toxic Lash instances
  but no Duplicate"* (wiki, Extra Hit). Here the swing is replayed whatever
  else is up, so with either ability active the number reads HIGH.
- **A slam's duplicate does not bypass shield gating** where those abilities'
  extra hits do. Nothing in this arena gates shields, so it costs nothing yet.

## MELEE INFLUENCE SPREADS FROM THINGS IT SHOULD NOT

The arcane is modelled — the roll, the window, the ten spreadable elements, the
radius, the faction rungs and the damage on the body it came from. Glaives can
trigger it with Electricity status, including a forced proc whose damage type
has combined into another element.
**One RESTRICTION is not applied**, and it makes the model too generous:

**It triggers only on DIRECT melee strikes.** *"Secondary melee effects such as
Magnetic's breakage effect and Dual Ichor Incarnon's toxin fields cannot trigger
Melee Influence."* The engine spreads from any qualifying status the swing
applied, so a build whose statuses come from a field or a breakage would spread
where the game does not. The roster has no such source on a melee today.

It is not `kind: unmodelled` in the data, because an arcane's admissions are
DERIVED from the effects its loader built and there is no effect to mark: what
is missing is a condition on one that works. That is why it is written here
instead of on the card, and it is the shape to watch for — a restriction is
easier to lose than a clause, because nothing goes silent when it is gone.

## A SHOT THAT CROSSES NOBODY LEAVES NO SPHERE

Aim is a place (MECHANICS §11), and pointing at bare floor is a legal shot that
deals ZERO — *"if it hits, it hits, and if it does not, it is zero"*. That much is modelled, and the api stopped refusing such a shot on
the same day.

**WHAT IS NOT** is the sphere it should leave where it landed. A weapon with a
damage radius that strikes nobody still detonates on the floor in game, and
anyone standing near that spot takes it — which makes "aim BESIDE the crowd so
the splash catches more of them" a real tactic. Here it is worth nothing,
because a missed shot produces no instance at all.

**WHY IT IS NOT A ONE-LINE FIX.** The miss is a `continue` that skips the whole
direct stage, and it skips it for good reasons named at the site: the status
draw, the gauge charge, the on-kill buffs and the combo count all live inside
it, and a hit that dealt zero is not what a miss is. It was tried by keeping the
instance alive with its damage zeroed, and that made a MISS proc status and
charge the gauge. Doing it properly means separating "compute this instance"
from "apply its consequences", or giving the sphere a STAGE of its own beside
the radial's — the second is the shape the code already has and is the way in.

Aiming AT a body, or within a body's width of one, is unaffected: the line
crosses it, the shot lands, and the sphere seeds from its surface as it should.

## THE OKINA — what its daggers and its Genesis still assume

The spectral daggers are modelled (`fight::daggers`, `notes:
okina_spectral_dagger`): the kill that makes one and its time, six at most,
the flight, the strike and the explosion, what reaches them (no melee damage
bonus; elements, crit, status, faction, Condition Overload on the strike,
Melee Careen on both) and Melee Influence opened by either and carrying only
the explosion's rolled statuses. What is left:

- **The ORBIT and the TARGET are stand-ins.** How long a dagger circles before
  it seeks is unpublished (1.0 s on the EVO1 card), and which body it seeks is
  unpublished too (the nearest inside 15 m). On every Okina entry's page
  (`spectral_dagger_orbit_and_target_assumed`). A measurement closes both.
- **The class heavy is 2x against the class table's 5x** — sourced, unmeasured
  (`dual_daggers_heavy_unmeasured`, `notes: dual_daggers_heavy`).
- **Seeing Red reads the AIMED body's bleed** for every hit a swing lands; a
  swing reaching a second body pays that body's hits off the first one's state.
  Its card line says so.
- **Edges, not gaps**: Sprint Speed, Parkour Velocity, Swordsman's Celerity and
  the held 5% Movement Speed (`no_movement`), Standoff (`no_holster`).

## FIRED UP — what its pile does not take

The pile is modelled (docs/MECHANICS.md §3 rule 8): a stack a landed direct
hit, read at the start of the next shot, 20 to the ceiling, emptied by 5 s
with no hit, on the direct hit's vector and its explosion's. What is left:

- **Where its Heat combines is unmeasured** — the owner's rule, pending the
  readings in MEASUREMENTS §The queue.
- **A DoT tick builds no stack.** W`Fired_Up`: ticks of a source that can
  trigger it build one each, Electricity and Gas one per enemy hit. Ticks are
  settled on a path that does not write the pile, so only direct hits count.
- **An explosion's hits build none**: the pile counts landed direct pellets
  (`RunResult::pellets`), as Hata-Satya's does — across every seat of a fight.
- **A hit is dated by the shot that fired it**, so a projectile's landing is
  read at its own shot's time for the 5 s pause.
- **Abilities and other Sentinel weapons** trigger it in game; no precept is
  run, so only the weapon in this fight does. Duplex Bond's clones neither
  benefit nor contribute and Manifold Bond is a precept card: none is run.
- **Other attack parts** — bomblets, grenades, a blob, an orb, a field — take
  no pile; no robotic weapon has one.

## THE MELEE ROSTER — what the pages describe and the engine does not apply

Every non-Exalted melee weapon in `Module:Weapons/data/melee` is in the roster,
built from the wiki's two modules and audited against its own page
(docs/MELEE.md §9). What a page describes beyond the swing, slide and slam
numbers, and the engine does not apply, is admitted on that weapon:

| gap | reason | on |
| --- | --- | --- |
| an attack beyond swing, slam and heavy slam — a throw, a shot, a projectile, a pool | `melee_attack_unmodelled` (names them) | the weapon |
| a glaive's heavy is an in-flight detonation, with no standing heavy | `glaive_heavy_is_a_throw` | glaives |
| shooting within light gunblade stance combos | `gunblade_light_shots_unmodelled` | gunblades; their separate heavy shots are modelled |
| special-heavy release, geometry and delivery limits | per-form admissions and `special_heavy_profile_limits` | ranged and mixed heavy profiles |
| a glaive's throw beyond what the arena holds — walls to bounce off, how the bounce count and the bounce explosion are read, the throw's animation, Tennokai and Melee Animosity on a throw (docs/MELEE.md §10) | `glaive_bounce_*`, `glaive_detonation_ends_bounces`, `glaive_throw_*` | every glaive's throws |
| a missing action, duration or attack event | `melee_legacy` | unavailable weapon inputs and legacy stance modes; no projectile is replaced with an invented sweep |
| a weapon's special attack beyond its modeled collision events | `melee_own_combo_unmodelled` | the named weapon's admission |
| a passive, a signature bonus, a wielder bonus | `melee_passive_unmodelled` (says what it is) | Wrath, Pride, Lesion, Tonkkatt, the block-charge Sword and Shields, … |
| infobox heavy total against the class table's | `melee_heavy_total_disputed` | where the two differ |
| Incarnon Genesis / Form | `melee_incarnon_unmodelled` | the Incarnon melee |

**Vinquibus.** Its dedicated bayonet occupies the melee slot and has an
independent build. A fight can switch between rifle and bayonet while
preserving their shared Precision and Ferocity counters.

**The stances.** Available stance and bare weapon inputs use the shared melee
actions (`notes: melee_shared_package_actions`). A missing bare ground branch
uses the default input when that branch is absent; an incomplete branch remains
unavailable. A seated stance without the requested input is refused
(`STANCE_LACKS_COMBO`). Sweep geometry, collision-window ends and animation
cancellation are not modelled; manual geometry masks and contact at the opening
marker remain arena rules. Gunblade projectile events without usable data
remain unmodelled. **Clashing Forest** is not in DE's export, so its Chinese
name is EMPTY until transcribed — and its art is the wiki's.

**Mods the new pools expose and nobody has transcribed**: eleven glaive throw
cards, Covert Lethality, Boreal's Contempt and Nira's Contempt
(`data/surveys/pool_mods.yaml`). Melee WEAPON augments (Blade of Truth, Justice
Blades, …) are not surveyed at all: `survey_weapon_mods.py` reads gun types only.

## Melee remaining limitations

Supported ordinary melee inputs are applied; each reason id in
`data/unmodelled/reasons.yaml` scopes remaining modelling limits to the
affected forms:

- `melee_timing`: playback fitting, collision windows and accepted-input
  boundaries remain uncalibrated.
- `melee_legacy`: retained motion/recovery approximation where a complete
  event timeline is unavailable; weapon wind-up applies independently.
- `melee_geometry`: declared reach/arcs rather than animated bone contact.
- `melee_slam`: declared damage/critical model and maximum-height radius;
  ascent, descent, collision and recovery are not a calibrated physical cycle.
- `melee_special`: unresolved selectors, intrinsic multipliers or
  secondary effects retain their declared sequence and modifier rules.
- `melee_ability`: ability/cast damage and measured combo overrides remain
  distinct from the base weapon clocks.
- `melee_assembly`: published Zaw assembly statistics remain authoritative;
  full runtime part-composition interactions remain unverified.
- `melee_counter`: unsupported initial/tier/cap differences retain the
  declared combo model.
- `melee_companion`: separate companion targeting and AI/retrieval cadence.

## Open decisions, not missing machinery

These are things the engine COULD do today and deliberately does not, because
doing them means inventing a play pattern. The repo's rule is that a policy is
the owner's call, not the model's (the 99-stack decision).

### Secondary weapons — remaining limitations

Shared primary limitations also apply wherever their reason ids are present on
a secondary entry:

- `modular_secondary_assembly`: secondary part overrides are configured;
  final assembly uses published component tables.
- `secondary_charge_packet`: charge projectile and duration are
  configured; any charge-cap damage multiplier remains unverified.
- `secondary_return_ammo`: Cantare and Riot-848 retain their return-ammo
  economy.
- `secondary_orb_packet`: Grimoire retains measured strike/blast damage;
  chain attenuation, target selection, meter and animation timing remain
  unverified.
- `secondary_blob`: attached and explosive components are modelled
  separately; unspecified base status, tick initialization, overflow and child
  bounce rules retain declared measured or approximated rules.
- `secondary_toggle_reload`: Scyotid magazine reload uses ordinary-fire
  timing; toggle recovery and snare timing remain open.
- `secondary_other_behavior`: alternative firing modes (deployed
  turrets, unrepresented bursts, Embolist's augment attack, Stug's charge) are
  not simulated.

### Primary weapons — remaining limitations

Structured reason ids scope the remaining primary modelling limits:

- `accuracy_runtime`: live growth, recovery, smoothing and per-ray beam
  wandering are applied to stationary 3D profiles; movement, view rotation,
  equip and stance transitions retain limits.
- `special_spread`: stationary 3D scenes apply configured projectile
  fans, concentric rings, multishot cone angles, extra-pellet floors,
  child-beam quaternions and converging or oscillating beam fans; arbitrary
  partial charges and planar fights retain envelope approximations.
- `beam_target_ramp`: first-contact ramp and reacquisition timing remain
  uncalibrated.
- `spool_pellets` and `rate_spool`: declared pellet stage and
  shot-count ramp span; counter cadence and reset remain unverified.
- `clip_burst`: base-magazine burst length rather than dynamic capacity.
- `ammo_runtime` and `forced_reload`: special ammo debits and
  forced reloads retain their declared cycle approximation.
- `falloff_runtime`: unusual falloff floor behavior remains unverified.
- `projectile_collision` and `beam_trace_punch`: collision width
  and beam punch-through target selection remain unverified.
- `projectile_callbacks`: unverified callback timing, scaling and
  secondary effects.
- `projectile_acceleration`: constant-flight approximation.
- `radial_critical`: published radial critical rules where radial
  critical-upgrade interactions remain unverified.
- `modular_assembly`: published Kitgun assembly tables remain
  authoritative.
- `battery_defaults`: absent defaults or script-driven recharge retain
  the declared recharge convention.

### Scourge and Void Bullet Attractor — open items

The thrown Scourge entry keeps one throw per magazine and the wind-up/reload
sequence (M42/M43). Gravity, speed decay and throw projectile selection remain
unmodelled (`scourge_throw`). In 3D, Scourge applies its 14 m pulse every 5 s
and spawns its 1.0 m `HEAD` attractor (`EnforceMinSpeed = true`), and Void
status spawns its 2.0 m `RadiantBulletAttractor` (`AutoTargetPart` locked on
first spawn) for player traces, beams, and physical projectiles. Floor
attachment (`scourge_field`), enemy outgoing fire redirection into attractors,
live ragdoll/bone-driven attractor sphere transforms, and Mag's
`BulletAttractorAbsorbHitProxy` damage buffer remain unmodelled.

### Dual Mode Chamber — OPEN (Felarx)

*"Reload toggles the weapon between +100% Projectile Speed and +4m Punch
Through."*

A TOGGLE is a play pattern, and picking a side for the player is the same class
of decision as reload interruption. Half of it is an edge and half is not, which
is what keeps it here rather than in the list above: punch through buys a second
body this arena does not have, but projectile speed is a stat the engine models
where it changes a pool. A perk that is half an edge is not an edge.

What is needed is a ruling, not machinery: "which side is the build in", or "it
alternates and the sim should model both halves of the cycle".

### Reload interruption — DECIDED: never interrupt

**The Felarx, and every by-round reloader.** In game you can fire mid-reload and
keep the shells already loaded; here a reload runs to the end. The machinery was
never the problem — the sim owns the shot schedule and a by-round reload is
already per shell — but *when* to interrupt is a POLICY, and the two extremes
disagree:

- **never interrupt** — every reload is a full magazine, and on the Felarx a full
  magazine of Mounting Momentum stacks with it;
- interrupt as soon as one shell is in — fastest back to firing, and worst for
  any per-shell buff.

**Never interrupt is the ruling.** It is the reading the weapon's
own numbers describe — a listed reload is a whole reload — and it is the one that
needs no play pattern invented for it. The alternative is not "more accurate", it
is a different player.

It stays in this file because it is still a thing the model does not do, and the
weapons that reload by round say so on their own cards: a player who interrupts
is trading stacks for uptime and will not reproduce these numbers exactly.

### Playing around a SPOOL — the SAME shape, DECIDED the same way

Six weapons spool (MECHANICS §9). Every spool is modelled; what is not, on any
of them, is the play pattern that dodges it:

- the Phenmor's Incarnon form FALLS to 60% over 51 held shots and resets when
  you stop firing, so a player who taps keeps more of it;
- the Gorgons and Somas CLIMB from 20-25%, and their pages say *"Burst firing
  maintains spool-up"* — so a player whose pauses are short enough may keep the
  climb through a reload, where this sim rebuilds it.

**The sim holds the trigger until the magazine is dry**, and the same ruling
covers both — the same one as the reload above, for the same reason. It is the
reading that needs no play pattern invented for it. Naming a burst length, or a
pause short enough to keep a spool, would be inventing the very thing the ruling
refuses to invent (owner — taken to the limit, a weapon
exempted from its own spool is a weapon fired one round at a time).

Each weapon's own card says so, which is what makes the decision reachable: the
`unmodeled:` line carries the caveat and the panel's passive strip states where
the rate starts and ends, beside the single number the stat panel prints.

### The MANUAL reload — and what it costs Ready Retaliation

This sim reloads when it cannot fire, and never a round earlier. A player
reloads whenever it suits them, and on one perk that is the whole difference:

**Ready Retaliation** ("On Reload From Empty: +100% Reload Speed") is
implemented: a reload from empty arms it when it COMPLETES, so the first reload
of a fight is the plain one and every later one from empty is faster — *"the
bonus will not apply to the first reload, only subsequent ones"* (wiki
`Boar_Incarnon_Genesis`). Assuming every buff up holds it for the whole fight.

The gap is the **Incarnon cycle**, where it is worth zero for a different reason:
the base form transmutes on a full gauge and therefore never empties, so no
window ever opens. The wiki's own note describes the play that fixes this —
*"Can affect transition into Incarnon form with a well-timed manual reload"* — and
a well-timed manual reload is precisely what this arena has no notion of. Same
ruling as everything else in this section: naming the moment to reload would be
inventing the play pattern.

Worth knowing because it changes what the numbers MEAN: a zero here is "under
this play pattern", and on this perk a player who reloads deliberately is buying
something real.

### The RELOAD'S TAIL — OPEN, and it wants a MEASUREMENT (every weapon)

A reload does not finish when its animation does. The magazine is actually full
at somewhere around **80–90% of the way through**, and what is left is a
recovery the player sits through. This engine models the
reload as one block of dead time with the magazine arriving at the END.

**Nothing computed today is wrong because of it.** The total is the same number
either way — the published reload time — so the shot cadence, the downtime and
every throughput figure are unaffected, which is why this is written down rather
than fixed.

What it WOULD move is when a reload-complete buff's window opens: earlier by the
length of the tail, on every perk that fires on `ReloadComplete` or
`ReloadFromEmpty`. On a buff with a clock that is a few tenths of a second of
uptime per reload; on a buff without one it is nothing at all.

The missing thing is a number, and it is per weapon: the real split between the
two halves. Until somebody measures it, a made-up 85% would be a precision
nobody checked — which is worse than the honest block this has now, because it
would read as measured. Recorded here so the question survives (see also
docs/MEASUREMENTS.md when it is answered).

### A buff one form of a cycle has alone — OPEN, and it wants a MEASUREMENT (Onos)

An Incarnon CYCLE shares one stack count per stacking buff between its two
forms, and each form converts the stacks at its own rate. A buff only ONE form
has breaks that: a base-form-only evolution's (Onos's Sequential Skullbuster,
`base_form_only: true`) is in the base form and not in the Incarnon one.

**Today it pays nothing in the cycle** (`with_cycle_buffs_aligned`, asserted by
`a_buff_one_form_of_a_cycle_has_alone_pays_nothing_and_breaks_nothing`). In the
base mode it pays in full; the cycle's number is the cycle without it. It is the
only such buff in the data, and every weapon whose two forms list the same
buffs — all of the others — is untouched by the rule.

What would make it right is two facts nobody has measured: whether its stacks
are earned while the weapon is in the OTHER form, and whether they survive the
transform. Guessing either would be a precision nobody checked, and the stacks
are counted in the per-shot loop, so the answer also decides where the form is
read there.

### The 99-stack Mounting Momentum edge

Reaching the cap needs a magazine that never empties, which is a firing pattern
rather than a property of the perk. DECIDED against, twice. Written
here so it is not re-proposed.

---

## What is NOT on this list, and why that matters

A perk absent from every class above and still marked "not modelled" is a TODO,
not an edge — it is real damage the sim does not compute yet. Those are the ones
worth building, and `cargo test -p wfsim-engine the_number_of_unmodelled` is the
ratchet that keeps their number going one way. Two of them were retired the day
this file was written:

- **Mounting Momentum's Incarnon route** — entering the form is a reload, so it
  pays a reload's stacks (one shell in, the rest out). Modelled 2026-08-09.
- **Incarnon Catalyst / Incarnon Efficiency's "transmutation charge"** — never a
  gap at all: the intake's clause splitter cut one sentence in half and filed
  the tail as unmodelled, so a fully-modelled perk printed "partly modelled"
  about its own second clause.

## The SPATIAL audit

Every effect in `data/` whose payload is about REACH, checked against whether
the engine reads it. Prompted by "review what is missing now that a formation
exists", and done by walking the data's own `kind:` vocabulary rather
than from memory — 22 spatial kinds across mods, arcanes and evolutions.

### Reaching the sim

| kind | where | what reads it |
|---|---|---|
| `punch_through_bonus` | 17 mods + evolutions + rivens | `panel.punch_through_m` (MECHANICS §13) |
| `blast_radius_bonus` | 4 mods (Firestorm family) | `radial.radius_m` and `lingering.radius_m` |
| `aoe_echo` | 1 arcane (Secondary Irradiate) | source-backed count state; immediate direct-hit scene adapter; native producer/window/recipient binding open ([scope](SECONDARY_IRRADIATE.md)) |
| `multishot_beyond_range` | 2 evolutions (Lone Enforcer) | `panel.multishot_beyond_range` |
| `beam_range_bonus` / `beam_range_percent` | 3 mods + 3 evolutions | `ap.range_m`, a WALL — `gap_m <= ap.range_m` |
| `accuracy_bonus` | 28 | the spread cone |
| `projectile_speed_bonus` | 4 | the falloff window, and the flight (`FightParams::flight_seconds`) |

`spread_audit` counts 101 of the roster's 224 entries reaching a formation now
— 7 beams, 54 explosive, 39 punch-through, 1 tendrils — against 62 before punch
through was read.

### LOADED AND NEVER READ — the gaps

**1. `explosion_on_kill` — Combustion Beam.** *"Enemies killed explode, dealing
600 Damage shortly after death."* Worth exactly nothing against one target,
which is why it was filed as indirect; against a formation it is a chain
reaction and the mod's whole identity.

**2. `status_spread_chance` — Shivering Contagion.** *"On Cold Status Effect:
100% chance to spread that status to other enemies within 6m."* A pure formation
mechanic — there was no second body for a status to spread to.

**3. `range_bonus` — Ballista Measure** (+20% Range, Arch-Gun). What DE means by
"Range" on an Arch-Gun is not settled by the card, which is its own reason to
leave it: a number applied to the wrong quantity is worse than one applied to
nothing.

### Fixed while auditing

**A punched body reads its OWN damage falloff.** It inherited the aimed body's,
which understates the drop for a body further down the line — the punch-through
work landed with the aimed pellet's factor still inside `raw_per_bucket`. It is
divided back out and the body's own put in, the same arithmetic the blast does
with its epicentre's. 1.0 for the whole roster minus nineteen entries, and 1.0
at contact for all of them.

**A chain hop still inherits the direct hit's falloff, and that is deliberate:**
a hop is defined as a percentage of the previous instance's damage, so it is a
share of what the beam delivered rather than a shot of its own.

## A BUFF CAN DEPEND ON THE WEAPON BEING IN YOUR HANDS

**Open decision**. Reported off the Grimoire's Invocations: with a Vome
Invocation equipped, the alt fire stacks it on every attack — but swapping
weapons mid-way stops the stacks paying, and swapping back makes them pay again.
Some things are worth something only while the weapon that earned them is out.

An Invocation's stacks are earned by the tome's alt fire and are worth something
only while the tome is OUT. Swap to the primary and the buff stops paying; swap
back and it pays again — the stacks are not lost, they are dormant.

THIS ENGINE HAS ONE WEAPON AND IT IS ALWAYS OUT, so nothing can be dormant and
the question cannot arise. It is recorded here rather than in a comment because
it is not a gap in a number — it is a rule the model has no PLACE for, and it
becomes a real decision the day weapon swapping lands:

* a buff would need to know whether its SOURCE is equipped, which is a third
  state beside "up" and "expired"
* a swap would have to be a play pattern somebody chose — how long you spend on
  each weapon is exactly the kind of thing this file says is the owner's call
  and not the model's

It is written down now because the observation is cheap to lose and expensive to
rediscover: every buff card in the roster is currently modelled as paying
whenever it is up, and that is right for one weapon and wrong for two.

---

## A gap that repeats is a reason, not a sentence

**A GAP THAT REPEATS IS A REASON, NOT A SENTENCE.**
`data/unmodelled/reasons.yaml` holds each one once, with `{named}` holes, and
a weapon references it: `- reason: innate_punch_through` / `m: 1.2`. Eleven
reasons cover 155 of 248 uses; a weapon whose falloff starts at a new distance
costs ZERO translation. PROSE IS STILL RIGHT for a gap that happens once and
needs its own sentences — 61 of them are — and a free-text parameter is not allowed,
since it would carry English into every translation. The i18n counter asks for
the TEMPLATE, and `trGap` fills the same holes into whichever language the
reader is in.

## How an admission reads

**THREE PARTS, NOTHING ELSE**: what the game does, with its source in
brackets; what the sim does instead; and which way the number moves: "reads
low", "reads high", "is the ceiling" or "is unaffected". One sentence each, in
sentence case, ending in a full stop. No capitals for emphasis, no code
identifiers or file paths, no history, and no comment on what the gap means to
a player ("the whole reason a player carries it"). An assumption opens
"Assumed:" or "Unmeasured:", and a gap with no published number opens
"Unpublished:". The Chinese is written from the finished English, never
alongside it.

## Arena boundary axioms

Global properties of the arena are stated once here rather than repeated as per-weapon banners:

- **Stealth, ragdoll, cover and self-stagger.** Enemies do not patrol or alert, corpses do not ragdoll into crowds, blasts cross no cover, and the wielder has no hitbox to take self-stagger or crowd control.
- **Holster, deployer cooldown and zoom selection.** One weapon is held for the engagement, so holstered reload does not tick and ground Arch-Gun five-minute deployer cooldowns do not apply after reserves run dry. Scoped weapons sit at the selected zoom level.
- **Melee, slam, glaive and modular conventions.** Melee combos, heavy attacks, heavy slams and glaive throws run on their action timelines and posed arena geometry, using published Zaw and Kitgun component assembly tables. Focus passives such as Naramon Power Spike belong to Operator configuration rather than individual melee entries.
- **Companion weapons and claws.** Companion guns and beast claws fire on their scenario cadence without companion movement, revival downtime or precept AI.

## Steflos and Corufell families

Steflos and Steflos Prime use the published approximate 2 m projectile width, damage, flight speed, distance falloff and Citrine signature projectile-speed bonus. Lifetime-dependent range, lifetime extensions and size growth are not applied.

Corufell and Corufell Prime have a Charged Projectile heavy mode with their own damage, crit, status, flight speed, falloff, infinite body punch through, combo spending and Citrine signature wind-up bonus. Both consecutive inputs use the configured release event and animation; the configured charge conflicts with the wiki and remains uncalibrated. Projectile width and maximum flight range are unpublished. The sliding scythe heavy is not modelled. Tennokai converts light inputs into the projectile profile.

## Special heavy attacks

Gunblade B actions contain a second firing marker whose behavior is unknown;
only the first emits a shot. Sarpa's internal burst spacing, damage and charge
conflicts, and Stropha's animated melee contact remain disclosed. Stropha's
two-endpoint falloff and wave expansion parameters and Quassus / Quassus
Prime's horizontal fan spread and first-dagger pinpoint rule are applied;
warfan animation release offsets, Syam's two wave shapes and flight speed, and
the thrown shield's exact radial geometry are not calibrated. Tenet disks
retain their per-source damage-mod exclusions and CO brackets; Grigori's
lifetime, bounces and heavy-slide trigger are not modelled. Wolf Sledge's
second-target seeking and return-flight hits are absent, and its throw cadence
is a disclosed stand-in.

Caustacyst's wave travels separately from its blade, with distance and body
decay and its own melee/universal damage rules. Its persistent rectangular
corrosive trail, pool contacts and blindness are not modelled. Coda's wave
stats follow its published page without an in-game calibration.

Zenistar's heavy mode deploys one disc, waits for its aura to expire and deploys
again. Combo scales both aura lifetime and periodic fire pulse damage without
being consumed by pulses; attack speed scales the `1.0 s` base pulse interval,
and melee range grows its radius. Early recall, floor placement, collision
stopping and the deployed blade's light-combo cycle are absent. Tennokai
conversion from light inputs is disabled for this deployment loop. The aura's
crit snapshots, stealth and special Warframe interactions remain uncalibrated.

Harmony detonates remaining damaging status ticks after a direct heavy hit
applies its own procs, including on follow-through bodies. Its single mixed
instance retains the stored damage families; Slash's Cinematic portion bypasses
armour. This routing and headshot-cap behavior require calibration. Radial and
heavy-slam cashout, ally grants and Jade's Ensemble are not modelled. The
wielder's heavy-kill duration buff is earned, configurable and recorded.

## Zaw Exodia

Triumph and Valor use the existing additional-combo mechanism, and Hunt applies
its slam pull in posed 3D fights. Contagion and Force require independent damage
instances; Epidemic needs its wave and suspension; Brave and Might need energy
regeneration, finishers and wielder healing. Those five are explicitly marked as
unmodelled on their cards and contribute no effects. [ZAW.md](ZAW.md) owns their
source rules and calibration requirements.

## Catalogued mods

An entry whose effects are exclusively `kind: unmodelled` supplies its card,
capacity and compatibility, and contributes no simulated effect. A partially
modelled card keeps its ordinary stat lines active and declares unsupported
clauses separately. Anchored Glide, Controlled Slide and Warrior's Rest apply
their Ability Strength bonus; their passive-disabling clauses are unmodelled.

Amalgam Ripkas True Steel has partial dismemberment coverage. Non-pinning projectiles, indirect damage and radial
severing depend on the damage source and the target’s death deformer.
Thalys adds the Void Splinters hit box to posed 3D geometry. The attachment
uses the struck proxy frame. Planar fights have no shard collision geometry. See [MELEE.md](MELEE.md) for the supported
combat events and [MECHANICS.md](MECHANICS.md) for Sentient Incision.

Biting Frost needs frozen-target weapon bonuses; Abundant Mutation,
Rhythm Guard and Rubble Heap need their frame-specific state. Gastroparesis is
modelled as a fight buff at a full gut of five consumed enemies (75% Gas Extra
Hit), while Feast digestion drain and lower stomach counts are not tracked
dynamically.
Valence Formation's configured fight buff is modelled, but its mod rank and
imbued-cast activation are not connected to the Warframe build.

The Wiki coverage survey in `data/surveys/wiki_mods.yaml` tracks collection
independently from mechanical support; `scripts/survey_mod_coverage.py`
refreshes it. Flawed variants,
Conclave-only cards, unrolled Rivens and innate ability stances carry explicit
exclusions in the survey.

## Narin

The builder resolves Narin’s base stats, ability costs and entered max-rank ability numbers with their stated strength, range and duration scaling. Sangodae’s fixed 50% Cold Elemental Ammo Extra Hit, guaranteed Cold status, and 15 s window are modelled as a selectable fight buff (`data/abilities/sangodae.yaml`); the Ice meter, Cold-stack rune drop rolls and ground pickups, and the 25% ability damage multiplier on Hakchum and Nurinarim are not simulated in weapon combat.

Neote’s casts and status applications, Naraemagi’s absorption and restoration, Hakchum’s landing and storm with Cold vulnerability, and Nurinarim’s gating, drain, marks, stripping and frozen explosions are not simulated. The ability entries disclose these limits; panel numbers alone do not implement their combat effects. Sources: [passive](https://wiki.warframe.com/w/Narin/Abilities/Passive), [abilities](https://wiki.warframe.com/w/Narin/Abilities).

## Companion bodies and actions

Companion health, shield, armor, innate polarities and modular parts resolve in
the body builder and reach its weapon's wielder. Enhanced Vitality, Calculated
Redirection and Metal Fiber modify those attributes; Fired Up and Contagious Bond
affect companion combat.
Movement, survival events, shield recovery, pickups, precept AI and linked owner
Warframe events are not simulated. Owner-reading Link mods, Hunter Synergy,
Mecha Overdrive, Tandem Bond and Gazal Machete's Djinn Fatal Attraction synergy
therefore retain explicit unmodelled boundary disclosures.
Vulpaphyla/Predasite antigen polarity is applied; mutagen damage resistance and
inherited mutagen/antigen combinations are not. Akaten, Batoten and Lacerten
have legal Hound carrier metadata but no combat weapon entries.

## Beast attack cycles

Claw base stats and supported weapon cards resolve through the ordinary damage
pipeline. In-game attack selection, movement, posture scoring, contact markers
and accepted next-action times are unresolved. Default intervals are
representative ordinary action estimates selected by pet weapon family. The
interval is automatic and is labelled as an estimate. Claws have no board
admission while their cycle is uncalibrated. Attacks are assumed to connect.
Catbrow-derived claws apply Swipe's extra targets and range to a capped sphere
assumed centered on the aimed body. Bone motion, visibility, contact pose,
range details and target ordering remain uncalibrated. Pounce and Sharpened
Claws precepts are not simulated.

## Beast Postures

All six Postures apply target intent under the contact assumption. Persistent
holds an individual, Frenzied prefers another, Assassin prefers the arena's
Eximus flag, Protector prefers bodies within 15 m of the owner, Balanced uses
free contact choice and Elusive disables ordinary attacks. Candidate selection
is deterministic: intent, distance from the last contact and body-index ties.
In-game weight magnitudes, other VIP classes, pathfinding, travel and
retaliation are not replayed. These remain explicit partial-support notes on
the cards.

Assassin's Overguard-only damage, Persistent's added Impact from total base,
Frenzied's status duration and Protector's extra forced Puncture are applied.
Balanced's moving-only stagger and Elusive's incoming-bullet evasion remain
unmodelled; the offensive arena has no companion movement or incoming attacks.
The card descriptions state these limits.

## Weapon hit and recovery boundaries

Shotgun Chipflip uses separate counters for its two conditions. Whether
the game shares the upgrade state between conditions, groups simultaneous
pellets or snapshots crit before a grant remains open. The simulator
reads the bonuses on each contact. Point Attraction uses the active
weapon's hit and skips replacement of an equal or longer Void window.
Yield races during replacement are outside the model.

Arcane Pistoleer uses the firing seat's hit clock. Transfer on re-equip and
temporary SentSlot weapons are outside the roster. Arcane Excision uses
a single refreshed timer for modeled exalted attacks. Other ability damage
sources, live healing delays and exact refresh ordering remain unverified.

## Takedown scene assumptions

The arena anchors the affected set on the aimed body at cast time. Eligible
living bodies in range stand in for attached beams. The hound's movement,
pull, line-of-sight failures and network role changes are outside the model.
Source objects use the seat's weapon and detached emitter categories.
Collision order follows the simulator's callbacks. The pulse scheduler uses
60 Hz and an independent seeded stream. Delivery uses the ordinary target
layers and caster kill-credit path. Exact target-specific drain modifiers,
native callback ordering, cleanup races and final cross-listener ownership
lack full client controls. See `BUFFS.md` for the implemented rules.

## Proc evaluator origin checks

The default enemy graph checks Blast and Tau physical origins after
selection. Per-target alternate evaluator installation, late additions to
zero-chance packets and the full capacity and replacement paths of custom
handlers remain unverified. Ordinary direct hits and transferred counters
carry no origin. Damage ticks with no status chance do not roll for status.

## Magnetic break source inputs

Magnetic break source normalization and the selected proxy's generic damage
modifier are applied when the weapon's `weakness_bonus` and the enemy's
`hit_proxies` modifier are configured (M8). A missing input retains the
pool/count source. Scalar declarations do not establish impact/radial/script
routing or a universal headshot factor.

Shield maximum queries and level writeback use binary32/integer rounding (M8);
Steel Path ordering and late Shield Disruption match M8. Empowered modes assume
the same before-level installation order as Steel Path without a mode-specific
gameplay control. Arbitrary faction/status eligibility and same-frame
radial/lethal ordering remain open; ordinary proc and measured source/landing
rules apply.

Structured upgrade folding is implemented for selected Shield and Arcane
queries. Primary Debilitate maps one simulator status submission to one
callback notification, and Secondary Encumber's conditional timer advances on
elapsed simulation event time. Remaining notification cadence and lifecycle
details remain open.

## Hokra defensive abilities and Black Rain

The standing profiles exclude these encounter changes.

- Hokra-Zef permanently detaches a drone, removing 13 upper proxies
  including the weakpoint and face. The drone fights independently.
- Hokra-Skoth's Siphon Guard grants five seconds of body immunity. Breaking
  its 7,500 HP core ends the guard early. Hits on the four sword reflectors
  can restore 1% of maximum health every 0.5 seconds, or shields at full health.
- Hokra-Ruuv's two orbiting shields block punch-through and radial damage
  for ten seconds.
- Outdoor Black Rain changes exposed brothers' combat faction to `RainMad`.
  Attacks lose their `TauSentient` bonuses. The brothers retain their
  elemental resistances.

## Tau composite crowd-control and Operator Amp arcanes

`TauImpact`, `TauPuncture`, and `TauSlash` damage channels, neutral resistance
columns, status stack caps, Condition Overload type counts, `TauImpact` on-death
tether grouping in multi-target scenes, and `TauPuncture` incoming-damage
redirection are simulated. Non-damage root locomotion limits on living
`TauImpact` targets and `TauSlash` extra health-orb drops on kill do not affect
weapon damage calculations without enemy patrol locomotion or health-orb
consumption rules. Operator Amp arcanes (`Magus Phase`) remain outside the
weapon arena while Amp firing is not part of Operator builds.

Azima traces use the field footprint. Individual spinning trace directions
and obstruction are unresolved. Secondary Sporelacer models child contact
and blast. The separate 35-damage embed-death path lacks a placement rule.
