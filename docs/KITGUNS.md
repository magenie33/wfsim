# Kitguns — a chamber in a slot is a weapon, and its parts are data

A Kitgun has no published stat line. It has a **chamber**, a **grip** and a
**loader**, and a composition rule that turns the three into one — exact, and
published by the wiki for all 1,200 assemblies through `Module:Modular`.
`data/kitguns/README.md` is the rule and the parts; this is the design.

## THE PARTS ARE DATA AND THE COMPOSITION IS PUBLISHED

`Module:Modular/data` is a structured Lua table, so a Kitgun costs part records
and one rule rather than 1,200 transcriptions:

| part | count | what it carries |
| --- | --- | --- |
| Chamber | 6 × 2 slots = 12 | crit, status, accuracy, ammo, spread, trigger, shot type, falloff, forced procs, multishot — plus a **damage table per GRIP**, a **fire-rate table per GRIP**, a **range table per GRIP** on a beam, a **charge table per GRIP** on Tombfinger's primary, and a **magazine table per SIZE CLASS** |
| Grip | 10 (5 primary, 5 secondary) | which SLOT the weapon is, and `Recoil` |
| Loader | 20 | three additive deltas, a magazine size class, a reload |

## THE SLOT IS THE WEAPON, NOT THE ASSEMBLY

DE's module has `KitgunPrimary` and `KitgunSecondary` as two blocks, and the
difference reaches the damage TYPE (a secondary Gaze deals Puncture + Radiation,
a primary Gaze Radiation alone). So the roster holds one entry per (chamber,
slot) — `gaze_primary`, `gaze_secondary` — each stating its own `mod_pools`.
Each entry's page offers only its own grips and loaders. Search and the fight
roster list both entries, with the slot in the name; choosing the other slot
uses ordinary weapon navigation. The address, module tabs and jump menu keep
the selected weapon and its build.

The two weapons share the chamber's wiki page, mastery track and riven family.
Their routes use the full ids, `/weapons/<chamber>_primary` and
`/weapons/<chamber>_secondary`. The old `/weapons/<Chamber>` route remains an
alias for the primary entry. A chamber has ONE riven, which fits
either slot and rolls the pistol pool (`riven_class: pistol` on the primary,
`data/notes.yaml` `kitgun_riven_is_the_chambers`), and both slots state the one
disposition every riven reads, 1.2.

## THE ASSEMBLY IS A BUILD AXIS

A build carries `{grip, loader}` (the chamber is the entry). The builder binds
one pair, the optimizer and the ranked picker bind the set, a board row carries
its parts so two assemblies are two rows, and a share link carries them inline.
A request naming no parts is fought with `data::weapons::kitguns::default_assembly` — the
grip nearest the chamber's own `base` preview and the first loader that changes
nothing — never with the preview itself, which no player can build.

Chamber and loader status values price the whole shot. Assembly adds the
loader delta, then divides by the chamber's native multishot before publishing
the per-projectile status chance. M132 confirms that secondary Vermisplicer's
39% shot budget is 7.8% per tendril. Additional multishot does not change this
denominator. `import_kitgun_status.py` binds every chamber's native count and
every loader's beam status override; compiled checks cover all beam assemblies.

## WHAT THE MODULE LEAVES OUT

It marks a chamber `AOE` and publishes no radius and no radial damage; it names
no chain; it misses guaranteed procs a page states. All of that is read off the
chamber's own page, as for any weapon:

| chamber | primary | secondary |
| --- | --- | --- |
| Catchmoon | wide projectile, infinite body punch through, 42 m, no head | the same, 20 m, semi-auto |
| Gaze | 8 ticks/s, 2.2 m endpoint sphere excluding the direct victim | beam chaining twice at 0.2^n, 1 m punch through |
| Rattleguts | plain hit-scan auto | plain hit-scan auto |
| Sporelacer | Impact sac, 2.1 m Toxin explosion, bounces | Impact sac, 4.7 m Toxin explosion, three bomblets |
| Tombfinger | charged; quick and charged explosions per grip | 43 contact and 41 radial, each plus the grip delta, reverse blast |
| Vermisplicer | 8 ticks/s, nearest three within 7 m at 0.75ⁿ | five locking beams, 1 m free-aim punch through |

An explosion is `blast:` on the chamber — ADDED (its own per-grip table) or
CARVED (a share of the shot's own damage type). A beam's sphere and chain are
the entry's `beam:` block, because they are geometry rather than damage.

Primary beam reach follows the grip directly. The endpoint sphere has
uniform damage. For fractional grip changes the packet amount rounds the
delta with `floor(delta + 0.5)` and retains the unrounded channel proportions.
Tombfinger applies the full grip change to both parts. The quick direct
packet splits it across Impact, Puncture and Radiation (21, 19, 18).
The charged packet splits it across Impact and Radiation (40, 18).

## THE EXCLUSIVE ARCANES

A Kitgun seats one **Pax** or **Residual** arcane beside its ordinary one, in a
seat of its own:

| arcane | here |
| --- | --- |
| **Pax Charge** | modelled — the magazine becomes a battery at the chamber's own rate (`recharge_per_second`), the delay is the loader's reload |
| **Pax Seeker** | 1–4 independent bolts on a headshot kill, including headshot Electricity and Gas ticks |
| **Pax Bolt**, **Pax Soar** | admitted — the Warframe layer and handling |
| **Residual Boils / Malodor / Shock / Viremia** | 20% on a Kitgun kill, up to two active fields across both slots |

[Pax Seeker](https://wiki.warframe.com/w/Pax_Seeker) uses the Q95
`kitgun_chamber_grip_table` for secondary chambers. Projectile bolts scale
the static direct amount (57 for Sporelacer, 43 for Tombfinger, 256 for
Catchmoon). Beam and hitscan bolts scale the direct amount including the
rounded grip delta. Vermisplicer uses five iterations of base 16. Both
paths add the rounded grip delta once after scaling. The coefficient is
two except for Catchmoon and Sporelacer, which ignore headshot bonuses.

Q95 HeadshotKillGuidedProj distributes bolts in live roster order within
20 m. The spawn point is 1.5 m above the head. Each bolt flies at 10 m/s
with 0.2 s unguided, a 0.1 s steering transition, a 320°/s turn limit,
a 2 m arrival radius and a lifetime drawn from 1.3–2.7 s.

Q95 ResidualTrigger.lua gives Shock one Electricity strike per two seconds
in 10 m. The initial candidate does not update the best distance, so a
second candidate displaces it. Boils places pods within 9 m every three
seconds starting at placement. Mature pods detonate near a live target or
at expiry. Both roll 20% status. Malodor deals 40 Cold per second at 20%
status and Viremia deals 10–40 Toxin per second at 0%, each within 9 m.

In 3D, Q83 BehaviorOverrides and W3D UpdateEndpoint select up to five
Vermisplicer targets in a 50° cone. The five children wrap across the
locked bodies, with one acquisition tick before damage. Locked beams use
torso attachments. Free aim uses the beam trace. Tombfinger keeps its
direct recipient and tests other blast recipients against the impact
plane facing the shooter. See [Vermisplicer](https://wiki.warframe.com/w/Vermisplicer)
and [Tombfinger](https://wiki.warframe.com/w/Tombfinger).

## Secondary grip and loader rules

Tombfinger splits the grip delta equally across its three contact channels
and adds the full delta to radial Radiation. Ulnaris deals 51 plus 49.
Catchmoon loses damage linearly from 8 to 16 m with a flat floor of 10
before upgrades. Sporelacer adds the loader delta to 3× on contact and blast.
Its three children retain 0% critical chance and a 1× multiplier.
Rattleguts holds 67 rounds with a high-capacity class I loader.
