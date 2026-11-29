# Companion weapons — legal carriers

A weapon's legal carrier set bounds its wielder. A prototype derives from
that set: first determine every eligible model and variant, then select the
lowest eligible attributes within the chosen scope. A weapon's acquisition
source does not establish its equipment restriction. Weapons with the same
carrier set can share a prototype; the weapon name alone does not require
another prototype.

Carrier eligibility and host mod eligibility are separate checks. Narrowing a
weapon to one eligible host also narrows the host's mod pool. A prototype must
state its carrier scope and the sources of its attributes; a pooled mod list
does not grant every carrier every model's exclusive precepts.

`data/companion_scopes.yaml` is the executable carrier authority. The host
picker, body panel and shared fight parser apply it. Concrete body and assembly
resolution is described in [WARFRAMES.md](WARFRAMES.md#companions).
Hound bodies and parts are modelled; the three Hound weapons have no combat
entries yet and are shown as unavailable on their compatible bodies.

## Robotic weapons

The general ranged set has **19 weapons**. Every one can be carried by all
17 Sentinel variants and every MOA model/component configuration. Hounds and
Beasts cannot carry them. Their default wielder is the Sentinel Prototype;
the MOA Prototype and concrete eligible bodies remain selectable.

| Weapon | Eligible carriers |
| --- | --- |
| Artax | Sentinels and MOAs |
| Burst Laser | Sentinels and MOAs |
| Burst Laser Prime | Sentinels and MOAs |
| Cryotra | Sentinels and MOAs |
| Deth Machine Rifle | Sentinels and MOAs |
| Deth Machine Rifle Prime | Sentinels and MOAs |
| Helstrum | Sentinels and MOAs |
| Laser Rifle | Sentinels and MOAs |
| Multron | Sentinels and MOAs |
| Prime Laser Rifle | Sentinels and MOAs |
| Prisma Burst Laser | Sentinels and MOAs |
| Stinger | Sentinels and MOAs |
| Sweeper | Sentinels and MOAs |
| Sweeper Prime | Sentinels and MOAs |
| Tazicor | Sentinels and MOAs |
| Verglas | Sentinels and MOAs |
| Verglas Prime | Sentinels and MOAs |
| Vulcax | Sentinels and MOAs |
| Vulklok | Sentinels and MOAs |

The Sentinel set is Carrier, Carrier Prime, Dethcube, Dethcube Prime, Diriga,
Djinn, Helios, Helios Prime, Nautilus, Nautilus Prime, Oxylus, Shade,
Prisma Shade, Shade Prime, Taxon, Wyrm and Wyrm Prime. The MOA models are
Lambeo, Oloro, Para and Nychus; the model that awards a precept does not limit
that precept to that model.

The remaining **five robotic weapons** have narrower scopes:

| Weapon | Eligible carriers | Equipment boundary |
| --- | --- | --- |
| Deconstructor | Helios and Helios Prime | No other Sentinel or MOA; no Hound |
| Deconstructor Prime | Helios and Helios Prime | Prime weapon does not require Prime host |
| Akaten | Every Hound model/configuration | Hec awards it; other Hounds can equip it |
| Batoten | Every Hound model/configuration | Dorma awards it; other Hounds can equip it |
| Lacerten | Every Hound model/configuration | Bhaira awards it; other Hounds can equip it |

Both Deconstructors therefore share the Helios carrier scope. A lowest-stat
representative must be selected inside that pair, rather than from unrelated
Sentinels or MOAs. All three Hound weapons share one Hound scope, including
component variation, and default to the Hound Prototype. They are absent from
the weapon roster; the other 21 robotic weapons are present.

Sources: [Sentinel](https://wiki.warframe.com/w/Sentinel),
[MOA](https://wiki.warframe.com/w/MOA_(Companion)),
[Deconstructor Prime](https://wiki.warframe.com/w/Deconstructor_Prime),
[Hound](https://wiki.warframe.com/w/Hound_(Companion)).
DE's [Update 30.5](https://www.warframe.com/en/patch-notes/pc/30-5-0)
documents the Hound acquisition models; acquisition is distinct from the
equipment scope.

## Beast claws

Each of the **17 claw weapons** is fixed to its named breed or Venari variant.
It is not interchangeable across other breeds in the same family. A scope
includes the eligible instances of that breed, including its permitted
variation, rather than one player-owned pet.

| Weapon | Eligible carrier scope | Client weapon record basename |
| --- | --- | --- |
| Adarza Claws | Adarza Kavat | `AdarzaPetWeapon` |
| Chesa Claws | Chesa Kubrow | `ChesaPetWeapon` |
| Crescent Claws | Crescent Vulpaphyla | `CrescentVulpaphylaPetWeapon` |
| Helminth Claws | Helminth Charger | `HelminthPetWeapon` |
| Huras Claws | Huras Kubrow | `HurasPetWeapon` |
| Medjay Claws | Medjay Predasite | `MedjayPredasitePetWeapon` |
| Panzer Claws | Panzer Vulpaphyla | `PanzerVulpaphylaPetWeapon` |
| Pharaoh Claws | Pharaoh Predasite | `PharaohPredasitePetWeapon` |
| Raksa Claws | Raksa Kubrow | `RaksaPetWeapon` |
| Sahasa Claws | Sahasa Kubrow | `SahasaPetWeapon` |
| Sly Claws | Sly Vulpaphyla | `SlyVulpaphylaPetWeapon` |
| Smeeta Claws | Smeeta Kavat | `SmeetaPetWeapon` |
| Sunika Claws | Sunika Kubrow | `SunikaPetWeapon` |
| Vasca Claws | Vasca Kavat | `VascaPetWeapon` |
| Venari Claws | Venari summoned by Khora | `VenariPetWeapon` |
| Venari Prime Claws | Venari Prime summoned by Khora Prime | `VenariPrimePetWeapon` |
| Vizier Claws | Vizier Predasite | `VizierPredasitePetWeapon` |

All weapon records in this table live under
`/Lotus/Types/Friendly/Pets/BeastWeapons/`. Each corresponding body suit fixes
that exact path in `SpecialSlotItem.SPECIAL_B_SLOT.ItemType`. Venari Prime's
weapon inherits from Venari's weapon, but the two bodies bind different paths;
inheritance does not allow either body to exchange its claws for the other's.

Sources: DE's [Update 37](https://www.warframe.com/en/patch-notes/pc/37-0-0),
DE Public Export, and [Claws (Beast)](https://wiki.warframe.com/w/Claws_(Beast)).

## Compatibility and prototype boundary

Public Export supplies identities for the 24 robotic weapons and 34 body suits,
joined by `uniqueName`. Sentinel and MOA exclusions forbid Hound weapons; only
Helios and Helios Prime allow Deconstructor / Deconstructor Prime. Hound bodies
exclude ranged robotic families and allow all three Hound weapon variants.

## Derived prototypes

There are three companion Prototypes: Sentinel, MOA and Hound. Their base attributes are fixed to each scope's
unmodded rank-30/gilded minima, with no assembly or gilding choices. Body mods
scale the fixed base.

| Prototype | Scope | Health | Shield | Armor |
| --- | --- | ---: | ---: | ---: |
| Sentinel | All 17 Sentinel variants; general ranged default | 450 | 130 | 80 |
| Prototype MOA | All 640 MOA assemblies | 367.5 | 315 | 350 |
| Prototype Hound | All 81 Hound assemblies | 315 | 315 | 315 |

Helios is not a Prototype. Both Deconstructors default to ordinary Helios
(560 health, 250 shield, 80 armor); their picker contains only Helios and Helios
Prime. Fixed breeds with invariant base attributes use the actual breed directly. Modular
Vulpaphyla and Predasite bodies retain their own part selectors; their parts
change polarity and unsupported resistance rules, not these three base stats.
Prototypes expose only mods compatible with every represented body, so the
Sentinel prototype cannot equip an individual Sentinel's exclusive precept.

Companion body stats, artifact slots and modular part modifiers live in
`data/companions/` and `data/companion_parts.yaml`. Component formulas
distinguish MOA base modifications from Hound additive bracket bonuses. No
attack timing or AI behavior follows from these body attributes.
