# wfsim — Data Sources

How to get game data efficiently instead of transcribing pages by hand. The
official wiki is backed by **structured Lua data modules**, and they are the
authoritative datamined values.

## THE WIKI IS `wiki.warframe.com`, AND ONLY THAT

`warframe.fandom.com` is the LEGACY mirror. It is not a second opinion and it
is not a fallback — it is an older copy, and reading a number off it is reading
a number from before whatever changed. Nothing in `data/` cites it and nothing
should.

It has to be said out loud because SEARCH DOES NOT AGREE: the Fandom copy
outranks the official wiki for most weapon queries, so "search for the wiki
page" lands there by default.

No other host is a source. Chinese text is DE's own, from its Public Export
(§"Chinese text").

## MEASUREMENT > WIKI > DE's PUBLIC EXPORT

ONE ORDER, FOR EVERY FIELD, whenever two sources disagree: an **in-game
measurement** (`docs/MEASUREMENTS.md`), then **the wiki** — its pages over its
data modules (§"INSIDE THE WIKI") — then **DE's Public Export**.

**Per-rank mod values** follow the linear per-rank increment rather than the
rounded max-rank display on the card (`data/notes.yaml` `package_rank_value`,
`MEASUREMENTS` M123/M124).

**Incarnon transition times** use each weapon profile's configured mode-switch
duration rather than magazine reload time (`INCARNON.md`, `MEASUREMENTS` M9).

**The export fills what the wiki does not state.** `scripts/de_export.py`
downloads it (English and Chinese) into `vendor/public-export/`: `uniqueName`
(every data file's `internal_name`), `baseDrain` / `fusionLimit`, polarity,
rarity, compatibility tags, the texture a card is drawn with, and DE's own card
text in every language. Where the wiki states the same field and disagrees, the
wiki wins — and inside the wiki a page's rank table wins over
`Module:Mods/data`, which is wrong about `BaseDrain` / `MaxRank` for about
twenty mods.

It is never the source of a mechanical number. `levelStats` is the card as DE
DISPLAYS it, rounded: Argon Scope reads 2 / 3 / 5 / 6 / 8 / 9 s where the
wiki's table is 1.5 s a rank. An agreement with the export is not evidence for
a number, it never breaks a tie between two wiki sources — settle that inside
the wiki, the weapon's OWN page and infobox module over a family overview
table, or measure — and it is never written into a data file as the reason a
number is right.

**Why not for numbers.** Its Arch-Gun entries carry the ARCHWING column of a
two-column infobox. Every Arch-Gun page has an `Archwing` tab and an
`Atmosphere` tab; the ground column doubles the damage, carries a finite ammo
pool instead of a regenerating magazine, has a real reload, and drops the
falloff. The export has one number per field and no idea a second column
exists. It AGREES with the wiki on crit chance, crit multiplier, status chance,
fire rate, magazine, polarities, mastery and internal name, which
is every field a cross-check would look at — so a cross-check passes, and the
Larkspur Prime posted 112 board rows at half its ground damage that way.
**An export cannot tell you that a question has two answers.** A page can,
because a human wrote the tab.

**Enemies are not in it at all.** The wiki's enemy module reads the `…Agent`
record, which is what the Simulacrum spawns and what a player measures (a level
1 Crewman is 90 health / 120 shield); a `…Avatar` record of the same unit holds
other stats. Join by `uniqueName`, then check that the uniqueName is the one
the wiki is talking about.

**Join by `internal_name` == `uniqueName` and never by name** — the export
carries duplicates that share a display name (the /Beginner/ and /Intermediate/
tiers of a card). WFCD's `warframe-items` is not a source: it is a second-hand
copy of this export.

## Magnetic break source inputs

Weapon `weakness_bonus` values live once in weapon YAML and are inherited by
alternate and transformed forms. Enemy `hit_proxies` declare ordered weak-point
multipliers and optional generic damage modifiers used by Magnetic break
normalization (M8). Direct-hit headshot rules remain separate from Magnetic
break normalization. Shield maximum queries use binary32 curves and integer
rounding around level scaling (M8).

## Additional multishot projectiles

Weapons whose subsequent multishot iterations fire a distinct projectile
resource declare those additional projectile profiles directly in their weapon
YAML (for example Latron Prime Incarnon, Grattler / Kuva Grattler Archwing and
atmosphere forms, and Tenet Detron primary). Each selected projectile resolves
its own direct and radial damage, crit and status through the shared build and
fight pipeline. The selected Phantasma or Phantasma Prime charged projectile
also selects its cluster. The ordinary projectile emits five children with
contact and explosion bases of 3 and 18. An additional projectile emits two
children with bases of 6 and 36.

Run `python scripts/audit_client_co.py BATCH OUT` with a PROJ-HITSCAN-01
client batch. The CSVs distinguish configured classes, classes supported by
native throw and recall routes, and projectile declarations whose CO class
still needs a damage-path comparison. The cluster comparison checks the
count and the two child bases against the selected native resources.

The client research batch `20261201T060809Z-condition-overload-and-phantasma-prime-charge`
binds the Phantasma Prime parent charge to its starting clip and the slot's
`ChargeTime`. Full-charge direct and radial values use the parent projectile
multiplier. The child resource uses a separate transfer field. The parent charge multiplier is independent of the child integer-component setter.

The receiver batch `20261201T070223Z-phantasma-beam-cluster-and-co-receiver`
contains sampled parent and child trajectories, target assignment, first
contact and expiry on eight offline scenes. The direct-reference supplement
`20261201T071259Z-co-direct-reference-roster` binds four packet outputs to
each tested getter or eligible fallback. Pass its directory as
`--direct-batch DIR` to `audit_client_co.py` to generate
`co-direct-native.csv`. Keep weapon owner, behavior slot, projectile,
reference prototype and additional-projectile selector when using a row.
An unsupported slot remains unresolved, and the direct control gives no
answer about area recipients.

Receiver batch `20261201T075453Z-phantasma-cluster-followup-controls`
binds the beam's 0.8 s delay and 1.2 s decay, child launch and life RNG,
unguided noise, guided transition, contact/expiry, Compression source
matching and charge release/cancellation. Numerical regression fixtures
cover the native directions and collision times at 30, 60 and 120 Hz.

Catalog closure uses the effective client package fields for
`TazronWeapon.Behaviors[0]` (`NumChains=3`, `SequentialChains=1`,
`ChainDistance=5`, `ChainDamageMultiplier=0.5`). For Tysis and Coda Tysis
the dart's `EmbedAttack` has base amounts 27 and 59 respectively. The
`20261129T050710Z` attachment controls bind the immediate tick, 1 s repeat,
2.5 s fuse and host-only delivery at zero radius. The client weapon
`LevelUpgrades` identify the twelve intrinsic syndicate emitters through
`WEAPON_SYNDICATE_POWER` and their explicit syndicate resource. The evolution
resources for Bo, Furax and Destreza Overhand declare `SET_BASE` on combo
usage efficiency. Thalys' `VoidHeavyScytheEvoTier1A` declares the grouped
20-stack range buff, and the Praedos slide range uses `CC_SLIDING`.

Receiver batch `20261202T013512Z-r56-cumulative-source-bindings` resolves
the four Primary/Secondary Deadhead and Dexterity extra-upgrade rank gates.
The archived native checks reject ranks 0–4 and accept rank 5. The accepted
entries declare −50% weapon recoil and +7.5 s melee combo duration,
respectively. The panel sums the recoil modifier with the weapon's other
recoil entries and floors the resulting kick at zero (native firing branch
`0x1744a0e`). The modeled shooter compensates for kick. Each selected gun
seat's combo seconds feed the wielder's melee combo-duration bucket before
duration multipliers. These are predictions from the declared operations.
Live camera displacement and the double-Dexterity expiry still need a control. An arcane effect's one-based `description_line` uses its own
`unlocks_at_rank` for the English card and its disclosure follows the same gate.

The R56 set-binding batch `20261202T040555Z-r56-set-bonus-bindings` ties
43 card resources to 12 set definitions through their native `ModSet` fields.
Nira's members point to `NiraSetMod` despite that definition's Boreal
localization tag. A legal companion body slot counts once independently of
card rank. Runtime set payouts require their own condition and recipient.

Anku and Skana Guardian's Promise point to a tier sub-upgrade with
`RequireOvershields.lua` and `WEAPON_MELEE_COMBO_USAGE_EFFICIENCY ADD 0.8`.
Skana Prime selects its Prime sub-upgrade. Prisma Skana's effective
`Evolutions` selects the ordinary one. Ack & Brunt Templar's Wrath uses
`RequireArmor.lua` with a 450 threshold and adds 0.7 to the same bucket.
Nami Solo Lone Blade uses `OnMeleeOnlySet` and adds 0.6 to base follow
through before the 3D sweep's 0–1 clamp.

Batch `20261202T043833Z-r57-original-106` binds the remaining clause owners.
The source index in `data/surveys/client_gap_owners.yaml` keeps Hound
members separate and uses the ordinary actor when an enemy has named variants.
Bo and Furax Swordsman's Flourish declare ADD 1 on the additional-combo
attribute, and Hate declares STACKING_MULTIPLY 1. OnMeleeOnlySet gates all
three on a drawn melee weapon. The ordinary swing uses a unit gain base per
eligible point (M97); the fight rolls its excess over one. For Bo Stalwart
Oak the working assumption is that drawn block and block-forward attacks
carry PM_PARRY. Above 450 armor it applies STACKING_MULTIPLY 3 on those
swings. The model does not generate incoming parries from the attack rate.

The Zanuka melee IP/IS/PS records select two equal components of 300
physical damage, 10% crit, a 3× crit multiplier and 15% status. The
ordinary main-hand contact uses its 2.5 m distance and one-target limit.
The assumed one-second interval comes from the reciprocal exported nominal
rate. This fixed AI interval also applies with attack-speed mods until their
effect on recovery is calibrated. Animation choice, approach and recovery
can change sustained DPS. The simulation uses the ordinary additive melee CO rule.

Warframe weapon-buff arcanes use each cosmetic enhancer's conditional event,
chance and duration, and its six binary32 upgrade values from the precision
archive. Rifle, shotgun, sniper and pistol recipients follow their equipment
pool across forms. Modular weapons use their configured pool. Precision's
separate SlingerPistols entry gives Regulators 1.8 at rank 5 versus 3.0
for the ordinary pistol entry. The single-weapon simulation arms these buffs
through its own weapon events. Arcane Battery uses StatIncreasePerArmor's
flat energy grant on equipped armor, capped at 1000. Ash's installed
NinjaPassive and its localized bleed description bind the status family.
NinjaPassive.AddUpgrades emits STACKING_MULTIPLY entries for attributes
367 and 370 with values 0.25 and 0.5 and the bleeding proc filter. These
join existing proc damage and duration bonuses before weapon-specific
bleed duration is applied.

Syndicate augments declare WEAPON_SYNDICATE_POWER ADD, 0.25 through 1.0.
The model treats this value as the fraction of earned affinity charging the
meter; damage, radius and cooldown come from the syndicate definition at
every rank. The English Public Export levelStats are display text only.
Nonlinear combat levels come from the corresponding package upgrades or
script parameters, including Precision Strike's reload ladder, Volatile
Variant's constant 3 m punch through and 25–50% barb status bonus, and
Range Advantage's 50–300% damage ladder. Double Tap uses a four-unit
damage ceiling with whole stacks per rank. Firing through another weapon's
event, unimplemented secondary clauses and mixed-source affinity retain
their existing scope.

NiraSetMod declares WEAPON_MELEE_SLAM_DAMAGE_BONUS, STACKING_MULTIPLY
1.5. The player melee compatibility excludes POWER_WEAPON. One, two and
three installed pieces give 150%, 300% and 450% as cross-checked against
the exported set table. The simulated ground slam spends this bonus on
the slam damage path. Excalibur's sword passive uses the sword, dual-swords,
nikana and rapier equipment classes (including Exalted Blade); Umbra's
independent Transference behavior remains open. Kullervo's passive adds
0.75 heavy efficiency and 1.0 wind-up speed before the normal caps and
timing rules. Helminth infusion does not transfer the caster passive.

Frame movement and shield-handling rows with per-rank tables read the
client's binary32 AVATAR_PARKOUR_BOOST, AVATAR_PARKOUR_GLIDE,
AVATAR_KNOCKDOWN_RECOVERY_SPEED, AVATAR_SHIELD_RECHARGE_RATE and
AVATAR_SHIELD_RECHARGE_DELAY entries. The frame builder reports these as
multipliers of the unmodified value. A build's parkour stat does not
supply a player trajectory, and a recharge-rate stat does not schedule
incoming fire in the weapon encounter. The Swarmer missile's ExplosionFallOff is 0.25;
the Fluctus wave already traces the ArchRocketProjectile resize profile.

The player ability cards use `20261107T010645Z-all-ability-actions`'s
validated Luau instruction streams, closure captures, typed parameter
views and exact script identities. Run the exported
`GetAbilityUpgradeLevelInfo` call for an unaugmented PvE actor at the top
ability level and read its labeled table. Individual and mixed build-stat
probes distinguish the common scaling axes. Unresolved numerical calls
remain unmodified base values; an unresolved branch is never taken as zero.
For existing weapon buffs the unrounded normalized combat value and its
subsumed variant take precedence over the game's rounded display number.
`OrbitalStrikeProjectile` separately declares kinematic movement, initial
speed 20 and maximum speed 40. Batch `20261202T085859Z-r59-player-strike` binds the player
`TrapperStrike.lua` card and strike rank branches. The candidate-level
preview interprets positive returns from virtual slot +0x700 as levels and
feeds the tier into the same stacking bracket as ability strength. Target
filters, the separate per-target packet and actual impact timing remain open.
The R59 cast/channel getters operate in binary32 with neutral cap attributes
0.25 and 1.75 and a minimum duration divisor of 0.01. Iron Skin estimates
the damage-controller input as equipped armor and the additional suit-getter
contribution as zero, before accounting for any live absorbed damage. The receiver calibration package preserves the probing
scripts, row-level results, input hashes and outstanding branches.

The melee package tree `FistMeleeTree.CC_SLIDING` selects `FistSlideA`,
a 0.9 s animation with a 3× sweep at 0.534857418 s. Maiming Strike's
`SlideAttackCritChanceMod.Upgrades` applies `WEAPON_CRIT_CHANCE` with
`STACKING_MULTIPLY` and the PvE selector `CC_SLIDING`. Furax's
`FuraxEvoTier3B` and its MK1 and Wraith variants set `WEAPON_CRIT_DAMAGE`
to 4 with `SET_BASE` and `ValidPostures={SLIDE}`. This posture can also
apply to a different attack made while the wielder is sliding.

The Tenet Envoy's player resource selects `LotusHomingBeaconStateBehavior`
and `CrpBriefcaseLauncherHomingProjectile`. In the client metadata archive
`20261106T150853Z-client-metadata-offline`, the projectile declares
40 m/s kinematic initial, minimum and maximum speeds, a six-second lifetime,
and a separate `MaxHomingSpeed` of 10. The projectile roster in
`20261128T092539Z-unified-projectile-hitscan-and-melee-ranged-calibration`
reports `ExplodeOnLifeExpired=false`. The December reticle-beacon batch `20261201T161023Z-reticle-beacon-flight-envoy`
binds the 10 m/s guided cap, ADS release and reload gate, and six-second
expiry without damage. The companion roster batch
`20261201T161230Z-projectile-flight-roster-controls` verifies that the launch
speed floors at 10% of base and the modified kinematic ceiling floors at
the base ceiling. Minimum speed, acceleration, homing cap and lifetime use
their resource values. Run `scripts/audit_projectile_flight.py ROSTER_BATCH
PACKAGE_BATCH SEED_CSV OUT` to join the 302 bindings to their reachable
resources and export the family controls. The supplied Zarr sample selected
Prisma Lenz ammunition. Zarr cannon and Kuva Zarr cannon use the Grineer
cannon cluster parents. Both and the secondary Sporelacer sac follow their
parsed gravity and speed fields to first contact.

Batch `20261201T141955Z-stormpath-motion-and-r48-closure` supplies open,
moving and blocked 30/60/120 Hz Stormpath controls. The force lasts 0.6 s,
uses acceleration `12 / (1 + 0.05 × distance)` and stops pulling inside
0.5 m. The returned trajectories coast after the force ends. Ground damping
and locomotion blending require mission observations. The second slide
uses the current actor position for its 14 m radial pulse. The open-scene
model applies the authored outward push of 340 as a velocity increment; the
return contains no post-push displacement trace for validating that approximation.
The R48 readback
also anchors the Phantasma refire clock to release, documents both Tatsu
seeker CO control routes and identifies the companion samples as decoded
poses. In the absence of an event-notify timestamp, the companion contact
fixture uses the decoded pose whose query segment comes closest to the intended
target. The exact attack timestamp remains unverified.
Pass this batch as `--readback-batch DIR` with `--stage-batch DIR` to apply the
Tatsu emitter correction and preserve both numerical seeker reference controls.

The CO and 3D receiver controls in batch
`20261201T113914Z-integrated-model-closure` join 492 catalog bindings to their
stages. Pass its directory as `--stage-batch DIR` to the audit script to
produce `co-player-stages.csv` with the four damage outputs per source condition.
Use the stage-level classification and source-owner condition from
`co-player-stage-gaps-crosswalk.json`. The Tatsu cluster emitter resolves to
`/Lotus/Weapons/Tenno/Melee/Swords/TnTwoHandedKatana/TnTwoHandedKatanaClusterBombProjectile`
in the melee projectile roster for both Tatsu variants. The emitter's
`ClusterProjectiles` field selects its sibling `TnTwoHandedKatanaProjectile`.
In the offline effective package the child has 96 Radiation contact damage
and initial and maximum speeds of 20 m/s. Its CO reference remains unbound.
The PvE AHBoltace attachment overrides the slide window and cooldown to eight
and six seconds in the retained weapon script roster. The Phantasma acceptance ledger reports pre-mitigation
packet values. The Furis and MK1 Furis slot-one trace radii are 0.24 m and
0 m. Target proxy radius contributes separately to lateral hit width.

## Primary, secondary and Kitgun calibration notes

- **3D spread profiles**: `data/geometry/accuracy-runtime.yaml` stores per-form
  3D standing shooting-channel spread growth, recovery and smoothing profiles.
- **Kitgun beam status**: chamber and loader beam status budgets are composed
  before dividing across innate beam tendrils (M132: Secondary Vermisplicer
  five tendrils sharing 39% status = 7.8% per tendril).
- **Composite and special attacks**: Stug binds attached ticks and blast
  explosions separately (M109/M127); Grimoire retains measured orb strike and
  final blast damage (M63); Catabolyst / Coda Catabolyst declare grenade fan
  and reload-throw rules; Tenet Plinx full-clip attacks keep their fixed
  unmodded composite damage and recharge cycle; Epitaph, Staticor, Cantare,
  Riot-848 and Scyotid keep their documented firing/reload semantics.
- **Reload and battery semantics**: looped shell reload is
  `start + magazine * loop + end`; battery refill is
  `empty_delay + magazine / regen_rate`, bounded by any empty-refill animation
  (M121). Lanka's `charge_cadence: draw_only` uses its positive fire-rate
  anchor for modifiers. Remaining open interactions are documented in
  `docs/UNMODELLED.md`.

## INSIDE THE WIKI: THE PAGE'S PROSE FIRST, THE MODULE SECOND

Read the weapon's own page BEFORE its module, and where the two disagree the
page wins. The module is a table somebody fills in; the page's Notes are where
a player writes down what the weapon does, and a field nobody has corrected
keeps whatever it was seeded with:

- **A module field can be a stale seed.** `AmmoCost` says 0.5 for every beam,
  and the Kuva Nukor's page says 1 — the page is right (`docs/MECHANICS.md`
  §beams, MEASUREMENTS).
- **A module field can be marked unknown by its own author.** Sporelacer's
  primary carries `Falloff.Reduction = 0.922` under a `-- TODO: Unknown falloff
  reduction` comment, and the infobox module gives `Reduction = 0` for the same
  attack. The page states "100% to ~7.8% from 8m to 16m", which is the number
  the data file carries.
- **A compatibility TAG is not a trigger.** Both Sporelacer records and the
  primary Catchmoon carry `SEMI_AUTO` while their pages say the primary fires on
  full-auto — the tag is the other slot's, copied with the shared internal name.
  A mod gated on `semi_auto` therefore does NOT reach them.

WHAT THE MODULE IS STILL THE AUTHORITY FOR: everything the prose never states —
the per-attack tables (damage split, crit, status, fire rate, multishot,
punch-through), a modular chamber's per-grip tables, and a flag like
`ForcedProcs` on an attack the page describes without naming its procs. Silence
in the prose is not a disagreement; a different NUMBER is.

Between two module answers, the weapon's OWN page and infobox module beat a
family overview table.

An enemy is the same: its own page and infobox beat `Enemy_Body_Parts` and every
other cross-unit table. The overview fills what the unit's page never states
(the Crewman's headcrit flag); where it gives a different number (the Babau's
head, 1.5x on its page and 1x there), the unit's page wins.

## Primary source: wiki Lua data modules (`?action=raw`)

The wiki stores stats in `Module:*/data*` pages. Append `?action=raw` to fetch
the raw Lua table. Weapons are partitioned by slot:

- Loader: `https://wiki.warframe.com/w/Module:Weapons/data` (accessor only)
- Actual data (one per slot), e.g.:
  - `https://wiki.warframe.com/w/Module:Weapons/data/secondary?action=raw`
  - `.../Module:Weapons/data/primary?action=raw`
  - `.../Module:Weapons/data/melee?action=raw`

Other categories live under the same `Module:.../data` pattern (mods, arcanes,
warframes, enemies, ...) — **locate the exact page per category before relying on
it** (names to be confirmed as we add each).

The **page infobox** (the `<div class="row"><div class="label left">…</div>
<div class="value right">…</div></div>` rows) is the human-rendered view of the
same data; parse label/value pairs if the module is unavailable.

## `Weapon Comparison/CSV` — every gun in one fetch

`https://wiki.warframe.com/w/Weapon_Comparison/CSV?action=raw` — 740 KB, **877
gun-attack rows over 508 weapons**, one comma-separated line per ATTACK, with
`InternalName` on 876 of them. It is `Module:Weapons/data` rendered flat, so it
needs no Lua parsing, no bench tool and no page-per-weapon fetching:
`scripts/wiki_weapon_csv.py` is the reader and it runs for anybody who has
cloned the repo, where `scripts/audit_weapon_stats.py` needs the gitignored
`private/scripts/wiki_weapons.py`.

    python scripts/wiki_weapon_csv.py coverage   # what the game has that we do not
    python scripts/wiki_weapon_csv.py check      # cross-check what we do have
    python scripts/wiki_weapon_csv.py --refresh …

The columns are the ones a weapon entry needs: every damage type, crit chance
and multiplier, status chance, forced procs, multishot, fire rate, burst count
and delay, charge time, mastery, magazine, ammo pickup/max/**cost**,
reload, shot type, shot speed, punch through, accuracy, slot, class, ammo type,
range, falloff start/end/reduction, spread, and `IsSilent`.

**FOUR THINGS ABOUT IT THAT DECIDE WHAT IT CAN CLAIM.** Every one was found by
running the tool, and every one silently corrupts a coverage count if missed:

1. **It is not live.** The page carries a "Manual Update" section: the CSV is a
   dump somebody pastes, not a render. It LAGS — thirteen of this roster's
   primaries and secondaries are newer than it (the Afentis Prime, the Coda
   Bubonico, the Enkaus, the Haalvu, the Perigale Prime, the Tenet Quanta).
   **`Module:Weapons/data` stays the authority**; this is the convenient view.
2. **It holds no Arch-Guns and no melee.** The gun table is Primary / Secondary
   / Robotic / Amp / Railjack only — Arch-Guns are a separate tab
   (`Weapon Comparison/Archgun`). So "nothing missing" is a claim about those
   slots and no others, and the tool prints which they are rather than letting
   the reader assume.
3. **The header repeats INSIDE the block, five times.** Reading from the last
   occurrence gives 425 rows of 877 — a coverage report that is wrong and looks
   fine.
4. **Ten rows do not parse, and they must be reported.** `ForcedProcs` can hold
   rendered HTML (a damage-type tooltip) containing commas AND double quotes,
   so no quoting convention recovers them; the surplus fields are folded back
   into that one column and the result is VALIDATED against the known slot names
   rather than trusted. A row that still does not line up is printed and dropped,
   never dropped quietly — a parser that skips silently reports better coverage
   than it has.

**MULTIPLE ROWS PER WEAPON IS NORMAL, NOT AMBIGUITY.** The module audit's rule —
an internal name shared by two rows is no key — is right THERE, where a row is a
weapon; here a row is an ATTACK and a Kuva weapon has four. Importing that rule
threw away 211 of the 355 joins. What ambiguity means here is decided per FIELD:
a weapon-level value is used when every attack row agrees and is counted as
unchecked when they do not.

### What the cross-check found

**Coverage: nothing missing.** 355 of the 508 weapons are in the roster and the
other 153 are out of scope by a decision with a document behind it — melee and
modular (`docs/KITGUNS.md`), Amps, Railjack armaments, and Exalted weapons,
which are the Warframe layer `docs/UNMODELLED.md` holds open.

**Cross-check: 1,652 values compared, four disagree.** They are recorded here
rather than written into the data, which is this file's own rule — a
disagreement is a prompt to read the weapon's PAGE, never a licence to bulk-write
a table's number over ours:

| entry | field | ours | CSV | read |
| --- | --- | --- | --- | --- |
| `ballistica_prime` | magazine | 8 | 32 | **ours is right, and the reserve is not.** The page: *"Consumes 4 ammo per shot … resulting in an 8-shot magazine"*. DE books a 32-ammo magazine at cost 4; we book 8 shots at cost 1, which agrees on shots per magazine and NOT on the reserve — `ammo_max: 210` is 52 shots for DE and 210 for us. Worth nothing under Infinite ammo and wrong without it. |
| `efv_8_mars` | reload | 1.7 s | 1.2 s | unread |
| `grimoire` | magazine | 1 | 0 | a tome has no magazine; the CSV's 0 is probably its way of saying so |
| `scyotid` | ammo_max | 320 | 1 | the CSV's 1 looks like a dump artefact on a 1999 weapon |


## Weapon entry schema (observed)

Each weapon maps name → a table like (Dual Toxocyst, verbatim keys):

```
Accuracy, AmmoMax, AmmoPickup, AmmoType, Class, Conclave, DefaultUpgrades,
Disposition, ExilusPolarity, Family, GripType, Image, IncarnonChargeGain,
IncarnonImage, InternalName, Introduced, Link, Magazine, Mastery, MaxRank, Name,
Polarities, Reload, SellPrice, Slot, Traits, Trigger,
Attacks = [ { AmmoCost, AttackIndex, AttackName, CritChance, CritMultiplier,
              Damage = {Impact, Puncture, Slash, ...}, FireRate, Multishot,
              PunchThrough, Range, ShotType, StatusChance, MinSpread, MaxSpread,
              IsSilent, [IncarnonCharges, Trigger] } ]
```

## Incarnon evolutions: which page documents them

Two kinds of Incarnon weapon, and they are documented in different places —
guessing wrong costs a 404:

- **Installed Genesis** (the Steel Path / Duviri route): the weapon has a
  separate `<Weapon>_Incarnon_Genesis` page carrying the install cost, the
  gauge economy and the evolution tiers. Dual Toxocyst →
  `Dual_Toxocyst_Incarnon_Genesis` ✔ (200).
- **Natively Incarnon** (the Zariman weapons — Laetum, Phenmor, Felarx,
  Innodem…): there is nothing to install, so there is **no** Genesis page.
  Everything lives on the weapon page itself. `Laetum_Incarnon_Genesis`
  does not exist (404) — cite `/w/Laetum`.

The data mirrors the same split: a natively-Incarnon entry carries no
`incarnon.install_cost` block.

## Mapping to our schema

Our field names follow the wiki concept words (snake_case + unit suffixes):

| wiki key | our field |
|---|---|
| `Attacks[]` | `forms[]` (base = Normal Attack, incarnon = Incarnon Form) |
| `CritChance` / `CritMultiplier` | `crit_chance` / `crit_multiplier` |
| `StatusChance` | `status_chance` |
| `FireRate` / `Multishot` | `fire_rate` / `multishot` |
| `PunchThrough` / `Range` | `punch_through_m` / `range_m` |
| `ShotType` "Hit-Scan" | `shot_type: hitscan` |
| `Damage.{Impact,Puncture,Slash}` | `damage.{impact,puncture,slash}` |
| `Mastery` / `MaxRank` | `mastery_rank` / `max_rank` |
| `DefaultUpgrades` (innate mod) | modeled as a `perks[]` entry |

## Working method

- Read the page, then transcribe the tables it does not state from the
  **module** (never from a summarizing reader); cite the module URL in each
  entry's `source`, and §"INSIDE THE WIKI" for which wins on a disagreement.
- **No `verification` blocks, no `schema_version`**:
  whatever is written in the data IS the current belief, corrected in place
  as measurements land. Confidence lives in
  git history, not per-file status fields. Golden tests vs
  Simulacrum remain the arbiter of the ENGINE; the data is simply kept
  current.
- **Field discipline** (a decision, full statement in
  [`../data/README.md`](../data/README.md)): fields are structured data a
  program consumes; human narrative is a `#` comment. No prose in fields.

### Chinese text

DE's Public Export in Chinese (`Export*_zh.json`) is the source of every
official Chinese string: `name` and card text per `uniqueName`, joined on our
`internal_name` — never by name. No wiki is a source of Chinese text. A string
the export does not carry is read off the Chinese client; until it is, it is
left EMPTY and the page falls back to English, or, where a line already
exists, it is kept and listed below as having no DE source. A string is never
derived from its English — DE's Chinese is routinely non-literal (Commodore's
Fortune is 准将沐福). `python scripts/de_i18n.py check` reports what is
unnamed.

**A string inside another item can be the source**, when that item's key
provably identifies the same thing: the six Acolytes are named by their Noggle
Statues (`…/ShipDecos/Acolyte*BobbleHead`, "Noggle Statue - Angst" →
焦虑摇头娃娃), and 组合枪 by the Kitgun Riven Mod
(`RawModularPistolRandomMod`, 组合枪裂罅 Mod).

**Strings with no DE source**, kept until read off the client:

- **Incarnon evolution names and card text**
  (`data/i18n/zh/evolutions.yaml`): the export carries no evolution string in
  any language. A card's numbers are our English description's.
- **Archon shard socket lines** (`shards` in `data/i18n/zh/names.yaml`): the
  export names the colours only; each socket's line is ours, in DE's stat
  words.
- **凶魂百夫长** (Thrax Centurion): no exported string names it.
- **Scan Aquatic Lifeforms** has no joined DE export entry; its companion
  card stays English until an official client string is available.

### A card is TWO fields, and we were reading one

DE's export carries a mod's localized card in two places, and DE decides
which one a given sentence lands in:

| field | holds | example |
| --- | --- | --- |
| `levelStats` | the rank's numbers | `["+40% 伤害", "+0.25 穿透"]` |
| `description` | the RULE the card opens with | `["仅适用于半自动扳机。射速无法修改。"]` |

`scripts/de_i18n.py descriptions` read only `levelStats`, so the opening line
was dropped from **35** mods and arcanes — the Cannonades printed their damage
and punch through and said nothing about the trigger they need or the fire rate
they lock, and Firestorm/Fulmination lost "提高范围攻击武器的爆炸半径。" that
their English cards carry.

There is no rule for guessing which field to look in: Primary Acuity's
"多重射击无法变动。" is inside `levelStats`, the Cannonades' equivalent is in
`description`. Both are read and joined, prefix first. The one guard is against
DOUBLE printing — DE writes an augment's whole sentence in both fields with
`|val|` where the number goes, so a prefix already present in the rank line
(compared with digits, the placeholder and whitespace removed) is dropped.

The generator is the only writer of `descriptions.yaml`; a gap like this is
fixed there and regenerated, never patched into the file.

## The wiki's own METHOD page, and where the mechanics pages are

Two links worth having in one place, because the answer to "where does this
number come from" for a MECHANIC is not the same as for a data field, and this
document was only about the second.

### [`WARFRAME_Wiki:Research`](https://wiki.warframe.com/w/WARFRAME_Wiki:Research)

The wiki's statement of how it establishes anything — its source hierarchy and
its testing toolbox. Both are useful here for different reasons.

**The hierarchy is the same shape as ours**, which is why a wiki page is worth
what it is worth: community research with a stated method > first-party data
(game files, Codex, Arsenal) > developer communications > third-party content >
anecdote. A page carrying a worked example with numbers sits near the top of
that; a page carrying an adjective sits near the bottom, and both look the same
in a quote. When two wiki pages disagree, this is the tiebreak to apply:
prefer the one that shows its arithmetic.

**The toolbox is the protocol library `docs/MEASUREMENTS.md` keeps reaching
for**, and several entries are things worth knowing exist before designing an
experiment:

| tool | what it establishes |
| --- | --- |
| Simulacrum (Relays, 50,000 standing) | the arena every M-number uses; enemies to level 5×MR+30 |
| Synthesis Scanner + Data-Parse Widget (25,000 standing) | an enemy's health class and damage modifiers, in game — the vulnerability COLUMN read off the target rather than off a table |
| Codex | first-party enemy stats and health classes |
| % -damage abilities (Smite, Reave, Mend & Maim) | total health/shields = damage dealt ÷ percent, so a pool can be measured without a table |
| armor strip at exact strength (Seeking Shuriken @143%, Pillage @400%, Abating Link @168%) | a pure-damage test with the armor curve taken out |
| Shattering Impact | the same, and it works on invulnerable enemies |
| Adaptation | which damage TYPE an enemy deals, by watching what it adapts to |
| weak-point revealers (Cyte-09's Seek, Zenith/Scourge alt-fire, Vesper 77 ADS, Thurible, Laetum/Phenmor) | where the multipliers actually are on a model |
| drop tables / World State API / EE.log | first-party data (the Public Export itself is a source — §"MEASUREMENT > PACKAGE > WIKI > DE's PUBLIC EXPORT") |

None of that is adopted as a data SOURCE — the two-source rule above is
unchanged. It is a list of instruments, and its place in this repo is that
`docs/MEASUREMENTS.md` designs protocols and this is what they can be built out
of.

### THE PER-WEAPON CATALOGS ARE CACHED LOCALLY

`node scripts/fetch_catalogs.mjs` writes both catalog pages' WIKITEXT to
`vendor/wiki/`:

| file | page |
| --- | --- |
| `condition_overload.wiki` | [Condition Overload (Mechanic)](https://wiki.warframe.com/w/Condition_Overload_(Mechanic)) |
| `primary_compression.wiki` | [Primary Compression](https://wiki.warframe.com/w/Primary_Compression) |

**Why cached at all.** These are the two tables with one ROW PER WEAPON
(docs/CATALOGS.md), so every intake reads them, and reading them over the
network is how a weapon gets added with its row unchecked — which is how the
Boar's CO row became the Boar Prime's. `grep -i scourge
vendor/wiki/condition_overload.wiki` is the whole lookup.

**The fetch drives the repo's own headless Chrome** (`cdp.mjs`, the same
machinery the UI checks use) and refuses to write anything with no wiki table
in it.

**Why WIKITEXT, not HTML.** A row is a `|`-separated line, so a weapon is one
`grep`, and a diff between two fetches is a diff of the CATALOG rather than of
the site's markup. `--force` re-fetches and says **MOVED** when the page
changed, which is the one event that invalidates every row this repo has
transcribed.

`vendor/` is gitignored: these are somebody else's pages and this script is the
tracked half. A row that DECIDES something is transcribed into the weapon's own
yaml and into docs/CATALOGS.md — the cache is where you go to find it, never
where the answer lives.

## The MECHANICS pages, which are not the same as the item pages

An item page states what a thing does; a MECHANIC page states the formula every
item of that kind obeys, and it is usually the only place the general rule is
written down. `Extra_Hit` is the case that prompted this note: Xata's Whisper's
own page describes its behaviour in prose, and the one line that makes the
prose add up ("Faction Damage Bonuses appear twice in the equation") is on the
mechanic page and nowhere else. MECHANICS §7 §"Extra Hit" quotes it in full.

**So when a card says something odd, look for a mechanic page before recording
it as an anomaly of that card.** `Extra_Hit`, `Faction_Damage_Bonus`,
`Damage_over_Time`, `Enemy_Body_Parts`, `Critical_Hit`, `Status_Effect`,
`Multishot`, `Condition_Overload_(Mechanic)` and the per-type
`Damage/<Type>_Damage` pages are the ones this engine has needed so far, and
each is cited at its formula in MECHANICS.

## FETCH THE MODULE WITH `curl`, not through a summarising reader

    curl -sS -A "wfsim-dev/1.0 (data cross-check)"       "https://wiki.warframe.com/w/Module:Weapons/data/primary?action=raw" -o primary.lua

332 KB, all 843 entries, greppable. `["Sybaris Prime"]` is at line 11836 — past
where any summarising fetch reaches, and that entry is how the burst counts were
finally checked (Normal 2 @ 0.062, Incarnon Form 4 @ 0.062, digit for digit
against what the rendered page had already given).

This is the route to use. The two below are what happens without it, kept
because the failure is not obvious.

## "RANGE" ON A GUN MEANS TWO DIFFERENT THINGS

Transcribing the roster's ranges in bulk would have been wrong, and the wiki's
own schema says why: on a gun entry `Range` is documented as *"the base radius
of area of effect in meters"* — **it is the AoE radius, not the shot's reach.**
Melee has a separate `MeleeRange`; a bullet's reach has no field at all.

On a RENDERED weapon page the same label appears under whichever attack block it
belongs to, and there it means whichever of the two that attack has:

| the attack | what its `Range` row is |
| --- | --- |
| a beam / continuous attack | HOW FAR IT REACHES — what `attack.range_m` wants |
| an AoE attack (a detonation, a charge blast) | THE BLAST RADIUS — already `radial.radius_m` |
| an ordinary bullet | no row at all |

So the Akarius's "Range: 7.2 m" is its explosion, the Phantasma's "Range: 20.0
m" is its beam, and the Onos Incarnon's "Range: 3.0 m" sits under its *Charge
Radial Attack* and is a radius. Reading the number without reading which block
it is in puts blast radii into weapons' reach.

**ASK WHICH BLOCK IT IS IN.** Every range in `data/weapons/` carries the
sentence it came from for exactly this reason, and the ARCH-GUN two-column rule
applies on top: the Cortege lists *"28 meters in Atmospheric Mode"* against 380
in Archwing, and the arena is on the ground.

WHERE A BEAM HAS NO ROW, LEAVE IT UNTRANSCRIBED. The Onos Incarnon's beam lists
none; `infinite` is a claim and the page does not make it. `range_m` absent
means "nobody has looked", which is what the ratchet in `data::weapons` counts —
203 of 224 today.

## The module pages TRUNCATE, and a summariser will fill the gap

`Module:Weapons/data/primary` and `/secondary` are single Lua tables of a few
hundred KB. Fetched through a summarising reader they arrive CUT OFF — measured:
the primary reached "Felarx" and the secondary "Hystrix Prime", both
alphabetical. Asked for a weapon past the cut, the reader answered with
confident numbers that were not in the content: a Sicarus fire rate of 5 (it is
3.5) and a Vasto of 3.33 (2.5). Both would have gone into the data.

Two habits come out of it, and they cost nothing:

- **Make absence answerable.** Ask for the alphabetical RANGE actually received,
  and say "if it falls outside that range, answer 'not present in source'".
  A reader that can report absence stops inventing.
- **The RENDERED weapon page is the reliable route for one weapon's stats.**
  Its infobox carries the same module fields — including `Burst Count` and
  `Burst Delay`, which nothing else publishes — and it is small enough to
  arrive whole. Cross-validated: the Dex Sybaris's page and its module entry
  agree digit for digit (2 and 4 rounds, 0.0900 s).

## Which source wins

The order is §"MEASUREMENT > PACKAGE > WIKI > DE's PUBLIC EXPORT"; nothing can show which
source is wrong about a field while only one is consulted, so each is
cross-checked, and the table says where each field is read.

| field | read from | on a conflict |
| --- | --- | --- |
| `base_drain`, `max_rank` | the wiki PAGE's rank table | `Module:Mods/data` is wrong for ~20 mods; the page and the export agreed 8 of 8 (Point Strike, Split Chamber, Metal Auger, Barrel Diffusion, Convulsion, Deep Freeze, Gunslinger, Suppress) |
| `internal_name` | DE's Public Export `uniqueName` | the wiki's `InternalName` wins if it disagrees, and the split is a finding |
| `polarity`, `rarity`, `exilus` | wiki module | `crosscheck.py` reports a split with the export |
| per-rank effect VALUES | the wiki page | the export's `levelStats` is rounded display (Argon Scope 2 s for 1.5 s) — the wiki wins until measured |
| card text, English and localized | DE's Public Export | the wiki's module can lag a patch (Update 44.0's weak-point cards); the page's own prose saying so is the wiki winning over its module |
| everything mechanical | wiki | a disagreement is itself the finding — `crosscheck.py` reports SOURCE-SPLIT |

**Join by `internal_name` == `uniqueName`. Never by name.** The export carries
duplicates sharing a display name — the /Beginner/ and /Intermediate/ tiers of
a card — and a name-keyed lookup confirms whichever one it meets first. The join
is exact: every mod and arcane file in `data/` that states an `internal_name`
matches exactly one entry.

## WEAPONS: the wiki module first, DE's export for identity

For a WEAPON the two sources are not peers: **wiki first**. DE's
`ExportWeapons` holds ONE record per weapon — `damagePerShot` in DE's order
(Impact, Puncture, Slash, Heat, …), crit, status, fire rate — so a weapon with
several attacks comes back BLENDED: the Acceltra is 35 pure Impact on its direct
hit, and the export returns 26 / 35.2 / 8.8, the shot and its AoE together. An
Incarnon weapon has four attacks, and only the module tells them apart.

| weapon field | authority |
| --- | --- |
| damage split, crit, status, fire rate, multishot, punch-through, per ATTACK | **wiki `Attacks[]`** |
| `Zoom`, `SniperComboMin`, `SniperComboReset`, `CompatibilityTags`, `IncarnonCharges`, `Falloff`, `ForcedProcs` | **wiki only** — the export carries none of them |
| `InternalName` | **DE's export** `uniqueName` — the join key; the module's is cross-checked against it |
| magazine, reload, mastery, accuracy | **wiki**, cross-checked against the export. Its `magazineSize` is in SHOTS where ours is ROUNDS, and `reloadTime` is sometimes the partial reload — `scripts/audit_weapon_stats.py` names each case |

### `private/scripts/wiki_weapons.py`

Reads the module properly instead of scraping a field at a time. A regex scrape
reads `Damage` out of whichever Attack comes first, and an Incarnon weapon has
four — so this parses the Lua table exactly (numbers, strings, booleans, nested
tables, `math.huge` → `None`). Verified against all five slot modules: 198
primary + 155 secondary + 249 melee + 50 archwing + 41 companion = **693
entries, no parse failures**.

```
python private/scripts/wiki_weapons.py "Vectis Prime"          # the entry, as JSON
python private/scripts/wiki_weapons.py "Vectis Prime" --check  # disagreements vs the export
python private/scripts/wiki_weapons.py --slot primary --list   # every name + Class
```

`--check` joins by the module's `InternalName` and compares magazine / reload /
mastery / accuracy, and the first attack's crit / status / fire
rate / damage against the export's one record. A damage split on a weapon with
several attacks is the export's blend, and the line says so.

The modules are cached under `private/scripts/.cache/` (~330 KB per slot);
`--refresh` re-fetches.

### THE WORLD STATE is DE's file, named from DE's dictionaries

`/utility` reads `api.warframe.com/cdn/worldState.php` — never warframestat.us,
which is WFCD. DE's host answers a Cloudflare Worker 403 whatever it sends, so
the QQ bot's server relays the file each minute (`bot/world.mjs`) and the worker
names and keeps it (`worker/world.js`). The file names a
fissure only by ids (`SolNode232`, `MT_VOID_CASCADE`, `VoidT6`), so
`scripts/world_names.py` writes `worker/world_names.json` from
`browse.wf/warframe-public-export-plus` — `ExportRegions.json` joined to DE's
`dict.en.json` and `dict.zh.json` by the dictionary key. It is the one place
Railjack nodes and mission names are exported. Rerun it when DE adds nodes; until
then a new node shows its id. The China servers keep a world state of their own,
and its source is unknown, so the page does not cover them.

**Arbitrations are not in DE's file.** The game computes the hourly rotation
ahead, and `browse.wf/arbys.txt` publishes it as `<unix seconds>,<node>` lines
years forward; the worker reads it (`worker/world.js` `arbitrationSchedule`) and
gives each hour its node's mission type and faction from `ExportRegions.json`.
It is the only source, so it is checked against the game: the hour shown must be
the one the game's Navigation shows.

### Warframe dictionary

`/utility/dictionary` uses the game's localization strings and named records
from [Public Export Plus](https://browse.wf/warframe-public-export-plus/).
Each record identifies its name by a localization key shared across languages.
Blueprints use the recipe's result id and the client's blueprint-name template.
Relic names come from [DE's Public Export](https://origin.warframe.com/PublicExport/index_en.txt.lzma)
and are joined by `uniqueName`. An unresolved localization is omitted. Share
links use a source-derived identifier for the entry.

`python scripts/warframe_dictionary.py --fetch` refreshes the snapshot.
Without `--fetch` it rebuilds from the local export files. The checked-in
index carries names and their categories. The site build serves it as a
content-addressed asset and requires no upstream request.

### RIVEN POOLS: class data and per-family evidence

Which stats a weapon's riven can roll is DE's own per-weapon table. It is in no
export, the wiki states a rule and immediately disclaims it (*"usually…
Exceptions exist on a case by case basis"*), and the exceptions are not rare —
six of 26 families in this roster.

So the source is **live riven listings**: `api.warframe.market`'s auction search
returns the stats each card rolled. `scripts/survey_riven_pools.py` counts them
per riven family (the unit DE rolls: one Boar riven fits the Boar and the Boar
Prime) and writes `data/rivens/pools.yaml`. This is the one place market data
enters the repo, and what is taken from it is the ATTRIBUTE LIST, never a price.

Three properties make it usable as a source rather than as a rumour:

- **It is counted, not read.** A riven carries 2-3 of ~24 class stats, so a stat
  that can roll appears in ~55 of 500 listings. Measured: rollable stats landed
  at 30-70, impossible ones at 0-4.
- **It admits a middle.** Listings are typed by players and a few are wrong (one
  Latron card claims Slash). Anything between the two bands is UNCLEAR and the
  engine keeps its own derivation, rather than guessing from a count of nine.
- **A real card is the strongest evidence there is.** The Furis is why: 13 of
  500 is inside the unclear band and a player has the riven.

None of that makes the raw count an AUTHORITY — see §"Riven pools: evidence
decides a physical stat, the rules the rest" below, which is where the counts go.
Full reasoning and the corrections: `docs/MEASUREMENTS.md` M35.

An explicit confirmation in `exceptions.yaml` outranks an older absence
count in `pools.yaml`. The survey check still compares unconfirmed pairs;
it does not refute a stat the game explicitly allows. Player shotgun Zoom
is one such confirmation (see notes: shotgun_riven_zoom).

**A CLASS's pool is a different question and DE answers it.** Which stats exist
at all, their bases, their name fragments and their display templates are
`upgradeEntries` on the riven ITEM, so `scripts/gen_rivens.py` reads the
committed export and nothing is scraped: five files today, rifle through melee.
Listings settle only what the export leaves ambiguous — a base's SIGN means one
thing on a stat that can be either slot and another on a stat that can only be
the malus (M71).

### Open SOURCE-SPLIT: the Torid Incarnon's beam geometry

The official wiki's raw wikitext (`?action=raw`) reads, with markup:

```
'''37''' meter range, and a '''2.3''' meter damage radius ...
chaining to up to '''5''' nearby enemies within '''7''' meters
```

Secondary sources in circulation — the abandoned Fandom wiki, Overframe build
pages, Steam threads — quote **40 m / 3 m / 6 m** instead, and at least one
search index asserts 37/2.3 is the *older* pair. DE's export cannot arbitrate:
it carries **no radius or range at all** for a weapon.

We follow the official wiki (37 / 2.3 / 7), which is what `torid_incarnon.yaml`
holds. **Nothing computes with these yet** — they are geometry for the
multi-target model, so a wrong value cannot currently move a result. Worth a
measurement before the 2D model consumes them; MEASUREMENTS M15 already needs
the same setup and can take the tape measure at the same time.

### What the second source catches

A single-source audit checks that a modeled value appears in the mod's own
description, so a wrong value hiding behind a coincidence in the same string
passes it. A second, independent ramp rules that out — which is why
`crosscheck.py` compares against both the wiki and DE's export.

### Second pass: rendered text vs `levelStats`, rank by rank

The checks above compare stored VALUES. This one compares what the card
SAYS — `desc_ranks` from `/api/meta` against DE's `levelStats`, every mod
at every rank, 1050 mod-ranks over 153 mods. It is the only check that can
see a value landing in the wrong SLOT, because both sides are the same
sentence. What it caught:

- **`shred` was a sixth survivor of the `(1/6, 1.0)` placeholder pair** — the
  audit above found five and this one was still reading **+100% fire rate at
  max instead of +30%**. That one is not cosmetic: the sim built with it.
- Values matched to placeholders by POSITION rather than by kind. Galvanized
  Crosshairs writes its duration and stack cap as literals, so its two X's are
  both crit — by position the 12-second duration took the second and printed
  "+1200% Critical Chance". Same shape in Galvanized Scope, Twitch, Reflex
  Draw, Aerial Ace.
- Rank-varying numbers written as LITERALS: `hawk_eye` "+80% Zoom" and
  `steady_hands` "-60% Weapon Recoil" (both ramp from a quarter of that), and
  "for 9s" in five pistol buff mods whose duration ramps 2s → 9s.
- A ramping duration stored as one constant (eight mods): the card read the
  max-rank duration at every rank. `duration_rank0` states the other end;
  `duration` stays the max-rank value the engine builds with.

`fixed_and_rank_varying_values_land_in_the_right_slots` pins the cases;
`desc_info_fills_every_x_across_the_pool` (over EVERY class) fails on any placeholder left unfilled.

### Mod compatibility is a UNION of pools

"Primary Mod" is not one pool. DE tags every mod, and the export carries the
tag as `compatName`:

| tag | count | who draws it |
|---|---|---|
| `PRIMARY` | 10 | every primary weapon |
| `Rifle` | 118 | the rifle class — assault rifles, bows, launchers, snipers, spearguns, crossbows, arm-cannons |
| `Assault Rifle` | 15 | assault rifles only |
| `Sniper` | 14 | snipers only |
| `Bow` | 10 | bows only |
| `Shotgun` | 119 | shotguns — a separate pool, not a subset of Rifle. 86 importable, 76 shipped (ten are PvP-exclusive, see below) |

So a weapon's pool is a union: a launcher draws `PRIMARY` + `Rifle` and no
narrower tag; a bow draws `PRIMARY` + `Rifle` + `Bow`; a shotgun draws
`PRIMARY` + `Shotgun`. `data/mods/<pool>/` is one pool each and a weapon names
the ones it draws (`mod_pools: [primary, rifle]`).

One flat pool per weapon was right only while every rifle-class weapon in the
roster was a launcher. It fails in both directions the moment a second type
arrives: an assault-rifle mod would be offered to a launcher, and a shotgun
would draw nothing.

All 10 `PRIMARY` mods are recorded.
**Hunter Munitions is modeled** — see MECHANICS §"Slash on critical". Four
still carry `kind: unmodelled`, and none of them is costly the way that one
would have been: corpse explosions (Combustion Beam) and status spread
(Shivering Contagion) only pay against a second target, aim-glide zoom (Aero
Periphery) has no damage term, and beam range (Sinister Reach) has no mod kind
yet and nothing in the roster can equip it anyway.

### A compat tag is not the whole restriction

`compatName` says WHICH POOL, not whether the weapon qualifies. Sinister Reach
and Combustion Beam are both tagged `PRIMARY` and neither can go on the Torid
 — they need a CONTINUOUS weapon, which DE's own internal
names say plainly (`WeaponBeamDistanceMod`, `WeaponBeamExplodeOnDeath`).

The Torid is the case that shows where the line falls: **its Incarnon form IS
a continuous beam and it still cannot take them.** The rule is asked of EVERY
firing mode the build has, and the Torid's other one is a semi-auto grenade
launcher. So `requires_weapon: continuous` is an EQUIP gate — the mod is never
offered — as distinct from `requires`, which lets a mod equip and sit inert.

The same sentence runs the other way and is why the pool depends on the BUILD:
a mod needing `semi_auto` is off the weapon once an evolution unlocks a form
that is not (Dual Toxocyst + Semi-Pistol Cannonade — see MEASUREMENTS M23).
`pool_for_build(weapon, evolutions)` is the one function; a CHARGED form does
not count, because such a weapon lists one trigger.

### Images: a map in the repo, the pictures from DE

`data/assets.yaml` maps id -> image file name, a CACHE KEY: the file is DE's
own texture, found through the id's `internal_name` in the Public Export and
downloaded from `content.warframe.com` by `scripts/fetch_images.py`, or the
wiki's for a `wiki:` name. No binary ever enters the repo. The map is small,
diffable and auditable, and it carries deliberate overrides with their reasons
(an Incarnon FORM shows its BASE weapon's image; the export hands some cards a
sibling's texture, and those come from the wiki).

Mod illustrations are official Digital Extremes game artwork.
`fetch_images.py::UNIQUE_NAMES` joins
cards whose gameplay records have no texture to an exported family member;
this changes only their art. The Pinnacle Pack Equilibrium uses the family's
exported illustration. Hysteria's `BerserkerHysteriaAbility.png` and Clashing
Forest's `Stances/StaffCombo1a.png` are extracted game illustrations absent
from Public Export. `fetch_images.py::EXTRACTED_ART` records their download
URLs and SHA-256 digests. [browse.wf](https://browse.wf/about) provides the
extracted copies; the host is independent of DE. The artwork is DE's, while
the download provenance is browse.wf. Wiki card frames and text are not mod
illustrations.

- **Completeness is enforced.** `every_data_entry_has_an_image` walks every
  weapon, mod and arcane in `data/` and names what is missing.
- **One picture, one subject.** `no_two_weapons_share_an_image` and
  `no_two_mod_families_share_an_image` fail when two different weapons, or two
  mod families, wear one file. DE's shared art for Charged Chamber and Primed
  Chamber is an explicit exception; they can equip together.
- **`scripts/gen_assets.py`** only ADDS what is missing, so the hand-written
  overrides survive. A new entry is named after DE's texture file, with as many
  folders in front as it takes for no different texture to wear the name
  (`RifleCritChanceWhileAiming.jpg` beside `PistolCritChanceWhileAiming.jpg`).

      python scripts/gen_assets.py           # report
      python scripts/gen_assets.py --write   # fill in
      python scripts/fetch_images.py         # download what is not cached

## Verification tooling (lives in `private/scripts/` — LOCAL, gitignored)

The pipeline that fills and checks `data/` is not in the repo (`/private/` is
"Private, never committed"), so it is listed here: the CHECKS are part of how
this data is trusted, and a reader of `data/` should know they exist even
though the scripts do not travel with it.

| script | what it asserts |
| --- | --- |
| `wiki_mods.py` / `wiki_arcanes.py` | shared fetch + parse of the authoritative Lua modules |
| `gen_mods.py --type <T>` | generate skeletons; never overwrites a curated file. Owns the import filters (PvP-only, removed-from-game, Flawed, Riven placeholders) |
| `verify_mods.py --type <T>` | COVERAGE (every importable wiki mod of that Type has a file, and no file is a stranger) + drain / polarity / rarity / max_rank / exilus. Imports `gen_mods`' filters so the two cannot disagree about what the pool should hold |

**Two of its findings are EXPECTED, and both are decisions, not gaps** — read
this before "fixing" either:

- `--type Rifle` reports 6 MISSING: **Apex Predator, Comet Rounds, Lucky Shot,
  Ripper Rounds, Serrated Rounds, Vanquished Prey**. All six are
  `/Lotus/Upgrades/Mods/PvPMods/Rifle/…` and the module tags them
  `Conclave: true` — but so are the four we DO ship (Agile Aim, Twitch, Eject
  Magazine, Reflex Draw), which Update 17.9 made PvE-legal. The module cannot
  tell the two apart; the authority is the wiki's `Rifle_Mods` / `Pistol_Mods`
  tables, which tag the restricted ones "Exclusive to PvP". The allowlist that
  encodes this lives in the engine test
  `data::mods::tests::only_pve_legal_conclave_mods_are_in_the_pools`, so the
  rule ships with the repo even though the script does not.
- `--type Shotgun` reports 10 MISSING: **Bounty Hunter, Crash Shot, Flak Shot,
  Hydraulic Chamber, Kill Switch, Loaded Capacity, Loose Chamber, Momentary
  Pause, Prize Kill, Shred Shot** — the same class of finding as the Rifle six,
  and settled the same way. All ten are `/Lotus/Upgrades/Mods/PvPMods/Shotgun/…`
  and `Shotgun_Mods` tags each "Exclusive to PvP"; the five that page leaves
  unmarked (Broad Eye, Double-Barrel Drift, Lock and Load, Snap Shot, Soft
  Hands) DO ship and are in the engine allowlist.
- `--type Archgun` reports `zodiac_shred` exilus false != wiki true. Deliberate
  — `MEASUREMENTS.md` **M17** holds the reasoning and the measurement that
  would settle it.
| `verify_arcanes.py --slot <S>` | same, for arcanes, plus the X-templated description token-matching the wiki's max-rank text |
| `audit_mod_effects.py --type <T>` | the EFFECT NUMBERS: every modeled `rankMax` must appear in the mod's own wiki description. Also flags CONDITIONAL-AS-FLAT (a description with an `On <trigger>:` line must produce a `kind: buff`) and DESC-STALE (the module's text lagging its own MaxRank) |
| `audit_arcane_effects.py --slot <S>` | the effect numbers at BOTH ends of the rank ramp, against the export's `levelStats` |
| `export.py` | DE's Public Export for the bench tools, through `scripts/de_export.py`, indexed by `uniqueName`, polarity in our spelling |
| `crosscheck.py --type <T>` / `--arcanes <S>` | DUAL VERIFICATION: ours vs wiki vs DE's export. Reports MISMATCH (ours disagrees with the export) and SOURCE-SPLIT (the two sources disagree with each other). Compares each number at the SOURCE's own precision, since the export's display rounds |
| `reconcile_export.py --type <T>` | rewrites `base_drain` / `max_rank` from DE's export. Only those two — matching an effect kind to a phrase in a stat string is guesswork, and a wrong guess there changes damage |
| `reconcile_families.py --type <T>` | `family` / `incompatible_with` by union-find over the wiki's `Incompatible` lists — the mutual-exclusivity groups the optimizer enforces |

Two systematic failure modes these caught, worth knowing because they are
INVISIBLE to a numbers-only check and both produce data that looks fine:

- **A missing `family`** lets the optimizer equip mutually exclusive mods
  together (Serration + Amalgam Serration) and report the result as a legal
  build. The whole rifle set had none.
- **A conditional bonus modeled as always-on**: the generator splits
  `"On Kill:\n+120% Critical Damage"` into an `unmodeled` marker for the
  trigger plus a plain bonus for the payload, so the value audits clean while
  the mod hands its entire worth over for free. Seven rifle mods.

And two cases where the wiki is the thing that is wrong, kept flagged rather
than silenced:

- On Hawk Eye and Steady Hands the module's `MaxRank` 5 is the wrong field,
  not its description: DE's export says fusionLimit 3 and the wiki page's rank
  table agrees. `audit_mod_effects.py` keeps a DESC-STALE category because the
  shape is possible in principle, but no known case is one.
- Amalgam Barrel Diffusion really grants **109.50%** multishot and the tooltip
  rounds to 110% — an explicit allowlist entry with the wiki quote, not a
  tolerance that would hide the next real error.

## Auditing the mod set

`python scripts/survey_mod_coverage.py --refresh` compares the Wiki's complete
mod module with weapon, Warframe, aura and companion catalogs, including beast
claws. `--intake` adds missing cards with explicitly unmodelled effects and
retains existing entries. Per-page rank tables override module rank and drain;
`python scripts/check_mod_coverage.py` checks multiline tables, flawed-table
boundaries and localized-overlay ownership. The committed survey is checked
by `every_scoped_wiki_mod_is_catalogued_or_has_an_exclusion` without networking.

Three mechanical sweeps, run after M22 found Primary Acuity modelled as an
unconditional +350%/+350%. Each compares `data/mods/` against a source that
did not write it:

1. **Values vs DE's card.** `levelStats[last].stats` in the committed export is
   the exact line DE prints at max rank. Compared unit-aware (percent kinds as
   percentages, faction `xN.N` as `N-1`, metres and flat counts on their own
   terms) against each effect's `rankMax`: **161 mods with percentage effects,
   0 disagreements**.
2. **Conditions vs the card's own words.** If the card says "Weak Point" or
   "when Aiming", the model must carry the matching condition. This is the one
   that catches the Acuity class of bug, so it is now a TEST rather than a
   script — `a_condition_on_the_card_is_a_condition_in_the_model`, verified to
   fail on the bug it was written for. The three mods it flags by hand are
   indirect-only payloads (movement speed, accuracy, double jump), which the
   test exempts because the condition cannot change a number this calculator
   produces.
3. **Pool vs `compatName`.** Every mod filed under `data/mods/<class>/` checked
   against the export's own compatibility field: **0 misfiled**.

Equippability beyond the pool (a mod a weapon may not take even though the
pool offers it) is `excludes_weapon` / `requires_weapon`, and the export does
not carry those tags — they come from the wiki page, one mod at a time.

### The WEAPON-EXCLUSIVE sweep

A mod that fits ONE weapon is invisible to every sweep above: the pools are
built from what `data/mods/` holds, so a mod nobody transcribed is one the
builder cannot offer and nothing notices. The Dread's Unseen Dread and the
Latron's Double Tap sat missing that way until someone read a wiki page.

`scripts/survey_weapon_mods.py` joins the export's `compatName` against our
weapon names and writes `data/surveys/weapon_exclusive_mods.yaml`, read by one
test (`the_weapon_exclusive_mods_we_still_owe_only_goes_down`) and nothing else.
Generic class tags belong to `survey_pool_mods.py` and are removed before this
join; otherwise a tag such as `Rifle` also matches a weapon named Flux Rifle.
The generated survey header owns the current carried, excluded and missing
counts.

The useful part is what the join does NOT answer. `compatName` says a mod for
this weapon exists in the game's files; it does not say a player may equip it in
the mission we simulate. A refused row carries its reason in the survey:

- **PvP.** A page that says *"Conclave-exclusive"* is refused; a `/PvPMods/`
  internal path alone is not evidence, because dual-purpose cards such as
  Double Tap are legal in PvE.
- **UNRELEASED.** An export record without a released wiki entry is recorded
  rather than offered to a player who cannot own it.

An exclusion costs a written reason, asserted by the same test — otherwise the
cheapest way to close a ratchet is to declare everything out of scope.

### The POOL-TAG sweep, and the pool that was a name and nothing else

The sibling of the sweep above, and the half it never covered. That one joins
`compatName` against WEAPON NAMES, which finds the mod written for one gun.
This one joins it against the **POOL TAGS** — `PRIMARY`, `Rifle`, `Assault
Rifle`, `Bow`, `Sniper`, `Shotgun`, `Pistol`, `Archgun` — which is where the
other five hundred live.

The failure mode is invisible in a way a missing mod is not: **a pool a weapon
DECLARES and no directory holds resolves to an empty list, with no error
anywhere.** A bow carrying `mod_pools: [primary, rifle, bow]` with no
`data/mods/bow/` cannot reach Split Flights, the only multishot mod a bow can
hold; a sniper carrying `[primary, rifle]` and no `sniper` cannot reach either
Chamber. No sweep that asks about the mods we HAVE can see it, which is why this
one works from the ROSTER.

`scripts/survey_pool_mods.py` writes `data/surveys/pool_mods.yaml`, read by
`the_pool_mods_we_still_owe_only_goes_down` and nothing else. 461 rows;
the ratchet opened at **29 owed**, which is a work list rather than a defect.

Two things it does that the weapon sweep does not:

- **The pool set comes from the ROSTER.** Every distinct tag in every weapon's
  `mod_pools:` must be a value of the script's `POOL_TAG` map, and the script
  REFUSES to run when one is not. That is the check that catches the next `bow`
  on the day somebody writes the tag down rather than months later.
- **Exclusions are RULES, not rows.** The weapon sweep keeps a per-`uniqueName`
  table because its refusals are one-offs with individual arguments; here they
  are whole families of DE's own bookkeeping — riven placeholders
  (`/Randomized/`), flawed variants (`/Beginner/`, `/Intermediate/` under a name
  already carried), export duplicates (`/Expert/` under a name already carried,
  where the real Primed mod has its own `uniqueName`), and Conclave-only mods.
  145 rows are excluded by four rules instead of 145 sentences.

The test carries one assertion that is not about the survey at all and is what
would have caught the original bug: **every pool a weapon claims holds at least
one mod.** Verified to bite — moving `data/mods/bow/` aside fails it with
`cernos_prime: mod pool `bow` is empty`.

### Re-reading the numbers back — `scripts/audit_weapon_stats.py`

Every guard in the repo checks a SHAPE: that a burst declares its count, that a
falloff spans, that a range page was opened. **A field transcribed into the
wrong slot satisfies all of them.** This tool asks the other question — does the
number in the yaml equal the number in the wiki's own weapon module? — and it is
the only one that does.

**AN AoE ATTACK KEEPS ITS INNATE PUNCH THROUGH.** `build::loadout::resolve`
gates only the MODS on the attack's shape and always keeps the innate metres,
so an entry never zeroes a punch through the wiki publishes.

**How an entry is matched to its attack.** A module row holds several attacks
and an entry carries ONE without recording which, so the match is by VALUE: the
candidates are the attacks whose damage vector is the entry's, and among them
the one that also agrees on crit, status, fire rate and multishot wins. The
Kohm's Single Pellet and Fully Spooled rows share their damage and differ in
everything else, and the entry deliberately carries the spooled one.

**PRIMARY AND SECONDARY ONLY, and that is the point.** An Arch-Gun's page has
TWO stat columns and the roster ships the ATMOSPHERE one; the module's row is
the ARCHWING column, so every Arch-Gun would report a disagreement and every one
of them would be us being right. A checker that cannot tell the columns apart
must not pretend to check them.

**Deliberate divergences are a TABLE with reasons** (`EXPECTED`), not a silent
pass: infinite punch through written as 999, the Ballistica Prime's magazine
counted in shots, the Tenet Plinx alt-fire's damage being its magazine times its
per-round figure. A new disagreement stands out instead of being lost among the
known ones.

It needs `private/scripts/wiki_weapons.py` and therefore does not run in CI.

### The catalogs, read from the SOURCE — `scripts/audit_condition_overload.py`

**CHECK A NEW WEAPON AGAINST THE WIKI PAGE, NEVER AGAINST docs/CATALOGS.md.**
Our transcription carries only rows the roster already has, so asking it whether
a NEW weapon has a row can only ever answer no. This tool reads the page.

`the_only_condition_overload_anomalies_are_the_ones_the_catalog_names` is the
CI-side guard and protects a different thing — that OUR data does not drift from
OUR list. Only this tool can see the wiki GAIN a row.

**IT REPORTS AN ATTACK NAME IT CANNOT PLACE** instead of passing over it. The
catalog names an attack the way that WEAPON's page does ("Projectile Impact",
"Direct Hit", "Lock-On Mode", "Reload From Empty Impact"), so a short list of
attack names skips rows in silence: a narrow vocabulary does not fail, it
under-reports.

Primary Compression has the same shape — an attack the published table names
and the roster leaves undeclared pays the arcane nothing at all — and is checked
by `the_roster_reproduces_primary_compressions_published_column`, which
re-derives the wiki's own Max Damage Bonus column from each entry's radius.

### The join key itself

Everything above joins our data to the export by `internal_name` ==
`uniqueName`, never by display name. So the join key is the one field whose
being WRONG produces no error anywhere: a key that resolves to nothing does not
fail a sweep, it MISSES one — and a miss is indistinguishable from a weapon
nobody has cross-checked. "Cross-checked, 0 disagreements" is exactly what a
comparison that never ran reports.

`scripts/survey_internal_names.py` writes `data/surveys/internal_names.yaml`
(one row per entry that STATES a key — a form inherits its weapon's and
states none), read by `every_internal_name_resolves_in_the_export` and nothing
else. Both halves refuse independently: the script will not record a key that
joins to nothing, and the test fails when an entry states a key the survey does
not hold. Verified to bite — a key one path segment short (the Hema's
`/LongGuns/`) fails the test naming the weapon and both paths, and makes the script exit non-zero
rather than write. Beast claw entries absent from the Public Export resolve
against the exact internal paths recorded in `data/weapons/beast_claws/`.

### Melee, firing cadence and companions

- **Melee**: `data/melee/actions.yaml` stores shared melee attack timelines;
  weapon-specific stats, follow-through, combo duration and charge live on
  each weapon entry. Companion melee and assembled Zaws keep separate rules
  (`docs/ZAW.md`, `docs/COMPANION_WEAPONS.md`).
- **Firing cadence and speed guards**: ordinary automatic firing uses
  `1 / effective_fire_rate`; semi-auto cadence floors at `0.1 s` where
  configured; reload speed floors at `0.01`, generic charge speed at `0.1`,
  and projectile initial speed at `0.1 × base` (`docs/MECHANICS.md`).
- **Beast claws, Postures and Swipe**: claw base stats, family interval
  estimates, Posture effects (`data/mods/beast_claws/`) and Swipe range/target
  caps (`data/mods/beast_claws/swipe.yaml`) follow `docs/MECHANICS.md` and
  `docs/UNMODELLED.md`.
- **Companion bodies and modular parts**: base attributes, innate polarities
  and modular part modifiers live in `data/companions/` and
  `data/companion_parts.yaml`, cross-checked against `Module:Companions/data`
  and DE Public Export (`docs/COMPANION_WEAPONS.md`).

## Equippability: the wiki module is the only structured source

A mod's `excludes_weapon` mirrors DE's own incompatibility tags. DE's Public
Export does NOT carry them — it has `compatName` (which pool) and nothing
about what a mod refuses. The wiki's **`Module:Mods/data`** does, as
`IncompatibilityTags`, the same list the mod infobox prints:

    curl "https://wiki.warframe.com/index.php?title=Module:Mods/data&action=raw"

157 entries in it carry tags; 13 of those are mods we have, and after this
pass all 13 match our files exactly. Eleven were missing before it
(`power_weapon` on Aerial Ace, Argon Scope, Bladed Rounds, Catalyzer Link,
Galvanized Scope/Crosshairs, Hydraulic Crosshairs, Sharpened Bullets, Eject
Magazine; `modular_gun` on Semi-Rifle Cannonade; `sentinel_mod`/`singleshot`
on Synth Charge). **A PATCH NOTE BEATS THE MODULE'S TAG**: Techrot Encore
re-enabled the Acolyte, Amalgam and melee combo cards on Exalted weapons, so
those files carry no `power_weapon` (`data/notes.yaml`
`exalted_mods_reenabled`).

**A fetched PROSE summary is not a source.** Primary Acuity briefly carried
`excludes_weapon: [sentinel_weapon, power_weapon]` on the strength of a
page-summary that read "cannot be equipped on sentinel or companion weapons".
The page's own wikitext says nothing of the kind and the module gives the mod
no tags at all. Both structured sources agreed and the sentence was invented.
Use the module, or the raw `action=raw` wikitext — never a summary of either.

## Enemies: art, and the Acolytes' three-way stat conflict

Enemy portraits are **not** in `data/assets.yaml`. That file resolves ids
through DE's Public Export, which has no enemies at all. The file name therefore
lives in the enemy's own
YAML as `image:`, wiki-hosted, exactly like an evolution's `icon:` —
`scripts/fetch_images.py` pulls both through `Special:FilePath` and
`build_site_app.py` refuses to build without them.

### The Acolytes

Six units — Angst, Malice, Mania, Misery, Torment, Violence — with ONE
defensive statline. Two sources, two answers:

| source | health | shield | armor |
|---|---|---|---|
| wiki `Module:Enemies/data/stalker` (post-U40) | 2500 | 1500 | 50 |
| DE's own U40 note ("Base Health: 5,500 (was 550)") | 5500 | 2500 | — |

We take the **wiki module**, which reads the `…/StrikerAcolyteAgent` record —
the object the game spawns — and the other one is explainable:

- DE's note is the patch-note figure; the wiki editor entered 2500/1500 in
  the same revision that carried the U40 changes (rev 2731762, health
  550→2500, shield 200→1500), i.e. after seeing both.

Unresolved until measured in-game. Recorded so a measurement can settle it.

**Impact stacks: 6, not 3.** The EN Acolytes page says any status caps at 4
"with the exception of Impact which can stack up to 3 times". It is the ONLY
page on the wiki that says 3 — `insource:"which can stack up to 6 times"`
hits Bosses, Adversary System, Kuva Lich, Sisters of Parvos, Void Angel,
Necramech and Technocyte Coda, and DE's own U27.3 note (the origin of the
rule, extended to the Acolytes in U29.5.4) reads 6.
Since the ordinary Impact cap is 5, the exception is inert either way — what
bites is the 4 on everything else.

**Damage attenuation is NOT set.** The Acolytes keep it after U40.0.2, but DE
publishes no MDPI/MDPS constants and we have measured none, so inventing a
fraction would be a faithful-looking guess. The files instead declare
`unmodeled: [damage attenuation]`, which the target card prints — a gap the
reader can see is a limitation; a gap they cannot is a wrong number.

## The faction vulnerability column, checked cell by cell

`data/factions/damage_modifiers.yaml` was transcribed by hand from the wiki's
**`Damage/Overview_Table`**. It has now been machine-compared against that
page's wikitext, every faction × every damage type:

    15 wiki columns, 0 mismatched

The table's 15 columns are Tenno, Grineer, Kuva Grineer, Corpus, Corpus
Amalgam, Infested, Infested Deimos, Orokin, Sentient, Narmer, The Murmur,
Zariman, Scaldra, Techrot, Anarchs — and our file holds exactly those, with
the same values. (Beware the parse: the first data row carries a `rowspan`
grouping cell, and a reader that mistakes the `|-` separator for a cell drops
the whole **Impact** row and reports four false mismatches.)

### `FactionDamageOverride` is the wiki's field, not ours

Worth stating because it looks like a wfsim invention. It is in the enemy
module's published schema (`Module:Enemies/data/doc`):

> `FactionDamageOverride` — optional String — "Override for enemies with
> different **faction resistance value** instead of that usually matches their
> faction."

34 module entries carry one (Zariman ×12, Grineer ×5, The Murmur ×2, Corpus
×1; a further 6 hold a pasted InternalName and are wiki typos). Thrax
Centurion's entry reads `Faction = "Unknown"` with
`FactionDamageOverride = "Zariman"` verbatim, which is where our file's pair
comes from.

The schema's wording is also the RULE: it overrides the *resistance value*,
nothing else. So the two faction systems key differently on purpose — Bane
follows `Faction`, the column follows `FactionDamageOverride ?? Faction` — and
a Thrax matches no faction mod while still taking Void ×1.5. It is equally
available to a custom enemy: the field is data, and a hand-made target can set
it to borrow any column in the table.

### Faction values with no column

The enemy modules use 18 distinct `Faction` values; the damage table publishes
15 columns. `Stalker` (the Acolytes), `Unknown` (Thrax), `Duviri`, `Neutral`,
`Objects`, `Predator`, `Prey` and `?` have none.

**That is not a gap — it is the answer.** The fifteen are the whole system, so
a faction the table leaves out is a unit the game gives no vulnerability or
resistance to, and it takes every damage type as written.
`data::factions::column()` returns the neutral column for an unlisted key
rather than reporting an error, and the file holds exactly the fifteen — no
hand-added neutral rows, with a test locking the set so "everything else is
neutral" cannot quietly come to mean "we lost a
column".

## Riven config multiplier: which published table

Every POSITIVE stat on a riven is scaled by a multiplier that depends on the
card's SHAPE — how many bonuses, and whether it carries a malus. Three published
tables disagree and only one survives checking.

| shape | wiki (ours) | riven-mirror |
|---|---|---|
| 2 bonuses | 0.99 | 1.0 |
| 3 bonuses | 0.75 | 0.755 |
| 2 + malus | 1.2375 | 1.243 |
| 3 + malus | 0.9375 | 0.942 |
| malus, 2 + malus | -0.495 | -0.5 |
| malus, 3 + malus | -0.75 | -0.755 |

**We take the wiki's, as the only set verified from a primary source and the
only one INTERNALLY CONSISTENT**: 1.2375 is exactly `0.99 x 1.25` and 0.9375
exactly `0.75 x 1.25`, so a malus pays the bonuses 25% in both rows. A typo does
not propagate like that. riven-mirror's (MIT, read from `toUpLevel` /
`toNegaUpLevel` in `src/warframe/rivenmod.ts`) is where the community's "1.0"
claim comes from and does not hold together: `1.243/1.0 = 1.243` against
`0.942/0.755 = 1.2477`. It looks like a rounding of a consistent set; the wiki's
does not.

TAKING 1.0 ON THE ARGUMENT THAT `base x 90` LANDS ON ROUND NUMBERS (165 / 150 /
120 / 90) IS WRONG: the wiki publishes its own base-value column and it IS
`base x 90` — Damage 165%, Critical Chance 149.99%, Fire Rate 60.03%, matching
DE's export to four figures including the ugly ones. Those numbers are the BASE,
reached before any config multiplier, so their roundness says nothing about it.
What remains is a 1% uncertainty on two-bonus rivens, and one in-game riven with
a known roll settles it.

## Riven pools: evidence decides a physical stat, the rules the rest

### Client restrictions and observed cards

The editor, card validator and optimizer read the same family exclusions.
A family shares cards across its variants. A documented card or family survey
verdict in `exceptions.yaml` or `physical.yaml` takes precedence over a
client prediction. The raw market counts in `pools.yaml` check the result.

`scripts/import_riven_restrictions.py <report-directory>` joins the hidden
panel and roll report to the catalog by `internal_name`. It writes
`data/rivens/restrictions.yaml`. The archetype supplies the positive and
curse roles, sentinel and Grimoire restrictions, and projectile compatibility
tags. The selected direct projectile or first behavior supplies AttackData.
Its Type passes directly. Only a physical Type admits extra physical labels,
with a strict float32 weight threshold above half the largest weight.
New-format absolute amounts do not supply those weights.

A family admits a stat if any member passes. A client exclusion requires
every member to have a resolved negative result. Missing members, unresolved
physical types and provisional weight histories keep the stat available with
an uncertainty mark. Families outside the atlas use the weapon-stat fallback
in `pools.rs`. The client reconstruction predicts eligibility. Server draw
weights, line correlations and installed projectile dispatch remain open.

Under unit common scale the replay gives positive factors 0.66, 0.825, 0.50
and 0.625 for 2+0, 2+1, 3+0 and 3+1. Curse factors are −0.33 and −0.50.
All six have the same 1.5 ratio to WFSim’s calibrated shape factors.
The replay leaves rank and the common live scale outside its arithmetic.

The identified title combines the weapon family with the positive line roots.
Descending roll order selects the first prefix, optional middle prefix and
final suffix. The curse contributes no fragment. Equal roll coordinates use
ascending unsigned client tags. For hand-entered cards without these tags the
editor marks tied titles as approximate and uses stable catalog order.
The English and Chinese identified templates both use a space after the
weapon and a hyphen before the middle prefix.

The physical survey asks the market one (family, stat, sign) at a time and
trusts a POSITIVE listing only when its generated name carries the stat's
syllable. Even that is not proof alone — a card filed under the wrong weapon
passes it — so two verified listings count only above the noise floor. A
NEGATIVE stat never reaches the name, so every count is set against the family's
own scale (its Damage and Critical Chance listings): `rolls` at a rolling stat's
rate, `never` at the noise floor of a market deep enough for absence to mean
something. Intermediate counts supply no family override.

One (family, stat) may appear in only one of the two evidence files
(`no_riven_fact_is_stated_in_both_evidence_files`): a card sent in for a pair
the survey has an answer for moves the pair into `exceptions.yaml`.

**THE RAW COUNT IS A CHECK, NOT A SOURCE.** When `pools.yaml` outranked the
derivation, a re-run of the scrape came back *"nothing rolls anything"* for every
family, wrote itself to disk, and was caught only because two unrelated tests
happened to fail. Now `the_survey_still_agrees_with_the_rules` fails, naming the
family and the stat, and `a_survey_that_refuses_everything_is_a_broken_scrape`
catches that specific failure before anyone reads a number off it.

---

## A mod pool a weapon claims must hold something

**A MOD POOL A WEAPON CLAIMS MUST HOLD SOMETHING.** DE tags a mod PRIMARY,
Rifle, or narrower — Assault Rifle, Bow, Sniper — and a weapon draws every tag
that applies to it, which is why `mod_pools:` is a LIST. A pool a weapon

DECLARES and no `data/mods/<pool>/` holds resolves to an empty list, with no
error anywhere. `scripts/survey_pool_mods.py` works from the ROSTER: every tag
any weapon claims must map to an export `compatName`, and the script REFUSES
to run when one does not. Its `data/surveys/pool_mods.yaml` is read by a
ratchet test that also asserts, per weapon, that each claimed pool holds at
least one mod. It is the sibling of `survey_weapon_mods.py`, which joins the
same field against WEAPON NAMES. Adding a mod starts there: run the survey,
take a row, transcribe it from the WIKI, lower the ceiling.
