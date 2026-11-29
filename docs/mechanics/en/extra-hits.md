# [Warframe] Extra Hits Mechanics Guide: Every Source, Formula & Hidden Panel

> **Author & Attribution**: WFSim | [wfsim.app](https://wfsim.app)  
> **Scope**: Complete mechanics reference for every Extra Hit family in Warframe — **Toxic Lash** (and its 271-mode hidden physical panel mismatch), **Xata's Whisper** (weapon-bound Void packet, projectile direct-impact branch & Blast 5 m AoE $F^3$ synergy), the shared **Elemental Ammo** family (**Resupply**, **Silken Stride**, **Reconifex**), **Primary Debilitate** (vs. **Secondary Encumber**), and the melee arcanes (**Melee Duplicate** & **Melee Influence**).

---

## Key Formulas {#key-formulas}

* **Extra Hit Direct Damage (Abilities)**:
  $$\text{Extra Hit Damage} = \text{Trigger Hit} \times \text{Extra Hit \%} \times \text{Bracket Correction} \times \text{Second Part Multiplier} \times F$$
  * $F = 1 + \text{Faction Bonus}$. Because the triggering hit already carries $F^1$, the Extra Hit itself carries **$F^2$**.
  * **Second Part Multiplier**: Only **Xata's Whisper** preserves the triggering hit's weakpoint/headshot multiplier a second time; **Toxic Lash** and the **Elemental Ammo** family (**Resupply**, **Silken Stride**, **Reconifex**) lock their own instance to `1×`.
  * **Bracket Correction**:
    * **Elemental Ammo** (`Resupply`, `Silken Stride`, `Reconifex`): `1` (direct copy of the post-quantization landed hit).
    * **Xata's Whisper**: reads the **projectile's direct-impact panel** on projectile weapons (even during projectile radial explosions), and restores the full weapon elemental/physical bracket on **Blast detonations**.
    * **Toxic Lash**: always rebuilds the bracket from the **weapon's active impact behavior**, which diverges from the arsenal card on projectile weapons and thrown melee.
* **The Faction Ladder**:
  $$\text{Weapon Hit } F^1 \;\longrightarrow\; \text{Extra Hit } F^2 \;\longrightarrow\; \text{Extra Hit Status DoT } F^3$$
* **Extra Hit Status DoT Tick**:
  $$\text{DoT Tick} = 0.5 \times \text{Extra Hit Damage} \times (1 + \text{Matching Element \%}) \times S \times F$$
  * A **damaging Extra Hit** replaces `Modded Base Damage` with its own damage, pulling every elemental mod into the DoT base and adding a third Faction layer ($F^3$).
  * A **0-damage Extra Hit (Primary Debilitate)** replaces nothing and falls back to the triggering hit's `Modded Base Damage` (elemental mods excluded), while still applying $F^3$.
* **Toxic Lash Hidden Physical Bracket**:
  $$\text{Card Bracket} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{card}}_k \cdot m_k \qquad\text{vs.}\qquad \text{Toxic Lash Bracket} = 1 + \Sigma E + \sum_{k \in \{I,P,S\}} w^{\text{hidden}}_k \cdot m_k$$

---

## 1. Unified Laws of Every Extra Hit {#overview}

Most elemental buffs in Warframe (such as **Shock Trooper** or **Venom Dose**) add percentage elemental damage directly into the weapon's mod pool. An **Extra Hit** does something completely different: when a weapon hit strikes a living target, it spawns a **separate secondary damage instance** beside the original hit, pops its own damage number, and runs its own status application.

```mermaid
flowchart LR
  A["Weapon Hit Instance<br/>Crit · Body Part · F¹"] -->|"Killing blow stops<br/>Extra Hit"| K["Target Dies (No Extra Hit)"]
  A -->|"Target survives"| B["Extra Hit Instance<br/>× Share × Bracket × F²"]
  B --> C["Separate Damage Number<br/>Inherits Crit (no re-roll)"]
  B --> D["Independent Status<br/>Forced or Single Weapon Roll"]
  D --> E["Status DoT<br/>Uses Extra Hit as Base · F³"]
```

Every ability Extra Hit obeys five shared rules:

1. **Per-instance triggering**: Every multishot pellet, direct impact, radial explosion, beam tick, chain hop, punch-through contact, ricochet, melee cleave, and slam wave triggers its own Extra Hit independently.
2. **Killed-target gate**: If the triggering hit kills the enemy, the Extra Hit does not fire.
3. **Crit inherited, never re-rolled**: Ability Extra Hits multiply the finished trigger hit (inheriting its crit multiplier, weakpoint multiplier, and $F^1$), without re-rolling crit or double-rolling **Devouring Attrition** (`21×` never squares into `441×`).
4. **No cross-chaining between abilities**: **Toxic Lash**, **Xata's Whisper**, and **Elemental Ammo** never trigger each other or themselves; when stacked together, they run strictly in parallel off the primary weapon hit.
5. **Standard target mitigation**: Every Extra Hit resolves through target shields, Overguard, armor, and health resistances like a real hit (Void deals `×1.5` to Overguard; Toxin bypasses shields).

### 1. The Faction Triple-Dip Ladder {#faction-ladder}

Because `Trigger Hit` already contains $F^1$, multiplying by Faction again on the Extra Hit and a third time on its status DoT builds a steep three-rung ladder:

| Damage Step | Faction Exponent | Primed Bane (`+55%` → $F=1.55$) | Roar (`+100%`) + Primed Bane ($F=2.55$) |
| :--- | :---: | :---: | :---: |
| Direct Weapon Hit | $F^1$ | `1.55×` | `2.55×` |
| Ordinary Weapon Status DoT / Blast Detonation | $F^2$ | `2.40×` | `6.50×` |
| **Extra Hit Direct Damage** (and **Melee Influence** spread hit) | **$F^2$** | **`2.40×`** | **`6.50×`** |
| **Extra Hit Status DoT** (and **Xata off Blast** / **Influence DoT**) | **$F^3$** | **`3.72×`** | **`16.58×`** |

### 2. Status Base Replacement vs. 0-Damage Fallback {#status-base}

An ordinary weapon DoT (Heat, Toxin, Electricity, Gas) reads `Modded Base Damage`, which **excludes elemental mods**; matching elemental mods appear only once outside.

A DoT created by a **damaging Extra Hit** (**Toxic Lash**, **Resupply**, **Silken Stride**, **Reconifex**) instead uses the **Extra Hit's own damage as `Modded Base Damage`**:

$$\text{Extra Hit DoT Tick} = 0.5 \times \underbrace{\Big(\text{Trigger Hit} \times \text{Share} \times \text{Bracket Correction} \times F\Big)}_{\text{already contains all elements and } F^2} \times (1 + \text{Matching Element \%}) \times S \times F$$

* **Every elemental mod enters the DoT base**: Cold or Radiation mods never scale an ordinary Toxin proc, yet under Toxic Lash, Silken Stride, or Toxin Resupply they enlarge the trigger hit, which enlarges the Extra Hit, which becomes the Toxin DoT base.
* **Matching elements double-dip**: A `+90% Toxin` mod boosts the Extra Hit via the total elemental bracket, then multiplies the forced Toxin DoT a second time via `(1 + 0.90)`.
* **0-damage Extra Hit exception (Primary Debilitate)**: Because a `0%`-damage split replaces nothing, its forced status falls back to the **triggering hit's own `Modded Base Damage`** (elemental mods excluded), while still reaching $F^3$.

### 3. Kill Credit & the Weakpoint-Kill Split {#weakpoint-kill-split}

When an Extra Hit deals the finishing blow, kill credit belongs to the triggering weapon — **but weakpoint-kill conditions split into two distinct buckets**:

| On-Kill Condition Type | Examples | Credited on Xata's Whisper / Elemental Ammo Headshot Kill? | Credited on Toxic Lash Kill? |
| :--- | :--- | :---: | :---: |
| **Standard Weapon Kill** | **Primary Merciless**, **Galvanized Chamber**, general on-kill stacks | **Yes** | **Yes** |
| **Weakpoint Hit-Proxy Kill** | **Primary Deadhead**, **Secondary Deadhead**, **Galvanized Scope**, **Galvanized Crosshairs**, **Cyte-09 Evade** duration extension | **No** (script Extra Hits carry no weakpoint hit proxy) | **No** (forced torso hit) |
| **Plain Head-Part Kill (no proxy check)** | **Pax Bolt**, **Perigale**, **Tenacious Bond** recovery, Zariman headshot evolutions | **Yes** (head part copied) | **No** (forced torso hit) |

This is why **Xata's Whisper** and even **Cyte-09's own Resupply** can "steal" **Primary Deadhead**, **Galvanized Scope**, and **Evade** weakpoint-kill procs whenever the Extra Hit finishes an enemy that barely survived the bullet.

### 4. All Members at a Glance (Grouped by Mechanism Family) {#members}

| Mechanism Family | Member | Base Share (100% Str) | Element | Status | Weakpoint | Bracket / Snapshot Source | Blast Trigger | Key Constraints |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- | :---: | :--- |
| **Behavior Rebuild** | **Toxic Lash (Saryn 3)** | `30%` guns & thrown glaives / `60%` melee | Toxin | **100% Forced** | `1×` body | Weapon active impact behavior (**hidden IPS**) | No | Melee `2×`, thrown glaives `1×`; delayed alt-fire reset |
| **Weapon-Bound Packet** | **Xata's Whisper (Xaku 1)** | `26%` | Void | Single roll (max 1 stack) | **2× double-dip** | Projectile **direct** panel / weapon behavior | **Yes ($F^3$)** | Fires on 5 m Blast AoE neighbors; blocks 441× Attrition |
| **Elemental Ammo** | **Resupply (Cyte-09 2)** | `25%` / `50%` Sniper | Chosen (10) | **100% Forced** | `1×` (`ignoreHS`) | Direct quantized hit copy | No | Clears on reload; excludes melee, Archguns & batteries |
| **Elemental Ammo** | **Silken Stride (Oraxia 4)** | `40%` / `80%` wall-latch | Toxin | **100% Forced** | `1×` (`ignoreHS`) | Direct quantized hit copy | No | Primary & Secondary; **supports batteries & reloads** |
| **Elemental Ammo** | **Reconifex Active Reload** | `25%` (flat, no Str) | Heat | **100% Forced** | `1×` (`ignoreHS`) | Direct quantized hit copy | No | `22%–38%` reload window; clears on reload |
| **0-Damage Split** | **Primary Debilitate** | `0%` | Split base elem | **100% Forced** | `1×` (no part) | Trigger hit's `Modded Base` ($F^3$) | No | Primary Arcane; triggers on 10-stack combined status |
| **Melee Snapshot #1** | **Melee Duplicate** | `100%` (Tier 1 crit) | Same as swing | Fresh crit & status | Inherited | Pre-CO snapshot (`0%` CO, $F^1$ / DoT $F^2$) | No | Heavies/glaives/waves eligible; blocks Lash/Xata/Influence |
| **Melee Snapshot #2** | **Melee Influence** | Element's share | Spread elem proc | **100% Forced** | `1×` on neighbors (carries $V_1$ HS) | Post-CO primary hit ($F_1 F_2$ hit, $F_1 F_2^2$ DoT) | No | `20 m` spread; `0%`-share forced procs still deal full DoT |

---

## 2. Toxic Lash (Saryn 3) & Hidden Physical Panels {#hidden-ips}

### 1. Core Mechanics, Melee 2× vs. Thrown Glaive 1× & Edge Rules {#toxic-lash-rules}

**Toxic Lash** grants a **100% forced Toxin** Extra Hit that scales with Ability Strength (`20 / 24 / 26 / 30%` by rank), pops **Spores** on hit, and spawns **Contagion Cloud** when augmented. Five exact rules govern its settlement:

1. **Melee `2×` vs. Thrown Glaive `1×`**: Direct melee swings, cleave follow-through, and melee slams (direct + radial waves) receive **double Toxic Lash (`60% × Str`)**. Airborne **thrown glaives and heavy detonations** settle as ranged hits and receive **`1×` (`30% × Str`)**, not `2×`.
2. **Forced `1×` body hit & no Blast detonations**: Toxic Lash forces a torso hit (`1×` weakpoint, does not bypass enemy shield gates) and explicitly rejects all proc-sourced damage, so **Blast detonations, Electric chains, and Gas clouds never trigger Toxic Lash**.
3. **Always rebuilds its bracket from the weapon's active impact behavior**: Unlike Xata's Whisper or Elemental Ammo, Toxic Lash never inspects projectile entities — producing the 271-mode hidden physical panel mismatch detailed below.
4. **Post-coalesce buffs double-dip**: Unconditional post-coalesce elemental buffs (such as Lavos's **Valence Formation**) amplify both the primary weapon hit and Toxic Lash's rebuilt elemental bracket, scaling Toxic Lash quadratically.
5. **Single-channel `+1,596.875%` clamp**: During bracket reconstruction (shared with Xata's Whisper), if any single modded damage channel exceeds `15.96875×` (`511/32`), normalization rescales all channels down to fit `15.96875×` and compresses the final bracket sum.

### 2. Worked Example: How 30% Toxic Lash Out-Ticks an Ordinary Toxin Proc {#worked-example-faction}

Take a hitscan weapon with `100` Base Damage, `+165%` Base Damage (`2.65×`), `+90%` Cold + `+90%` Toxin (`+180%` total elemental → `2.80×`), `+55%` Faction ($F = 1.55$), `100%` Ability Strength (`30%` Toxic Lash), non-crit body hit on an unarmored target:

| Component | Calculation | Hit / Tick | 6-Tick Total | Faction |
| :--- | :--- | :---: | :---: | :---: |
| Modded Base | `100 × 2.65` | `265.0` | — | — |
| Weapon Direct Hit | `265 × 2.80 × 1.55` | **`1,150.1`** | — | $F^1$ |
| Ordinary Weapon Toxin DoT | `0.5 × 265 × (1 + 0.90) × 1.55²` | `604.8` | `3,629.0` | $F^2$ |
| Toxic Lash Extra Hit | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | $F^2$ |
| **Toxic Lash Forced Toxin DoT** | `0.5 × 534.8 × (1 + 0.90) × 1.55` | **`787.5`** | **`4,724.9`** | **$F^3$** |

Even at baseline `30%`, Toxic Lash's forced Toxin tick (`787.5`) beats the weapon's own Toxin proc (`604.8`) by **30.2%**. At `200%` Strength (`60%` share), each tick reaches `1,575.0` — **2.6×** an ordinary Toxin proc.

### 3. Why Projectile Cards and Toxic Lash Disagree {#why-mismatch-happens}

Every weapon firing mode carries a weapon-level **impact behavior panel**:
* **Hitscan and beam weapons** deal damage directly from that weapon-level panel, so the arsenal card and the weapon-level panel are always 100% identical.
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) spawn a separate **projectile entity** whose own data defines the arsenal card, direct hit, and explosion. Because the weapon-level impact panel is unused for normal projectile hits, it frequently retains a **default equal-thirds template (`33.3% / 33.3% / 33.3%`)** or **an inherited split from a parent weapon archetype**.

```mermaid
flowchart TB
  W["Projectile Weapon Fires"] --> P["Projectile Direct-Impact Panel<br/>(Direct Hits)"]
  W --> E["Projectile Explosion Panel<br/>(Radial AoE Card)"]
  W --> B["Weapon Impact Behavior Panel<br/>(Hidden Default / Inherited Template)"]
  P -->|"Direct + Radial AoE"| X["Xata's Whisper (Xaku)<br/>Reads projectile direct panel"]
  E -->|"Copies finished hit"| R["Elemental Ammo (Resupply / Silken Stride / Reconifex)<br/>Always follows landed hit"]
  B -->|"Always reads weapon behavior"| T["Toxic Lash (Saryn)<br/>Reweighs via hidden IPS"]
```

Because **Toxic Lash** always queries the weapon's active impact behavior:
* **Elemental mods** scale total damage regardless of physical shares and behave normally;
* **Physical mods (Impact / Puncture / Slash mods and Riven physical stats)** scale strictly by the **hidden Impact / Puncture / Slash shares $w^{\text{hidden}}_k$**, completely ignoring the projectile card.

### 4. Worked Example: Akarius Prime with Impact vs. Puncture Mods {#worked-example-akarius}

**Akarius Prime**'s direct rocket is **100% Impact** (`0% Puncture / 0% Slash`) on its arsenal card, yet its hidden weapon impact behavior carries **`10% Impact / 80% Puncture / 10% Slash`**.

Using normalized `100` Base Damage, `+180%` elemental mods (`2.80` baseline bracket), $F = 1.0$, and adding one `+120%` physical mod, compare **Toxic Lash (30%)** against **Resupply (25%)**:

| Mod Change | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem only) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (Pummel) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (Bore) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (Maim) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |

Slotting `+120% Puncture` (**Bore**) adds **0%** to Akarius Prime's direct rocket hit, yet boosts Toxic Lash and its forced Toxin DoT by **`+34.3%`**. Meanwhile, `+120% Impact` (**Pummel**) lifts the direct rocket by `+42.9%`, yet adds only **`+4.3%`** to Toxic Lash.

### 5. Six Hidden Panel Patterns Across All 271 Mismatched Modes {#six-hidden-patterns}

Across the full roster, **271 weapon modes (219 distinct weapons)** carry a hidden impact behavior split that differs from their projectile or explosion card, falling into six patterns:

| Hidden Pattern | Modes | Hidden Share (I / P / S) | Representative Weapons |
| :--- | :---: | :---: | :--- |
| **Default Equal Thirds** | `182` | `33.3% / 33.3% / 33.3%` | Acceltra Prime, Kuva Bramma, Kuva Zarr, Boltor Prime, Laetum (Incarnon), Phenmor (Base), Kuva Ayanga, Larkspur Prime (Charged), Catchmoon, all 13 thrown melee / glaives |
| **Custom Inherited Split** | `49` | Weapon-specific split | Akarius Prime (`10/80/10`), Laetum Base (`10/80/10`), Felarx Base (`28/42/30`), Alternox Prime (`75/15/10`), Kuva Chakkhurr (`37/29/34`), Tombfinger (`0/50/50`), Zymos (`43/10/47`), Velocitus (`40/35/25`) |
| **Pure Impact (100% I)** | `27` | `100% / 0% / 0%` | Kuva Ogris, Epitaph Prime, Lanka, Latron Prime (Incarnon Explosion), Phenmor (Incarnon), Prisma Angstrum (Incarnon), Miter (Base), Coda Bassocyst, Nagantaka Prime (Alt) |
| **Pure Elemental (0% IPS)** | `10` | `0% / 0% / 0%` | Astilla Prime, Felarx (Incarnon), Cedo Prime (Alt), Battacor, Corinth (Alt), Afentis (Base) — **all physical mods add 0% to Toxic Lash** |
| **Pure Slash (100% S)** | `2` | `0% / 0% / 100%` | Komorex, Mandonel (Base) — **Slash mods apply at 100% efficiency to Toxic Lash** |
| **Pure Puncture (100% P)** | `1` | `0% / 100% / 0%` | Harpak (Alt-Fire Harpoon) |

### 6. Mode Switching & Delayed Alt-Fire Resets {#mode-flips}

Because multi-mode weapons switch active firing behaviors, **the hidden physical panel can flip mid-weapon**:

* **Felarx**: Base shotgun reads `28% I / 42% P / 30% S`; **Incarnon Form** flips to pure Corrosive **`0% / 0% / 0%`**.
* **Laetum**: Base form reads `10% I / 80% P / 10% S`; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **Phenmor** & **Angstrum / Prisma Angstrum**: Base form reads `33.3% / 33.3% / 33.3%`; **Incarnon Form** flips to **`100% Impact`**.
* **Miter**: Base sawblade reads **`100% Impact`**; **Incarnon Form** flips to **`33.3% / 33.3% / 33.3%`**.
* **Hystrix Prime**: Switching quills changes behavior slots — **Toxin quills** read `60% I / 10% P / 30% S`, while **Cold / Heat / Electricity quills** flip to **`33.3% / 33.3% / 33.3%`** (card is `6% / 86% / 8%`).
* **Alternox Prime**: Primary fire reads `75% I / 15% P / 10% S` (card is pure Electricity); Alt-Fire flips to **`33.3% / 33.3% / 33.3%`**.
* **Aeolak**: Primary fire reads `33.3% / 33.3% / 33.3%`; Alt-Fire grenade flips to `37% I / 29% P / 34% S`.
* **Glaive Prime / Xoris / Wolf Sledge (all 13 thrown melee)**: Normal melee swings use real card IPS and **`2×` melee Toxic Lash**; **thrown attacks and heavy detonations** switch to the throw behavior (`33.3% / 33.3% / 33.3%`) and drop to **`1×` ranged Toxic Lash**.
* **Delayed alt-fire projectiles (Tenet Plinx, Bubonico / Coda Bubonico)**: Because the weapon's active behavior index reverts from Alt-Fire back to Primary Fire before an airborne grenade or vortex detonates, Toxic Lash evaluates **Primary Fire's** impact behavior when the delayed explosion lands.
* **Atmospheric Archguns**: Deploying an Archgun in atmosphere copies its heavy-weapon behavior table over its base behaviors (for example, **Kuva Ayanga** shifts from `80% Slash` to `33.3% / 33.3% / 33.3%`).

---

## 3. Xata's Whisper (Xaku 1): Weapon-Bound Packet & Blast Synergy {#xatas-whisper}

**Xata's Whisper** (`20 / 22 / 24 / 26%` Void, halved in Archwing space missions) has the most distinctive architecture in the Extra Hit family: its on-hit handler **builds a complete weapon-attributed damage packet bound to the triggering weapon and its active firing behavior**, then submits it straight into the target's damage intake.

### 1. Weakpoint Double-Dip, Single Void Roll & Devouring Attrition Guard {#xata-core}

1. **The only Extra Hit that double-dips weakpoints & headshots**: Xata's Whisper copies the triggering hit's hit part onto the Void packet without disabling headshot bonus multipliers. On a `1,000` base hit landing a `3×` headshot with `+55%` Faction ($F = 1.55$, direct headshot `4,650`):
   * **Toxic Lash (`30%`, forced `1×` body)**: `4,650 × 0.30 × 1.0 × 1.55 = 2,162.3`
   * **Xata's Whisper (`26%`, second `3×` head)**: `4,650 × 0.26 × 3.0 × 1.55 = 5,621.9` (**2.60×** larger than Toxic Lash)
   * As noted in Section 1.3, because the synthetic packet has no weakpoint hit proxy, **Xata headshot kills do not trigger Primary/Secondary Deadhead or Galvanized Scope/Crosshairs**.
2. **Single status roll capped at 1 Void stack**: Xata's Whisper runs one random check against the weapon's status chance; even at `400%` status chance, each Xata hit applies **at most 1 Void proc**.
3. **Devouring Attrition guard & flat crit interaction**: While resolving, Xata's Whisper temporarily suppresses the weapon's non-crit bonus (**Devouring Attrition**), preventing `21× × 21× = 441×` double rolls. Flat Avatar crit buffs (**Arcane Avenger**, Puncture status) can technically push Xata's packet into a crit tier, but its base crit multiplier starts at `1.0×` (dealing `1.0×` damage unless raised by flat crit damage such as **Tenacious Bond** `+1.2×` or **Cold** status).
4. **Helminth slot-order mutual mute**: Xata's Whisper and Toxic Lash mute each other while executing, resolving in Warframe ability-slot order (`Slot 1/2` Xata settles before `Slot 3` Toxic Lash; `Slot 4` Xata settles after Toxic Lash).

### 2. Projectile Direct-Impact Branch (Including Projectile Explosions) {#xata-projectile-branch}

Before reconstructing its elemental/physical bracket, Xata's Whisper checks whether the weapon's active firing behavior spawns a projectile:

* **Hitscan, continuous beams, and regular melee** (no projectile): Xata falls back to the weapon's active impact behavior (same path as Toxic Lash).
* **Projectile weapons (bows, launchers, bolts, thrown glaives)**: Xata reads **only the projectile's direct-impact panel** — never the weapon's hidden behavior template, and **never a separate explosion panel**.
  * On **direct projectile hits**, Xata avoids Toxic Lash's hidden IPS mismatch completely and matches the direct-hit card.
  * On **projectile radial explosions** (such as **Latron Prime** Incarnon, **Tonkor**, or **Kuva Ogris**), the active firing behavior still points to the projectile, so **Xata evaluates physical mods against the projectile's direct-impact panel rather than the explosion's card**. For example, **Latron Prime Incarnon**'s radial explosion is `70 Puncture + 70 Heat`, yet its projectile direct impact is `100% Impact` — so on the AoE explosion, `+120% Impact` scales Xata to `2.2×`, while `+120% Puncture` adds `0%` (`1.0×`).
  * Any weapon flat `ExtraDamage` bonus is split equally across positive base channels on the reconstructed projectile packet.

### 3. Blast Detonation Synergy: 1.5 s Expiries & 5 m AoE Neighbors at F³ {#blast-triple-dip}

**Blast** detonations already carry **$F^2$** and exclude elemental mods (`bracket = 1`). Because Toxic Lash and Elemental Ammo require a non-proc hit, **Xata's Whisper is the only Extra Hit triggered by Blast detonations**, adding a **third Faction layer ($F^3$)** and **restoring the weapon's full elemental/physical bracket**:

* **1.5 s Single-Stack Expiry**: Each expiring stack deals `0.30 × Modded Base × F²` to the surviving host and triggers **1 Xata hit per expiring stack**.
* **10-Stack or On-Death Detonation**: Cancels remaining `1.5 s` timers and emits **1 aggregated `5 m` radial Blast explosion** (`3.0 × sum(stack bases) × F²`) that excludes the central victim. **Every surviving enemy within `5 m`** receives that aggregated Blast hit and triggers **1 Xata's Whisper Extra Hit at $F^3$ + restored weapon bracket**.

Worked example with `265` Modded Base (`100` base + `+165%` damage), `+180%` total elemental (`2.80×`), `+55%` Faction ($F = 1.55$), and `100%` Strength (`26%` Xata):
* **10-Stack Blast AoE on a neighbor within 5 m** ($F^2$, no elemental mods): `3.0 × 265 × 1.55² = 1,910.0`
* **Xata's Whisper triggered on that neighbor** ($F^3$ + restored `2.80×` bracket): `1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2`

That single `26%` Xata hit (`2,155.2`) out-damages the 10-stack Blast detonation itself (`1,910.0`) by **13%**, and is **4.65×** larger than Xata off an ordinary direct body shot (`463.5`), while the Void status bubble simultaneously pulls subsequent pellets, punch-through rounds, and ricochets back into the crowd.

---

## 4. The Elemental Ammo Family: Resupply, Silken Stride & Reconifex {#elemental-ammo}

**Cyte-09's Resupply**, **Oraxia's Silken Stride**, and **Reconifex's Active Reload** are not three separate systems — all three route through the exact same **Elemental Ammo** Extra Hit handler.

### 1. Shared Direct-Copy Pipeline & 1/32 Quantization {#elemental-ammo-shared}

Every Elemental Ammo buff obeys five shared rules:

1. **Direct copy of the landed quantized hit (zero hidden IPS mismatch)**: Unlike Toxic Lash or Xata's Whisper, Elemental Ammo never rebuilds a bracket from weapon or projectile templates. It sums the incoming hit's quantized damage shares (`1/32` steps, `0.03125` each) across physical, elemental, Void, and Tau channels (excluding Finisher/Cinematic channels) and multiplies by the hit's pre-mitigation scalar (which already includes crit, weakpoint, and $F^1$).
   * Because each damage share quantizes to `1/32` steps before summing, an equal-thirds weapon (`33.3% / 33.3% / 33.3%`) quantizes each physical share to `11/32 = 0.34375`, giving `total share = 33/32 = 1.03125` — a free **`+3.125%`** boost to Elemental Ammo!
2. **100% forced status & $F^2 / F^3$ ladder**: Unconditionally applies a guaranteed status proc of the buff's element (subject to target status immunities and stack caps), scaling the Extra Hit at **$F^2$** and its damaging DoTs at **$F^3$** with all weapon elemental mods inside the DoT base.
3. **Locked `1×` weakpoint & hard-blocked crits**: Copies the hit part with headshot bonus disabled (`1×` weakpoint) and sets a non-default source proc flag that **hard-blocks critical evaluation** even under flat Avatar crit buffs.
4. **Guns only — blocks Melee, Blast detonations & script Extra Hits**: The Elemental Ammo trigger condition accepts only hitscan, projectile, and radial weapon hits with no source proc — blocking **melee swings**, **Blast detonations**, and **Toxic Lash / Xata's Whisper** (so all three abilities run cleanly in parallel without chaining).
5. **No weakpoint hit proxy**: Like Xata's Whisper, Elemental Ammo's synthetic damage packet has no weakpoint hit proxy, so finishing an enemy with Resupply or Silken Stride does **not** trigger **Primary/Secondary Deadhead**, **Galvanized Scope/Crosshairs**, or **Cyte-09's Evade** weakpoint duration extension.

### 2. Member Comparison, Weapon Exclusions & Priority Rules {#elemental-ammo-matrix}

Because all Elemental Ammo buffs share a single prioritized slot per weapon, **higher-priority sources override lower-priority ones** on the same gun:

| Property | **Cyte-09 Resupply** | **Oraxia Silken Stride** | **Reconifex Active Reload** |
| :--- | :--- | :--- | :--- |
| **Element** | Selectable (**10 elements**: Heat, Cold, Electricity, Toxin, Blast, Radiation, Gas, Magnetic, Viral, Corrosive) | Fixed **Toxin** | Fixed **Heat** |
| **Base Share** | `10 / 15 / 20 / 25%` | `10 / 20 / 30 / 40%` | Flat `25%` |
| **Ability Strength Scaling** | **Yes** (snapshotted on ammo pack cast) | **Yes** | **No** |
| **Conditional `2×` Bonus** | **`2×` (`50% × Str`) on Sniper Rifles** (includes **Neutralizer**; excludes Bows & Spearguns) | **`2×` (`80% × Str`) while wall-latched** | None (`22%–38%` reload window) |
| **Weapon Slots** | Active firearm | **Both Primary & Secondary** | Reconifex only |
| **Battery Weapons** | **Excluded** (**Nataruk**, **Fulmin**, **Shedu**, **Bubonico**, **Cycron**, **Pax Charge**) | **Supported** | N/A (belt magazine) |
| **Archguns & Melee** | **Excluded** | **Excluded** | N/A |
| **Incarnon Alt Forms** | Excluded on standard Incarnon transformations | **Supported** | N/A |
| **Cleared on Reload?** | **Yes** (lasts for the refilled magazine) | **No** (persists across reloads & weapon swaps) | **Yes** |
| **Override Priority** | Medium (`2nd`) | **Highest (`1st`)** | Lowest (`3rd`) |

---

## 5. 0-Damage Status Split: Primary Debilitate (vs. Secondary Encumber) {#primary-debilitate}

**Primary Debilitate** sits on the opposite edge of the Extra Hit category: when a hit carries a combined status (Blast, Radiation, Gas, Magnetic, Viral, or Corrosive) against a target already at **10 stacks** of that combined status, it spawns a **0%-damage Extra Hit with a 100% forced proc** of one randomly chosen constituent base element (`50/50` split, without consuming the combined stacks):

| Combined Status at 10 Stacks | Random Base Element Split (`50/50`) |
| :--- | :---: |
| **Blast** | Heat / Cold |
| **Radiation** | Heat / Electricity |
| **Gas** | Heat / Toxin |
| **Magnetic** | Cold / Electricity |
| **Viral** | Cold / Toxin |
| **Corrosive** | Electricity / Toxin |

Three rules distinguish **Primary Debilitate** from **Secondary Encumber**:
1. **0-damage base fallback + $F^3$**: Because Primary Debilitate deals `0` direct damage, its forced base-element DoT falls back to the **triggering hit's `Modded Base Damage`** (elemental mods excluded), while still applying Faction a third time (**$F^3$**).
2. **Fresh packet drops hit part**: Primary Debilitate builds a brand-new damage packet copying only the source scalar — it **does not inherit the triggering hit's head/weakpoint part**. By contrast, **Secondary Encumber** increments status counters directly on the **existing hit packet**, preserving its hit part.
3. **Once per qualifying combined element per callback**: If one hit triggers multiple qualifying combined elements and both roll Heat, the new packet carries 1 forced Heat proc (not 2); if they roll Cold and Toxin, the packet carries 1 Cold and 1 Toxin simultaneously.

---

## 6. Melee Extra-Hit Arcanes: Two-Snapshot Architecture {#melee-arcanes}

**Melee Duplicate** and **Melee Influence** behave like mirror opposites because they read **two completely different snapshots** of the triggering melee swing:

```mermaid
flowchart TD
  S0["Melee Hit Enters Damage Pipeline<br/>Stance · Heavy · Follow-Through · 1/32 Quantized"] --> S1["Snapshot #1 (Pre-Step1)<br/>NO CO · NO Faction · Unrolled Crit"]
  S1 --> P1["Step 1: Apply CO + Faction F₁ + Weakpoint + Crit Roll"]
  P1 --> S2["Snapshot #2 (Post-Step1/Procs)<br/>Contains V₁ CO · F₁ · V₁ Weakpoint · Rolled Crit & Procs"]
  S1 -->|"Replayed on Tier-1 Yellow Crit<br/>as DoT-typed Hit 2"| MD["Melee Duplicate<br/>0% CO · F¹ Direct / F² DoT · Fresh Crit & Status"]
  S2 -->|"Broadcast to 20 m Neighbors<br/>on Active Electricity Window"| MI["Melee Influence<br/>V₁ CO & HS Carried · F₁·F₂ Direct / F₁·F₂² DoT"]
```

### 1. Melee Duplicate: Tier-1 Yellow Crit Replay & 0% Condition Overload {#melee-duplicate}

At Rank 5 (`25 / 40 / 55 / 70 / 85 / 100%` across Ranks 0–5), **Melee Duplicate** replays the swing on **exact Tier-1 yellow critical hits**:

1. **Strict Tier-1 gate evaluated after all crit buffs**: Non-crits (Tier 0) and orange/red crits (Tier $\ge 2$) are rejected. **Blood Rush**, **Wrathful Advance**, **Arcane Avenger**, enemy **Puncture** stacks (`+5%–+25%`), and **Vigilante** crit tier-ups all resolve **before** the gate — so a Vigilante tier-up from yellow to orange disqualifies the hit from duplicating.
2. **Wide attack eligibility**: "Base Critical Hit" means Tier-1 crit, not light attacks only. **Light attacks, Heavy strikes, Thrown Glaive bounces, Glaive Heavy Detonations, Gunblade shots, Quassus heavy daggers, and Melee Energy Waves (Exalted Blade, Desert Wind, Syam, Corufell, Hate Incarnon)** are all eligible. Melee slam radial waves have `0%` base crit (only eligible if flat crit buffs force a Tier-1 crit).
3. **Hit 2 drops Condition Overload (`0%` CO)**: Because Hit 2 clones the pre-Step1 snapshot and submits it as a DoT-typed hit, **Condition Overload is completely skipped on Hit 2** while **Pressure Point**, stance multipliers, heavy combo multipliers, follow-through, and weakpoint multipliers are preserved.
4. **Faction once & zero cross-triggers**: Hit 2 independently re-rolls crit (`Tier 0/1/2`) and status + forced procs, applies **Faction once ($F^1$ direct, $F^2$ DoT)**, adds `+0` combo, triggers **Shattering Impact** a second time, and **cannot trigger Toxic Lash, Xata's Whisper, Melee Influence, or another Melee Duplicate**.

### 2. Melee Influence: Primary-Target Snapshot, 0%-Share Forced Procs & F³ Spread {#melee-influence}

**Melee Influence** has a flat `20%` chance on a melee Electricity status proc to open an `18 s` window (`20 m` radius at Rank 5, ignoring line of sight; cannot refresh while active):

1. **Eligible spread procs**: Spreads all **10 elemental status types** (Heat, Cold, Electricity, Toxin, Blast, Radiation, Gas, Magnetic, Viral, Corrosive), including **forced stance/heavy elemental procs**. Excludes physical (IPS), Void, Lifted, and **all script Extra Hit procs** (Toxic Lash Toxin, Xata Void, and Elemental Ammo procs never open or spread through Melee Influence).
2. **Carries the primary target's multipliers once**: Primary victim $V_1$'s **Condition Overload**, **melee weakpoint/headshot multiplier (`3×`)**, **crit**, and **Faction $F_1$** are baked into the spread packet once. Each neighbor $V_2$ within `20 m` takes a `1×` torso hit with **no Condition Overload re-evaluation** against $V_2$'s statuses and **no crit re-roll**.
3. **0%-share forced procs deal `0` direct damage yet full-strength DoTs**: Neighbor $V_2$ multiplies the spread packet by its own Faction $F_2$:
   * **Spread direct hit**: $(B_1 \cdot F_2) \times \text{element share}$ — so a forced stance elemental proc whose element has `0%` modded share deals `0` direct spread damage, while a modded element scales at $F_1 \cdot F_2$ ($F^2$ in same-faction crowds).
   * **Spread status DoT / Blast**: Snapshots the **full** $B_1 \cdot F_2$ base **regardless of element share**, then ticks with $F_2$ a second time for **$F_1 \cdot F_2^2$ ($F^3$ in same-faction crowds)** — meaning even a `0%`-share forced stance proc spreads a full-damage DoT to every enemy within `20 m`!

---

## 7. Common Misconceptions {#misconceptions}

1. **Misconception: "Xata's Whisper and Toxic Lash share the same hidden physical panel mismatch on projectile weapons."**  
   → **Actual mechanic**: Only **Toxic Lash** always reads the weapon's active impact behavior (producing the 271 mismatched modes). **Xata's Whisper** checks for a projectile entity first and reads the **projectile's direct-impact panel** — so it matches the direct-hit card on direct impacts, while still reading the projectile's direct-impact panel on projectile radial explosions (such as **Latron Prime** Incarnon AoE). **Elemental Ammo** (**Resupply**, **Silken Stride**, **Reconifex**) copies the landed quantized hit directly and never reads any hidden panel.
2. **Misconception: "Thrown glaive attacks get Toxic Lash's `2×` melee multiplier."**  
   → **Actual mechanic**: Only direct melee swings, follow-through cleave, and melee slams receive `2×` (`60% × Str`). Airborne **thrown glaive flights and heavy detonations** settle as ranged hits (`1×`, `30% × Str`) while reading the throw behavior's `33.3% / 33.3% / 33.3%` hidden physical split.
3. **Misconception: "A headshot kill finished by Xata's Whisper or Resupply stacks Primary Deadhead, Galvanized Scope, or Cyte-09's Evade."**  
   → **Actual mechanic**: Both Xata's Whisper and Elemental Ammo construct synthetic damage packets with no weakpoint hit proxy. Standard on-kill conditions (**Primary Merciless**, **Galvanized Chamber**) and plain head-part conditions (**Pax Bolt**, **Perigale**) are credited, while weakpoint hit-proxy conditions (**Primary/Secondary Deadhead**, **Galvanized Scope/Crosshairs**, **Evade** extension) are **not** credited.
4. **Misconception: "Xata's Whisper above 100% status chance applies multiple Void procs per hit, or can double-roll Devouring Attrition into `441×`."**  
   → **Actual mechanic**: Xata's Whisper executes a single random status roll capped at **1 Void stack per hit**, and temporarily suppresses **Devouring Attrition** during execution so the `21×` non-crit multiplier is inherited once and never squared.
5. **Misconception: "Melee Duplicate only works on light attacks and copies Condition Overload onto Hit 2."**  
   → **Actual mechanic**: **Melee Duplicate** triggers on any **Tier-1 yellow crit** from light strikes, heavy strikes, thrown glaives/detonations, gunblades, **Quassus** daggers, or melee energy waves (**Exalted Blade**, **Desert Wind**, **Syam**, **Corufell**, **Hate** Incarnon). Because Hit 2 replays the pre-Step1 snapshot as a DoT-typed hit, it receives **`0%` Condition Overload**, applies Faction once (`F¹`), and cannot trigger Toxic Lash, Xata's Whisper, or Melee Influence.
6. **Misconception: "A `0%`-share forced elemental proc (such as a stance-forced proc) deals zero DoT when spread by Melee Influence."**  
   → **Actual mechanic**: On `0%`-share forced elemental procs, **Melee Influence** deals `0` direct spread damage to neighbors within `20 m`, yet the spread status proc still snapshots the **full** primary-target hit base (`V₁` Condition Overload, weakpoint, crit, and $F_1 \cdot F_2^2 = F^3$ in same-faction crowds).
7. **Misconception: "Elemental bracket scaling on Toxic Lash and Xata's Whisper is uncapped."**  
   → **Actual mechanic**: During bracket reconstruction, if any single modded damage channel exceeds `15.96875×` (`511/32`), channel normalization clamps it to `15.96875×` and scales all other channels down proportionally, compressing the final bracket sum.

---

## 8. Quick Reference Summary {#summary}

| Question | Answer |
| :--- | :--- |
| How many times does Faction Damage apply? | Weapon hit $F^1$ → Extra Hit $F^2$ → Extra Hit DoT **$F^3$** (and **Xata's Whisper** off a Blast detonation hits $F^3$ on the direct Extra Hit). |
| Why do Extra Hit DoTs hit so hard? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus $F^3$. |
| Why do Xata / Resupply headshot kills fail to stack Deadhead? | Script-created Extra Hit packets carry no weakpoint hit proxy, so weakpoint-kill conditions (**Deadhead**, **Galvanized Scope**, **Evade**) do not credit them. |
| How do Toxic Lash, Xata's Whisper & Elemental Ammo differ on projectiles? | **Toxic Lash** reads the weapon's hidden impact behavior (271 mismatched modes; thrown glaives `1×`); **Xata's Whisper** reads the projectile's **direct-impact** panel (even on AoE explosions); **Elemental Ammo** (**Resupply**, **Silken Stride**, **Reconifex**) copies the quantized landed hit directly. |
| Which Extra Hit triggers off Blast detonations? | **Xata's Whisper only** — firing on both `1.5 s` expiries and every surviving neighbor in a `5 m` 10-stack/on-death Blast AoE at $F^3$ + restored weapon bracket. |
| Why do Melee Duplicate and Melee Influence behave so differently? | **Melee Duplicate** replays the pre-CO snapshot (`0%` CO, $F^1$, Tier-1 yellow crits only, no Toxic Lash/Xata/Influence); **Melee Influence** broadcasts the post-CO primary hit to `20 m` ($F^2$ direct, $F^3$ full-base DoT even on `0%`-share forced procs). |

---

*Compiled by **WFSim** — free to share with attribution. Explore more weapon mechanics and exact damage calculations at [wfsim.app](https://wfsim.app).*
