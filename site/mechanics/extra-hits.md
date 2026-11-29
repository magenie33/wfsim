> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/mechanics/extra-hits | Updated: 2026-11-29 | 中文: https://wfsim.app/mechanics/zh/extra-hits | Reuse: https://wfsim.app/reuse

# [Warframe] Extra Hits & Hidden Physical Panels Mechanics Guide

> **Author & Attribution**: WFSim | [wfsim.app](https://wfsim.app)  
> **Scope**: Unified Extra Hit damage formula, the Faction triple-dip ladder, status DoT base replacement, **Xata's Whisper**'s weapon-bound damage packet & Blast detonation synergy, and **Toxic Lash**'s hidden Impact/Puncture/Slash panel mismatch across projectile weapons and thrown melee.

---

## Key Formulas

* **Extra Hit Direct Damage**:
  $$\text{Extra Hit Damage} = \text{Trigger Hit} \times \text{Extra Hit \%} \times \text{Bracket Correction} \times \text{Second Part Multiplier} \times F$$
  * $F = 1 + \text{Faction Bonus}$. Because the triggering hit already carries $F^1$, the Extra Hit itself carries **$F^2$**.
  * **Second Part Multiplier**: Only **Xata's Whisper** preserves the triggering hit's body part and applies the weakpoint/headshot multiplier a second time; **Toxic Lash**, **Resupply**, and all other members force a `1×` body landing.
  * **Bracket Correction**: `1` for **Resupply** (copies the landed hit); **Xata's Whisper** reads the projectile entity's own panel on projectile weapons (and restores the full weapon elemental/physical bracket on **Blast detonations**); **Toxic Lash** always re-evaluates the bracket from the weapon's own impact behavior panel, which diverges from the arsenal card on projectile weapons and thrown melee.
* **The Faction Ladder**:
  $$\text{Weapon Hit } F^1 \;\longrightarrow\; \text{Extra Hit } F^2 \;\longrightarrow\; \text{Extra Hit Status DoT } F^3$$
* **Extra Hit Status DoT Tick**:
  $$\text{DoT Tick} = 0.5 \times \text{Extra Hit Damage} \times (1 + \text{Matching Element \%}) \times S \times F$$
  * Ordinary weapon status procs read `Modded Base Damage` (excluding elemental mods). A **damaging Extra Hit** replaces that base with the Extra Hit's own damage, pulling all elemental mods into the DoT base and adding a third Faction layer ($F^3$).
  * A **0-damage Extra Hit (Primary Debilitate)** replaces nothing and falls back to the triggering hit's `Modded Base Damage`.
* **Toxic Lash Hidden Physical Bracket (Projectile Mismatch)**:
  $$\text{Card Bracket} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{card}}_k \cdot m_k \qquad\text{vs.}\qquad \text{Toxic Lash Bracket} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{hidden}}_k \cdot m_k$$
  * $\Sigma E$ is total elemental mod bonus, $m_k$ is the Impact/Puncture/Slash mod (or Riven) bonus, and $w^{\text{hidden}}_k$ is the hidden Impact / Puncture / Slash share stored on the weapon's active impact behavior.

---

## 1. What an Extra Hit Is

Most elemental buffs in Warframe (such as **Shock Trooper** or **Venom Dose**) simply add percentage elemental damage into the weapon's existing mod pool. An **Extra Hit** works differently: whenever a weapon hit strikes a living target, it spawns a **separate secondary damage instance** beside the original hit, pops its own damage number, and runs its own status application.

```mermaid
flowchart LR
  A["Weapon Hit Instance<br/>Crit · Body Part · F¹"] -->|"Killing blow stops<br/>Extra Hit"| K["Target Dies (No Extra Hit)"]
  A -->|"Target survives"| B["Extra Hit Instance<br/>× Share × Bracket × F²"]
  B --> C["Separate Damage Number<br/>Inherits Crit · No Second Crit"]
  B --> D["Independent Status<br/>Forced or Weapon SC"]
  D --> E["Status DoT<br/>Uses Extra Hit as Base · F³"]
```

Every Extra Hit obeys five shared rules:

1. **Per-pellet / per-instance triggering**: Every multishot pellet, direct impact, and radial explosion triggers its own Extra Hit.
2. **Killed-target gate**: If the triggering hit kills the enemy, the Extra Hit does not fire. Conversely, if the Extra Hit finishes the enemy, the kill is credited to the weapon (triggering on-kill Arcanes and Galvanized stacks).
3. **Crit inherited, never re-rolled**: Because the Extra Hit multiplies the finished trigger hit, it inherits the hit's crit multiplier, but cannot roll its own crit and cannot re-roll **Devouring Attrition** (2000% non-crit) into `21 × 21 = 441×`.
4. **Independent status**: The Extra Hit carries a pure single-element packet and either forces a **100% guaranteed proc** or rolls the weapon's own status chance independently.
5. **Standard target mitigation**: The Extra Hit resolves through target health, armor, shields, and resistances like any real hit (Void deals `×1.5` against Overguard; Toxin bypasses shields).

---

## 2. Core Formula & the Faction Triple-Dip Ladder

### 1. Why Extra Hits Add a Faction Layer

Rather than rebuilding damage from scratch, an Extra Hit multiplies the triggering hit's finished damage by its percentage share and another Faction multiplier:

$$\text{Extra Hit Damage} = \text{Trigger Hit} \times \text{Extra Hit \%} \times \text{Bracket Correction} \times \text{Second Part Multiplier} \times (1 + \text{Faction Bonus})$$

Because `Trigger Hit` already carries `F¹`, applying `F` outside produces a clean three-rung ladder:

| Damage Step | Faction Exponent | Primed Bane (+55% → $F=1.55$) | Roar (+100%) + Primed Bane ($F=2.55$) |
| :--- | :---: | :---: | :---: |
| Direct Weapon Hit | $F^1$ | `1.55×` | `2.55×` |
| Ordinary Status DoT / Blast Detonation | $F^2$ | `2.40×` | `6.50×` |
| **Extra Hit Direct Damage** | **$F^2$** | **`2.40×`** | **`6.50×`** |
| **Status DoT Created by Extra Hit** | **$F^3$** | **`3.72×`** | **`16.58×`** |

### 2. Xata's Whisper × Blast Detonation Triple-Dip

A **Blast** detonation (at 10 stacks or expiry) deals radial damage that already carries **$F^2$** and excludes elemental mods (`bracket = 1`).

**Xata's Whisper** is the **only** Extra Hit triggered by Blast detonations — Toxic Lash explicitly rejects proc-sourced hits, and Resupply does not trigger off Blast detonations either. When Xata's Whisper fires off a Blast detonation, it does two things at once:
1. Multiplies by Faction a **third time**, putting the Extra Hit direct damage itself at **$F^3$**;
2. Restores the triggering weapon's full elemental/physical bracket that the detonation itself did not receive.

With `265` Modded Base (`100` base + `+165%` damage), `+180%` total elemental (`2.80×`), `+55%` Faction (`F = 1.55`), and `100%` Strength (`26%` Xata's Whisper):
* **10-Stack Blast Detonation** ($F^2$, no elemental mods): `3.0 × 265 × 1.55² = 1,910.0`
* **Xata's Whisper off that Detonation** ($F^3$ + restored `2.80×` bracket): `1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2`

That single `26%` Xata hit (`2,155.2`) out-damages the 10-stack Blast detonation itself (`1,910.0`) by **13%** (`1.13×`), and is **4.65×** larger than Xata off an ordinary direct body shot (`463.5`).

---

## 3. Extra Hit Status Base & Elemental Double-Dip

### 1. Damaging Extra Hits Pull Elemental Mods into the DoT Base

An ordinary weapon DoT (Heat, Toxin, Electricity, Gas) reads `Modded Base Damage`, which **excludes elemental mods**; matching elemental mods appear only once outside.

A DoT created by a **damaging Extra Hit** instead uses the **Extra Hit's own damage as `Modded Base Damage`**:

$$\text{Extra Hit DoT Tick} = 0.5 \times \underbrace{\Big(\text{Trigger Hit} \times \text{Share} \times \text{Bracket Correction} \times F\Big)}_{\text{already contains all elements and } F^2} \times (1 + \text{Matching Element \%}) \times S \times F$$

Two major consequences follow immediately:
* **Every elemental mod enters the DoT base**: Mods like Cold or Heat normally never boost a Toxin proc, but under Toxic Lash (or Toxin Resupply) they enlarge the trigger hit, which enlarges the Extra Hit, which becomes the Toxin DoT base.
* **Matching elements double-dip**: A `+90% Toxin` mod scales Toxic Lash's Extra Hit via the total elemental bracket, then scales its forced Toxin proc a second time via `(1 + 0.90)`.

### 2. The 0-Damage Rule (Primary Debilitate)

**Primary Debilitate** splits a 10-stack combined status into its constituent base element via a **0%-damage Extra Hit with a 100% forced proc**.

Because a 0-damage Extra Hit replaces nothing, its status DoT falls back to the **triggering hit's own `Modded Base Damage`** (elemental mods excluded), while still advancing the Faction ladder to **$F^3$**. One rule covers the entire category:
> **A damaging Extra Hit replaces the status base with its own damage; a 0-damage Extra Hit replaces nothing and preserves the triggering hit's base.**

### 3. Worked Example: How 30% Toxic Lash Out-Ticks an Ordinary Toxin Proc

Take a hitscan weapon with `100` Base Damage, `+165%` Base Damage (`2.65×`), `+90%` Cold + `+90%` Toxin (`+180%` total elemental → `2.80×`), `+55%` Faction (`F = 1.55`), `100%` Ability Strength (`30%` Toxic Lash), non-crit body hit on an unarmored target:

| Component | Calculation | Hit / Tick | 6-Tick Total | Faction |
| :--- | :--- | :---: | :---: | :---: |
| Modded Base | `100 × 2.65` | `265.0` | — | — |
| Weapon Direct Hit | `265 × 2.80 × 1.55` | **`1,150.1`** | — | $F^1$ |
| Ordinary Weapon Toxin DoT | `0.5 × 265 × (1 + 0.90) × 1.55²` | `604.8` | `3,629.0` | $F^2$ |
| Toxic Lash Extra Hit | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | $F^2$ |
| **Toxic Lash Forced Toxin DoT** | `0.5 × 534.8 × (1 + 0.90) × 1.55` | **`787.5`** | **`4,724.9`** | **$F^3$** |

Even at baseline `30%`, Toxic Lash's forced Toxin tick (`787.5`) beats the weapon's own Toxin proc (`604.8`) by **30.2%**. At `200%` Strength (`60%` share), each tick reaches `1,575.0` — **2.6×** an ordinary Toxin proc.

---

## 4. Full Member Comparison & Xata's Whisper's Weapon-Bound Architecture

### 1. Side-by-Side Member Matrix

| Source | Base Share (100% Str) | Element | Status | Weakpoint Double-Dip | Reads Hidden IPS | Triggered by Blast Detonation | Special Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Toxic Lash (Saryn 3)** | `30%` guns / `60%` melee | Toxin | **100% Forced** | No (`1×` body) | **Yes (always weapon behavior)** | No | **Doubled share on melee** |
| **Xata's Whisper (Xaku 1)** | `26%` | Void | Single roll at weapon SC (max 1 stack) | **Yes (2× part)** | **No (projectiles read projectile)** | **Yes ($F^3$ + restored bracket)** | Weapon-bound packet; mutes Toxic Lash during execution |
| **Resupply (Cyte-09 2)** | `25%` / `50%` Sniper | Chosen (10 elements) | **100% Forced** | No (`1×` body) | **No (copies hit)** | No | Magazine reload buff for firearms |
| **Primary Debilitate** | `0%` (proc only) | Split base element | **100% Forced** | No | No (`0` dmg) | No | Primary Arcane; triggers at 10 stacks |
| **Melee Duplicate** | `100%` (Tier 1 crit) | Same as swing | **Fresh crit & status roll** | No | No (replays swing) | No | Base yellow crits only; Faction once |
| **Melee Influence** | Element's share | Spread elemental proc | **100% Forced spread** | No | No (uses struck body's CO) | No | Spread hit $F^2$, spread DoT $F^3$ |

### 2. Why Xata's Whisper Acts Like a Virtual Weapon Shot

**Xata's Whisper** has the most distinctive implementation in the Extra Hit family: rather than adding a passive elemental modifier, its on-hit handler **builds a complete weapon-attributed damage packet bound to the triggering weapon and its active firing behavior index**, and submits it straight through the target's weapon damage intake. Five defining behaviors follow directly from this:

1. **The only Extra Hit that double-dips weakpoints & headshots**: Xata's Whisper copies the triggering hit's body part directly onto the Void packet (whereas Toxic Lash hardcodes a `1×` body hit part). On a `1,000` base body hit landing a `3×` headshot with `+55%` Faction (`F = 1.55`, direct headshot `4,650`):
   * **Toxic Lash (30%, forced `1×` body)**: `4,650 × 0.30 × 1.0 × 1.55 = 2,162.3`
   * **Xata's Whisper (26%, second `3×` head)**: `4,650 × 0.26 × 3.0 × 1.55 = 5,621.9` (**2.60×** larger than Toxic Lash)
2. **Exclusive Blast detonation synergy**: Toxic Lash requires a non-proc direct hit, blocking Blast detonations. Xata's Whisper skips only standard DoT channels and **lets Blast detonations through** — firing as the triggering weapon with **$F^3$ direct damage** plus the weapon's restored elemental/physical bracket, while its Void status bubble pulls subsequent pellets, punch-through rounds, and ricochets back into the target.
3. **Reads the projectile entity on projectile weapons**: Before building its bracket, Xata's Whisper checks whether the active fire behavior spawns a projectile. Non-projectiles read the weapon impact behavior, while **projectile weapons read the projectile's own damage panel**, avoiding Toxic Lash's hidden weapon-behavior mismatch.
4. **Single status roll capped at 1 Void stack**: Xata's Whisper performs one Bernoulli roll against the weapon's status chance; even above 100% status chance, each Xata hit applies at most 1 Void proc.
5. **Recursion & Devouring Attrition guards**: While resolving, Xata's Whisper temporarily mutes both itself and Toxic Lash so they cannot recursively trigger each other, and temporarily zeroes out non-crit bonus upgrades (**Devouring Attrition**) before restoring them immediately afterward.

### 3. Melee Influence & Melee Duplicate Nuances

* **Melee Influence** shares the Extra Hit Faction ladder (`F²` on spread damage, `F³` on spread DoT), with two distinct rules:
  1. **Condition Overload reads the struck target only**: status stacks on nearby enemies receiving the spread do not change the spread damage;
  2. **Spread DoTs keep the original swing's base**: the spread proc uses the same base scale as the original swing's proc, advanced one rung further on the Faction ladder (`F³`).
* **Melee Duplicate** replays the swing on a Tier 1 (yellow) crit with fresh crit and status rolls, applying Faction only once (`F¹`).

---

## 5. Toxic Lash & Hidden Physical Panels on Projectile Weapons

Players pairing **Toxic Lash** with projectile weapons often run into a startling contradiction: slotting `+120% Impact` onto a **100% Impact** launcher barely moves Toxic Lash, while slotting `+120% Puncture` — which adds zero damage on the arsenal card — boosts Toxic Lash by over a third.

This behavior is completely deterministic and stems directly from how projectile weapons store their attack data versus how Toxic Lash queries it.

### 1. Why the Card and Toxic Lash Disagree

Every weapon firing mode carries a weapon-level **impact behavior panel (`AttackData`)**:
* **Hitscan and beam weapons** deal damage directly from that weapon-level panel, so the arsenal card and the weapon-level panel are always 100% identical.
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) spawn a separate **projectile entity** whose own data defines the arsenal card, direct hit, and explosion. Because the weapon-level impact panel is unused for normal projectile hits, it frequently retains either a **default equal-thirds template (`33.3% / 33.3% / 33.3%`)** or **an inherited physical/elemental split from a parent weapon archetype**.

```mermaid
flowchart TB
  W["Projectile Weapon Fires"] --> P["Projectile Entity Panel<br/>(Arsenal Card · Direct & Radial Hits)"]
  W --> B["Weapon Impact Behavior AttackData<br/>(Hidden Default / Inherited Template)"]
  P -->|"Copies finished hit"| R["Resupply (Cyte-09)<br/>Always follows card IPS"]
  P -->|"Checks projectile branch"| X["Xata's Whisper (Xaku)<br/>Reads projectile panel"]
  B -->|"Always reads weapon behavior"| T["Toxic Lash (Saryn)<br/>Reweighs via hidden IPS"]
```

Because **Toxic Lash** always queries the weapon's active impact behavior without checking for a projectile entity:
* **Elemental mods (Heat / Cold / Electricity / Toxin)** scale total damage regardless of physical shares, so they behave normally;
* **Physical mods (Impact / Puncture / Slash mods and Riven physical stats)** scale strictly by the **hidden Impact / Puncture / Slash shares $w^{\text{hidden}}_k$** on the weapon behavior panel, ignoring the projectile card completely.

### 2. How the Three Active Abilities Differ

| Active Ability | Projectile Bracket Source | Affected by Hidden IPS Mismatch? |
| :--- | :--- | :---: |
| **Toxic Lash (Saryn 3)** | Always reads weapon impact behavior $1 + \Sigma E + \sum w^{\text{hidden}}_k m_k$ | **Yes** |
| **Xata's Whisper (Xaku 1)** | Checks projectile entity first; reads projectile panel on projectile guns | **No (follows projectile panel)** |
| **Resupply (Cyte-09 2)** | Copies a straight fraction of the landed hit | **No (follows card IPS)** |

### 3. Worked Example: Akarius Prime with Impact vs. Puncture Mods

**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**'s direct rocket is **100% Impact** (`0% Puncture / 0% Slash`) on its arsenal card, yet its hidden weapon impact behavior carries **`10% Impact / 80% Puncture / 10% Slash`**.

Using normalized `100` Base Damage, `+180%` elemental mods (`2.80` baseline bracket), `F = 1.0`, and adding a single `+120%` physical mod, compare **Toxic Lash (30%)** against **Resupply (25%)**:

| Mod Change | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem only) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (Pummel) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (Bore) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (Maim) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |

Slotting `+120% Puncture` (**Bore**) adds **0%** to [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)'s direct rocket hit, yet boosts Toxic Lash and its forced Toxin DoT by **`+34.3%`**. Meanwhile, `+120% Impact` (**Pummel**) lifts the direct rocket by `+42.9%`, yet adds only **`+4.3%`** to Toxic Lash.

### 4. Six Hidden Panel Patterns Across All 271 Mismatched Modes

Across the full roster, **271 weapon modes (219 distinct weapons)** carry a hidden impact behavior split that differs from their projectile or explosion card, falling into six clean patterns:

| Hidden Pattern | Modes | Hidden Share (I / P / S) | Representative Weapons |
| :--- | :---: | :---: | :--- |
| **Default Equal Thirds** | `182` | `33.3% / 33.3% / 33.3%` | [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma), [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Laetum](https://wfsim.app/weapons/Laetum) (Incarnon), [Phenmor](https://wfsim.app/weapons/Phenmor) (Base), [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) (Charged), [Catchmoon](https://wfsim.app/weapons/catchmoon_secondary), all 13 thrown melee / glaives |
| **Custom Inherited Split** | `49` | Weapon-specific split | [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime) (`10/80/10`), [Laetum](https://wfsim.app/weapons/Laetum) Base (`10/80/10`), [Felarx](https://wfsim.app/weapons/Felarx) Base (`28/42/30`), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) (`75/15/10`), [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr) (`37/29/34`), [Tombfinger](https://wfsim.app/weapons/tombfinger_secondary) (`0/50/50`), [Zymos](https://wfsim.app/weapons/Zymos) (`43/10/47`), [Velocitus](https://wfsim.app/weapons/Velocitus) (`40/35/25`) |
| **Pure Impact (100% I)** | `27` | `100% / 0% / 0%` | [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Lanka](https://wfsim.app/weapons/Lanka), [Latron Prime](https://wfsim.app/weapons/Latron_Prime) (Incarnon Explosion), [Phenmor](https://wfsim.app/weapons/Phenmor) (Incarnon), [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum) (Incarnon), [Miter](https://wfsim.app/weapons/Miter) (Base), [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime) (Alt) |
| **Pure Elemental (0% IPS)** | `10` | `0% / 0% / 0%` | [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [Felarx](https://wfsim.app/weapons/Felarx) (Incarnon), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime) (Alt), [Battacor](https://wfsim.app/weapons/Battacor), [Corinth](https://wfsim.app/weapons/Corinth) (Alt), [Afentis](https://wfsim.app/weapons/Afentis) (Base) — **all physical mods add 0% to Toxic Lash** |
| **Pure Slash (100% S)** | `2` | `0% / 0% / 100%` | [Komorex](https://wfsim.app/weapons/Komorex), [Mandonel](https://wfsim.app/weapons/Mandonel) (Base) — **Slash mods apply at 100% efficiency to Toxic Lash** |
| **Pure Puncture (100% P)** | `1` | `0% / 100% / 0%` | [Harpak](https://wfsim.app/weapons/Harpak) (Alt-Fire Harpoon) |

### 5. Mode Switching Flips the Hidden Panel Mid-Weapon

Because multi-mode weapons (Incarnon transformations, alt-fires, quill cycling, glaive throws) switch active firing behaviors, **the hidden physical panel can flip completely on the same weapon**:

* **[Felarx](https://wfsim.app/weapons/Felarx)**: Base shotgun reads `28% I / 42% P / 30% S`; **Incarnon Form** flips to pure Corrosive **`0% / 0% / 0%`** (physical mods add zero).
* **[Laetum](https://wfsim.app/weapons/Laetum)**: Base form reads `10% I / 80% P / 10% S`; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **[Phenmor](https://wfsim.app/weapons/Phenmor)**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **[Angstrum](https://wfsim.app/weapons/Angstrum) / [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **[Miter](https://wfsim.app/weapons/Miter)**: Base sawblade reads **`100% Impact`**; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)**: Switching elemental quills changes behavior slots — **Toxin quills** read `60% I / 10% P / 30% S`, while **Cold / Heat / Electricity quills** flip to **`33.3% / 33.3% / 33.3%`** (despite the card being `6% I / 86% P / 8% S`).
* **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**: Primary fire reads `75% I / 15% P / 10% S` (even though the card is pure Electricity with 0% IPS); Alt-Fire flips to **`33.3% / 33.3% / 33.3%`**.
* **[Aeolak](https://wfsim.app/weapons/Aeolak)**: Primary fire reads `33.3% / 33.3% / 33.3%`; Alt-Fire grenade flips to `37% I / 29% P / 34% S`.
* **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime) / [Xoris](https://wfsim.app/weapons/Xoris) / [Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge) (all 13 thrown melee)**: Normal melee swings use real card IPS; **thrown attacks and heavy detonations** switch to the throw behavior and read **`33.3% / 33.3% / 33.3%`** (while still retaining Toxic Lash's 2× melee multiplier).

---

## 6. Common Modding Pitfalls

1. **Elemental & Faction mods still dominate over physical mods**: Even on a hidden `100%` physical slot, a physical mod only adds into the elemental bracket, whereas **elemental mods boost both the hit and the Extra Hit (and double-dip matching DoTs)** and **Faction mods scale DoTs as $F^3$**. The main practical impact of hidden IPS is evaluating physical Riven positives and negatives.
2. **Harmless-looking negative physical Rivens can hurt Toxic Lash**: On pure-elemental projectile weapons such as **[Lanka](https://wfsim.app/weapons/Lanka)** (`100%` hidden Impact) or **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)** (`75%` hidden Impact), a negative Impact Riven appears free on the arsenal card yet directly subtracts from Toxic Lash's hidden bracket.
3. **Resupply Toxin vs. Toxic Lash**: Cyte-09's **Resupply** set to Toxin shares Toxic Lash's `100% forced Toxin + elements-in-DoT-base + F³` ladder, reaches `50%` on Sniper Rifles, and is **completely immune to hidden physical panel mismatches**.
4. **Extra Hits do not double-roll Devouring Attrition**: On **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Phenmor](https://wfsim.app/weapons/Phenmor)**, and **[Felarx](https://wfsim.app/weapons/Felarx)**, the 2000% non-crit roll occurs once on the triggering hit and is inherited — never squared to `441×` (Xata's Whisper explicitly suppresses the non-crit upgrade during execution).

---

## 7. Quick Reference Summary

| Question | Answer |
| :--- | :--- |
| How does an Extra Hit differ from an elemental buff? | It spawns a separate secondary damage instance with its own status roll instead of diluting the elemental mod pool. |
| How many times does Faction Damage apply? | Hit $F^1$ → Extra Hit $F^2$ → Extra Hit DoT **$F^3$** (and Xata's Whisper off a Blast detonation hits $F^3$ on the direct Extra Hit). |
| Why do Extra Hit DoTs hit so hard? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus $F^3$. |
| Why is Xata's Whisper uniquely weapon-like? | It builds a weapon-bound damage packet: the only Extra Hit that double-dips weakpoints, the only one triggered by Blast detonations ($F^3$ + restored weapon bracket), and it reads the projectile panel on projectile guns instead of the hidden behavior panel. |
| What is the "hidden panel" read by Toxic Lash? | The weapon's active impact behavior `AttackData`; hitscan/beam weapons match their card, while **271 projectile & thrown modes** diverge. |
| Which Extra Hits avoid the hidden physical mismatch? | **Xata's Whisper** (reads projectile panel on projectile guns) and **Cyte-09's Resupply** (copies the landed hit directly). |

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

