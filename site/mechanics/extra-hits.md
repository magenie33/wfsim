> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/mechanics/extra-hits | Simulator: https://wfsim.app/mechanics/extra-hits#extra-hit-calculator | Updated: 2026-12-08 | 中文: https://wfsim.app/zh/mechanics/extra-hits | Reuse: https://wfsim.app/reuse

# Extra Hits & Hidden IPS

- **What It Does**: Spawns a **separate secondary damage instance** beside each non-lethal hit, with its own number & status roll
- **Faction Ladder**: Weapon Hit **`F¹`** → Extra Hit **`F²`** → Extra Hit DoT **`F³`** (**Xata off Blast** reaches **`F³`** direct)
- **DoT Base Rule**: Damaging Extra Hits replace `Modded Base` (**all elements enter DoT base**); `0`-dmg (**Debilitate**) falls back to trigger base
- **Bracket Sources**: **Toxic Lash** → weapon **hidden IPS** (`271` modes) · **Xata** → projectile direct · **Elemental Ammo** → exact hit copy
- **Elemental Ammo Slot**: All **6** sources share **1 slot/gun** (`Max > Medium > Low`); suppressed in **Incarnon Forms**
- **Kill-Credit Trap**: Script Extra Hits carry **no weakpoint hit proxy** — finishing kills skip **Deadhead**, **Galv. Scope** & **Evade**


> [!TLDR] At a Glance — 5 Rules That Change How You Build Extra Hits
> * **Faction damage triple-dips (`F³`)**: Because the Extra Hit multiplies a finished `F¹` hit by `F` again (`F²`) and replaces `Modded Base` for its forced DoT (`F³`), **Roar + Primed Bane (`F = 2.55`) scales Extra Hit DoTs by `16.58×`** — and every elemental mod on your gun (even Cold or Radiation) now feeds that DoT base.
> * **Toxic Lash reads hidden physical panels on projectile guns**: Across **271 weapon modes**, the weapon-level behavior panel disagrees with the projectile card. On **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** (card `100% Impact`, hidden `10/80/10`), slotting **`+120% Puncture`** adds `0%` to the rocket yet boosts Toxic Lash by **`+34.3%`**.
> * **Xata's Whisper is the only Extra Hit that double-dips headshots AND triggers off Blast**: It reads projectile direct panels (avoiding Toxic Lash's hidden IPS), triggers off every 5 m **Blast** detonation at **`F³`** with restored weapon elements, and caps at 1 Void proc per hit.
> * **All 6 Elemental Ammo buffs fight for 1 slot and stop in Incarnon Forms**: **Silken Stride** (`Max`) overrides **Resupply / Demonium Rune / Sangodae / Gastroparesis** (`Medium`), which override **[Reconifex](https://wfsim.app/weapons/Reconifex)** (`Low`). None work in Incarnon Forms — except **Demonium Rune's `+30% × Str` Fire Rate**, which stays active in both cases.
> * **Melee Duplicate & Melee Influence read opposite snapshots**: **Melee Duplicate** replays the Pre-CO snapshot (**`0%` Condition Overload**, exact Tier-1 yellow crits only); **Melee Influence** broadcasts the Post-CO primary hit to `20 m` (**`F³` full-base DoTs** even on `0%`-share forced stance procs).

## Key Formulas

| Mechanic | Formula / Constant | Scope & Exceptions |
| --- | --- | --- |
| **Ability Extra Hit** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit` carries `F¹`, so Extra Hit is **`F²`**; only **Xata's Whisper** keeps `SecondPart`, others lock `1×` |
| **Faction Ladder** | `Weapon Hit F¹ → Extra Hit F² → Extra Hit DoT F³` | `F = 1 + FactionMod + Roar`; **Xata off Blast** reaches **`F³`** on the direct Void hit |
| **Extra Hit DoT Tick** | `DoT Tick = 0.5 × ExtraHit × (1 + MatchElem%) × S × F` | Damaging Extra Hits replace `ModdedBase`; `0`-dmg (**Primary Debilitate**) falls back to trigger `ModdedBase` (still `F³`) |
| **Bracket Source** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **Elemental Ammo** copies hit (`1`); **Xata** reads projectile direct; **Toxic Lash** reads hidden behavior (`271` modes) |
| **Melee Duplicate** | Tier-1 yellow crit replays Pre-CO snapshot: **`0% CO`**, `F¹` hit / `F²` DoT | Fresh crit & status roll; cannot trigger Toxic Lash, Xata's Whisper, or Melee Influence |
| **Melee Influence** | `20 m` broadcast of Post-CO host hit: `F₁·F₂` hit / `F₁·F₂²` DoT (**`F³`** same faction) | Spreads all 10 elemental procs; `0%`-share forced procs deal `0` direct yet full-base DoT |

---

## 1. Unified Laws of Every Extra Hit

Ordinary elemental buffs (like **Shock Trooper**) add into your weapon's mod pool. An **Extra Hit** spawns a **separate secondary damage instance** beside any non-lethal hit, with its own damage number and status roll.

```text
Weapon Hit (F^1, Crit, Part)
  |-- Killing blow --> Stops (no Extra Hit)
  |-- Target survives --> Extra Hit (F^2, inherits Crit, no re-roll)
        * Toxic Lash     -> rebuilds bracket from weapon HIDDEN IPS (271 mismatched modes)
        * Xata's Whisper -> reads PROJECTILE direct panel + 2x weakpoint + triggers off Blast
        * Elemental Ammo -> copies landed quantized hit directly (1 shared slot: Max > Med > Low)
        --> Forced Status DoT uses Extra Hit as Modded Base (all elements enter base + F^3)
```

All ability Extra Hits obey **5 shared laws**:
1. **Per-instance triggering**: Every multishot pellet, direct hit, explosion, beam tick, chain hop, punch-through contact, ricochet, melee cleave, and slam wave triggers its own Extra Hit.
2. **Killed-target gate**: If the triggering hit kills the target, the Extra Hit does not fire.
3. **Crit inherited, never re-rolled**: Ability Extra Hits multiply the finished trigger hit (inheriting crit, weakpoint, and `F¹`) without re-rolling crit or squaring **Devouring Attrition** (`21×` never becomes `441×`).
4. **No cross-chaining**: **Toxic Lash**, **Xata's Whisper**, and **Elemental Ammo** never trigger each other; when stacked, they run strictly in parallel off the primary weapon hit.
5. **Real target mitigation**: Each Extra Hit resolves through shields, Overguard (`×1.5` Void), armor, and health resistances (Toxin bypasses shields).

### The Faction Triple-Dip Ladder

| Damage Step | Exponent | Primed Bane (`+55%`, `F = 1.55`) | Roar (`+100%`) + Primed Bane (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Direct Weapon Hit | `F¹` | `1.55×` | `2.55×` |
| Ordinary Weapon DoT / Blast Detonation | `F²` | `2.40×` | `6.50×` |
| **Extra Hit Direct** (and **Melee Influence** spread hit) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **Extra Hit DoT** (and **Xata off Blast** / **Influence DoT**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### Status Base Replacement vs. 0-Damage Fallback

```text
Extra Hit Damage   = Trigger Hit × Share × Bracket Correction × F       (contains all elements + F²)
Extra Hit DoT Tick = 0.5 × Extra Hit Damage × (1 + MatchElem%) × S × F  (reaches F³)
```

* **Every elemental mod feeds the DoT base**: Cold or Radiation mods never scale an ordinary Toxin proc, yet under Toxic Lash, Silken Stride, or Toxin Resupply they enlarge the trigger hit → enlarge the Extra Hit → enlarge the Toxin DoT base.
* **Matching elements double-dip**: `+90% Toxin` scales the Extra Hit via the elemental bracket, then multiplies the forced Toxin DoT again by `(1 + 0.90)`.
* **0-damage exception (**Primary Debilitate**)**: A `0%`-damage split replaces nothing, so its forced proc falls back to the **trigger hit's `Modded Base`** (elemental mods excluded), while still applying **`F³`**.

### Kill Credit & the Weakpoint-Kill Split

Finishing kills belong to the triggering weapon, **but weakpoint-kill conditions split in two**:

| On-Kill Condition Type | Examples | Xata / Elemental Ammo Headshot Kill? | Toxic Lash Kill? |
| --- | --- | :---: | :---: |
| **Standard Weapon Kill** | **Primary Merciless**, **Galvanized Chamber** | **Yes** | **Yes** |
| **Weakpoint Hit-Proxy Kill** | **Primary / Secondary Deadhead**, **Galvanized Scope / Crosshairs**, **Cyte-09 Evade** | **No** (no weakpoint hit proxy) | **No** (forced torso) |
| **Plain Head-Part Kill** | **Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**, **Tenacious Bond**, Zariman evolutions | **Yes** (copies head part) | **No** (forced torso) |

> [!BUILD]
> If your build depends on **Deadhead**, **Galvanized Scope**, or **Cyte-09 Evade** duration extensions, watch out for **Xata's Whisper** or **Resupply** stealing weakpoint-kill credit whenever the Extra Hit delivers the last sliver of damage.

### All 11 Extra Hit Members at a Glance

| Family | Member | Base Share (`100%` Str) | Element | Status | Weakpoint | Bracket / Snapshot | Blast? | Key Constraints |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Behavior Rebuild** | **Toxic Lash** (Saryn 3) | `30%` gun/glaive · `60%` melee | Toxin | **Forced** | `1×` | Weapon **hidden IPS** | No | Melee `2×`, thrown glaives `1×`; delayed alt-fire reset |
| **Weapon Packet** | **Xata's Whisper** (Xaku 1) | `26%` | Void | `1` roll (max 1) | **`2×`** | Projectile **direct** | **Yes (`F³`)** | Fires on 5 m Blast neighbors; blocks `441×` Attrition |
| **Elemental Ammo** | **Silken Stride** (Oraxia 4) | `40%` / `80%` wall-latch | Toxin | **Forced** | `1×` | Exact hit copy | No | **Max** prio; Primary/Secondary + batteries; no Incarnon |
| **Elemental Ammo** | **Resupply** (Cyte-09 2) | `25%` / `50%` Sniper | Chosen (10) | **Forced** | `1×` | Exact hit copy | No | **Med** prio; clears on reload; no batteries/Tomes/Incarnon |
| **Elemental Ammo** | **Demonium Rune** (Uriel) | `30%` (+`30%` FR) | Heat | **Forced** | `1×` | Exact hit copy | No | **Med** prio; `10 s × Dur`; **FR persists in Incarnon & under Oraxia** |
| **Elemental Ammo** | **Sangodae** (Narin) | `50%` (fixed) | Cold | **Forced** | `1×` | Exact hit copy | No | **Med** prio; fixed `15 s`; batteries OK; no Incarnon |
| **Elemental Ammo** | **Gastroparesis** (Grendel) | `15%–75%` (`5×15%`) | Gas | **Forced** | `1×` | Exact hit copy | No | **Med** prio; scales with gut count (max 5); no Incarnon |
| **Elemental Ammo** | **[Reconifex](https://wfsim.app/weapons/Reconifex)** Reload | `25%` (flat) | Heat | **Forced** | `1×` | Exact hit copy | No | **Low** prio (never overrides other buffs); clears on reload |
| **0-Dmg Split** | **Primary Debilitate** | `0%` | Split elem | **Forced** | `1×` | Trigger `Modded Base` (`F³`) | No | Primary Arcane; triggers at 10 stacks of combined status |
| **Melee #1** | **Melee Duplicate** | `100%` (Tier-1 crit) | Same | Fresh roll | Inherited | Pre-CO (`0%` CO, `F¹`/`F²`) | No | Heavies/glaives/waves OK; blocks Lash/Xata/Influence |
| **Melee #2** | **Melee Influence** | Elem share | Spread proc | **Forced** | `1×` (`V₁` HS) | Post-CO (`F₁·F₂` / `F₁·F₂²`) | No | `20 m` spread; `0%`-share forced procs still deal full DoT |

---

## 2. Toxic Lash & Hidden Physical Panels


### Core Rules, Melee 2× vs. Thrown Glaives 1×

**Toxic Lash** (Saryn 3, `20 / 24 / 26 / 30% × Str`, 100% forced Toxin, pops **Spores**, spawns **Contagion Cloud**):
1. **Melee `2×` vs. Thrown [Glaive](https://wfsim.app/weapons/Glaive) `1×`**: Direct swings, cleave, and slams get **`2×` (`60% × Str`)**; airborne **thrown glaive flights and heavy detonations** settle as ranged hits (**`1×` / `30% × Str`**).
2. **Forced `1×` torso & no proc triggers**: Rejects all proc-sourced damage (**Blast detonations, Electric arcs, Gas clouds never trigger Toxic Lash**).
3. **Always reads the weapon's active impact behavior**: Never queries projectile entities → creates the 271-mode hidden IPS mismatch.
4. **Post-coalesce buffs double-dip**: Unconditional post-coalesce buffs (like Lavos's **Valence Formation**) amplify both the primary hit and Toxic Lash's rebuilt bracket.
5. **Single-channel `+1,596.875%` clamp**: Shared with Xata's Whisper — if any single modded channel exceeds `15.96875×` (`511/32`), normalization rescales all channels down proportionally.

#### Worked Proof: Why 30% Toxic Lash Beats an Ordinary Weapon Toxin Proc (+30.2% at 100% Str)

Hitscan weapon: `100` Base, `+165%` Base (`2.65×`), `+90%` Cold + `+90%` Toxin (`2.80×`), `+55%` Faction (`F = 1.55`), `100%` Str (`30%` Lash), unarmored body hit:

| Component | Calculation | Hit / Tick | 6-Tick Total | Faction |
| --- | --- | :---: | :---: | :---: |
| Modded Base | `100 × 2.65` | `265.0` | — | — |
| Weapon Direct Hit | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| Ordinary Weapon Toxin DoT | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Toxic Lash Extra Hit | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **Toxic Lash Forced Toxin DoT** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

At `200%` Strength (`60%`), each tick reaches `1,575.0` — **`2.6×`** an ordinary Toxin proc.


### Why Projectile Cards & Toxic Lash Disagree

* **Hitscan & beams** deal damage directly from the weapon-level impact behavior panel (card and behavior are 100% identical).
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) store their card, direct hit, and explosion on a separate **projectile entity**. The unused weapon-level impact behavior keeps a **default equal-thirds template (`33.3/33.3/33.3`)** or an **inherited parent split**.

```text
Card Bracket       = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Toxic Lash Bracket = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

Elemental mods (`ΣElem%`) behave normally; **physical mods & Riven IPS stats (`m_k`) scale strictly by `w_hidden`**.

#### Worked Proof: Akarius Prime (+120% Puncture Adds 0% to Rocket, +34.3% to Toxic Lash)

**[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** card is **`100% Impact`**, yet hidden impact behavior is **`10% I / 80% P / 10% S`**. With `100` base, `+180%` elements (`2.80` bracket), `F = 1.0`:

| Mod Added | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (**Pummel**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (**Bore**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (**Maim**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |


### Six Hidden Panel Patterns (271 Mismatched Modes)

| Hidden Pattern | Modes | Hidden Share (I/P/S) | Representative Weapons |
| --- | :---: | :---: | --- |
| **Default Equal Thirds** | `182` | `33.3 / 33.3 / 33.3` | **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**, **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr)**, **[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**, **[Laetum](https://wfsim.app/weapons/Laetum)** (Incarnon), **[Phenmor](https://wfsim.app/weapons/Phenmor)** (Base), **[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** (Charged), **[Catchmoon](https://wfsim.app/weapons/catchmoon_secondary)**, all 13 thrown melee / glaives |
| **Custom Inherited** | `49` | Weapon-specific | **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)** (`10/80/10`), **[Laetum](https://wfsim.app/weapons/Laetum)** Base (`10/80/10`), **[Felarx](https://wfsim.app/weapons/Felarx)** Base (`28/42/30`), **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)** (`75/15/10`), **[Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr)** (`37/29/34`), **[Tombfinger](https://wfsim.app/weapons/tombfinger_secondary)** (`0/50/50`), **[Zymos](https://wfsim.app/weapons/Zymos)** (`43/10/47`), **[Velocitus](https://wfsim.app/weapons/Velocitus)** (`40/35/25`) |
| **Pure Impact** | `27` | `100 / 0 / 0` | **[Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris)**, **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**, **[Lanka](https://wfsim.app/weapons/Lanka)**, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (Incarnon AoE), **[Phenmor](https://wfsim.app/weapons/Phenmor)** (Incarnon), **[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)** (Incarnon), **[Miter](https://wfsim.app/weapons/Miter)** (Base), **[Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst)**, **[Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime)** (Alt) |
| **Pure Elemental (`0%` IPS)** | `10` | `0 / 0 / 0` | **[Astilla Prime](https://wfsim.app/weapons/Astilla_Prime)**, **[Felarx](https://wfsim.app/weapons/Felarx)** (Incarnon), **[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)** (Alt), **[Battacor](https://wfsim.app/weapons/Battacor)**, **[Corinth](https://wfsim.app/weapons/Corinth)** (Alt), **[Afentis](https://wfsim.app/weapons/Afentis)** (Base) — physical mods add `0%` |
| **Pure Slash** | `2` | `0 / 0 / 100` | **[Komorex](https://wfsim.app/weapons/Komorex)**, **[Mandonel](https://wfsim.app/weapons/Mandonel)** (Base) — Slash mods apply at `100%` |
| **Pure Puncture** | `1` | `0 / 100 / 0` | **[Harpak](https://wfsim.app/weapons/Harpak)** (Alt-Fire Harpoon) |

### Mode Switching & Delayed Alt-Fire Resets

* **Incarnon & Alt-Fire Flips**: **[Felarx](https://wfsim.app/weapons/Felarx)** (`28/42/30` → `0/0/0` Incarnon) · **[Laetum](https://wfsim.app/weapons/Laetum)** (`10/80/10` → `33/33/33`) · **[Phenmor](https://wfsim.app/weapons/Phenmor)** & **[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)** (`33/33/33` → `100% I`) · **[Miter](https://wfsim.app/weapons/Miter)** (`100% I` → `33/33/33`) · **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)** (Toxin quills `60/10/30` vs Cold/Heat/Elec `33/33/33`) · **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)** (`75/15/10` → `33/33/33` Alt) · **[Aeolak](https://wfsim.app/weapons/Aeolak)** (`33/33/33` → `37/29/34` Alt).
* **Thrown Melee (**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**, **[Xoris](https://wfsim.app/weapons/Xoris)**, **[Wolf Sledge](https://wfsim.app/weapons/Wolf_Sledge)**)**: Swings use card IPS + `2×` Lash; throws/detonations flip to `33/33/33` + `1×` Lash.
* **Delayed Alt-Fires (**[Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx)**, **[Bubonico](https://wfsim.app/weapons/Bubonico) / [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**)**: Active behavior reverts to Primary before the grenade/vortex explodes, so Toxic Lash evaluates Primary Fire's panel.
* **Atmospheric Archguns**: Heavy-weapon table overwrites base behaviors (e.g. **[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)** shifts from `80% Slash` to `33/33/33`).

---

## 3. Xata's Whisper: Weapon-Bound Packet & Blast F³

### Weakpoint Double-Dip, 1 Void Cap & Devouring Attrition Guard

**Xata's Whisper** (Xaku 1, `20 / 22 / 24 / 26% × Str` Void, halved in Archwing space) builds a complete weapon-attributed packet:
1. **Only Extra Hit that double-dips weakpoints & headshots**: On a `1,000` base hit landing a `3×` headshot with `F = 1.55` (`4,650` hit), Toxic Lash (`30%`, `1×` body) deals `2,162.3` while Xata (`26%`, second `3×` head) deals **`5,621.9` (`2.60×` larger)**.
2. **Single status check capped at 1 Void stack**: Even at `400%` status, Xata applies at most 1 Void proc per hit.
3. **Devouring Attrition guard**: Suppresses non-crit `21×` during Xata so it never squares to `441×`. Flat crit (**Arcane Avenger**, Puncture) can make Xata crit at `1.0×` base CD (only gaining damage with flat CD like **Tenacious Bond** `+1.2×` or **Cold**).
4. **Helminth slot order**: Xata and Toxic Lash mutually mute while resolving in ability-slot order (`Slot 1/2` Xata before `Slot 3` Lash; `Slot 4` Xata after).

### Projectile Direct-Impact Branch

* **Hitscan, beams, melee**: Reads weapon active impact behavior (same as Toxic Lash).
* **Projectile weapons**: Reads **only the projectile's direct-impact panel** — avoiding Toxic Lash's hidden IPS mismatch on direct hits, **yet still using the direct-impact panel on radial explosions**. Example: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon AoE is `70 Puncture + 70 Heat`, while its direct impact is `100% Impact` — so on the AoE explosion, `+120% Impact` scales Xata to `2.2×` while `+120% Puncture` adds `0%`. Any flat weapon extra damage splits evenly across positive base channels.

### Blast Detonation Synergy (5 m AoE Neighbors at F³)

**Blast** detonations already carry **`F²`** without elemental mods (`bracket = 1`). Because Toxic Lash and Elemental Ammo reject proc-sourced damage, **Xata's Whisper is the only Extra Hit triggered by Blast detonations** — adding **`F³`** and **restoring the weapon's full elemental/physical bracket**:
* **`1.5 s` single-stack expiry**: Triggers 1 Xata hit per expiring stack on the surviving host (`0.30 × Modded Base × F²`).
* **10-stack or on-death `5 m` Blast AoE**: Every surviving neighbor within `5 m` receives the aggregated Blast hit (`3.0 × Σbases × F²`) and triggers **1 Xata hit at `F³` + full weapon bracket**.

#### Worked Proof: 26% Xata off 10-Stack Blast Out-Damages the Blast Itself (+13%)

`265` Modded Base (`100` + `+165%`), `+180%` elements (`2.80×`), `+55%` Faction (`F = 1.55`), `100%` Str (`26%` Xata):
```text
10-Stack Blast AoE on 5 m neighbor (F², no elem)     = 3.0 × 265 × 1.55²            = 1,910.0
Xata's Whisper on that neighbor (F³ + 2.80× bracket) = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
That single `26%` Void hit (`2,155.2`) beats the 10-stack Blast (`1,910.0`) by **13%**, is **`4.65×`** larger than Xata off a direct body shot (`463.5`), and spawns a Void bubble that pulls subsequent rounds back into the pack.


---

## 4. The Elemental Ammo Family (All 6 Sources)

**Silken Stride** (Oraxia 4), **Resupply** (Cyte-09 2), **Demonium Rune** (Uriel passive), **Sangodae** (Narin passive), **Gastroparesis** (Grendel augment), and **[Reconifex](https://wfsim.app/weapons/Reconifex)** Active Reload all route through **one shared Elemental Ammo handler** and compete for **one slot per firearm** (alongside Duviri Decrees and Yuvan Peak's `50%` Cold Iceblade of Narin Blessing).

### Shared Direct-Copy Pipeline & 1/32 Quantization

1. **Copies the landed hit directly (zero hidden IPS mismatch)**: Sums the hit's `1/32`-quantized damage shares (`0.03125` steps) across physical/elemental/Void/Tau channels (excluding Finisher/Cinematic). On an equal-thirds weapon (`33.3% × 3`), each quantizes to `11/32`, totaling `33/32 = 1.03125` — a free **`+3.125%`** boost.
2. **100% forced status & `F² / F³` ladder**: Pulls all weapon elemental mods into the DoT base (for **Gastroparesis** Gas, all weapon elements enter the `75%` Extra Hit base, while the outer Gas tick reads only literal Gas bonuses like **Leaded Gas**).
3. **Locked `1×` weakpoint & hard-blocked crits**: Even flat Warframe crit buffs cannot make Elemental Ammo crit.
4. **Base-form Primary/Secondary firearms only**: Suppressed in **Incarnon Forms** (Base form stays eligible); blocks melee, Archguns, Blast detonations, and script Extra Hits (Toxic Lash & Xata run in parallel alongside the winning Elemental Ammo buff).
5. **No weakpoint hit proxy**: Finishing kills do not stack Deadhead, Galvanized Scope/Crosshairs, or Cyte-09 Evade.

### Full 6-Member Matrix & Priority Stack (`Max > Medium > Low`)

Only **one** Elemental Ammo buff is active per firearm, chosen by tier (`Max > Medium > Low`, then highest resolved share within `Medium`; lower buffs automatically resume when a higher-priority buff expires):

| Property | **Silken Stride** (Oraxia 4) | **Resupply** (Cyte-09 2) | **Demonium Rune** (Uriel) | **Sangodae** (Narin) | **Gastroparesis** (Grendel) | **[Reconifex](https://wfsim.app/weapons/Reconifex)** Reload |
| --- | --- | --- | --- | --- | --- | --- |
| **Element** | **Toxin** | Selectable (**10**) | **Heat** (+ Fire Rate) | **Cold** | **Gas** | **Heat** |
| **Base Share** | `40%` (`80%` wall-latch) | `25%` (`50%` Snipers / **[Neutralizer](https://wfsim.app/weapons/Neutralizer)**) | `30%` (+`30%` FR) | Fixed `50%` | `15%`/foe (`75%` at 5) | Flat `25%` |
| **Strength Scaling** | **Yes** | **Yes** (cast snapshot) | **Yes** (`100%` if subsumed) | **No** (`15 s` fixed) | **No** (rank × gut) | **No** |
| **Squad Shareable** | Self | **Squad** (2 packs) | **Squad** (`10 s × Dur`) | Self / client rune | Self | Self |
| **Batteries & Tomes** | **Yes** | **Excluded** (**[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Fulmin](https://wfsim.app/weapons/Fulmin)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Bubonico](https://wfsim.app/weapons/Bubonico)**, **[Cycron](https://wfsim.app/weapons/Cycron)**, **[Plinx](https://wfsim.app/weapons/Plinx)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Flux Rifle](https://wfsim.app/weapons/Flux_Rifle)**, **Pax Charge**, **[Grimoire](https://wfsim.app/weapons/Grimoire)**) | **Yes** | **Yes** | **Yes** | N/A |
| **Incarnon Forms** | **Excluded** | **Excluded** | **Excluded** (**FR stays active**) | **Excluded** | **Excluded** | N/A |
| **Clears on Reload** | No | **Yes** | No | No | No (while gut > 0) | **Yes** |
| **Slot Priority** | **Max (`1st`)** | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | **Low (`3rd`)** |

* **Uriel's split buff**: **Demonium Rune's** `+30% × Str` Fire Rate is a separate standard Fire Rate buff (additive with FR mods) — it stays active even in **Incarnon Forms** and even when **Silken Stride** overrides the Elemental Ammo slot.
* **Resupply & non-battery bows**: Non-battery bows (**[Dread](https://wfsim.app/weapons/Dread)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**) and **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)** draw from ammo reserves and **do** receive Resupply; battery-flagged **[Nataruk](https://wfsim.app/weapons/Nataruk)** and **Pax Charge** Kitguns do not.

### Acid Shells & Corpse-Explosion Chains (`F¹ → F² → F³`)

On **[Sobek](https://wfsim.app/weapons/Sobek) / [Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek)**, **Acid Shells** detonates killed targets for `450 Corrosive + 45% Enemy Base Max Health Blast` in a `10 m` radius (linear falloff, `0%` crit, `0%` status). Because the explosion is weapon-attributed:
1. **Explosion scales `F¹`, Extra Hits `F²`, Extra Hit DoTs `F³`**: Surviving neighbors trigger **Xata's Whisper**, **Toxic Lash**, and active **Elemental Ammo** straight off the `45% Max HP` blast.
2. **Direct Extra Hit kills chain; status kills do not (Update 44.1.3)**: Direct blast or direct Extra Hit kills immediately detonate the neighbor's own Acid Shells; deaths caused later by a status/DoT from an Acid Shells Extra Hit do not retrigger Acid Shells.

---

## 5. 0-Damage Status Split: Primary Debilitate vs. Secondary Encumber

Against targets at **10 stacks** of a combined status, **Primary Debilitate** spawns a **`0%`-damage Extra Hit** forcing 1 random constituent base element (`50/50`, without consuming the combined stacks):

| 10-Stack Combined | `50/50` Base Split |
| --- | :---: |
| **Blast** / **Radiation** / **Gas** | Heat or Cold · Heat or Electricity · Heat or Toxin |
| **Magnetic** / **Viral** / **Corrosive** | Cold or Electricity · Cold or Toxin · Electricity or Toxin |

* **0-damage base fallback + `F³`**: Reads the trigger hit's `Modded Base` (no elemental mods) while still applying **`F³`**.
* **Drops hit part**: Builds a fresh packet without copying head/weakpoint part (**Secondary Encumber** mutates the existing packet and keeps its hit part).
* **Deduplicated per callback**: Multiple qualifying combined elements rolling the same base element in one hit apply at most 1 stack of that element (different rolled elements apply together).

---

## 6. Melee Extra-Hit Arcanes: Two-Snapshot Split

**Melee Duplicate** and **Melee Influence** behave like mirror opposites because they capture **two different snapshots** of the swing:

```text
Melee Swing (Stance / Heavy / Follow-Through)
  |-- Snapshot #1 (Pre-Step1: 0% CO, no Faction, unrolled Crit)
  |     --> Melee Duplicate (Tier-1 yellow crit only): 0% CO, F^1 hit / F^2 DoT, fresh crit/status
  v
Step 1: Apply CO + Faction F1 + Weakpoint + Crit Roll
  |-- Snapshot #2 (Post-Step1: carries V1 CO, F1, V1 Weakpoint, Crit)
        --> Melee Influence (20m on Elec proc): F1*F2 direct / F1*F2^2 DoT (F^3 same faction)
            (0%-share forced elemental procs deal 0 direct, yet full-base DoT)
```

### Melee Duplicate: Tier-1 Yellow Crit Replay & 0% CO
At Rank 5 (`100%` chance), replays the swing on **exact Tier-1 yellow critical hits**:
1. **Strict Tier-1 gate after all crit buffs**: Rejects non-crits and orange/red crits (`Tier ≥ 2`). **Blood Rush**, **Wrathful Advance**, **Arcane Avenger**, **Puncture** (`+5%–+25%`), and **Vigilante** tier-ups all resolve *before* the gate (so a Vigilante yellow→orange upgrade disqualifies duplication).
2. **Wide eligibility**: Covers light attacks, heavy strikes, **thrown glaive bounces & heavy detonations**, gunblade shots, **[Quassus](https://wfsim.app/weapons/Quassus)** daggers, and melee energy waves (**[Exalted Blade](https://wfsim.app/weapons/Exalted_Blade)**, **[Desert Wind](https://wfsim.app/weapons/Desert_Wind)**, **[Syam](https://wfsim.app/weapons/Syam)**, **[Corufell](https://wfsim.app/weapons/Corufell)**, **[Hate](https://wfsim.app/weapons/Hate)** Incarnon). Slam radial waves (`0%` base crit) require flat crit buffs.
3. **`0%` Condition Overload on Hit 2**: Replays the Pre-Step1 snapshot as a DoT-typed hit — skipping Condition Overload while keeping Pressure Point, stance/heavy multipliers, follow-through, and weakpoints.
4. **Faction once (`F¹`/`F²`) & zero cross-triggers**: Fresh crit & status roll, `+0` combo, triggers **Shattering Impact** again, and **never triggers Toxic Lash, Xata's Whisper, Melee Influence, or itself**.

### Melee Influence: Post-CO Snapshot, 0%-Share Procs & F³ Spread
`20%` chance on a melee Electricity proc to open an **`18 s`, `20 m`** spread window (ignores LoS; cannot refresh while active):
1. **Spreads all 10 elemental statuses** (including forced stance/heavy elemental procs). Excludes physical IPS, Void, Lifted, and all script Extra Hit procs (Toxic Lash, Xata, Elemental Ammo never open or spread through Influence).
2. **Bakes primary victim `V₁`'s multipliers once (`B₁`)**: `V₁`'s Condition Overload, melee headshot (`3×`), crit, and `F₁` are locked into `B₁`. Neighbors `V₂` take a `1×` torso hit with no CO re-evaluation and no crit re-roll.
3. **`0%`-share forced procs still spread full-base DoTs**:
   ```text
   Spread Direct = (B₁ × F₂) × element share         (F₁·F₂ = F² same faction; 0 if share is 0%)
   Spread DoT    = snapshots full (B₁ × F₂), ticks × F₂  (ignores share; F₁·F₂² = F³ same faction)
   ```

> [!BUILD]
> Pair **Melee Duplicate** with Pressure Point / base-damage builds tuned near `100%` crit chance (avoiding orange crit overshoot and Vigilante sets); pair **Melee Influence** with **Condition Overload** + **Faction** (`F³`) + forced elemental stances, because even `0%`-share forced procs spread full-strength DoTs across `20 m`.

---

## 7. Common Myths vs. Reality

> [!MYTH]
> **Myth**: Xata's Whisper and Toxic Lash share the same hidden physical panel mismatch on projectile weapons.
> **Reality**: Only **Toxic Lash** reads the weapon's hidden impact behavior (`271` modes). **Xata's Whisper** reads the **projectile's direct-impact panel** (matching direct hits, while also reading direct-impact IPS on radial explosions like **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon). **Elemental Ammo** copies the landed hit directly with zero mismatch.

> [!MYTH]
> **Myth**: Thrown glaives get Toxic Lash's `2×` melee multiplier.
> **Reality**: Direct swings, cleave, and slams get `2×` (`60% × Str`); airborne **thrown glaive flights and heavy detonations** settle as ranged hits (`1×`, `30% × Str`) using the `33.3/33.3/33.3` throw panel.

> [!MYTH]
> **Myth**: Headshot kills finished by Xata's Whisper or Resupply stack Deadhead, Galvanized Scope, or Cyte-09's Evade.
> **Reality**: Both construct script packets with no weakpoint hit proxy. Standard kills (**Merciless**, **Galvanized Chamber**) and plain head-part checks (**Pax Bolt**, **[Perigale](https://wfsim.app/weapons/Perigale)**) credit normally, while hit-proxy weakpoint kills (**Deadhead**, **Galvanized Scope/Crosshairs**, **Evade**) do not.

> [!MYTH]
> **Myth**: Xata's Whisper above 100% status applies multiple Void procs or squares Devouring Attrition into `441×`.
> **Reality**: Xata runs one status check capped at **1 Void proc per hit**, and suppresses **Devouring Attrition** while executing so `21×` is inherited once and never squared.

> [!MYTH]
> **Myth**: Melee Duplicate works only on light attacks and copies Condition Overload onto Hit 2.
> **Reality**: **Melee Duplicate** triggers on any exact **Tier-1 yellow crit** (including heavies, thrown glaives, gunblades, **[Quassus](https://wfsim.app/weapons/Quassus)**, and energy waves), replays the Pre-CO snapshot (**`0%` Condition Overload**, `F¹` hit), and cannot trigger Toxic Lash, Xata, or Influence.

> [!MYTH]
> **Myth**: A `0%`-share forced elemental proc deals zero DoT when spread by Melee Influence.
> **Reality**: It deals `0` direct spread damage to `20 m` neighbors, yet the spread proc snapshots the **full** primary-target hit base (`V₁` CO, weakpoint, crit, and **`F³`** in same-faction crowds).

> [!MYTH]
> **Myth**: Elemental bracket scaling on Toxic Lash and Xata's Whisper is uncapped.
> **Reality**: If any single modded damage channel exceeds `15.96875×` (`511/32`) during bracket rebuild, normalization clamps it and scales all other channels down proportionally.

---

## 8. Quick Reference Summary

| Question | Answer |
| --- | --- |
| How many times does Faction Damage apply? | Weapon hit `F¹` → Extra Hit `F²` → Extra Hit DoT **`F³`** (**Xata off Blast** hits `F³` direct). |
| Why do Extra Hit DoTs out-damage weapon DoTs? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus `F³`. |
| Why do Xata / Resupply headshot kills skip Deadhead? | Script Extra Hits carry no weakpoint hit proxy, so hit-proxy weakpoint checks (**Deadhead**, **Galv. Scope**, **Evade**) do not credit them. |
| How do Toxic Lash, Xata & Elemental Ammo differ on projectiles? | **Toxic Lash** reads hidden weapon IPS (`271` modes; thrown glaives `1×`); **Xata** reads projectile direct panel (even on AoE); **Elemental Ammo** copies the landed quantized hit directly. |
| Do multiple Elemental Ammo buffs stack, or work in Incarnon Form? | **No** — all 6 share **1 slot** (`Silken Stride` > `Resupply`/`Demonium`/`Sangodae`/`Gastroparesis` > `Reconifex`) and stop in Incarnon Forms (**Demonium Rune's Fire Rate** stays active in both). |
| How does Acid Shells interact with Extra Hits on [Sobek](https://wfsim.app/weapons/Sobek)? | Blast scales `F¹` and triggers Extra Hits at `F²` (DoT `F³`) on neighbors; direct Extra Hit kills chain Acid Shells, status kills do not (Update 44.1.3). |
| Which Extra Hit triggers off Blast detonations? | **Xata's Whisper only** — firing on both `1.5 s` expiries and every surviving `5 m` neighbor at `F³` + restored weapon bracket. |
| Why do Melee Duplicate & Melee Influence act so differently? | **Duplicate** replays Pre-CO (`0%` CO, `F¹`, Tier-1 yellow only, no cross-triggers); **Influence** broadcasts Post-CO to `20 m` (`F²` direct, `F³` full-base DoT even on `0%`-share forced procs). |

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

