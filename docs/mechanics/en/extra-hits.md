# [Warframe] Extra Hits & Hidden Physical Panels Mechanics Guide

> **Author & Attribution**: WFSim | [wfsim.app](https://wfsim.app)  
> **Scope**: Unified Extra Hit damage formula, the Faction triple-dip ladder, status DoT base replacement, **Xata's Whisper**'s weapon-bound damage packet & Blast detonation synergy, and **Toxic Lash**'s hidden Impact/Puncture/Slash panel mismatch across projectile weapons and thrown melee.

---

## Key Formulas {#key-formulas}

* **Extra Hit Direct Damage**:
  $$\text{Extra Hit Damage} = \text{Trigger Hit} \times \text{Extra Hit \%} \times \text{Bracket Correction} \times \text{Second Part Multiplier} \times F$$
  * $F = 1 + \text{Faction Bonus}$. Because the triggering hit already carries $F^1$, the Extra Hit itself carries **$F^2$**.
  * **Second Part Multiplier**: Only **Xata's Whisper** preserves the triggering hit's body part and applies the weakpoint/headshot multiplier a second time; **Toxic Lash**, **Resupply**, and all other members force a `1×` body landing.
  * **Bracket Correction**: `1` for **Resupply**, **Silken Stride**, and **Reconifex** (Elemental Ammo copies the landed quantized hit directly); **Xata's Whisper** reads the projectile's direct-impact panel on projectile weapons (even for projectile explosions) and restores the full weapon elemental/physical bracket on **Blast detonations**; **Toxic Lash** always re-evaluates the bracket from the weapon's own impact behavior panel, which diverges from the arsenal card on projectile weapons and thrown melee.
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

## 1. What an Extra Hit Is {#overview}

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
2. **Killed-target gate & weakpoint-kill split**: If the triggering hit kills the enemy, the Extra Hit does not fire. If the Extra Hit deals the killing blow, the kill is credited to the weapon (triggering standard on-kill effects such as Primary Merciless and Galvanized Chamber), **but weakpoint-kill conditions requiring a weakpoint hit proxy (Primary/Secondary Deadhead, Galvanized Scope/Crosshairs, and Cyte-09's Evade extension) are not credited** on kills finished by Xata's Whisper or Elemental Ammo.
3. **Crit inherited, never re-rolled**: Because the Extra Hit multiplies the finished trigger hit, it inherits the hit's crit multiplier, but cannot roll its own crit and cannot re-roll **Devouring Attrition** (2000% non-crit) into `21 × 21 = 441×`.
4. **Independent status**: The Extra Hit carries a pure single-element packet and either forces a **100% guaranteed proc** or rolls the weapon's own status chance independently.
5. **Standard target mitigation**: The Extra Hit resolves through target health, armor, shields, and resistances like any real hit (Void deals `×1.5` against Overguard; Toxin bypasses shields).

---

## 2. Core Formula & the Faction Triple-Dip Ladder {#faction-ladder}

### 1. Why Extra Hits Add a Faction Layer {#core-formula}

Rather than rebuilding damage from scratch, an Extra Hit multiplies the triggering hit's finished damage by its percentage share and another Faction multiplier:

$$\text{Extra Hit Damage} = \text{Trigger Hit} \times \text{Extra Hit \%} \times \text{Bracket Correction} \times \text{Second Part Multiplier} \times (1 + \text{Faction Bonus})$$

Because `Trigger Hit` already carries `F¹`, applying `F` outside produces a clean three-rung ladder:

| Damage Step | Faction Exponent | Primed Bane (+55% → $F=1.55$) | Roar (+100%) + Primed Bane ($F=2.55$) |
| :--- | :---: | :---: | :---: |
| Direct Weapon Hit | $F^1$ | `1.55×` | `2.55×` |
| Ordinary Status DoT / Blast Detonation | $F^2$ | `2.40×` | `6.50×` |
| **Extra Hit Direct Damage** | **$F^2$** | **`2.40×`** | **`6.50×`** |
| **Status DoT Created by Extra Hit** | **$F^3$** | **`3.72×`** | **`16.58×`** |

### 2. Xata's Whisper × Blast Detonation Triple-Dip {#blast-triple-dip}

A **Blast** detonation (at 10 stacks or expiry) deals radial damage that already carries **$F^2$** and excludes elemental mods (`bracket = 1`).

**Xata's Whisper** is the **only** Extra Hit triggered by Blast detonations — Toxic Lash and the Elemental Ammo family explicitly reject proc-sourced hits. When Xata's Whisper fires off a Blast detonation, it does two things at once:
1. Multiplies by Faction a **third time**, putting the Extra Hit direct damage itself at **$F^3$**;
2. Restores the triggering weapon's full elemental/physical bracket that the detonation itself did not receive.

On a **10-stack or on-death Blast detonation**, the detonation emits a single aggregated **5 m radial explosion** that excludes the central victim; **every surviving enemy within 5 m** receives one aggregated Blast hit and triggers its own **$F^3$ Xata's Whisper Extra Hit**. On single-stack `1.5 s` expiries, each expiring stack on the surviving host triggers one Xata hit.

With `265` Modded Base (`100` base + `+165%` damage), `+180%` total elemental (`2.80×`), `+55%` Faction (`F = 1.55`), and `100%` Strength (`26%` Xata's Whisper):
* **10-Stack Blast Detonation** ($F^2$, no elemental mods): `3.0 × 265 × 1.55² = 1,910.0`
* **Xata's Whisper off that Detonation** ($F^3$ + restored `2.80×` bracket): `1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2`

That single `26%` Xata hit (`2,155.2`) out-damages the 10-stack Blast detonation itself (`1,910.0`) by **13%** (`1.13×`), and is **4.65×** larger than Xata off an ordinary direct body shot (`463.5`).

---

## 3. Extra Hit Status Base & Elemental Double-Dip {#status-base}

### 1. Damaging Extra Hits Pull Elemental Mods into the DoT Base {#elemental-into-dot}

An ordinary weapon DoT (Heat, Toxin, Electricity, Gas) reads `Modded Base Damage`, which **excludes elemental mods**; matching elemental mods appear only once outside.

A DoT created by a **damaging Extra Hit** instead uses the **Extra Hit's own damage as `Modded Base Damage`**:

$$\text{Extra Hit DoT Tick} = 0.5 \times \underbrace{\Big(\text{Trigger Hit} \times \text{Share} \times \text{Bracket Correction} \times F\Big)}_{\text{already contains all elements and } F^2} \times (1 + \text{Matching Element \%}) \times S \times F$$

Two major consequences follow immediately:
* **Every elemental mod enters the DoT base**: Mods like Cold or Heat normally never boost a Toxin proc, but under Toxic Lash (or Toxin Resupply) they enlarge the trigger hit, which enlarges the Extra Hit, which becomes the Toxin DoT base.
* **Matching elements double-dip**: A `+90% Toxin` mod scales Toxic Lash's Extra Hit via the total elemental bracket, then scales its forced Toxin proc a second time via `(1 + 0.90)`.

### 2. The 0-Damage Rule (Primary Debilitate) {#zero-damage-debilitate}

**Primary Debilitate** splits a 10-stack combined status into its constituent base element via a **0%-damage Extra Hit with a 100% forced proc**.

Because a 0-damage Extra Hit replaces nothing, its status DoT falls back to the **triggering hit's own `Modded Base Damage`** (elemental mods excluded), while still advancing the Faction ladder to **$F^3$**. One rule covers the entire category:
> **A damaging Extra Hit replaces the status base with its own damage; a 0-damage Extra Hit replaces nothing and preserves the triggering hit's base.**

### 3. Worked Example: How 30% Toxic Lash Out-Ticks an Ordinary Toxin Proc {#worked-example-faction}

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

## 4. Full Member Comparison & Xata's Whisper's Weapon-Bound Architecture {#members}

### 1. Side-by-Side Member Matrix {#member-matrix}

| Source | Base Share (100% Str) | Element | Status | Weakpoint Double-Dip | Reads Hidden IPS | Triggered by Blast Detonation | Special Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Toxic Lash (Saryn 3)** | `30%` guns & thrown glaives / `60%` melee | Toxin | **100% Forced** | No (`1×` body) | **Yes (always weapon behavior)** | No | **Doubled on melee strikes; thrown glaives count as ranged (`1×`)** |
| **Xata's Whisper (Xaku 1)** | `26%` | Void | Single roll at weapon SC (max 1 stack) | **Yes (2× part)** | **Projectile direct panel** | **Yes ($F^3$ + restored bracket)** | Weapon-bound packet; triggers on 5 m Blast AoE neighbors; does not credit Deadhead/Scope kills |
| **Resupply (Cyte-09 2)** | `25%` / `50%` Sniper | Chosen (10 elements) | **100% Forced** | No (`1×` body) | **No (copies hit)** | No | Clears on reload; excludes melee, Archguns, and battery weapons |
| **Silken Stride (Oraxia 4)** | `40%` / `80%` wall-latch | Toxin | **100% Forced** | No (`1×` body) | **No (copies hit)** | No | Primary & Secondary; **supports battery weapons and persists across reloads** |
| **Reconifex Active Reload** | `25%` (flat, no Str) | Heat | **100% Forced** | No (`1×` body) | **No (copies hit)** | No | Same Elemental Ammo path; clears on reload |
| **Primary Debilitate** | `0%` (proc only) | Split base element | **100% Forced** | No | No (`0` dmg) | No | Primary Arcane; triggers at 10 stacks |
| **Melee Duplicate** | `100%` (Tier 1 crit) | Same as swing | **Fresh crit & status roll** | No | No (replays swing) | No | Works on heavies/glaives/waves; **drops Condition Overload (`0%` CO)**; Faction once; never triggers Toxic Lash / Xata / Influence |
| **Melee Influence** | Element's share | Spread elemental proc | **100% Forced spread** | No | No (uses struck body's CO) | No | Spread hit $F^2$, spread DoT $F^3$ (full base even on `0%`-share forced procs); ignores script Extra Hit procs |

### 2. Why Xata's Whisper Acts Like a Virtual Weapon Shot {#xata-headshot}

**Xata's Whisper** has the most distinctive implementation in the Extra Hit family: rather than adding a passive elemental modifier, its on-hit handler **builds a complete weapon-attributed damage packet bound to the triggering weapon and its active firing behavior index**, and submits it straight through the target's weapon damage intake. Five defining behaviors follow directly from this:

1. **The only Extra Hit that double-dips weakpoints & headshots**: Xata's Whisper copies the triggering hit's body part directly onto the Void packet (whereas Toxic Lash hardcodes a `1×` body hit part). On a `1,000` base body hit landing a `3×` headshot with `+55%` Faction (`F = 1.55`, direct headshot `4,650`):
   * **Toxic Lash (30%, forced `1×` body)**: `4,650 × 0.30 × 1.0 × 1.55 = 2,162.3`
   * **Xata's Whisper (26%, second `3×` head)**: `4,650 × 0.26 × 3.0 × 1.55 = 5,621.9` (**2.60×** larger than Toxic Lash)
   * Because the synthetic packet carries no weakpoint hit proxy, finishing an enemy with Xata's Whisper does **not** trigger weakpoint-kill arcanes or mods (**Primary/Secondary Deadhead**, **Galvanized Scope/Crosshairs**).
2. **Exclusive Blast detonation synergy (including 5 m AoE neighbors)**: Toxic Lash and Elemental Ammo require a non-proc direct hit, blocking Blast detonations. Xata's Whisper skips only standard DoT channels and **lets Blast detonations through** — firing on both `1.5 s` expiries and every neighbor struck by a **10-stack / on-death 5 m Blast AoE** with **$F^3$ direct damage** plus the weapon's restored elemental/physical bracket, while its Void status bubble pulls subsequent pellets, punch-through rounds, and ricochets back into the target.
3. **Reads the projectile's direct-impact panel on projectile weapons**: Before building its bracket, Xata's Whisper checks whether the active fire behavior spawns a projectile. Non-projectiles read the weapon impact behavior, while **projectile weapons always read the projectile's direct-impact panel** (ignoring both the weapon's hidden behavior template and any separate explosion panel — so a projectile radial explosion such as **Latron Prime Incarnon**'s AoE still scales physical mods from the projectile's `100% Impact` direct panel).
4. **Single status roll capped at 1 Void stack**: Xata's Whisper performs one Bernoulli roll against the weapon's status chance; even above 100% status chance, each Xata hit applies at most 1 Void proc.
5. **Recursion & Devouring Attrition guards**: While resolving, Xata's Whisper temporarily mutes both itself and Toxic Lash so they cannot recursively trigger each other, and temporarily zeroes out non-crit bonus upgrades (**Devouring Attrition**) before restoring them immediately afterward.

### 3. Melee Influence & Melee Duplicate Nuances {#melee-influence-duplicate}

* **Melee Influence** shares the Extra Hit Faction ladder (`F²` on spread damage, `F³` on spread DoT), with three distinct rules:
  1. **Carries the struck target's modifiers only**: Condition Overload, melee weakpoint multiplier, crit, and Faction $F_1$ are snapshotted once on the struck target and never re-evaluated against nearby enemies receiving the `20 m` spread;
  2. **Spread DoTs keep the full swing base even at `0%` element share**: direct spread damage scales by the element's share (dealing `0` direct damage on a `0%`-share forced stance proc), while the spread status proc snapshots the **full** swing base regardless of share ($F_1 \cdot F_2^2 = F^3$ in same-faction crowds);
  3. **Ignores Extra Hit procs**: procs created by Toxic Lash, Xata's Whisper, or Elemental Ammo never open or spread through Melee Influence.
* **Melee Duplicate** triggers on any Tier 1 (yellow) crit from light strikes, heavy strikes, thrown glaives/detonations, gunblades, or melee energy waves. Its second hit replays the pre-Condition-Overload swing snapshot as a DoT-typed hit: it **re-rolls crit and status independently**, applies **Faction once (`F¹`)**, **drops Condition Overload (`0%` CO)**, and **cannot trigger Toxic Lash, Xata's Whisper, Melee Influence, or another Melee Duplicate**.

---

## 5. Toxic Lash & Hidden Physical Panels on Projectile Weapons {#hidden-ips}

Players pairing **Toxic Lash** with projectile weapons often run into a startling contradiction: slotting `+120% Impact` onto a **100% Impact** launcher barely moves Toxic Lash, while slotting `+120% Puncture` — which adds zero damage on the arsenal card — boosts Toxic Lash by over a third.

This behavior is completely deterministic and stems directly from how projectile weapons store their attack data versus how Toxic Lash queries it.

### 1. Why the Card and Toxic Lash Disagree {#why-mismatch-happens}

Every weapon firing mode carries a weapon-level **impact profile**:
* **Hitscan and beam weapons** deal damage directly from that weapon-level panel, so the arsenal card and the weapon-level panel are always 100% identical.
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) spawn a separate **projectile entity** whose own data defines the arsenal card, direct hit, and explosion. Because the weapon-level impact panel is unused for normal projectile hits, it frequently retains either a **default equal-thirds template (`33.3% / 33.3% / 33.3%`)** or **an inherited physical/elemental split from a parent weapon archetype**.

```mermaid
flowchart TB
  W["Projectile Weapon Fires"] --> P["Projectile Entity Panel<br/>(Arsenal Card · Direct & Radial Hits)"]
  W --> B["Weapon Impact Profile<br/>(Hidden Default / Inherited Template)"]
  P -->|"Copies finished hit"| R["Resupply (Cyte-09)<br/>Always follows card IPS"]
  P -->|"Checks projectile branch"| X["Xata's Whisper (Xaku)<br/>Reads projectile panel"]
  B -->|"Always reads weapon behavior"| T["Toxic Lash (Saryn)<br/>Reweighs via hidden IPS"]
```

Because **Toxic Lash** always queries the weapon's active impact behavior without checking for a projectile entity:
* **Elemental mods (Heat / Cold / Electricity / Toxin)** scale total damage regardless of physical shares, so they behave normally;
* **Physical mods (Impact / Puncture / Slash mods and Riven physical stats)** scale strictly by the **hidden Impact / Puncture / Slash shares $w^{\text{hidden}}_k$** on the weapon behavior panel, ignoring the projectile card completely.

### 2. How the Three Active Abilities Differ {#reweigh-vs-copy}

| Active Ability | Projectile Bracket Source | Affected by Hidden IPS Mismatch? |
| :--- | :--- | :---: |
| **Toxic Lash (Saryn 3)** | Always reads weapon impact behavior $1 + \Sigma E + \sum w^{\text{hidden}}_k m_k$ | **Yes** |
| **Xata's Whisper (Xaku 1)** | Checks projectile entity first; reads projectile panel on projectile guns | **No (follows projectile panel)** |
| **Resupply (Cyte-09 2)** | Copies a straight fraction of the landed hit | **No (follows card IPS)** |

### 3. Worked Example: Akarius Prime with Impact vs. Puncture Mods {#worked-example-akarius}

**Akarius Prime**'s direct rocket is **100% Impact** (`0% Puncture / 0% Slash`) on its arsenal card, yet its hidden weapon impact behavior carries **`10% Impact / 80% Puncture / 10% Slash`**.

Using normalized `100` Base Damage, `+180%` elemental mods (`2.80` baseline bracket), `F = 1.0`, and adding a single `+120%` physical mod, compare **Toxic Lash (30%)** against **Resupply (25%)**:

| Mod Change | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem only) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (Pummel) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (Bore) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (Maim) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |

Slotting `+120% Puncture` (**Bore**) adds **0%** to Akarius Prime's direct rocket hit, yet boosts Toxic Lash and its forced Toxin DoT by **`+34.3%`**. Meanwhile, `+120% Impact` (**Pummel**) lifts the direct rocket by `+42.9%`, yet adds only **`+4.3%`** to Toxic Lash.

### 4. Six Hidden Panel Patterns Across All 271 Mismatched Modes {#six-hidden-patterns}

Across the full roster, **271 weapon modes (219 distinct weapons)** carry a hidden impact behavior split that differs from their projectile or explosion card, falling into six clean patterns:

| Hidden Pattern | Modes | Hidden Share (I / P / S) | Representative Weapons |
| :--- | :---: | :---: | :--- |
| **Default Equal Thirds** | `182` | `33.3% / 33.3% / 33.3%` | Acceltra Prime, Kuva Bramma, Kuva Zarr, Boltor Prime, Laetum (Incarnon), Phenmor (Base), Kuva Ayanga, Larkspur Prime (Charged), Catchmoon, all 13 thrown melee / glaives |
| **Custom Inherited Split** | `49` | Weapon-specific split | Akarius Prime (`10/80/10`), Laetum Base (`10/80/10`), Felarx Base (`28/42/30`), Alternox Prime (`75/15/10`), Kuva Chakkhurr (`37/29/34`), Tombfinger (`0/50/50`), Zymos (`43/10/47`), Velocitus (`40/35/25`) |
| **Pure Impact (100% I)** | `27` | `100% / 0% / 0%` | Kuva Ogris, Epitaph Prime, Lanka, Latron Prime (Incarnon Explosion), Phenmor (Incarnon), Prisma Angstrum (Incarnon), Miter (Base), Coda Bassocyst, Nagantaka Prime (Alt) |
| **Pure Elemental (0% IPS)** | `10` | `0% / 0% / 0%` | Astilla Prime, Felarx (Incarnon), Cedo Prime (Alt), Battacor, Corinth (Alt), Afentis (Base) — **all physical mods add 0% to Toxic Lash** |
| **Pure Slash (100% S)** | `2` | `0% / 0% / 100%` | Komorex, Mandonel (Base) — **Slash mods apply at 100% efficiency to Toxic Lash** |
| **Pure Puncture (100% P)** | `1` | `0% / 100% / 0%` | Harpak (Alt-Fire Harpoon) |

### 5. Mode Switching Flips the Hidden Panel Mid-Weapon {#mode-flips}

Because multi-mode weapons (Incarnon transformations, alt-fires, quill cycling, glaive throws) switch active firing behaviors, **the hidden physical panel can flip completely on the same weapon**:

* **Felarx**: Base shotgun reads `28% I / 42% P / 30% S`; **Incarnon Form** flips to pure Corrosive **`0% / 0% / 0%`** (physical mods add zero).
* **Laetum**: Base form reads `10% I / 80% P / 10% S`; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **Phenmor**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **Angstrum / Prisma Angstrum**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **Miter**: Base sawblade reads **`100% Impact`**; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **Hystrix Prime**: Switching elemental quills changes behavior slots — **Toxin quills** read `60% I / 10% P / 30% S`, while **Cold / Heat / Electricity quills** flip to **`33.3% / 33.3% / 33.3%`** (despite the card being `6% I / 86% P / 8% S`).
* **Alternox Prime**: Primary fire reads `75% I / 15% P / 10% S` (even though the card is pure Electricity with 0% IPS); Alt-Fire flips to **`33.3% / 33.3% / 33.3%`**.
* **Aeolak**: Primary fire reads `33.3% / 33.3% / 33.3%`; Alt-Fire grenade flips to `37% I / 29% P / 34% S`.
* **Glaive Prime / Xoris / Wolf Sledge (all 13 thrown melee)**: Normal melee swings use real card IPS and receive Toxic Lash's `2×` melee bonus; **thrown attacks and heavy detonations** switch to the throw behavior (`33.3% / 33.3% / 33.3%`) and count as ranged hits (**`1×` Toxic Lash share**, not `2×`).
* **Delayed alt-fire projectiles (Tenet Plinx, Bubonico / Coda Bubonico)**: Because the active firing mode reverts to primary fire while an alt-fire grenade or vortex is still airborne, Toxic Lash evaluates the primary mode's impact behavior panel when the delayed explosion lands.

---

## 6. Common Modding Pitfalls {#common-pitfalls}

1. **Elemental & Faction mods still dominate over physical mods**: Even on a hidden `100%` physical slot, a physical mod only adds into the elemental bracket, whereas **elemental mods boost both the hit and the Extra Hit (and double-dip matching DoTs)** and **Faction mods scale DoTs as $F^3$**. The main practical impact of hidden IPS is evaluating physical Riven positives and negatives.
2. **Harmless-looking negative physical Rivens can hurt Toxic Lash**: On pure-elemental projectile weapons such as **Lanka** (`100%` hidden Impact) or **Alternox Prime** (`75%` hidden Impact), a negative Impact Riven appears free on the arsenal card yet directly subtracts from Toxic Lash's hidden bracket.
3. **Resupply / Silken Stride vs. Toxic Lash**: Cyte-09's **Resupply** (Toxin, `25%` / `50%` Sniper) and Oraxia's **Silken Stride** (`40%` Toxin / `80%` wall-latched) share Toxic Lash's `100% forced Toxin + elements-in-DoT-base + F³` ladder while remaining **completely immune to hidden physical panel mismatches**. Note that Resupply excludes melee, Archguns, and battery weapons, whereas Silken Stride works on battery weapons and persists across reloads.
4. **Extra Hits do not double-roll Devouring Attrition, and single-channel elemental mods cap at `+1,596.875%`**: On **Laetum**, **Phenmor**, and **Felarx**, the 2000% non-crit roll occurs once on the triggering hit and is inherited — never squared to `441×`. Under Toxic Lash and Xata's Whisper, if any single modded damage channel exceeds `15.96875×` (`511/32`), bracket normalization clamps that channel and compresses the rebuilt sum.

---

## 7. Quick Reference Summary {#summary}

| Question | Answer |
| :--- | :--- |
| How does an Extra Hit differ from an elemental buff? | It spawns a separate secondary damage instance with its own status roll instead of diluting the elemental mod pool. |
| How many times does Faction Damage apply? | Hit $F^1$ → Extra Hit $F^2$ → Extra Hit DoT **$F^3$** (and Xata's Whisper off a Blast detonation hits $F^3$ on the direct Extra Hit). |
| Why do Extra Hit DoTs hit so hard? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus $F^3$. |
| Why is Xata's Whisper uniquely weapon-like? | It builds a weapon-bound damage packet: the only Extra Hit that double-dips weakpoints, the only one triggered by Blast detonations ($F^3$ + restored weapon bracket), and it reads the projectile panel on projectile guns instead of the hidden behavior panel. |
| What is the "hidden panel" read by Toxic Lash? | The weapon's active impact profile; hitscan/beam weapons match their card, while **271 projectile & thrown modes** diverge. |
| Which Extra Hits avoid the hidden physical mismatch? | **Xata's Whisper** (reads projectile panel on projectile guns) and **Cyte-09's Resupply** (copies the landed hit directly). |
