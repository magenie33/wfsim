# Extra Hits & Hidden IPS

:::infobox
What It Does | Spawns a **separate secondary damage instance** beside each non-lethal hit, with its own number & status roll
Faction Ladder | Weapon Hit **`F¹`** → Extra Hit **`F²`** → Extra Hit DoT **`F³`** (**Xata off Blast** reaches **`F³`** direct)
DoT Base Rule | Damaging Extra Hits replace `Modded Base` (**all elements enter DoT base**); `0`-dmg (**Debilitate**) falls back to trigger base
Bracket Sources | **Toxic Lash** → weapon **hidden IPS** (`271` modes) · **Xata** → projectile direct · **Elemental Ammo** → exact hit copy
Elemental Ammo Slot | All **6** sources share **1 slot/gun** (`Max > Medium > Low`); suppressed in **Incarnon Forms**
Kill-Credit Trap | Script Extra Hits carry **no weakpoint hit proxy** — finishing kills skip **Deadhead**, **Galv. Scope** & **Evade**
:::

> [!TLDR] At a Glance — 5 Rules That Change How You Build Extra Hits
> * **Faction damage triple-dips (`F³`)**: Because the Extra Hit multiplies a finished `F¹` hit by `F` again (`F²`) and replaces `Modded Base` for its forced DoT (`F³`), **Roar + Primed Bane (`F = 2.55`) scales Extra Hit DoTs by `16.58×`** — and every elemental mod on your gun (even Cold or Radiation) now feeds that DoT base.
> * **Toxic Lash reads hidden physical panels on projectile guns**: Across **271 weapon modes**, the weapon-level behavior panel disagrees with the projectile card. On **Akarius Prime** (card `100% Impact`, hidden `10/80/10`), slotting **`+120% Puncture`** adds `0%` to the rocket yet boosts Toxic Lash by **`+34.3%`**.
> * **Xata's Whisper is the only Extra Hit that double-dips headshots AND triggers off Blast**: It reads projectile direct panels (avoiding Toxic Lash's hidden IPS), triggers off every 5 m **Blast** detonation at **`F³`** with restored weapon elements, and caps at 1 Void proc per hit.
> * **All 6 Elemental Ammo buffs fight for 1 slot and stop in Incarnon Forms**: **Silken Stride** (`Max`) overrides **Resupply / Demonium Rune / Sangodae / Gastroparesis** (`Medium`), which override **Reconifex** (`Low`). None work in Incarnon Forms — except **Demonium Rune's `+30% × Str` Fire Rate**, which stays active in both cases.
> * **Melee Duplicate & Melee Influence read opposite snapshots**: **Melee Duplicate** replays the Pre-CO snapshot (**`0%` Condition Overload**, exact Tier-1 yellow crits only); **Melee Influence** broadcasts the Post-CO primary hit to `20 m` (**`F³` full-base DoTs** even on `0%`-share forced stance procs).

## Key Formulas {#key-formulas}

| Mechanic | Formula / Constant | Scope & Exceptions |
| --- | --- | --- |
| **Ability Extra Hit** | `ExtraHit = TriggerHit × Share × BracketCorr × SecondPart × F` | `TriggerHit` carries `F¹`, so Extra Hit is **`F²`**; only **Xata's Whisper** keeps `SecondPart`, others lock `1×` |
| **Faction Ladder** | `Weapon Hit F¹ → Extra Hit F² → Extra Hit DoT F³` | `F = 1 + FactionMod + Roar`; **Xata off Blast** reaches **`F³`** on the direct Void hit |
| **Extra Hit DoT Tick** | `DoT Tick = 0.5 × ExtraHit × (1 + MatchElem%) × S × F` | Damaging Extra Hits replace `ModdedBase`; `0`-dmg (**Primary Debilitate**) falls back to trigger `ModdedBase` (still `F³`) |
| **Bracket Source** | `Card = 1 + ΣE + Σ(w_card × m_k)` vs `Hidden = 1 + ΣE + Σ(w_hidden × m_k)` | **Elemental Ammo** copies hit (`1`); **Xata** reads projectile direct; **Toxic Lash** reads hidden behavior (`271` modes) |
| **Melee Duplicate** | Tier-1 yellow crit replays Pre-CO snapshot: **`0% CO`**, `F¹` hit / `F²` DoT | Fresh crit & status roll; cannot trigger Toxic Lash, Xata's Whisper, or Melee Influence |
| **Melee Influence** | `20 m` broadcast of Post-CO host hit: `F₁·F₂` hit / `F₁·F₂²` DoT (**`F³`** same faction) | Spreads all 10 elemental procs; `0%`-share forced procs deal `0` direct yet full-base DoT |

---

## 1. Unified Laws of Every Extra Hit {#overview}

Ordinary elemental buffs (like **Shock Trooper**) add into your weapon's mod pool. An **Extra Hit** spawns a **separate secondary damage instance** beside any non-lethal hit, with its own damage number and status roll.

:::diagram extra-hit-ladder

All ability Extra Hits obey **5 shared laws**:
1. **Per-instance triggering**: Every multishot pellet, direct hit, explosion, beam tick, chain hop, punch-through contact, ricochet, melee cleave, and slam wave triggers its own Extra Hit.
2. **Killed-target gate**: If the triggering hit kills the target, the Extra Hit does not fire.
3. **Crit inherited, never re-rolled**: Ability Extra Hits multiply the finished trigger hit (inheriting crit, weakpoint, and `F¹`) without re-rolling crit or squaring **Devouring Attrition** (`21×` never becomes `441×`).
4. **No cross-chaining**: **Toxic Lash**, **Xata's Whisper**, and **Elemental Ammo** never trigger each other; when stacked, they run strictly in parallel off the primary weapon hit.
5. **Real target mitigation**: Each Extra Hit resolves through shields, Overguard (`×1.5` Void), armor, and health resistances (Toxin bypasses shields).

### The Faction Triple-Dip Ladder {#faction-ladder}

| Damage Step | Exponent | Primed Bane (`+55%`, `F = 1.55`) | Roar (`+100%`) + Primed Bane (`F = 2.55`) |
| --- | :---: | :---: | :---: |
| Direct Weapon Hit | `F¹` | `1.55×` | `2.55×` |
| Ordinary Weapon DoT / Blast Detonation | `F²` | `2.40×` | `6.50×` |
| **Extra Hit Direct** (and **Melee Influence** spread hit) | **`F²`** | **`2.40×`** | **`6.50×`** |
| **Extra Hit DoT** (and **Xata off Blast** / **Influence DoT**) | **`F³`** | **`3.72×`** | **`16.58×`** |

### Status Base Replacement vs. 0-Damage Fallback {#status-base}

```text
Extra Hit Damage   = Trigger Hit × Share × Bracket Correction × F       (contains all elements + F²)
Extra Hit DoT Tick = 0.5 × Extra Hit Damage × (1 + MatchElem%) × S × F  (reaches F³)
```

* **Every elemental mod feeds the DoT base**: Cold or Radiation mods never scale an ordinary Toxin proc, yet under Toxic Lash, Silken Stride, or Toxin Resupply they enlarge the trigger hit → enlarge the Extra Hit → enlarge the Toxin DoT base.
* **Matching elements double-dip**: `+90% Toxin` scales the Extra Hit via the elemental bracket, then multiplies the forced Toxin DoT again by `(1 + 0.90)`.
* **0-damage exception (**Primary Debilitate**)**: A `0%`-damage split replaces nothing, so its forced proc falls back to the **trigger hit's `Modded Base`** (elemental mods excluded), while still applying **`F³`**.

### Kill Credit & the Weakpoint-Kill Split {#weakpoint-kill-split}

Finishing kills belong to the triggering weapon, **but weakpoint-kill conditions split in two**:

| On-Kill Condition Type | Examples | Xata / Elemental Ammo Headshot Kill? | Toxic Lash Kill? |
| --- | --- | :---: | :---: |
| **Standard Weapon Kill** | **Primary Merciless**, **Galvanized Chamber** | **Yes** | **Yes** |
| **Weakpoint Hit-Proxy Kill** | **Primary / Secondary Deadhead**, **Galvanized Scope / Crosshairs**, **Cyte-09 Evade** | **No** (no weakpoint hit proxy) | **No** (forced torso) |
| **Plain Head-Part Kill** | **Pax Bolt**, **Perigale**, **Tenacious Bond**, Zariman evolutions | **Yes** (copies head part) | **No** (forced torso) |

> [!BUILD]
> If your build depends on **Deadhead**, **Galvanized Scope**, or **Cyte-09 Evade** duration extensions, watch out for **Xata's Whisper** or **Resupply** stealing weakpoint-kill credit whenever the Extra Hit delivers the last sliver of damage.

### All 11 Extra Hit Members at a Glance {#members}

| Family | Member | Base Share (`100%` Str) | Element | Status | Weakpoint | Bracket / Snapshot | Blast? | Key Constraints |
| --- | --- | :---: | :---: | :---: | :---: | --- | :---: | --- |
| **Behavior Rebuild** | **Toxic Lash** (Saryn 3) | `30%` gun/glaive · `60%` melee | Toxin | **Forced** | `1×` | Weapon **hidden IPS** | No | Melee `2×`, thrown glaives `1×`; delayed alt-fire reset |
| **Weapon Packet** | **Xata's Whisper** (Xaku 1) | `26%` | Void | `1` roll (max 1) | **`2×`** | Projectile **direct** | **Yes (`F³`)** | Fires on 5 m Blast neighbors; blocks `441×` Attrition |
| **Elemental Ammo** | **Silken Stride** (Oraxia 4) | `40%` / `80%` wall-latch | Toxin | **Forced** | `1×` | Exact hit copy | No | **Max** prio; Primary/Secondary + batteries; no Incarnon |
| **Elemental Ammo** | **Resupply** (Cyte-09 2) | `25%` / `50%` Sniper | Chosen (10) | **Forced** | `1×` | Exact hit copy | No | **Med** prio; clears on reload; no batteries/Tomes/Incarnon |
| **Elemental Ammo** | **Demonium Rune** (Uriel) | `30%` (+`30%` FR) | Heat | **Forced** | `1×` | Exact hit copy | No | **Med** prio; `10 s × Dur`; **FR persists in Incarnon & under Oraxia** |
| **Elemental Ammo** | **Sangodae** (Narin) | `50%` (fixed) | Cold | **Forced** | `1×` | Exact hit copy | No | **Med** prio; fixed `15 s`; batteries OK; no Incarnon |
| **Elemental Ammo** | **Gastroparesis** (Grendel) | `15%–75%` (`5×15%`) | Gas | **Forced** | `1×` | Exact hit copy | No | **Med** prio; scales with gut count (max 5); no Incarnon |
| **Elemental Ammo** | **Reconifex** Reload | `25%` (flat) | Heat | **Forced** | `1×` | Exact hit copy | No | **Low** prio (never overrides other buffs); clears on reload |
| **0-Dmg Split** | **Primary Debilitate** | `0%` | Split elem | **Forced** | `1×` | Trigger `Modded Base` (`F³`) | No | Primary Arcane; triggers at 10 stacks of combined status |
| **Melee #1** | **Melee Duplicate** | `100%` (Tier-1 crit) | Same | Fresh roll | Inherited | Pre-CO (`0%` CO, `F¹`/`F²`) | No | Heavies/glaives/waves OK; blocks Lash/Xata/Influence |
| **Melee #2** | **Melee Influence** | Elem share | Spread proc | **Forced** | `1×` (`V₁` HS) | Post-CO (`F₁·F₂` / `F₁·F₂²`) | No | `20 m` spread; `0%`-share forced procs still deal full DoT |

---

## 2. Toxic Lash & Hidden Physical Panels {#hidden-ips}

:::widget extra-hit

### Core Rules, Melee 2× vs. Thrown Glaives 1× {#toxic-lash-rules}

**Toxic Lash** (Saryn 3, `20 / 24 / 26 / 30% × Str`, 100% forced Toxin, pops **Spores**, spawns **Contagion Cloud**):
1. **Melee `2×` vs. Thrown Glaive `1×`**: Direct swings, cleave, and slams get **`2×` (`60% × Str`)**; airborne **thrown glaive flights and heavy detonations** settle as ranged hits (**`1×` / `30% × Str`**).
2. **Forced `1×` torso & no proc triggers**: Rejects all proc-sourced damage (**Blast detonations, Electric arcs, Gas clouds never trigger Toxic Lash**).
3. **Always reads the weapon's active impact behavior**: Never queries projectile entities → creates the 271-mode hidden IPS mismatch.
4. **Post-coalesce buffs double-dip**: Unconditional post-coalesce buffs (like Lavos's **Valence Formation**) amplify both the primary hit and Toxic Lash's rebuilt bracket.
5. **Single-channel `+1,596.875%` clamp**: Shared with Xata's Whisper — if any single modded channel exceeds `15.96875×` (`511/32`), normalization rescales all channels down proportionally.

:::example Worked Proof: Why 30% Toxic Lash Beats an Ordinary Weapon Toxin Proc (+30.2% at 100% Str)
Hitscan weapon: `100` Base, `+165%` Base (`2.65×`), `+90%` Cold + `+90%` Toxin (`2.80×`), `+55%` Faction (`F = 1.55`), `100%` Str (`30%` Lash), unarmored body hit:

| Component | Calculation | Hit / Tick | 6-Tick Total | Faction |
| --- | --- | :---: | :---: | :---: |
| Modded Base | `100 × 2.65` | `265.0` | — | — |
| Weapon Direct Hit | `265 × 2.80 × 1.55` | **`1,150.1`** | — | `F¹` |
| Ordinary Weapon Toxin DoT | `0.5 × 265 × 1.90 × 1.55²` | `604.8` | `3,629.0` | `F²` |
| Toxic Lash Extra Hit | `1,150.1 × 0.30 × 1.55` | **`534.8`** | — | `F²` |
| **Toxic Lash Forced Toxin DoT** | `0.5 × 534.8 × 1.90 × 1.55` | **`787.5`** | **`4,724.9`** | **`F³`** |

At `200%` Strength (`60%`), each tick reaches `1,575.0` — **`2.6×`** an ordinary Toxin proc.
:::

### Why Projectile Cards & Toxic Lash Disagree {#why-mismatch-happens}

* **Hitscan & beams** deal damage directly from the weapon-level impact behavior panel (card and behavior are 100% identical).
* **Projectile weapons** (bows, launchers, bolts, plasma guns, thrown secondaries, thrown glaives) store their card, direct hit, and explosion on a separate **projectile entity**. The unused weapon-level impact behavior keeps a **default equal-thirds template (`33.3/33.3/33.3`)** or an **inherited parent split**.

```text
Card Bracket       = 1 + ΣElem% + (w_card_I × m_I + w_card_P × m_P + w_card_S × m_S)
Toxic Lash Bracket = 1 + ΣElem% + (w_hidden_I × m_I + w_hidden_P × m_P + w_hidden_S × m_S)
```

Elemental mods (`ΣElem%`) behave normally; **physical mods & Riven IPS stats (`m_k`) scale strictly by `w_hidden`**.

:::example Worked Proof: Akarius Prime (+120% Puncture Adds 0% to Rocket, +34.3% to Toxic Lash)
**Akarius Prime** card is **`100% Impact`**, yet hidden impact behavior is **`10% I / 80% P / 10% S`**. With `100` base, `+180%` elements (`2.80` bracket), `F = 1.0`:

| Mod Added | Card Bracket | Rocket Hit | Hidden Bracket | Toxic Lash (30%) | vs. Baseline | Resupply (25%) | vs. Baseline |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline (`+180%` Elem) | `2.80` | `280.0` | `2.80` | `84.0` | `0.0%` | `70.0` | `0.0%` |
| **+120% Impact** (**Pummel**) | `4.00` | `400.0` (`+42.9%`) | `2.92` | **`87.6`** | **`+4.3%`** | `100.0` | `+42.9%` |
| **+120% Puncture** (**Bore**) | `2.80` | `280.0` (`+0.0%`) | `3.76` | **`112.8`** | **`+34.3%`** | `70.0` | `+0.0%` |
| **+120% Slash** (**Maim**) | `2.80` | `280.0` (`+0.0%`) | `2.92` | `87.6` | `+4.3%` | `70.0` | `+0.0%` |
:::

### Six Hidden Panel Patterns (271 Mismatched Modes) {#six-hidden-patterns}

| Hidden Pattern | Modes | Hidden Share (I/P/S) | Representative Weapons |
| --- | :---: | :---: | --- |
| **Default Equal Thirds** | `182` | `33.3 / 33.3 / 33.3` | **Acceltra Prime**, **Kuva Bramma**, **Kuva Zarr**, **Boltor Prime**, **Laetum** (Incarnon), **Phenmor** (Base), **Kuva Ayanga**, **Larkspur Prime** (Charged), **Catchmoon**, all 13 thrown melee / glaives |
| **Custom Inherited** | `49` | Weapon-specific | **Akarius Prime** (`10/80/10`), **Laetum** Base (`10/80/10`), **Felarx** Base (`28/42/30`), **Alternox Prime** (`75/15/10`), **Kuva Chakkhurr** (`37/29/34`), **Tombfinger** (`0/50/50`), **Zymos** (`43/10/47`), **Velocitus** (`40/35/25`) |
| **Pure Impact** | `27` | `100 / 0 / 0` | **Kuva Ogris**, **Epitaph Prime**, **Lanka**, **Latron Prime** (Incarnon AoE), **Phenmor** (Incarnon), **Prisma Angstrum** (Incarnon), **Miter** (Base), **Coda Bassocyst**, **Nagantaka Prime** (Alt) |
| **Pure Elemental (`0%` IPS)** | `10` | `0 / 0 / 0` | **Astilla Prime**, **Felarx** (Incarnon), **Cedo Prime** (Alt), **Battacor**, **Corinth** (Alt), **Afentis** (Base) — physical mods add `0%` |
| **Pure Slash** | `2` | `0 / 0 / 100` | **Komorex**, **Mandonel** (Base) — Slash mods apply at `100%` |
| **Pure Puncture** | `1` | `0 / 100 / 0` | **Harpak** (Alt-Fire Harpoon) |

### Mode Switching & Delayed Alt-Fire Resets {#mode-flips}

* **Incarnon & Alt-Fire Flips**: **Felarx** (`28/42/30` → `0/0/0` Incarnon) · **Laetum** (`10/80/10` → `33/33/33`) · **Phenmor** & **Prisma Angstrum** (`33/33/33` → `100% I`) · **Miter** (`100% I` → `33/33/33`) · **Hystrix Prime** (Toxin quills `60/10/30` vs Cold/Heat/Elec `33/33/33`) · **Alternox Prime** (`75/15/10` → `33/33/33` Alt) · **Aeolak** (`33/33/33` → `37/29/34` Alt).
* **Thrown Melee (**Glaive Prime**, **Xoris**, **Wolf Sledge**)**: Swings use card IPS + `2×` Lash; throws/detonations flip to `33/33/33` + `1×` Lash.
* **Delayed Alt-Fires (**Tenet Plinx**, **Bubonico / Coda Bubonico**)**: Active behavior reverts to Primary before the grenade/vortex explodes, so Toxic Lash evaluates Primary Fire's panel.
* **Atmospheric Archguns**: Heavy-weapon table overwrites base behaviors (e.g. **Kuva Ayanga** shifts from `80% Slash` to `33/33/33`).

---

## 3. Xata's Whisper: Weapon-Bound Packet & Blast F³ {#xatas-whisper}

### Weakpoint Double-Dip, 1 Void Cap & Devouring Attrition Guard {#xata-core}

**Xata's Whisper** (Xaku 1, `20 / 22 / 24 / 26% × Str` Void, halved in Archwing space) builds a complete weapon-attributed packet:
1. **Only Extra Hit that double-dips weakpoints & headshots**: On a `1,000` base hit landing a `3×` headshot with `F = 1.55` (`4,650` hit), Toxic Lash (`30%`, `1×` body) deals `2,162.3` while Xata (`26%`, second `3×` head) deals **`5,621.9` (`2.60×` larger)**.
2. **Single status check capped at 1 Void stack**: Even at `400%` status, Xata applies at most 1 Void proc per hit.
3. **Devouring Attrition guard**: Suppresses non-crit `21×` during Xata so it never squares to `441×`. Flat crit (**Arcane Avenger**, Puncture) can make Xata crit at `1.0×` base CD (only gaining damage with flat CD like **Tenacious Bond** `+1.2×` or **Cold**).
4. **Helminth slot order**: Xata and Toxic Lash mutually mute while resolving in ability-slot order (`Slot 1/2` Xata before `Slot 3` Lash; `Slot 4` Xata after).

### Projectile Direct-Impact Branch {#xata-projectile-branch}

* **Hitscan, beams, melee**: Reads weapon active impact behavior (same as Toxic Lash).
* **Projectile weapons**: Reads **only the projectile's direct-impact panel** — avoiding Toxic Lash's hidden IPS mismatch on direct hits, **yet still using the direct-impact panel on radial explosions**. Example: **Latron Prime** Incarnon AoE is `70 Puncture + 70 Heat`, while its direct impact is `100% Impact` — so on the AoE explosion, `+120% Impact` scales Xata to `2.2×` while `+120% Puncture` adds `0%`. Any flat weapon extra damage splits evenly across positive base channels.

### Blast Detonation Synergy (5 m AoE Neighbors at F³) {#blast-triple-dip}

**Blast** detonations already carry **`F²`** without elemental mods (`bracket = 1`). Because Toxic Lash and Elemental Ammo reject proc-sourced damage, **Xata's Whisper is the only Extra Hit triggered by Blast detonations** — adding **`F³`** and **restoring the weapon's full elemental/physical bracket**:
* **`1.5 s` single-stack expiry**: Triggers 1 Xata hit per expiring stack on the surviving host (`0.30 × Modded Base × F²`).
* **10-stack or on-death `5 m` Blast AoE**: Every surviving neighbor within `5 m` receives the aggregated Blast hit (`3.0 × Σbases × F²`) and triggers **1 Xata hit at `F³` + full weapon bracket**.

:::example Worked Proof: 26% Xata off 10-Stack Blast Out-Damages the Blast Itself (+13%)
`265` Modded Base (`100` + `+165%`), `+180%` elements (`2.80×`), `+55%` Faction (`F = 1.55`), `100%` Str (`26%` Xata):
```text
10-Stack Blast AoE on 5 m neighbor (F², no elem)     = 3.0 × 265 × 1.55²            = 1,910.0
Xata's Whisper on that neighbor (F³ + 2.80× bracket) = 1,910.0 × 0.26 × 2.80 × 1.55 = 2,155.2
```
That single `26%` Void hit (`2,155.2`) beats the 10-stack Blast (`1,910.0`) by **13%**, is **`4.65×`** larger than Xata off a direct body shot (`463.5`), and spawns a Void bubble that pulls subsequent rounds back into the pack.
:::

---

## 4. The Elemental Ammo Family (All 6 Sources) {#elemental-ammo}

**Silken Stride** (Oraxia 4), **Resupply** (Cyte-09 2), **Demonium Rune** (Uriel passive), **Sangodae** (Narin passive), **Gastroparesis** (Grendel augment), and **Reconifex** Active Reload all route through **one shared Elemental Ammo handler** and compete for **one slot per firearm** (alongside Duviri Decrees and Yuvan Peak's `50%` Cold Iceblade of Narin Blessing).

### Shared Direct-Copy Pipeline & 1/32 Quantization {#elemental-ammo-shared}

1. **Copies the landed hit directly (zero hidden IPS mismatch)**: Sums the hit's `1/32`-quantized damage shares (`0.03125` steps) across physical/elemental/Void/Tau channels (excluding Finisher/Cinematic). On an equal-thirds weapon (`33.3% × 3`), each quantizes to `11/32`, totaling `33/32 = 1.03125` — a free **`+3.125%`** boost.
2. **100% forced status & `F² / F³` ladder**: Pulls all weapon elemental mods into the DoT base (for **Gastroparesis** Gas, all weapon elements enter the `75%` Extra Hit base, while the outer Gas tick reads only literal Gas bonuses like **Leaded Gas**).
3. **Locked `1×` weakpoint & hard-blocked crits**: Even flat Warframe crit buffs cannot make Elemental Ammo crit.
4. **Base-form Primary/Secondary firearms only**: Suppressed in **Incarnon Forms** (Base form stays eligible); blocks melee, Archguns, Blast detonations, and script Extra Hits (Toxic Lash & Xata run in parallel alongside the winning Elemental Ammo buff).
5. **No weakpoint hit proxy**: Finishing kills do not stack Deadhead, Galvanized Scope/Crosshairs, or Cyte-09 Evade.

### Full 6-Member Matrix & Priority Stack (`Max > Medium > Low`) {#elemental-ammo-matrix}

Only **one** Elemental Ammo buff is active per firearm, chosen by tier (`Max > Medium > Low`, then highest resolved share within `Medium`; lower buffs automatically resume when a higher-priority buff expires):

| Property | **Silken Stride** (Oraxia 4) | **Resupply** (Cyte-09 2) | **Demonium Rune** (Uriel) | **Sangodae** (Narin) | **Gastroparesis** (Grendel) | **Reconifex** Reload |
| --- | --- | --- | --- | --- | --- | --- |
| **Element** | **Toxin** | Selectable (**10**) | **Heat** (+ Fire Rate) | **Cold** | **Gas** | **Heat** |
| **Base Share** | `40%` (`80%` wall-latch) | `25%` (`50%` Snipers / **Neutralizer**) | `30%` (+`30%` FR) | Fixed `50%` | `15%`/foe (`75%` at 5) | Flat `25%` |
| **Strength Scaling** | **Yes** | **Yes** (cast snapshot) | **Yes** (`100%` if subsumed) | **No** (`15 s` fixed) | **No** (rank × gut) | **No** |
| **Squad Shareable** | Self | **Squad** (2 packs) | **Squad** (`10 s × Dur`) | Self / client rune | Self | Self |
| **Batteries & Tomes** | **Yes** | **Excluded** (**Nataruk**, **Fulmin**, **Shedu**, **Bubonico**, **Cycron**, **Plinx**, **Basmu**, **Flux Rifle**, **Pax Charge**, **Grimoire**) | **Yes** | **Yes** | **Yes** | N/A |
| **Incarnon Forms** | **Excluded** | **Excluded** | **Excluded** (**FR stays active**) | **Excluded** | **Excluded** | N/A |
| **Clears on Reload** | No | **Yes** | No | No | No (while gut > 0) | **Yes** |
| **Slot Priority** | **Max (`1st`)** | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | Medium (`2nd`) | **Low (`3rd`)** |

* **Uriel's split buff**: **Demonium Rune's** `+30% × Str` Fire Rate is a separate standard Fire Rate buff (additive with FR mods) — it stays active even in **Incarnon Forms** and even when **Silken Stride** overrides the Elemental Ammo slot.
* **Resupply & non-battery bows**: Non-battery bows (**Dread**, **Cinta**, **Paris Prime**) and **Epitaph Prime** draw from ammo reserves and **do** receive Resupply; battery-flagged **Nataruk** and **Pax Charge** Kitguns do not.

### Acid Shells & Corpse-Explosion Chains (`F¹ → F² → F³`) {#acid-shells-extra-hit}

On **Sobek / Kuva Sobek**, **Acid Shells** detonates killed targets for `450 Corrosive + 45% Enemy Base Max Health Blast` in a `10 m` radius (linear falloff, `0%` crit, `0%` status). Because the explosion is weapon-attributed:
1. **Explosion scales `F¹`, Extra Hits `F²`, Extra Hit DoTs `F³`**: Surviving neighbors trigger **Xata's Whisper**, **Toxic Lash**, and active **Elemental Ammo** straight off the `45% Max HP` blast.
2. **Direct Extra Hit kills chain; status kills do not (Update 44.1.3)**: Direct blast or direct Extra Hit kills immediately detonate the neighbor's own Acid Shells; deaths caused later by a status/DoT from an Acid Shells Extra Hit do not retrigger Acid Shells.

---

## 5. 0-Damage Status Split: Primary Debilitate vs. Secondary Encumber {#primary-debilitate}

Against targets at **10 stacks** of a combined status, **Primary Debilitate** spawns a **`0%`-damage Extra Hit** forcing 1 random constituent base element (`50/50`, without consuming the combined stacks):

| 10-Stack Combined | `50/50` Base Split |
| --- | :---: |
| **Blast** / **Radiation** / **Gas** | Heat or Cold · Heat or Electricity · Heat or Toxin |
| **Magnetic** / **Viral** / **Corrosive** | Cold or Electricity · Cold or Toxin · Electricity or Toxin |

* **0-damage base fallback + `F³`**: Reads the trigger hit's `Modded Base` (no elemental mods) while still applying **`F³`**.
* **Drops hit part**: Builds a fresh packet without copying head/weakpoint part (**Secondary Encumber** mutates the existing packet and keeps its hit part).
* **Deduplicated per callback**: Multiple qualifying combined elements rolling the same base element in one hit apply at most 1 stack of that element (different rolled elements apply together).

---

## 6. Melee Extra-Hit Arcanes: Two-Snapshot Split {#melee-arcanes}

**Melee Duplicate** and **Melee Influence** behave like mirror opposites because they capture **two different snapshots** of the swing:

:::diagram melee-snapshots

### Melee Duplicate: Tier-1 Yellow Crit Replay & 0% CO {#melee-duplicate}
At Rank 5 (`100%` chance), replays the swing on **exact Tier-1 yellow critical hits**:
1. **Strict Tier-1 gate after all crit buffs**: Rejects non-crits and orange/red crits (`Tier ≥ 2`). **Blood Rush**, **Wrathful Advance**, **Arcane Avenger**, **Puncture** (`+5%–+25%`), and **Vigilante** tier-ups all resolve *before* the gate (so a Vigilante yellow→orange upgrade disqualifies duplication).
2. **Wide eligibility**: Covers light attacks, heavy strikes, **thrown glaive bounces & heavy detonations**, gunblade shots, **Quassus** daggers, and melee energy waves (**Exalted Blade**, **Desert Wind**, **Syam**, **Corufell**, **Hate** Incarnon). Slam radial waves (`0%` base crit) require flat crit buffs.
3. **`0%` Condition Overload on Hit 2**: Replays the Pre-Step1 snapshot as a DoT-typed hit — skipping Condition Overload while keeping Pressure Point, stance/heavy multipliers, follow-through, and weakpoints.
4. **Faction once (`F¹`/`F²`) & zero cross-triggers**: Fresh crit & status roll, `+0` combo, triggers **Shattering Impact** again, and **never triggers Toxic Lash, Xata's Whisper, Melee Influence, or itself**.

### Melee Influence: Post-CO Snapshot, 0%-Share Procs & F³ Spread {#melee-influence}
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

## 7. Common Myths vs. Reality {#misconceptions}

> [!MYTH]
> **Myth**: Xata's Whisper and Toxic Lash share the same hidden physical panel mismatch on projectile weapons.
> **Reality**: Only **Toxic Lash** reads the weapon's hidden impact behavior (`271` modes). **Xata's Whisper** reads the **projectile's direct-impact panel** (matching direct hits, while also reading direct-impact IPS on radial explosions like **Latron Prime** Incarnon). **Elemental Ammo** copies the landed hit directly with zero mismatch.

> [!MYTH]
> **Myth**: Thrown glaives get Toxic Lash's `2×` melee multiplier.
> **Reality**: Direct swings, cleave, and slams get `2×` (`60% × Str`); airborne **thrown glaive flights and heavy detonations** settle as ranged hits (`1×`, `30% × Str`) using the `33.3/33.3/33.3` throw panel.

> [!MYTH]
> **Myth**: Headshot kills finished by Xata's Whisper or Resupply stack Deadhead, Galvanized Scope, or Cyte-09's Evade.
> **Reality**: Both construct script packets with no weakpoint hit proxy. Standard kills (**Merciless**, **Galvanized Chamber**) and plain head-part checks (**Pax Bolt**, **Perigale**) credit normally, while hit-proxy weakpoint kills (**Deadhead**, **Galvanized Scope/Crosshairs**, **Evade**) do not.

> [!MYTH]
> **Myth**: Xata's Whisper above 100% status applies multiple Void procs or squares Devouring Attrition into `441×`.
> **Reality**: Xata runs one status check capped at **1 Void proc per hit**, and suppresses **Devouring Attrition** while executing so `21×` is inherited once and never squared.

> [!MYTH]
> **Myth**: Melee Duplicate works only on light attacks and copies Condition Overload onto Hit 2.
> **Reality**: **Melee Duplicate** triggers on any exact **Tier-1 yellow crit** (including heavies, thrown glaives, gunblades, **Quassus**, and energy waves), replays the Pre-CO snapshot (**`0%` Condition Overload**, `F¹` hit), and cannot trigger Toxic Lash, Xata, or Influence.

> [!MYTH]
> **Myth**: A `0%`-share forced elemental proc deals zero DoT when spread by Melee Influence.
> **Reality**: It deals `0` direct spread damage to `20 m` neighbors, yet the spread proc snapshots the **full** primary-target hit base (`V₁` CO, weakpoint, crit, and **`F³`** in same-faction crowds).

> [!MYTH]
> **Myth**: Elemental bracket scaling on Toxic Lash and Xata's Whisper is uncapped.
> **Reality**: If any single modded damage channel exceeds `15.96875×` (`511/32`) during bracket rebuild, normalization clamps it and scales all other channels down proportionally.

---

## 8. Quick Reference Summary {#summary}

| Question | Answer |
| --- | --- |
| How many times does Faction Damage apply? | Weapon hit `F¹` → Extra Hit `F²` → Extra Hit DoT **`F³`** (**Xata off Blast** hits `F³` direct). |
| Why do Extra Hit DoTs out-damage weapon DoTs? | Damaging Extra Hits replace `Modded Base` with the Extra Hit itself, pulling all elemental mods into the DoT base plus `F³`. |
| Why do Xata / Resupply headshot kills skip Deadhead? | Script Extra Hits carry no weakpoint hit proxy, so hit-proxy weakpoint checks (**Deadhead**, **Galv. Scope**, **Evade**) do not credit them. |
| How do Toxic Lash, Xata & Elemental Ammo differ on projectiles? | **Toxic Lash** reads hidden weapon IPS (`271` modes; thrown glaives `1×`); **Xata** reads projectile direct panel (even on AoE); **Elemental Ammo** copies the landed quantized hit directly. |
| Do multiple Elemental Ammo buffs stack, or work in Incarnon Form? | **No** — all 6 share **1 slot** (`Silken Stride` > `Resupply`/`Demonium`/`Sangodae`/`Gastroparesis` > `Reconifex`) and stop in Incarnon Forms (**Demonium Rune's Fire Rate** stays active in both). |
| How does Acid Shells interact with Extra Hits on Sobek? | Blast scales `F¹` and triggers Extra Hits at `F²` (DoT `F³`) on neighbors; direct Extra Hit kills chain Acid Shells, status kills do not (Update 44.1.3). |
| Which Extra Hit triggers off Blast detonations? | **Xata's Whisper only** — firing on both `1.5 s` expiries and every surviving `5 m` neighbor at `F³` + restored weapon bracket. |
| Why do Melee Duplicate & Melee Influence act so differently? | **Duplicate** replays Pre-CO (`0%` CO, `F¹`, Tier-1 yellow only, no cross-triggers); **Influence** broadcasts Post-CO to `20 m` (`F²` direct, `F³` full-base DoT even on `0%`-share forced procs). |
