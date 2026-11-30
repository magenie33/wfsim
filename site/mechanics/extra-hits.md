> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/mechanics/extra-hits | Updated: 2026-11-30 | 中文: https://wfsim.app/mechanics/zh/extra-hits | Reuse: https://wfsim.app/reuse

# [Warframe] Extra Hits Mechanics & Damage Calculation Guide

> **Author & Attribution**: WFSim | [wfsim.app](https://wfsim.app)  
> **Scope**: Complete damage resolution rules for every Extra Hit family in Warframe — **Toxic Lash** (and its 271-mode hidden physical panel mismatch), **Xata's Whisper** (weapon-bound Void packet, projectile direct-impact branch & 5 m Blast AoE `F³` synergy), the shared **Elemental Ammo** family (**Silken Stride**, **Resupply**, **Demonium Rune**, **Sangodae**, **Gastroparesis**, **[Reconifex](https://wfsim.app/weapons/Reconifex)**), **Acid Shells** corpse-explosion Extra Hits, **Primary Debilitate** (vs. **Secondary Encumber**), and the melee arcanes (**Melee Duplicate** & **Melee Influence**).

---

## Key Formulas & Constants

| Quantity | Formula / Constant | Scope |
| --- | --- | --- |
| **Ability Extra Hit** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit` already carries `F¹`, so direct Extra Hit scales as **`F²`**; only **Xata's Whisper** keeps `SecondPart`, others lock `1×` |
| **Faction Ladder** | `Weapon Hit F¹ → Extra Hit F² → Extra Hit DoT F³` | `F = 1 + FactionBonus`; **Xata's Whisper off Blast** reaches **`F³`** on the direct Void hit |
| **Extra Hit DoT Tick** | `DoT Tick = 0.5 × ExtraHit × (1 + MatchElem%) × S × F` | Damaging Extra Hits replace `ModdedBase` (all elements enter DoT base + `F³`); `0`-damage (**Primary Debilitate**) falls back to trigger `ModdedBase` (still `F³`) |
| **Bracket Correction** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **Elemental Ammo** copies quantized hit (`1`); **Xata's Whisper** reads projectile direct panel; **Toxic Lash** reads weapon hidden behavior (271 modes) |
| **Melee Duplicate** | Exact **Tier-1 yellow crit** replays pre-CO snapshot: `0% CO`, `F¹` hit / `F²` DoT | Fresh crit & status roll; cannot trigger Toxic Lash, Xata's Whisper, or Melee Influence |
| **Melee Influence** | `20 m` broadcast of post-CO host hit: `F₁ · F₂` direct / `F₁ · F₂²` DoT (`F³` same faction) | Spreads all 10 elemental procs; `0%`-share forced procs deal `0` direct yet full-base DoT |

---

## 1. Unified Laws of Every Extra Hit

Most elemental buffs in Warframe (such as **Shock Trooper** or **Fireball Frenzy**) add percentage elemental damage directly into the weapon's mod pool. An **Extra Hit** does something completely different: when a weapon hit strikes a living target, it spawns a **separate secondary damage instance** beside the original hit, pops its own damage number, and runs its own status application.

```mermaid
flowchart LR
    A["Weapon Hit Instance (Crit / Body Part / F¹)"] -->|"Killing blow stops Extra Hit"| K["Target Dies (No Extra Hit)"]
    A -->|"Target survives"| B["Extra Hit Instance (× Share × Bracket × F²)"]
    B --> C["Separate Damage Number (Inherits Crit, no re-roll)"]
    B --> D["Independent Status (Forced or Single Weapon Roll)"]
    D --> E["Status DoT (Uses Extra Hit as Base · F³)"]
```

Every ability Extra Hit obeys five shared rules:

1. **Per-instance triggering**: Every multishot pellet, direct impact, radial explosion, beam tick, chain hop, punch-through contact, ricochet, melee cleave, and slam wave triggers its own Extra Hit independently.
2. **Killed-target gate**: If the triggering hit kills the enemy, the Extra Hit does not fire.
3. **Crit inherited, never re-rolled**: Ability Extra Hits multiply the finished trigger hit (inheriting its crit multiplier, weakpoint multiplier, and `F¹`), without re-rolling crit or double-rolling **Devouring Attrition** (`21×` never squares into `441×`).
4. **No cross-chaining between abilities**: **Toxic Lash**, **Xata's Whisper**, and **Elemental Ammo** never trigger each other or themselves; when stacked together, they run strictly in parallel off the primary weapon hit.
5. **Standard target mitigation**: Every Extra Hit resolves through target shields, Overguard, armor, and health resistances like a real hit (Void deals `×1.5` to Overguard; Toxin bypasses shields).

### 1. The Faction Triple-Dip Ladder

Because `Trigger Hit` already contains `F¹`, multiplying by Faction again on the Extra Hit and a third time on its status DoT builds a steep three-rung ladder:

| Damage Step | Faction Exponent | Primed Bane (`+55%` → `F = 1.55`) | Roar (`+100%`) + Primed Bane (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Direct Weapon Hit | `F¹` | `1.55×` | `2.55×` |
| Ordinary Weapon Status DoT / Blast Detonation | `F²` | `2.40×` | `6.50×` |
| **Extra Hit Direct Damage** (and **Melee Influence** spread hit) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **Extra Hit Status DoT** (and **Xata off Blast** / **Influence DoT**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### 2. Status Base Replacement vs. 0-Damage Fallback

An ordinary weapon DoT (Heat, Toxin, Electricity, Gas) reads `Modded Base Damage`, which **excludes elemental mods**; matching elemental mods appear only once outside.

A DoT created by a **damaging Extra Hit** (**Toxic Lash**, **Silken Stride**, **Resupply**, **Demonium Rune**, **Gastroparesis**, **[Reconifex](https://wfsim.app/weapons/Reconifex)**) instead uses the **Extra Hit's own damage as `Modded Base Damage`**:

```text
Extra Hit Damage   = Trigger Hit × Share × Bracket Correction × F    (contains all elements and F²)
Extra Hit DoT Tick = 0.5 × Extra Hit Damage × (1 + Matching Elem%) × S × F    (total F³)
```

* **Every elemental mod enters the DoT base**: Cold or Radiation mods never scale an ordinary Toxin proc, yet under Toxic Lash, Silken Stride, or Toxin Resupply they enlarge the trigger hit, which enlarges the Extra Hit, which becomes the Toxin DoT base.
* **Matching elements double-dip**: A `+90% Toxin` mod boosts the Extra Hit via the total elemental bracket, then multiplies the forced Toxin DoT a second time via `(1 + 0.90)`.
* **0-damage Extra Hit exception (Primary Debilitate)**: Because a `0%`-damage split replaces nothing, its forced status falls back to the **triggering hit's own `Modded Base Damage`** (elemental mods excluded), while still reaching `F³`.

### 3. Kill Credit & the Weakpoint-Kill Split

When an Extra Hit deals the finishing blow, kill credit belongs to the triggering weapon — **but weakpoint-kill conditions split into two distinct buckets**:

| On-Kill Condition Type | Examples | Credited on Xata's Whisper / Elemental Ammo Headshot Kill? | Credited on Toxic Lash Kill? |
| --- | --- | :---: | :---: |
| **Standard Weapon Kill** | **Primary Merciless**, **Galvanized Chamber**, general on-kill stacks | **Yes** | **Yes** |
| **Weakpoint Hit-Proxy Kill** | **Primary Deadhead**, **Secondary Deadhead**, **Galvanized Scope**, **Galvanized Crosshairs**, **Cyte-09 Evade** duration extension | **No** (script Extra Hits carry no weakpoint hit proxy) | **No** (forced torso hit) |
| **Plain Head-Part Kill (no proxy check)** | **Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**, **Tenacious Bond** recovery, Zariman headshot evolutions | **Yes** (head part copied) | **No** (forced torso hit) |

This is why **Xata's Whisper** and even **Cyte-09's own Resupply** can "steal" **Primary Deadhead**, **Galvanized Scope**, and **Evade** weakpoint-kill procs whenever the Extra Hit finishes an enemy that barely survived the bullet.

### 4. All Members at a Glance (Grouped by Mechanism Family)

| Mechanism Family | Member | Base Share (100% Str) | Element | Status | Weakpoint | Bracket / Snapshot Source | Blast Trigger | Key Constraints |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Behavior Rebuild** | **Toxic Lash** (Saryn 3) | `30%` guns & thrown glaives / `60%` melee | Toxin | **100% Forced** | `1×` body | Weapon active impact behavior (**hidden IPS**) | No | Melee `2×`, thrown glaives `1×`; delayed alt-fire reset |
| **Weapon-Bound Packet** | **Xata's Whisper** (Xaku 1) | `26%` | Void | Single roll (max 1 stack) | **`2×` double-dip** | Projectile **direct** panel / weapon behavior | **Yes (`F³`)** | Fires on 5 m Blast AoE neighbors; blocks `441×` Attrition |
| **Elemental Ammo** | **Silken Stride** (Oraxia 4) | `40%` / `80%` wall-latch | Toxin | **100% Forced** | `1×` | Direct quantized hit copy | No | **Max** priority; Primary & Secondary; supports batteries; **excludes Incarnon forms** |
| **Elemental Ammo** | **Resupply** (Cyte-09 2) | `25%` / `50%` Sniper | Chosen (10) | **100% Forced** | `1×` | Direct quantized hit copy | No | **Medium** priority; clears on reload; excludes batteries, Tomes & Incarnon forms |
| **Elemental Ammo** | **Demonium Rune** (Uriel Passive) | `30%` (+`30%` Fire Rate) | Heat | **100% Forced** | `1×` | Direct quantized hit copy | No | **Medium** priority; `10 s × Dur`; `+30% × Str` Fire Rate persists in Incarnon forms & under Silken Stride |
| **Elemental Ammo** | **Sangodae** (Narin Passive) | `50%` (fixed, no Str) | Cold | **100% Forced** | `1×` | Direct quantized hit copy | No | **Medium** priority; fixed `15 s` window; supports batteries; excludes Incarnon forms |
| **Elemental Ammo** | **Gastroparesis** (Grendel Augment) | `15%–75%` (`5 × 15%`, no Str) | Gas | **100% Forced** | `1×` | Direct quantized hit copy | No | **Medium** priority; scales with gut count (up to 5 foes); excludes Incarnon forms |
| **Elemental Ammo** | **[Reconifex](https://wfsim.app/weapons/Reconifex)** Active Reload | `25%` (flat, no Str) | Heat | **100% Forced** | `1×` | Direct quantized hit copy | No | **Low** priority (never overrides active Elemental Ammo buffs); clears on reload |
| **0-Damage Split** | **Primary Debilitate** | `0%` | Split base elem | **100% Forced** | `1×` (no part) | Trigger hit's `Modded Base` (`F³`) | No | Primary Arcane; triggers on 10-stack combined status |
| **Melee Snapshot #1** | **Melee Duplicate** | `100%` (Tier 1 crit) | Same as swing | Fresh crit & status | Inherited | Pre-CO snapshot (`0%` CO, `F¹` / DoT `F²`) | No | Heavies/glaives/waves eligible; blocks Lash/Xata/Influence |
| **Melee Snapshot #2** | **Melee Influence** | Element's share | Spread elem proc | **100% Forced** | `1×` on neighbors (carries `V₁` HS) | Post-CO primary hit (`F₁ · F₂` hit, `F₁ · F₂²` DoT) | No | `20 m` spread; `0%`-share forced procs still deal full DoT |

---

## 2. Toxic Lash & Hidden Physical Panels

### 1. Core Mechanics, Melee 2× vs. Thrown Glaive 1×

**Toxic Lash** (Saryn 3) grants a **100% forced Toxin** Extra Hit that scales with Ability Strength (`20 / 24 / 26 / 30%` by rank), pops **Spores** on hit, and spawns **Contagion Cloud** when augmented. Five exact rules govern its settlement:

1. **Melee `2×` vs. Thrown [Glaive](https://wfsim.app/weapons/Glaive) `1×`**: Direct melee swings, cleave follow-through, and melee slams (direct + radial waves) receive **double Toxic Lash (`60% × Str`)**. Airborne **thrown glaives and heavy detonations** settle as ranged hits and receive **`1×` (`30% × Str`)**, not `2×`.
2. **Forced `1×` body hit & no Blast detonations**: Toxic Lash forces a torso hit (`1×` weakpoint, does not bypass enemy shield gates) and explicitly rejects all proc-sourced damage, so **Blast detonations, Electric chains, and Gas clouds never trigger Toxic Lash**.
3. **Always rebuilds its bracket from the weapon's active impact behavior**: Unlike Xata's Whisper or Elemental Ammo, Toxic Lash never inspects projectile entities — producing the 271-mode hidden physical panel mismatch detailed below.
4. **Post-coalesce buffs double-dip**: Unconditional post-coalesce elemental buffs (such as Lavos's **Valence Formation**) amplify both the primary weapon hit and Toxic Lash's rebuilt elemental bracket, scaling Toxic Lash quadratically.
5. **Single-channel `+1,596.875%` clamp**: During bracket reconstruction (shared with Xata's Whisper), if any single modded damage channel exceeds `15.96875×` (`511/32`), normalization rescales all channels down to fit `15.96875×` and compresses the final bracket sum.

### 2. Worked Example: How 30% Toxic Lash Out-Ticks an Ordinary Toxin Proc

Take a hitscan weapon with `100` Base Damage, `+165%` Base Damage (`2.65×`), `+90%` Cold + `+90%` Toxin (`+180%` total elemental → `2.80×`), `+55%` Faction (`F = 1.55`), `100%` Ability Strength (`30%` Toxic Lash), non-crit body hit on an unarmored target:

| Component | Calculation | Hit / Tick | 6-Tick Total | Faction |
| --- | --- | :---: | :---: | :---: |
| Modded Base | `100 × 2.65` | `265.0` | — | — |
| Weapon Direct Hit | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| Ordinary Weapon Toxin DoT | `0.5 × 265 × (1 + 0.90) × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Toxic Lash Extra Hit | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **Toxic Lash Forced Toxin DoT** | `0.5 × 534.8 × (1 + 0.90) × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

Even at baseline `30%`, Toxic Lash's forced Toxin tick (`787.5`) beats the weapon's own Toxin proc (`604.8`) by **30.2%**. At `200%` Strength (`60%` share), each tick reaches `1,575.0` — **2.6×** an ordinary Toxin proc.

### 3. Why Projectile Cards and Toxic Lash Disagree

Every weapon firing mode carries a weapon-level **impact behavior panel**:
* **Hitscan and beam weapons** deal damage directly from that weapon-level panel, so the arsenal card and the weapon-level panel are always 100% identical.
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) spawn a separate **projectile entity** whose own data defines the arsenal card, direct hit, and explosion. Because the weapon-level impact panel is unused for normal projectile hits, it frequently retains a **default equal-thirds template (`33.3% / 33.3% / 33.3%`)** or **an inherited split from a parent weapon archetype**.

```mermaid
flowchart TB
    W["Projectile Weapon Fires"] --> P["Projectile Direct-Impact Panel (Direct Hits)"]
    W --> E["Projectile Explosion Panel (Radial AoE Card)"]
    W --> B["Weapon Impact Behavior Panel (Hidden Default / Inherited Template)"]
    P -->|"Direct + Radial AoE"| X["Xata's Whisper (Reads projectile direct panel)"]
    E -->|"Copies finished hit"| R["Elemental Ammo (Resupply / Silken Stride / Reconifex: follows landed hit)"]
    B -->|"Always reads weapon behavior"| T["Toxic Lash (Reweighs via hidden IPS)"]
```

Because **Toxic Lash** always queries the weapon's active impact behavior, the rebuilt bracket obeys:

```text
Card Bracket       = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Toxic Lash Bracket = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

* **Elemental mods (`ΣElem%`)** scale total damage regardless of physical shares and behave normally;
* **Physical mods (Impact / Puncture / Slash mods and Riven physical stats `m_k`)** scale strictly by the **hidden Impact / Puncture / Slash shares `w_hidden`**, completely ignoring the projectile card.

### 4. Worked Example: Akarius Prime with Impact vs. Puncture Mods

**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**'s direct rocket is **100% Impact** (`0% Puncture / 0% Slash`) on its arsenal card, yet its hidden weapon impact behavior carries **`10% Impact / 80% Puncture / 10% Slash`**.

Using normalized `100` Base Damage, `+180%` elemental mods (`2.80` baseline bracket), `F = 1.0`, and adding one `+120%` physical mod, compare **Toxic Lash (30%)** against **Resupply (25%)**:

| Mod Change | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem only) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (**Pummel**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (**Bore**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (**Maim**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |

Slotting `+120% Puncture` (**Bore**) adds **0%** to [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)'s direct rocket hit, yet boosts Toxic Lash and its forced Toxin DoT by **`+34.3%`**. Meanwhile, `+120% Impact` (**Pummel**) lifts the direct rocket by `+42.9%`, yet adds only **`+4.3%`** to Toxic Lash.

### 5. Six Hidden Panel Patterns Across All 271 Mismatched Modes

Across the full roster, **271 weapon modes (219 distinct weapons)** carry a hidden impact behavior split that differs from their projectile or explosion card, falling into six patterns:

| Hidden Pattern | Modes | Hidden Share (I / P / S) | Representative Weapons |
| --- | :---: | :---: | --- |
| **Default Equal Thirds** | `182` | `33.3% / 33.3% / 33.3%` | [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma), [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Laetum](https://wfsim.app/weapons/Laetum) (Incarnon), [Phenmor](https://wfsim.app/weapons/Phenmor) (Base), [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) (Charged), [Catchmoon](https://wfsim.app/weapons/catchmoon_secondary), all 13 thrown melee / glaives |
| **Custom Inherited Split** | `49` | Weapon-specific split | [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime) (`10/80/10`), [Laetum](https://wfsim.app/weapons/Laetum) Base (`10/80/10`), [Felarx](https://wfsim.app/weapons/Felarx) Base (`28/42/30`), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) (`75/15/10`), [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr) (`37/29/34`), [Tombfinger](https://wfsim.app/weapons/tombfinger_secondary) (`0/50/50`), [Zymos](https://wfsim.app/weapons/Zymos) (`43/10/47`), [Velocitus](https://wfsim.app/weapons/Velocitus) (`40/35/25`) |
| **Pure Impact (100% I)** | `27` | `100% / 0% / 0%` | [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Lanka](https://wfsim.app/weapons/Lanka), [Latron Prime](https://wfsim.app/weapons/Latron_Prime) (Incarnon Explosion), [Phenmor](https://wfsim.app/weapons/Phenmor) (Incarnon), [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) (Incarnon), [Miter](https://wfsim.app/weapons/Miter) (Base), [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) (Alt) |
| **Pure Elemental (0% IPS)** | `10` | `0% / 0% / 0%` | [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [Felarx](https://wfsim.app/weapons/Felarx) (Incarnon), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime) (Alt), [Battacor](https://wfsim.app/weapons/Battacor), [Corinth](https://wfsim.app/weapons/Corinth) (Alt), [Afentis](https://wfsim.app/weapons/Afentis) (Base) — **all physical mods add 0% to Toxic Lash** |
| **Pure Slash (100% S)** | `2` | `0% / 0% / 100%` | [Komorex](https://wfsim.app/weapons/Komorex), [Mandonel](https://wfsim.app/weapons/Mandonel) (Base) — **Slash mods apply at 100% efficiency to Toxic Lash** |
| **Pure Puncture (100% P)** | `1` | `0% / 100% / 0%` | [Harpak](https://wfsim.app/weapons/Harpak) (Alt-Fire Harpoon) |

### 6. Mode Switching & Delayed Alt-Fire Resets

Because multi-mode weapons switch active firing behaviors, **the hidden physical panel can flip mid-weapon**:

* **[Felarx](https://wfsim.app/weapons/Felarx)**: Base shotgun reads `28% I / 42% P / 30% S`; **Incarnon Form** flips to pure Corrosive **`0% / 0% / 0%`**.
* **[Laetum](https://wfsim.app/weapons/Laetum)**: Base form reads `10% I / 80% P / 10% S`; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **[Phenmor](https://wfsim.app/weapons/Phenmor)** & **[Angstrum](https://wfsim.app/weapons/Angstrum) / [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **[Miter](https://wfsim.app/weapons/Miter)**: Base sawblade reads **`100% Impact`**; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)**: Switching quills changes behavior slots — **Toxin quills** read `60% I / 10% P / 30% S`, while **Cold / Heat / Electricity quills** flip to **`33.3% / 33.3% / 33.3%`** (card is `6% / 86% / 8%`).
* **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**: Primary fire reads `75% I / 15% P / 10% S` (card is pure Electricity); Alt-Fire flips to **`33.3% / 33.3% / 33.3%`**.
* **[Aeolak](https://wfsim.app/weapons/Aeolak)**: Primary fire reads `33.3% / 33.3% / 33.3%`; Alt-Fire grenade flips to `37% I / 29% P / 34% S`.
* **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime) / [Xoris](https://wfsim.app/weapons/Xoris) / [Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge) (all 13 thrown melee)**: Normal melee swings use real card IPS and **`2×` melee Toxic Lash**; **thrown attacks and heavy detonations** switch to the throw behavior (`33.3% / 33.3% / 33.3%`) and drop to **`1×` ranged Toxic Lash**.
* **Delayed alt-fire projectiles ([Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx), [Bubonico](https://wfsim.app/weapons/Bubonico) / [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico))**: Because the weapon's active behavior index reverts from Alt-Fire back to Primary Fire before an airborne grenade or vortex detonates, Toxic Lash evaluates **Primary Fire's** impact behavior when the delayed explosion lands.
* **Atmospheric Archguns**: Deploying an Archgun in atmosphere copies its heavy-weapon behavior table over its base behaviors (for example, **[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)** shifts from `80% Slash` to `33.3% / 33.3% / 33.3%`).

---

## 3. Xata's Whisper: Weapon-Bound Packet & Blast Synergy

**Xata's Whisper** (Xaku 1, `20 / 22 / 24 / 26%` Void, halved in Archwing space missions) has the most distinctive architecture in the Extra Hit family: its on-hit handler **builds a complete weapon-attributed damage packet bound to the triggering weapon and its active firing behavior**, then submits it straight into the target's damage intake.

### 1. Weakpoint Double-Dip, Single Void Roll & Devouring Attrition Guard

1. **The only Extra Hit that double-dips weakpoints & headshots**: Xata's Whisper copies the triggering hit's hit part onto the Void packet without disabling headshot bonus multipliers. On a `1,000` base hit landing a `3×` headshot with `+55%` Faction (`F = 1.55`, direct headshot `4,650`):
   * **Toxic Lash (`30%`, forced `1×` body)**: `4,650 × 0.30 × 1.0 × 1.55 = 2,162.3`
   * **Xata's Whisper (`26%`, second `3×` head)**: `4,650 × 0.26 × 3.0 × 1.55 = 5,621.9` (**2.60×** larger than Toxic Lash)
   * As noted in Section 1.3, because the synthetic packet has no weakpoint hit proxy, **Xata headshot kills do not trigger Primary/Secondary Deadhead or Galvanized Scope/Crosshairs**.
2. **Single status roll capped at 1 Void stack**: Xata's Whisper runs one random check against the weapon's status chance; even at `400%` status chance, each Xata hit applies **at most 1 Void proc**.
3. **Devouring Attrition guard & flat crit interaction**: While resolving, Xata's Whisper temporarily suppresses the weapon's non-crit bonus (**Devouring Attrition**), preventing `21× × 21× = 441×` double rolls. Flat Avatar crit buffs (**Arcane Avenger**, Puncture status) can technically push Xata's packet into a crit tier, but its base crit multiplier starts at `1.0×` (dealing `1.0×` damage unless raised by flat crit damage such as **Tenacious Bond** `+1.2×` or **Cold** status).
4. **Helminth slot-order mutual mute**: Xata's Whisper and Toxic Lash mute each other while executing, resolving in Warframe ability-slot order (`Slot 1/2` Xata settles before `Slot 3` Toxic Lash; `Slot 4` Xata settles after Toxic Lash).

### 2. Projectile Direct-Impact Branch (Including Projectile Explosions)

Before reconstructing its elemental/physical bracket, Xata's Whisper checks whether the weapon's active firing behavior spawns a projectile:

* **Hitscan, continuous beams, and regular melee** (no projectile): Xata falls back to the weapon's active impact behavior (same path as Toxic Lash).
* **Projectile weapons (bows, launchers, bolts, thrown glaives)**: Xata reads **only the projectile's direct-impact panel** — never the weapon's hidden behavior template, and **never a separate explosion panel**.
  * On **direct projectile hits**, Xata avoids Toxic Lash's hidden IPS mismatch completely and matches the direct-hit card.
  * On **projectile radial explosions** (such as **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon, **[Tonkor](https://wfsim.app/weapons/Tonkor)**, or **[Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris)**), the active firing behavior still points to the projectile, so **Xata evaluates physical mods against the projectile's direct-impact panel rather than the explosion's card**. For example, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime) Incarnon**'s radial explosion is `70 Puncture + 70 Heat`, yet its projectile direct impact is `100% Impact` — so on the AoE explosion, `+120% Impact` scales Xata to `2.2×`, while `+120% Puncture` adds `0%` (`1.0×`).
  * Any weapon flat extra-damage bonus is split equally across positive base channels on the reconstructed projectile packet.

### 3. Blast Detonation Synergy: 1.5 s Expiries & 5 m AoE Neighbors at F³

**Blast** detonations already carry **`F²`** and exclude elemental mods (`bracket = 1`). Because Toxic Lash and Elemental Ammo require a non-proc hit, **Xata's Whisper is the only Extra Hit triggered by Blast detonations**, adding a **third Faction layer (`F³`)** and **restoring the weapon's full elemental/physical bracket**:

* **1.5 s Single-Stack Expiry**: Each expiring stack deals `0.30 × Modded Base × F²` to the surviving host and triggers **1 Xata hit per expiring stack**.
* **10-Stack or On-Death Detonation**: Cancels remaining `1.5 s` timers and emits **1 aggregated `5 m` radial Blast explosion** (`3.0 × sum(stack bases) × F²`) that excludes the central victim. **Every surviving enemy within `5 m`** receives that aggregated Blast hit and triggers **1 Xata's Whisper Extra Hit at `F³` + restored weapon bracket**.

Worked example with `265` Modded Base (`100` base + `+165%` damage), `+180%` total elemental (`2.80×`), `+55%` Faction (`F = 1.55`), and `100%` Strength (`26%` Xata):

```text
10-Stack Blast AoE on a neighbor within 5 m (F², no elem mods)  = 3.0 × 265 × 1.55²             = 1,910.0
Xata's Whisper triggered on that neighbor (F³ + 2.80× bracket)  = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```

That single `26%` Xata hit (`2,155.2`) out-damages the 10-stack Blast detonation itself (`1,910.0`) by **13%**, and is **4.65×** larger than Xata off an ordinary direct body shot (`463.5`), while the Void status bubble simultaneously pulls subsequent pellets, punch-through rounds, and ricochets back into the crowd.

---

## 4. The Elemental Ammo Family: All 6 Arsenal Sources & Priority Stack

**Oraxia's Silken Stride**, **Cyte-09's Resupply**, **Uriel's Demonium Rune** (passive demon Vythelas), **Narin's Sangodae** (passive Cold rune), **Grendel's Gastroparesis** (passive augment), and **[Reconifex](https://wfsim.app/weapons/Reconifex)'s Active Reload** are not six independent systems — all six route through the exact same **Elemental Ammo** Extra Hit handler and compete for **one shared Elemental Ammo slot per firearm** (alongside out-of-arsenal sources such as **Duviri Decrees** and Yuvan Peak's 3-hour **Iceblade of Narin Blessing**, which grants a `50%` Cold Elemental Ammo Extra Hit).

### 1. Shared Direct-Copy Pipeline & 1/32 Quantization

Every Elemental Ammo buff obeys five shared rules:

1. **Direct copy of the landed quantized hit (zero hidden IPS mismatch)**: Unlike Toxic Lash or Xata's Whisper, Elemental Ammo never rebuilds a bracket from weapon or projectile templates. It sums the incoming hit's quantized damage shares (`1/32` steps, `0.03125` each) across physical, elemental, Void, and Tau channels (excluding Finisher/Cinematic channels) and multiplies by the hit's pre-mitigation scalar (which already includes crit, weakpoint, and `F¹`).
   * Because each damage share quantizes to `1/32` steps before summing, an equal-thirds weapon (`33.3% / 33.3% / 33.3%`) quantizes each physical share to `11/32 = 0.34375`, giving `total share = 33/32 = 1.03125` — a free **`+3.125%`** boost to Elemental Ammo.
2. **100% forced status & `F² / F³` ladder**: Unconditionally applies a guaranteed status proc of the buff's element (subject to target status immunities and stack caps), scaling the Extra Hit at **`F²`** and its damaging DoTs at **`F³`** with all weapon elemental mods inside the DoT base. (For **Gastroparesis**'s Gas cloud, all weapon elemental mods still enter the `75%` Gas Extra Hit base, while the Gas tick's outer element multiplier reads only literal Gas bonuses such as **Leaded Gas**.)
3. **Locked `1×` weakpoint & hard-blocked crits**: Copies the hit part with headshot bonus disabled (`1×` weakpoint) and sets a non-default source proc flag that **hard-blocks critical evaluation** even under flat Warframe crit buffs.
4. **Non-Incarnon firearms only — blocks Melee, Archguns, Incarnon Forms, Blast & script Extra Hits**: Every Elemental Ammo source is limited to Primary and Secondary firearms in their **Base form** (suppressed while transformed into an **Incarnon Form**, while **Base form** hits on Incarnon weapons remain eligible), and accepts only weapon hits with no source proc — blocking **melee swings**, **Archguns**, **Blast detonations**, and **Toxic Lash / Xata's Whisper** (which run in parallel alongside the winning Elemental Ammo buff).
5. **No weakpoint hit proxy**: Like Xata's Whisper, Elemental Ammo's synthetic damage packet has no weakpoint hit proxy, so finishing an enemy with any Elemental Ammo buff does **not** trigger **Primary/Secondary Deadhead**, **Galvanized Scope/Crosshairs**, or **Cyte-09's Evade** weakpoint duration extension.

### 2. Full 6-Member Matrix, Single-Slot Priority (`Max > Medium > Low`) & Uriel's Split Buff

Every firearm holds **at most one active Elemental Ammo buff** at a time, resolved by priority tier (**`Max > Medium > Low`**) and, within the `Medium` tier, by highest resolved damage share (when a short-lived higher-priority buff expires, any remaining Elemental Ammo buff on the weapon automatically resumes):

| Property | **Silken Stride** (Oraxia 4) | **Resupply** (Cyte-09 2) | **Demonium Rune** (Uriel Passive) | **Sangodae** (Narin Passive) | **Gastroparesis** (Grendel Augment) | **[Reconifex](https://wfsim.app/weapons/Reconifex)** Active Reload |
| --- | --- | --- | --- | --- | --- | --- |
| **Element** | Fixed **Toxin** | Selectable (**10 elements**) | Fixed **Heat** (+ Fire Rate) | Fixed **Cold** | Fixed **Gas** | Fixed **Heat** |
| **Base Share** | `10 / 20 / 30 / 40%` (`80%` wall-latched) | `10 / 15 / 20 / 25%` (`50%` on **Sniper Rifles** incl. **[Neutralizer](https://wfsim.app/weapons/Neutralizer)**) | `30%` (+`30%` Fire Rate) | Fixed `50%` | `6 / 9 / 12 / 15%` per foe in gut (`75%` at 5 foes) | Flat `25%` (`22%–38%` reload window) |
| **Scales with Strength?** | **Yes** | **Yes** (snapshotted on cast) | **Yes** (`100%` if Demonium subsumed away) | **No** (fixed `50%`, fixed `15 s`) | **No** (scales with rank & gut count) | **No** |
| **Squad Shareable?** | Self only | **Squad** (2 ammo packs) | **Squad** (collectible rune, `10 s × Dur`) | Self / Narin client rune | Self only | Wielder only |
| **Battery & Tome Weapons** | **Supported** | **Excluded** (**[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Fulmin](https://wfsim.app/weapons/Fulmin)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Bubonico](https://wfsim.app/weapons/Bubonico)**, **[Cycron](https://wfsim.app/weapons/Cycron)**, **[Plinx](https://wfsim.app/weapons/Plinx)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Flux Rifle](https://wfsim.app/weapons/Flux_Rifle)**, **Pax Charge**, **[Grimoire](https://wfsim.app/weapons/Grimoire)**) | **Supported** | **Supported** | **Supported** | N/A (belt magazine) |
| **Incarnon Alt Forms** | **Excluded** | **Excluded** | **Excluded** (Extra Hit only; **Fire Rate stays active**) | **Excluded** | **Excluded** | N/A |
| **Cleared on Reload?** | **No** | **Yes** | **No** | **No** | **No** (persists while gut > 0) | **Yes** |
| **Slot Priority** | **Max (`1st`)** | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | **Low (`3rd`)** |

Two mechanical subtleties stand out in squad builds:
* **Uriel's Demonium Rune splits into two independent buffs**: Collecting Vythelas's rune applies the `+30% × Str` Heat Elemental Ammo buff **and** a separate standard `+30% × Str` Fire Rate upgrade (additive with Fire Rate mods). Even when a firearm transforms into an **Incarnon Form** or when **Oraxia's Silken Stride** (`Max` priority) overrides the Heat Elemental Ammo slot, **Demonium Rune's `+30% × Str` Fire Rate remains fully active**.
* **Resupply's Battery & Tome gate vs. Regular Bows**: Resupply rejects battery-flagged weapons (including **[Nataruk](https://wfsim.app/weapons/Nataruk)** and Kitguns equipping **Pax Charge**) and zero-ammo-cost Tomes (**[Grimoire](https://wfsim.app/weapons/Grimoire)**), whereas non-battery bows (**[Dread](https://wfsim.app/weapons/Dread)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**) and **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)** draw from reserves without a battery flag and **do** receive Resupply.

### 3. Acid Shells & Corpse-Explosion Extra Hits (`F¹ → F² → F³`)

On **[Sobek](https://wfsim.app/weapons/Sobek)** and **[Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek)**, **Acid Shells** causes killed enemies to explode for `450 Corrosive + 45% Enemy Base Max Health Blast` in a `10 m` radius (with linear falloff, `0%` crit, and `0%` status on the explosion itself). Because the corpse explosion is attributed to the [Sobek](https://wfsim.app/weapons/Sobek):

1. **Explosion scales at `F¹`, Extra Hits at `F²`, Extra Hit DoTs at `F³`**: Every surviving neighbor hit by the `10 m` corpse explosion triggers **Xata's Whisper**, **Toxic Lash** (reading [Sobek](https://wfsim.app/weapons/Sobek)'s impact bracket), and the active **Elemental Ammo** buff (copying `dmg_explosion` directly at `1.0×` bracket) — turning an un-moddable `45% Max HP` explosion into a **`45% Max HP × Share × F²`** Extra Hit and an **`F³`** forced status DoT across the crowd.
2. **Direct Extra Hit kills chain Acid Shells; status kills do not (Update 44.1.3)**: If either the Acid Shells blast itself **or** the direct Extra Hit damage kills a neighbor, that neighbor immediately detonates its own Acid Shells explosion. However, if a neighbor survives both hits and later dies to a **status effect / DoT** applied by an Acid Shells Extra Hit, that status-caused death is blocked from retriggering Acid Shells to prevent runaway corpse-DoT loops.

---

## 5. 0-Damage Status Split: Primary Debilitate vs. Secondary Encumber

**Primary Debilitate** sits on the opposite edge of the Extra Hit category: when a hit carries a combined status (Blast, Radiation, Gas, Magnetic, Viral, or Corrosive) against a target already at **10 stacks** of that combined status, it spawns a **`0%`-damage Extra Hit with a 100% forced proc** of one randomly chosen constituent base element (`50/50` split, without consuming the combined stacks):

| Combined Status at 10 Stacks | Random Base Element Split (`50/50`) |
| --- | :---: |
| **Blast** | Heat / Cold |
| **Radiation** | Heat / Electricity |
| **Gas** | Heat / Toxin |
| **Magnetic** | Cold / Electricity |
| **Viral** | Cold / Toxin |
| **Corrosive** | Electricity / Toxin |

Three rules distinguish **Primary Debilitate** from **Secondary Encumber**:
1. **0-damage base fallback + `F³`**: Because Primary Debilitate deals `0` direct damage, its forced base-element DoT falls back to the **triggering hit's `Modded Base Damage`** (elemental mods excluded), while still applying Faction a third time (**`F³`**).
2. **Fresh packet drops hit part**: Primary Debilitate builds a brand-new damage packet copying only the source scalar — it **does not inherit the triggering hit's head/weakpoint part**. By contrast, **Secondary Encumber** increments status counters directly on the **existing hit packet**, preserving its hit part.
3. **Once per qualifying combined element per callback**: If one hit triggers multiple qualifying combined elements and both roll Heat, the new packet carries `1` forced Heat proc (not `2`); if they roll Cold and Toxin, the packet carries `1` Cold and `1` Toxin simultaneously.

---

## 6. Melee Extra-Hit Arcanes: Two-Snapshot Architecture

**Melee Duplicate** and **Melee Influence** behave like mirror opposites because they read **two completely different snapshots** of the triggering melee swing:

```mermaid
flowchart TD
    S0["Melee Hit Enters Damage Pipeline (Stance / Heavy / Follow-Through / 1/32 Quantized)"] --> S1["Snapshot #1 (Pre-Step1: NO CO / NO Faction / Unrolled Crit)"]
    S1 --> P1["Step 1: Apply CO + Faction F₁ + Weakpoint + Crit Roll"]
    P1 --> S2["Snapshot #2 (Post-Step1/Procs: Contains V₁ CO / F₁ / V₁ Weakpoint / Rolled Crit & Procs)"]
    S1 -->|"Replayed on Tier-1 Yellow Crit as DoT-typed Hit 2"| MD["Melee Duplicate (0% CO · F¹ Direct / F² DoT · Fresh Crit & Status)"]
    S2 -->|"Broadcast to 20 m Neighbors on Active Electricity Window"| MI["Melee Influence (V₁ CO & HS Carried · F₁·F₂ Direct / F₁·F₂² DoT)"]
```

### 1. Melee Duplicate: Tier-1 Yellow Crit Replay & 0% Condition Overload

At Rank 5 (`25 / 40 / 55 / 70 / 85 / 100%` across Ranks 0–5), **Melee Duplicate** replays the swing on **exact Tier-1 yellow critical hits**:

1. **Strict Tier-1 gate evaluated after all crit buffs**: Non-crits (Tier 0) and orange/red crits (`Tier ≥ 2`) are rejected. **Blood Rush**, **Wrathful Advance**, **Arcane Avenger**, enemy **Puncture** stacks (`+5%–+25%`), and **Vigilante** crit tier-ups all resolve **before** the gate — so a Vigilante tier-up from yellow to orange disqualifies the hit from duplicating.
2. **Wide attack eligibility**: "Base Critical Hit" means Tier-1 crit, not light attacks only. **Light attacks, Heavy strikes, Thrown [Glaive](https://wfsim.app/weapons/Glaive) bounces, [Glaive](https://wfsim.app/weapons/Glaive) Heavy Detonations, Gunblade shots, [Quassus](https://wfsim.app/weapons/Quassus) heavy daggers, and Melee Energy Waves ([Exalted Blade](https://wfsim.app/weapons/Exalted_Blade), [Desert Wind](https://wfsim.app/weapons/Desert_Wind), [Syam](https://wfsim.app/weapons/Syam), [Corufell](https://wfsim.app/weapons/Corufell), [Hate](https://wfsim.app/weapons/Hate) Incarnon)** are all eligible. Melee slam radial waves have `0%` base crit (only eligible if flat crit buffs force a Tier-1 crit).
3. **Hit 2 drops Condition Overload (`0%` CO)**: Because Hit 2 clones the pre-Step1 snapshot and submits it as a DoT-typed hit, **Condition Overload is completely skipped on Hit 2** while **Pressure Point**, stance multipliers, heavy combo multipliers, follow-through, and weakpoint multipliers are preserved.
4. **Faction once & zero cross-triggers**: Hit 2 independently re-rolls crit (`Tier 0/1/2`) and status + forced procs, applies **Faction once (`F¹` direct, `F²` DoT)**, adds `+0` combo, triggers **Shattering Impact** a second time, and **cannot trigger Toxic Lash, Xata's Whisper, Melee Influence, or another Melee Duplicate**.

### 2. Melee Influence: Primary-Target Snapshot, 0%-Share Forced Procs & F³ Spread

**Melee Influence** has a flat `20%` chance on a melee Electricity status proc to open an `18 s` window (`20 m` radius at Rank 5, ignoring line of sight; cannot refresh while active):

1. **Eligible spread procs**: Spreads all **10 elemental status types** (Heat, Cold, Electricity, Toxin, Blast, Radiation, Gas, Magnetic, Viral, Corrosive), including **forced stance/heavy elemental procs**. Excludes physical (IPS), Void, Lifted, and **all script Extra Hit procs** (Toxic Lash Toxin, Xata Void, and Elemental Ammo procs never open or spread through Melee Influence).
2. **Carries the primary target's multipliers once**: Primary victim `V₁`'s **Condition Overload**, **melee weakpoint/headshot multiplier (`3×`)**, **crit**, and **Faction `F₁`** are baked into the spread packet once (written `B₁`). Each neighbor `V₂` within `20 m` takes a `1×` torso hit with **no Condition Overload re-evaluation** against `V₂`'s statuses and **no crit re-roll**.
3. **0%-share forced procs deal `0` direct damage yet full-strength DoTs**: Neighbor `V₂` multiplies the spread packet by its own Faction `F₂`:

```text
Spread Direct Hit  = (B₁ × F₂) × element share              (F₁ × F₂ = F² same faction; 0 if share is 0%)
Spread DoT / Blast = snapshots full (B₁ × F₂), ticks × F₂   (ignores share; F₁ × F₂² = F³ same faction)
```

That means even a `0%`-share forced stance proc spreads a full-damage DoT to every enemy within `20 m`.

---

## 7. Common Misconceptions

1. **Misconception: "Xata's Whisper and Toxic Lash share the same hidden physical panel mismatch on projectile weapons."**  
   → **Actual mechanic**: Only **Toxic Lash** always reads the weapon's active impact behavior (producing the 271 mismatched modes). **Xata's Whisper** checks for a projectile entity first and reads the **projectile's direct-impact panel** — so it matches the direct-hit card on direct impacts, while still reading the projectile's direct-impact panel on projectile radial explosions (such as **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon AoE). **Elemental Ammo** (**Silken Stride**, **Resupply**, **Demonium Rune**, **Sangodae**, **Gastroparesis**, **[Reconifex](https://wfsim.app/weapons/Reconifex)**) copies the landed quantized hit directly and never reads any hidden panel.
2. **Misconception: "Thrown glaive attacks get Toxic Lash's `2×` melee multiplier."**  
   → **Actual mechanic**: Only direct melee swings, follow-through cleave, and melee slams receive `2×` (`60% × Str`). Airborne **thrown glaive flights and heavy detonations** settle as ranged hits (`1×`, `30% × Str`) while reading the throw behavior's `33.3% / 33.3% / 33.3%` hidden physical split.
3. **Misconception: "A headshot kill finished by Xata's Whisper or Resupply stacks Primary Deadhead, Galvanized Scope, or Cyte-09's Evade."**  
   → **Actual mechanic**: Both Xata's Whisper and Elemental Ammo construct synthetic damage packets with no weakpoint hit proxy. Standard on-kill conditions (**Primary Merciless**, **Galvanized Chamber**) and plain head-part conditions (**Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**) are credited, while weakpoint hit-proxy conditions (**Primary/Secondary Deadhead**, **Galvanized Scope/Crosshairs**, **Evade** extension) are **not** credited.
4. **Misconception: "Xata's Whisper above 100% status chance applies multiple Void procs per hit, or can double-roll Devouring Attrition into `441×`."**  
   → **Actual mechanic**: Xata's Whisper executes a single random status roll capped at **1 Void stack per hit**, and temporarily suppresses **Devouring Attrition** during execution so the `21×` non-crit multiplier is inherited once and never squared.
5. **Misconception: "Melee Duplicate only works on light attacks and copies Condition Overload onto Hit 2."**  
   → **Actual mechanic**: **Melee Duplicate** triggers on any **Tier-1 yellow crit** from light strikes, heavy strikes, thrown glaives/detonations, gunblades, **[Quassus](https://wfsim.app/weapons/Quassus)** daggers, or melee energy waves (**[Exalted Blade](https://wfsim.app/weapons/Exalted_Blade)**, **[Desert Wind](https://wfsim.app/weapons/Desert_Wind)**, **[Syam](https://wfsim.app/weapons/Syam)**, **[Corufell](https://wfsim.app/weapons/Corufell)**, **[Hate](https://wfsim.app/weapons/Hate)** Incarnon). Because Hit 2 replays the pre-Step1 snapshot as a DoT-typed hit, it receives **`0%` Condition Overload**, applies Faction once (`F¹`), and cannot trigger Toxic Lash, Xata's Whisper, or Melee Influence.
6. **Misconception: "A `0%`-share forced elemental proc (such as a stance-forced proc) deals zero DoT when spread by Melee Influence."**  
   → **Actual mechanic**: On `0%`-share forced elemental procs, **Melee Influence** deals `0` direct spread damage to neighbors within `20 m`, yet the spread status proc still snapshots the **full** primary-target hit base (`V₁` Condition Overload, weakpoint, crit, and `F₁ · F₂² = F³` in same-faction crowds).
7. **Misconception: "Elemental bracket scaling on Toxic Lash and Xata's Whisper is uncapped."**  
   → **Actual mechanic**: During bracket reconstruction, if any single modded damage channel exceeds `15.96875×` (`511/32`), channel normalization clamps it to `15.96875×` and scales all other channels down proportionally, compressing the final bracket sum.

---

## 8. Quick Reference Summary

| Question | Answer |
| --- | --- |
| How many times does Faction Damage apply? | Weapon hit `F¹` → Extra Hit `F²` → Extra Hit DoT **`F³`** (and **Xata's Whisper** off a Blast detonation hits `F³` on the direct Extra Hit). |
| Why do Extra Hit DoTs hit so hard? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus `F³`. |
| Why do Xata / Resupply headshot kills fail to stack Deadhead? | Script-created Extra Hit packets carry no weakpoint hit proxy, so weakpoint-kill conditions (**Deadhead**, **Galvanized Scope**, **Evade**) do not credit them. |
| How do Toxic Lash, Xata's Whisper & Elemental Ammo differ on projectiles? | **Toxic Lash** reads the weapon's hidden impact behavior (271 mismatched modes; thrown glaives `1×`); **Xata's Whisper** reads the projectile's **direct-impact** panel (even on AoE explosions); **Elemental Ammo** (**Silken Stride**, **Resupply**, **Demonium Rune**, **Sangodae**, **Gastroparesis**, **[Reconifex](https://wfsim.app/weapons/Reconifex)**) copies the quantized landed hit directly. |
| Do multiple Elemental Ammo buffs stack on one gun, or work in Incarnon Form? | **No** — all 6 share **one** slot (`Silken Stride` `Max` > `Resupply` / `Demonium Rune` / `Sangodae` / `Gastroparesis` `Medium` > `Reconifex` `Low`) and stop in **Incarnon Forms**, though **Demonium Rune's `+30% × Str` Fire Rate** stays active in both cases. |
| How does Acid Shells interact with Extra Hits on [Sobek](https://wfsim.app/weapons/Sobek)? | Acid Shells scales by `F¹` and triggers Extra Hits at `F²` (DoT `F³`) on surviving neighbors; direct Extra Hit kills chain Acid Shells, whereas Extra Hit status kills do not (Update 44.1.3). |
| Which Extra Hit triggers off Blast detonations? | **Xata's Whisper only** — firing on both `1.5 s` expiries and every surviving neighbor in a `5 m` 10-stack/on-death Blast AoE at `F³` + restored weapon bracket. |
| Why do Melee Duplicate and Melee Influence behave so differently? | **Melee Duplicate** replays the pre-CO snapshot (`0%` CO, `F¹`, Tier-1 yellow crits only, no Toxic Lash/Xata/Influence); **Melee Influence** broadcasts the post-CO primary hit to `20 m` (`F²` direct, `F³` full-base DoT even on `0%`-share forced procs). |

---

*Compiled by **WFSim** — free to share with attribution. Explore more weapon mechanics and exact damage calculations at [wfsim.app](https://wfsim.app).*

## Appendix: Complete Weapon Hidden Physical Panel Index

### Custom Inherited Hidden IPS (49)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Alt-Fire | Primary | 60% / 10% / 30% | 37% / 29% / 34% |
| [Akarius](https://wfsim.app/weapons/Akarius) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime) | — | Secondary | 100% / 0% / 0% | 10% / 80% / 10% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Base | Primary | 0% / 0% / 0% | 75% / 15% / 10% |
| [Arbucep](https://wfsim.app/weapons/Arbucep) | — | Archgun | 0% / 0% / 0% | 40% / 35% / 25% |
| [Attica](https://wfsim.app/weapons/Attica) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Base | Secondary | 5% / 55% / 40% | 15% / 70% / 15% |
| [Basmu](https://wfsim.app/weapons/Basmu) | — | Primary | 0% / 0% / 0% | 35% / 35% / 30% |
| [Bubonico](https://wfsim.app/weapons/Bubonico) | Base | Primary | 4.9% / 31.7% / 46.3% | 40% / 35% / 25% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Base | Primary | 50% / 40% / 10% | 80% / 15% / 5% |
| [Coda Hema](https://wfsim.app/weapons/Coda_Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime) | — | Archgun | 44.8% / 0% / 0% | 80% / 10% / 10% |
| [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime) | — | Secondary | 90% / 5% / 5% | 10% / 80% / 10% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Base | Primary | 20% / 36% / 44% | 28% / 42% / 30% |
| [Fluctus](https://wfsim.app/weapons/Fluctus) | — | Archgun | 20% / 10% / 70% | 10% / 10% / 80% |
| [Fulmin](https://wfsim.app/weapons/Fulmin) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime) | — | Primary | 20% / 0% / 0% | 40% / 5% / 55% |
| [Grattler](https://wfsim.app/weapons/Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Grimoire](https://wfsim.app/weapons/Grimoire) | Alt-Fire | Secondary | 0% / 0% / 0% | 43% / 10% / 47% |
| [Harpak](https://wfsim.app/weapons/Harpak) | Base | Primary | 10% / 75% / 15% | 75% / 15% / 10% |
| [Hema](https://wfsim.app/weapons/Hema) | — | Primary | 0% / 0% / 0% | 25% / 25% / 50% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Base | Secondary | 6% / 86% / 8% | 60% / 10% / 30% |
| [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr) | — | Primary | 100% / 0% / 0% | 37% / 29% / 34% |
| [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) | — | Archgun | 10% / 80% / 10% | 40% / 35% / 25% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Base | Secondary | 40% / 0% / 60% | 10% / 80% / 10% |
| [Mara Detron](https://wfsim.app/weapons/Mara_Detron) | — | Secondary | 0% / 0% / 0% | 50% / 25% / 25% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Base | Primary | 1% / 9% / 90% | 15% / 70% / 15% |
| [Onos](https://wfsim.app/weapons/Onos) | — | Secondary | 0% / 100% / 0% | 30% / 70% / 0% |
| [Prisma Twin Gremlins](https://wfsim.app/weapons/Prisma_Twin_Gremlins) | — | Secondary | 11% / 47% / 42% | 10% / 70% / 20% |
| [Riot-848](https://wfsim.app/weapons/Riot-848) | — | Secondary | 0% / 100% / 0% | 25% / 25% / 50% |
| [Shedu](https://wfsim.app/weapons/Shedu) | — | Primary | 0% / 0% / 0% | 40% / 35% / 25% |
| [Spira](https://wfsim.app/weapons/Spira) | — | Secondary | 10% / 60% / 30% | 10% / 85% / 5% |
| [Steflos](https://wfsim.app/weapons/Steflos) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime) | — | Primary | 40.6% / 0% / 0% | 26% / 26% / 48% |
| [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos) | Aimed | Secondary | 40% / 32% / 28% | 43% / 10% / 47% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_primary) | — | Primary | 72.9% / 0% / 0% | 0% / 50% / 50% |
| [Tombfinger](https://wfsim.app/weapons/tombfinger_secondary) | — | Secondary | 42.5% / 26.6% / 0% | 0% / 50% / 50% |
| [Trumna](https://wfsim.app/weapons/Trumna) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 40% / 5% / 55% |
| [Twin Gremlins](https://wfsim.app/weapons/Twin_Gremlins) | — | Secondary | 33.3% / 33.3% / 33.3% | 10% / 70% / 20% |
| [Velocitus](https://wfsim.app/weapons/Velocitus) | — | Archgun | 25% / 25% / 25% | 40% / 35% / 25% |
| [Zakti](https://wfsim.app/weapons/Zakti) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime) | — | Secondary | 40% / 60% / 0% | 25% / 25% / 50% |
| [Zhuge](https://wfsim.app/weapons/Zhuge) | — | Primary | 5% / 75% / 20% | 15% / 70% / 15% |
| [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime) | — | Primary | 20% / 45% / 35% | 15% / 70% / 15% |
| [Zymos](https://wfsim.app/weapons/Zymos) | — | Secondary | 40% / 60% / 0% | 43% / 10% / 47% |

### Pure Impact (100% / 0% / 0%) (27)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Buzlok](https://wfsim.app/weapons/Buzlok) | Alt-Fire | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Carmine Penta](https://wfsim.app/weapons/Carmine_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [EFV-8 Mars](https://wfsim.app/weapons/EFV-8_Mars) | Charged | Secondary | 26.7% / 73.3% / 0% | 100% / 0% / 0% |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Primary | 0% / 25% / 0% | 100% / 0% / 0% |
| [Epitaph](https://wfsim.app/weapons/Epitaph) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime) | — | Secondary | 40% / 15% / 45% | 100% / 0% / 0% |
| [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris) | — | Primary | 70% / 30% / 0% | 100% / 0% / 0% |
| [Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Lanka](https://wfsim.app/weapons/Lanka) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Latron](https://wfsim.app/weapons/Latron) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith) | Incarnon Explosion | Primary | 0% / 50% / 0% | 100% / 0% / 0% |
| [Miter](https://wfsim.app/weapons/Miter) | Charged | Primary | 5% / 5% / 90% | 100% / 0% / 0% |
| [Nagantaka](https://wfsim.app/weapons/Nagantaka) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) | Alt-Fire | Primary | 1% / 9% / 90% | 100% / 0% / 0% |
| [Ogris](https://wfsim.app/weapons/Ogris) | — | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Panthera](https://wfsim.app/weapons/Panthera) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) | — | Primary | 20% / 10% / 70% | 100% / 0% / 0% |
| [Penta](https://wfsim.app/weapons/Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Incarnon | Primary | 0% / 0% / 57.1% | 100% / 0% / 0% |
| [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) | Incarnon | Secondary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Purgator 1](https://wfsim.app/weapons/Purgator_1) | — | Primary | 45% / 55% / 0% | 100% / 0% / 0% |
| [Secura Penta](https://wfsim.app/weapons/Secura_Penta) | Explosion | Primary | 0% / 0% / 0% | 100% / 0% / 0% |
| [Tonkor](https://wfsim.app/weapons/Tonkor) | — | Primary | 0% / 100% / 0% | 100% / 0% / 0% |
| [Vulklok](https://wfsim.app/weapons/Vulklok) | — | Companion | 0% / 0% / 0% | 100% / 0% / 0% |

### Pure Elemental — 0% Physical (0% / 0% / 0%) (10)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Afentis](https://wfsim.app/weapons/Afentis) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Base | Primary | 20% / 60% / 20% | 0% / 0% / 0% |
| [Astilla](https://wfsim.app/weapons/Astilla) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime) | — | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Battacor](https://wfsim.app/weapons/Battacor) | — | Primary | 0% / 36.4% / 0% | 0% / 0% / 0% |
| [Cedo](https://wfsim.app/weapons/Cedo) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime) | Alt-Fire | Primary | 0% / 0% / 100% | 0% / 0% / 0% |
| [Corinth](https://wfsim.app/weapons/Corinth) | Alt-Fire | Primary | 100% / 0% / 0% | 0% / 0% / 0% |
| [Felarx](https://wfsim.app/weapons/Felarx) | Incarnon | Primary | 33.3% / 0% / 0% | 0% / 0% / 0% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Base | Secondary | 0% / 20% / 0% | 0% / 0% / 0% |

### Pure Slash (0% / 0% / 100%) (2)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Komorex](https://wfsim.app/weapons/Komorex) | — | Primary | 10% / 42% / 48% | 0% / 0% / 100% |
| [Mandonel](https://wfsim.app/weapons/Mandonel) | — | Archgun | 0% / 22.2% / 0% | 0% / 0% / 100% |

### Pure Puncture (0% / 100% / 0%) (1)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Harpak](https://wfsim.app/weapons/Harpak) | Alt-Fire | Primary | 40% / 50% / 10% | 0% / 100% / 0% |

### Default Equal Thirds (33.3% / 33.3% / 33.3%) (182)

| Weapon | Mode | Slot | Card IPS (I/P/S) | Hidden IPS (I/P/S) |
| --- | :---: | :---: | :---: | :---: |
| [Acceltra](https://wfsim.app/weapons/Acceltra) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Acrid](https://wfsim.app/weapons/Acrid) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Aegrit](https://wfsim.app/weapons/Aegrit) | — | Secondary | 50% / 20% / 30% | 33.3% / 33.3% / 33.3% |
| [Aeolak](https://wfsim.app/weapons/Aeolak) | Base | Primary | 25% / 38.3% / 28.3% | 33.3% / 33.3% / 33.3% |
| [Afentis](https://wfsim.app/weapons/Afentis) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime) | Alt-Fire | Primary | 60% / 30% / 10% | 33.3% / 33.3% / 33.3% |
| [Akbolto](https://wfsim.app/weapons/Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime) | — | Secondary | 10% / 86% / 4% | 33.3% / 33.3% / 33.3% |
| [Aksondol](https://wfsim.app/weapons/Aksondol) | — | Secondary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Alternox](https://wfsim.app/weapons/Alternox) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Alt-Fire | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Angstrum](https://wfsim.app/weapons/Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Charged | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Ballistica](https://wfsim.app/weapons/Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Bolto](https://wfsim.app/weapons/Bolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Base | Primary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Boltor](https://wfsim.app/weapons/Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Bubonico](https://wfsim.app/weapons/Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cantare](https://wfsim.app/weapons/Cantare) | — | Secondary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Castanas](https://wfsim.app/weapons/Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_primary) | — | Primary | 41.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Catchmoon](https://wfsim.app/weapons/catchmoon_secondary) | — | Secondary | 36.5% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cerata](https://wfsim.app/weapons/Cerata) | Throw | Melee | 16.4% / 19.4% / 25.9% | 33.3% / 33.3% / 33.3% |
| [Cernos](https://wfsim.app/weapons/Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Base | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cestra](https://wfsim.app/weapons/Cestra) | Incarnon | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Cinta](https://wfsim.app/weapons/Cinta) | — | Primary | 0% / 80% / 20% | 33.3% / 33.3% / 33.3% |
| [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Coda Pathocyst](https://wfsim.app/weapons/Coda_Pathocyst) | Throw | Melee | 16.5% / 15.2% / 26.9% | 33.3% / 33.3% / 33.3% |
| [Coda Sporothrix](https://wfsim.app/weapons/Coda_Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Coda Tysis](https://wfsim.app/weapons/Coda_Tysis) | — | Secondary | 23.7% / 42.1% / 34.2% | 33.3% / 33.3% / 33.3% |
| [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cortege](https://wfsim.app/weapons/Cortege) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Alt-Fire | Secondary | 4% / 42% / 54% | 33.3% / 33.3% / 33.3% |
| [Cyanex](https://wfsim.app/weapons/Cyanex) | Base | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Daikyu](https://wfsim.app/weapons/Daikyu) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime) | — | Primary | 30% / 40% / 30% | 33.3% / 33.3% / 33.3% |
| [Dera](https://wfsim.app/weapons/Dera) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Dera Vandal](https://wfsim.app/weapons/Dera_Vandal) | — | Primary | 20% / 75% / 5% | 33.3% / 33.3% / 33.3% |
| [Despair](https://wfsim.app/weapons/Despair) | Base | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Despair](https://wfsim.app/weapons/Despair) | Incarnon | Secondary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Detron](https://wfsim.app/weapons/Detron) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Drakgoon](https://wfsim.app/weapons/Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Dread](https://wfsim.app/weapons/Dread) | Base | Primary | 5% / 5% / 90% | 33.3% / 33.3% / 33.3% |
| [Dread](https://wfsim.app/weapons/Dread) | Incarnon | Primary | 25% / 0% / 25% | 33.3% / 33.3% / 33.3% |
| [Dual Cestra](https://wfsim.app/weapons/Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Evensong](https://wfsim.app/weapons/Evensong) | — | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Exergis](https://wfsim.app/weapons/Exergis) | — | Primary | 3.7% / 22.2% / 48.1% | 33.3% / 33.3% / 33.3% |
| [Falcor](https://wfsim.app/weapons/Falcor) | Throw | Melee | 8% / 16% / 32% | 33.3% / 33.3% / 33.3% |
| [Ferrox](https://wfsim.app/weapons/Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Base | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Fusilai](https://wfsim.app/weapons/Fusilai) | Semi-Auto | Secondary | 0% / 40% / 60% | 33.3% / 33.3% / 33.3% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Glaive](https://wfsim.app/weapons/Glaive) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Glaive Prime](https://wfsim.app/weapons/Glaive_Prime) | Throw | Melee | 15% / 15% / 70% | 33.3% / 33.3% / 33.3% |
| [Gorgon](https://wfsim.app/weapons/Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Gorgon Wraith](https://wfsim.app/weapons/Gorgon_Wraith) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Grimoire](https://wfsim.app/weapons/Grimoire) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Halikar](https://wfsim.app/weapons/Halikar) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Halikar Wraith](https://wfsim.app/weapons/Halikar_Wraith) | Throw | Melee | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Helstrum](https://wfsim.app/weapons/Helstrum) | — | Companion | 55% / 45% / 0% | 33.3% / 33.3% / 33.3% |
| [Higasa](https://wfsim.app/weapons/Higasa) | — | Primary | 0% / 60% / 40% | 33.3% / 33.3% / 33.3% |
| [Hikou](https://wfsim.app/weapons/Hikou) | — | Secondary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime) | — | Secondary | 10% / 85% / 5% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Cold Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Electric Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | Heat Quill | Secondary | 6% / 86% / 8% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Javlok](https://wfsim.app/weapons/Javlok) | Base | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kestrel](https://wfsim.app/weapons/Kestrel) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kestrel Prime](https://wfsim.app/weapons/Kestrel_Prime) | Throw | Melee | 80% / 10% / 10% | 33.3% / 33.3% / 33.3% |
| [Kompressa](https://wfsim.app/weapons/Kompressa) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kulstar](https://wfsim.app/weapons/Kulstar) | — | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Kunai](https://wfsim.app/weapons/Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga) | — | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Kuva Drakgoon](https://wfsim.app/weapons/Kuva_Drakgoon) | — | Primary | 10% / 10% / 80% | 33.3% / 33.3% / 33.3% |
| [Kuva Seer](https://wfsim.app/weapons/Kuva_Seer) | — | Secondary | 20% / 52% / 28% | 33.3% / 33.3% / 33.3% |
| [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Laetum](https://wfsim.app/weapons/Laetum) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur](https://wfsim.app/weapons/Larkspur) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) | Charged | Archgun | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Laser Rifle](https://wfsim.app/weapons/Laser_Rifle) | — | Companion | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Lenz](https://wfsim.app/weapons/Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex](https://wfsim.app/weapons/Lex) | Incarnon | Secondary | 30% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Lex Prime](https://wfsim.app/weapons/Lex_Prime) | Incarnon | Secondary | 33.3% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Miter](https://wfsim.app/weapons/Miter) | Incarnon | Primary | 20% / 10% / 70% | 33.3% / 33.3% / 33.3% |
| [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai) | Base | Secondary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai) | Incarnon | Secondary | 20% / 35% / 45% | 33.3% / 33.3% / 33.3% |
| [MK1-Paris](https://wfsim.app/weapons/MK1-Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [MK1-Paris](https://wfsim.app/weapons/MK1-Paris) | Incarnon | Primary | 16.7% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [MK1-Strun](https://wfsim.app/weapons/MK1-Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Alt-Fire | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Morgha](https://wfsim.app/weapons/Morgha) | Base | Archgun | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Multron](https://wfsim.app/weapons/Multron) | — | Companion | 0% / 100% / 0% | 33.3% / 33.3% / 33.3% |
| [Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta) | Base | Primary | 10% / 60% / 30% | 33.3% / 33.3% / 33.3% |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | — | Primary | 0% / 72% / 28% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Alt-Fire | Primary | 0% / 25% / 25% | 33.3% / 33.3% / 33.3% |
| [Nunchasa](https://wfsim.app/weapons/Nunchasa) | Charged | Primary | 0% / 50% / 0% | 33.3% / 33.3% / 33.3% |
| [Orvius](https://wfsim.app/weapons/Orvius) | Throw | Melee | 20% / 5% / 75% | 33.3% / 33.3% / 33.3% |
| [Paracyst](https://wfsim.app/weapons/Paracyst) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Base | Primary | 5% / 80% / 15% | 33.3% / 33.3% / 33.3% |
| [Paris](https://wfsim.app/weapons/Paris) | Incarnon | Primary | 20.6% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Base | Primary | 2.5% / 80% / 17.5% | 33.3% / 33.3% / 33.3% |
| [Paris Prime](https://wfsim.app/weapons/Paris_Prime) | Incarnon | Primary | 19.2% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Pathocyst](https://wfsim.app/weapons/Pathocyst) | Throw | Melee | 17% / 14.9% / 27.1% | 33.3% / 33.3% / 33.3% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Charged | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Phenmor](https://wfsim.app/weapons/Phenmor) | Base | Primary | 0% / 30% / 70% | 33.3% / 33.3% / 33.3% |
| [Prime Laser Rifle](https://wfsim.app/weapons/Prime_Laser_Rifle) | — | Companion | 10% / 70% / 20% | 33.3% / 33.3% / 33.3% |
| [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) | Charged | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Prisma Gorgon](https://wfsim.app/weapons/Prisma_Gorgon) | Incarnon | Primary | 20% / 60% / 20% | 33.3% / 33.3% / 33.3% |
| [Prisma Lenz](https://wfsim.app/weapons/Prisma_Lenz) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Prisma Tetra](https://wfsim.app/weapons/Prisma_Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Proboscis Cernos](https://wfsim.app/weapons/Proboscis_Cernos) | — | Primary | 37% / 11% / 52% | 33.3% / 33.3% / 33.3% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quanta Vandal](https://wfsim.app/weapons/Quanta_Vandal) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Quellor](https://wfsim.app/weapons/Quellor) | Alt-Fire | Primary | 42.9% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica) | Charged | Secondary | 5% / 90% / 5% | 33.3% / 33.3% / 33.3% |
| [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica) | Incarnon | Secondary | 0% / 0% / 100% | 33.3% / 33.3% / 33.3% |
| [Rakta Cernos](https://wfsim.app/weapons/Rakta_Cernos) | — | Primary | 90% / 5% / 5% | 33.3% / 33.3% / 33.3% |
| [Sancti Castanas](https://wfsim.app/weapons/Sancti_Castanas) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Scourge](https://wfsim.app/weapons/Scourge) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Scyotid](https://wfsim.app/weapons/Scyotid) | Semi-Auto | Secondary | 0% / 20% / 0% | 33.3% / 33.3% / 33.3% |
| [Secura Dual Cestra](https://wfsim.app/weapons/Secura_Dual_Cestra) | — | Secondary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Alt-Fire | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Sepulcrum](https://wfsim.app/weapons/Sepulcrum) | Base | Secondary | 20% / 56% / 24% | 33.3% / 33.3% / 33.3% |
| [Simulor](https://wfsim.app/weapons/Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Spira Prime](https://wfsim.app/weapons/Spira_Prime) | — | Secondary | 10% / 80% / 10% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_primary) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporelacer](https://wfsim.app/weapons/sporelacer_secondary) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Sporothrix](https://wfsim.app/weapons/Sporothrix) | — | Primary | 27% / 31% / 42% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Base | Primary | 14% / 32% / 54% | 33.3% / 33.3% / 33.3% |
| [Stahlta](https://wfsim.app/weapons/Stahlta) | Charged | Primary | 20% / 30% / 50% | 33.3% / 33.3% / 33.3% |
| [Staticor](https://wfsim.app/weapons/Staticor) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stinger](https://wfsim.app/weapons/Stinger) | — | Companion | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun](https://wfsim.app/weapons/Strun) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Prime](https://wfsim.app/weapons/Strun_Prime) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Strun Wraith](https://wfsim.app/weapons/Strun_Wraith) | Incarnon | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Stug](https://wfsim.app/weapons/Stug) | Incarnon | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Supra](https://wfsim.app/weapons/Supra) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Supra Vandal](https://wfsim.app/weapons/Supra_Vandal) | — | Primary | 10% / 75% / 15% | 33.3% / 33.3% / 33.3% |
| [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor) | Incarnon | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Synoid Simulor](https://wfsim.app/weapons/Synoid_Simulor) | — | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Talons](https://wfsim.app/weapons/Talons) | — | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Akbolto](https://wfsim.app/weapons/Telos_Akbolto) | — | Secondary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor) | Base | Primary | 10% / 90% / 0% | 33.3% / 33.3% / 33.3% |
| [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor) | Incarnon | Primary | 10% / 30% / 60% | 33.3% / 33.3% / 33.3% |
| [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) | Alt-Fire | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) | Base | Secondary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos) | Base | Secondary | 40% / 32% / 28% | 33.3% / 33.3% / 33.3% |
| [Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy) | — | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox) | Alt-Fire | Primary | 70% / 15% / 15% | 33.3% / 33.3% / 33.3% |
| [Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx) | Alt-Fire | Secondary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta) | Alt-Fire | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Spirex](https://wfsim.app/weapons/Tenet_Spirex) | — | Secondary | 33.3% / 16.7% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra) | Alt-Fire | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra) | Base | Primary | 22% / 56% / 22% | 33.3% / 33.3% / 33.3% |
| [Tetra](https://wfsim.app/weapons/Tetra) | — | Primary | 20% / 80% / 0% | 33.3% / 33.3% / 33.3% |
| [Tysis](https://wfsim.app/weapons/Tysis) | — | Secondary | 18.4% / 46.9% / 34.7% | 33.3% / 33.3% / 33.3% |
| [Vectis](https://wfsim.app/weapons/Vectis) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime) | Incarnon | Primary | 0% / 0% / 0% | 33.3% / 33.3% / 33.3% |
| [Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge) | Throw | Melee | 51% / 3% / 46% | 33.3% / 33.3% / 33.3% |
| [Xoris](https://wfsim.app/weapons/Xoris) | Throw | Melee | 20% / 34% / 46% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Alt-Fire | Primary | 30% / 50% / 20% | 33.3% / 33.3% / 33.3% |
| [Zarr](https://wfsim.app/weapons/Zarr) | Base | Primary | 100% / 0% / 0% | 33.3% / 33.3% / 33.3% |

