# wfsim data

Versioned game data — the "database". Data is **normalized** so anything reusable
is defined once and referenced by `id`, never inlined/duplicated. Terminology
follows [`../docs/GLOSSARY.md`](../docs/GLOSSARY.md); how to fetch data in bulk
from the wiki's structured modules is in
[`../docs/DATA_SOURCES.md`](../docs/DATA_SOURCES.md).

**Rights.** What this tree holds is **facts**, re-expressed in WFSim's own
schema — no wiki page, prose or media is reproduced here. The WARFRAME Wiki is
where most of those facts are checked, and it is credited accordingly; it
declares its own content **CC BY-NC-SA 3.0**. That, and the terms covering the
measurements, engine outputs and game art beside this tree, is set out in
[`../LICENSE-DATA.md`](../LICENSE-DATA.md).

## Reference graph

```
item  ──references──▶  perk (trigger + grants)
(weapon / arcane / mod)   (data/perks/, carries its granted effects inline)
```

- Modular weapons retain their parts on the `assembly` build axis. Kitguns
  use `kitguns/` and `{grip, loader}`; Zaws use `zaws/parts.yaml` and
  `{grip, link}`. Composition runs before the shared weapon panel
  ([Zaws](../docs/ZAW.md), [Kitguns](../docs/KITGUNS.md)).
- A perk carries its `grants` block inline; a separate buff table returns
  only if two perks ever grant the same effect.
- Melee stance and weapon inputs reference `melee/actions.yaml` by action tree
  and context. Its JSON-compatible YAML defines each shared action once while
  retaining geometry masks. See `docs/MELEE.md` §9.

## i18n: English is the source, translations are overlays

- ids are NEVER translated; every entity's own `name` field is the English
  source of truth. A locale is a DIRECTORY — `data/i18n/<locale>/` — whose
  yaml files are MERGED into one overlay (`engine::data::i18n`), and there is
  no English overlay at all:

  | file | written by | holds |
  |---|---|---|
  | `names.yaml` | a translator | `id → display name`, per entity table |
  | `ui.yaml` | a translator | `ui:` (keyed by the English source string) + `effect_phrases:` |
  | `descriptions.yaml` | **generated** | mod/arcane card text in DE's own words, one entry per rank |

  Two files may not fill the same table — a duplicate key is a hard error,
  not a last-one-wins.
- Overlays may be arbitrarily incomplete: a missing entry falls back to
  English in the UI. Partial translation is always a valid state.
- Referential integrity is machine-enforced (`engine::data::i18n` tests):
  every overlay key must be a real id — a translator's typo fails CI, so a
  translation PR can never break the app.
- **One source**: every localized name is DE's official client string via
  their Public Export (`python scripts/de_i18n.py check` joins our
  `internal_name` to their `uniqueName`; `de_i18n.py fill` bulk-seeds a
  section from it). A string the export cannot supply is read off the
  client, or left empty and listed (docs/DATA_SOURCES.md §"Chinese text").
- **A card is not a bag of terms.** Mod and arcane descriptions are NOT
  assembled by substituting terms into our English line — they are DE's own
  localized sentence, per rank, taken whole
  (`python scripts/de_i18n.py descriptions` → `descriptions.yaml`). Phrase
  substitution reaches "Fire Rate" → "射速" and stops there: the same card's
  "(x2 for Bows)" stayed English, where DE writes "（弓类武器效果加倍）". Two
  tests hold the generated file to our data — one entry per rank, and every
  number it states must be one we state too (allowing for DE's display
  rounding; ranks between the two we store are our interpolation, so only the
  endpoints are compared).
- `effect_phrases` remains, DEMOTED to the fallback: it translates what DE
  never wrote — our engine-generated effect lines, panel labels, and the
  entities their export cannot be joined to (Incarnon evolutions carry no
  `internal_name`, so all 31 are still on this path). `ui:` is keyed by the
  English source string. English needs no entries: the source is the fallback.

## Perks: define once, reference anywhere

A `perks:` entry is **either a bare id (a reference) or a full inline
definition** — both forms are valid, and **both register the perk in the
GLOBAL perk namespace**:

```yaml
# weapon_a.yaml — defines a one-off perk INLINE (no ceremony needed)
perks:
  - id: venom_burst
    trigger: kill
    grants: { ... }

# weapon_b.yaml — a later carrier just references the bare id,
# regardless of where the definition lives
perks:
  - venom_burst
```

The three rules:

1. **Define once, anywhere.** A perk's single definition may live in
   `perks/<id>.yaml` (the table) or inline in one item's `perks:` list.
   Resolution (`engine::data::weapons::perk`) searches the table first, then
   every item's inline definitions.
2. **Every other carrier writes the bare id.** Never a second copy — both
   Dual Toxocyst forms reference `frenzy` (a table perk).
3. **Ids are globally unique, machine-enforced** —
   `data::weapons::tests::perk_ids_are_globally_unique_across_table_and_inlines`
   fails the build on a duplicate (inline shadowing a table id, or the same
   id inlined twice), so a bare id is never ambiguous.

Moving a much-shared inline perk into `perks/<id>.yaml` is tidiness, not a
sharing requirement: it is a pure move — no referencing entry changes.

## Directories

Mod effects using structured upgrade entries store `UpgradeType`,
`OperationType`, `Value`, `FusionPowerStep` and `FusionPowerCurve`. Their
values are compiled at the requested rank in binary32. They cannot also declare
`rank0`, `rankMax` or `rank_values`. The loader derives description endpoints
from the same input; those display values are never calculation inputs.

| dir | holds | key fields |
|---|---|---|
| `perks/` | grantors (weapon passives; loaded by `engine::data::weapons::perks`) | `trigger`, `scope`, `duration_seconds`, `max_stacks`, `grants` (inline effect block) |
| `arcanes/` | arcane **items** | `rarity`, `max_rank`, `arcanes_to_max`, `drop_chance`, `perk` |
| `equipment_slots.yaml` | the arsenal slots, in home-page order (loaded by `engine::data::equipment_slots`) | `id`, `name` (the game's English), `holds`, `de_category` |
| `weapons/` | weapons, one directory per `slot` | **`slot`** + **`weapon_type`** (both REQUIRED; see [`../docs/GLOSSARY.md`](../docs/GLOSSARY.md) "Slot, weapon type and class"), **`form`** (REQUIRED — which form this entry is, from the closed vocabulary `base` / `charged` / `incarnon`; see [`../docs/GLOSSARY.md`](../docs/GLOSSARY.md) "FORMS"), `transform_group` (the entries that are forms of ONE weapon), `weakness_bonus` (native weapon/proxy normalization input, inherited by forms), `perks` (perk id list), `incarnon_evolutions` |
| `mods/` | mods | `polarity`, `base_drain`/`max_rank` (drain = base+rank), bucketed `effects` with `per_rank`, **`family` + `incompatible_with`** (variants of one mod are mutually exclusive - the wiki module's `Incompatible` field, machine-readable) |
| `debuffs/` | **debuffs** applied by procs — same shape as `buffs/`, scoped to the target (a proc is only the trigger; see BUFFS.md "Debuffs") | `applied_by.damage_type`, `duration_seconds`, `max_stacks`, `stack_overflow`, `per_stack_modifiers`, `modifier_caps/conditions`, `cc_effects`, `aliases`, `internal_name` |
| `attenuation.yaml` | Fixed post-critical damage attenuation profiles. An enemy binds its exact avatar with `attenuation.fixed_post_crit`. | `avatars` maps avatar to controller path; `controllers` supplies health fractions, absolute floors, level breakpoint, smoothing seconds and native pellet factor. |
| `enemies/` | enemies (loaded by `engine::data::enemies`; `custom/` holds synthetic test targets, `acolytes/` the six that share one statline) | `stats` (base values at `base_level`), `hit_proxies` (ordered base weakness and optional generic damage multiplier for Magnetic source selection), `body_parts` (multiplier / `is_head` / `crit_bonus`; aim weights are scenario-side), `faction` (the COMBAT one — what Bane answers to) + `scaling_faction` (the level curves), `can_be_eximus`, `mercy_eligible`, `status_stack_caps`, `attenuation`, `image` (wiki-hosted portrait — enemy art is NOT in `assets.yaml`, see [`../docs/DATA_SOURCES.md`](../docs/DATA_SOURCES.md)), `unmodeled` (gaps the target card prints), `faction_damage_override`, `synthetic`, raw `mechanics` |
| `i18n/` | one DIRECTORY per locale (`zh/`, files merged; loaded by `engine::data::i18n`, served at `/api/i18n`) | `id → name` maps (`weapons`, `enemies`, `damage_types`, `mods`, `arcanes`, `evolutions`, `auras`, `shards`, `warframe_mods`, `warframe_arcanes`, `warframe_abilities`), `ui` + `effect_phrases`, and the generated `mod_descriptions` / `arcane_descriptions` (DE's card text, one entry per rank) |
| `companions/` | concrete companion bodies and scoped prototypes (`engine::data::companions`) | `id`, `name`, `kind`, `groups`, `stats`, `polarities`, `assembly`, `prototype_scope`, `precept_limits`, `internal_name` |
| `companion_scopes.yaml` | weapon carrier sets and scoped defaults | `companions`, `weapons`, `default`, `unmodelled_weapons` |
| `companion_parts.yaml` | legal modular parts and category labels | `family`, `slot`, `base`, `bonus`, `ungilded_bonus`, `modify_base`, `polarity`, `unmodelled` |
| `companion_mods/` | body cards: `body_stat`, weapon `element_per_hit` (Fired Up), or explicit `unmodelled` effects | `rarity`, `polarity`, `base_drain`, `max_rank`, `compat`, `precept`, `family`, `description`, `effects` |
| `warframes/` | the frames the Warframe builder seats (loaded by `engine::data::warframes`; armor, energy and sprint stay in `frames.yaml`) | rank-30 `health` and `shield`, innate `polarities`, `aura_polarity`, `passive`, `abilities` (four ids in slot order) |
| `warframe_mods/` | Warframe mods and augments (auras are `auras/`) | `polarity`, `base_drain`/`max_rank`, `exilus`, `family`, `set` + `set_bonus`, `augments` (the ability it needs), `description`, typed `effects` (`<stat>_bonus` at `rankMax`, else `unmodelled` with the card's `text`) |
| `artifact_mods/` | Antique mods for the Operator's Tektolyst Artifact | `school`, `max_rank`, `description` (the card at max rank), `bonus` (the second line: `per` = `unique_school` or a school id, `value`, `unit`, `stat`) |
| `artifact_arcanes/` | Tektolyst Artifact arcanes | `rarity`, `max_rank`, `description` |
| `warframe_arcanes/` | Warframe arcanes | `rarity`, `max_rank`, `description`, typed `effects` as above |
| `warframe_abilities/` | an ability's CARD — cost, icon, text, and for a seated frame its numbers; `abilities/` is the BUFF one hands a weapon | `frame`, `slot`, `energy_cost`, `subsumable`, `augments`, `icon`, `drain_per_second`, `stats` (`value` at max rank, `scales_with`, `helminth_value`, `adds_to_base`, `channel_multiplier`) |
| `factions/` | faction damage modifiers (post-U36, faction-wide) as **numeric multipliers** per damage type (unlisted = 1.0; today's values happen to be 1.5/0.5 — never assume it). Loaded by `engine::data::factions`; an enemy's key resolves through `faction_damage_override ?? faction`. The **fifteen columns here are the whole system** (the wiki's `Damage/Overview_Table`, verified cell by cell) — a faction they do not name takes every damage type as written | `factions.<id>.<damage_type>: <mult>`, `special` (Object, Overguard pools), `faction_mods` (Bane system) |
| `tenno/` | the **player** (loaded by `engine::data::tenno`), shaped like a Warframe — the field names are the wiki module's. `state` gates mods: a `condition: aiming` / `invisible` / `airborne` / `sliding_or_aim_gliding` is asked of it. `armor` and `energy` are read by the `tenno_scaled` arcanes (Primary Bulwark, Primary Overcharge). The rest is still INERT — nothing shoots back yet, and `health`/`shield` are PLACEHOLDERS at 1, not Warframe stats | `health`, `shield`, `overguard`, `armor`, `energy`, `sprint`, `state.{aiming,invisible,airborne,sliding,aim_gliding,energy_pct}` |

## Where a parameter lives

A parameter goes on whichever entity *owns* it, so it is not duplicated:

- **Buff-intrinsic** (shape of the effect): per-stack value, rate cap, duration,
  scope default. Example: Secondary Enervate's `+0.10` flat crit per stack and
  its `30 Hz` cap live on the **buff**.
- **Perk-intrinsic** (grant logic + rank scaling): trigger, and per-rank params
  the buff refers to. Example: Secondary Enervate's rank→`reset_after_big_crits`
  table lives on the **perk**; the buff's `reset.threshold_param` points at it.
- **Item-intrinsic**: rarity, drop chance, max rank, slot. Live on the **item**.

## Which mods a weapon can equip

The pool tag is not the whole rule, and every part of the rule is DATA:

| key | on | means |
|---|---|---|
| `mod_pools` | weapon | the class tables it draws (`primary` + `rifle`, …) |
| `requires_weapon` | mod | a weapon PROPERTY the mod needs (`continuous` across every firing mode; `semi_auto` / `beam` via static compatibility tags) |
| `excludes_weapon` | mod | DE's INCOMPATIBILITY tags (`sentinel_weapon`, `power_weapon`) |
| `family` | mod | mutually exclusive with its family-mates |
| `requires` | mod | a calc-layer gate: it equips and sits inert |

`engine::data::mods::pool_for_build` is the only place that combines them
(`pool_for_weapon` is it with nothing installed), and `/api/meta` sends each
weapon the resulting **id list** — plus `evo_forbids`, what each evolution
takes OFF that list, because installing a form gives the weapon a second firing
mode. The client never re-derives either. Two rules there are read off the weapon rather than declared: a
weapon with no `ammo_max` is offered no ammo-maximum mod ("Mods that affect
Ammo Maximum have no effect on Robotic weapon because they already have
unlimited ammo reserves", wiki `Sentinel`), and a sentinel weapon is offered no
mod tagged `sentinel_weapon`. That last one is why plain Serration equips on
Verglas Prime and **Amalgam** Serration does not — an Amalgam mod's second half
buffs the Warframe, and a companion is not the Warframe.

Mod-to-mod equip conflicts are enforced through `family`.
The source `incompatible_with` lists name other mods; the engine does not
apply those lists. `excludes_weapon` names weapon kinds.

## Conventions

- **Field discipline: a field is structured data that a program
  consumes; human narrative is a comment.** Every field must have a consumer —
  the engine, the UI, a script, or a code==data pin test (e.g. Secondary
  Enervate's ramp constants, pinned by
  `rules::perks::secondary_enervate::tests::from_rank_matches_the_arcane_yaml`).
  Notes, rules-as-prose, caveats and reasoning go in `#` comments, never in
  fields. Structured game facts WITHOUT a consumer yet (e.g. an unmodeled
  mechanic's parameters) may stay as fields — they are columns awaiting a
  consumer, and they must be values, not sentences.
- **One vocabulary across the catalogs.** A mod, an evolution and an arcane
  that name the same trigger, grant, condition, decay or clearing event spell
  it the same way, and the spelling is the one `engine::model` parses
  (`BuffTrigger::from_id`, `BuffGrant::from_id`, `IndirectStat::from_id`,
  `TennoCondition::from_id`, …). A bare grant is its RELATIVE bucket
  (`multishot` is the mods' +%); `flat_` adds to the number itself and `base_`
  to the weapon's base before the mods multiply. A `stacking_buff` states
  `trigger`, `grants` and `per_stack` (or `rank0`/`rankMax`) the same way in
  every catalog. `data::tests::every_word_in_the_catalogs_is_the_vocabulary`
  fails on any other word.
- **An effect the loader does not parse must SAY SO, in a comment.** The three
  loaders disagree about what happens to a `kind` they do not recognise, and
  only one of them leaves a trace:
  - `data::evolutions` falls through to `EvoEffect::Inert(kind)`, which the UI
    renders as *"<kind> (no single-target DPS effect)"* — visible, honest.
  - `data::arcanes` has an explicit `kind: unmodelled` carrying a **`note`**,
    which `describe()` renders. There, `note` IS a consumed field.
  - `data::mods` hits `_ => return None`: the effect is dropped and the mod
    loads **as if the entry were not there**, with nothing on screen to say so.
  That silence is how `blast_radius_bonus` sat inert on Fulmination for months.
  So any entry whose `kind` its own loader does not match carries a comment
  naming the consequence. Grep the loader before assuming a kind is live —
  `note`/`desc` are consumed for arcanes and dead everywhere else.
- **`data/debuffs/` is loaded by nothing.** It is the written spec for status
  effects; the behaviour is hand-implemented in `engine::fight` /
  `engine::rules::status`, which cite the files by name. Treat a change there as a
  documentation change that also needs code.
- Two metadata fields are kept by convention even without a code consumer:
  `source` (`url` — provenance, see
  [`../docs/DATA_SOURCES.md`](../docs/DATA_SOURCES.md)) and `internal_name`
  (DE's uniqueName — the join key to external datasets/importers).
- Every entry's `id` matches its filename. The directory IS the table: no
  `kind`/type tags duplicating what the path already says.
- No `schema_version`, no `verification` blocks: the
  data is the current belief, corrected in place; confidence lives in git
  history and golden tests.
- Names can collide across kinds by design (a *Frenzy* perk grants a *Frenzy*
  buff); the directory disambiguates.
- **Custom enemies**: any YAML dropped under `enemies/` (conventionally
  `enemies/custom/`) becomes a saved target type. Mark hand-made targets that
  do not exist in-game with `synthetic: true`. The loader rejects impossible
  data instead of guessing: unsupported fields with consequences (e.g.
  `shield > 0` before shields are implemented) and impossible combinations
  (e.g. Eximus of a unit with `can_be_eximus: false`) are hard errors.
