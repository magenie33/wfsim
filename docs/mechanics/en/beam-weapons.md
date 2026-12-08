# Beam Weapons

:::infobox
Trigger Type | `Held` (Continuous) — 1 damage tick every `1 ÷ Fire Rate` s
Ammo Economy | **0.5 ammo/tick** standard · **1.0/tick** on Incarnon charge bars & select beams
Ramp-Up Curve | Starts at weapon floor (usually **20%**), climbs over **0.6 s**, holds **0.8 s** on cease-fire, decays over **1.2 s**
Multishot Rule | Beams merge into **1 tick**: Direct `× M`, Status `× M`, Crit **1×** → **DoTs scale as `M²`**
Punch Through | Any terminal damage sphere (`radius > 0`) clamps Punch Through depth to **0**
Headshots | Main-beam direct & Punch-Through hits only (spheres, chains, tendrils lock to body)
:::

> [!TLDR] At a Glance — 5 Rules That Change How You Build Beams
> * **Multishot squares your DoTs (`M²`)**: Extra multishot hits merge into one tick — multiplying both status proc rate (`× M`) and base damage per proc (`× M`). For Heat, Toxin, Electricity, Gas, and Slash, **3× multishot yields 9× DoT DPS** (three times what a rifle gets).
> * **Tick 1 is NOT a fixed 20%**: The ramp clock advances by `1 ÷ Fire Rate` *before* Tick 1 fires, so faster fire rates open at a lower single-tick % simply because Tick 1 lands sooner — and every DoT stack applied during ramp-up permanently snapshots that lower damage.
> * **Short reloads never lose ramp**: Stopping fire preserves 100% ramp for **0.8 s** per target. **Phantasma Prime** (0.5 s reload) stays at 100%; **Tenet Glaxion** (2.0 s reload) resets completely cold.
> * **Punch Through is dead on sphere beams**: Any beam with a terminal damage radius (`radius > 0`) — including **Torid (Incarnon)**, **Ignis Wraith**, and **Catabolyst** — hard-clamps Punch Through to **0**. Save PT mods for `radius == 0` chainers (**Amprex**, **Kuva Nukor**, **Tenet Glaxion**, **Tenet Cycron**, **Larkspur**).
> * **Beam length ≠ chain range**: **Sinister Reach** / **Ruinous Extension** extend main beam (and **Ocucor** tendril) length only; **Firestorm** enlarges terminal spheres only. Neither extends chain hop distance.

## Key Formulas {#key-formulas}

| Mechanic | Formula / Constant | Scope & Exceptions |
| --- | --- | --- |
| **Tick Rate & Ammo** | `Ticks/s = Fire Rate` · `0.5 ammo/tick` | `1.0/tick` on all Incarnon bars, base **Ignis**, **Atomos**, base **Nukor**, **Verglas**, **Basmu** / **Athodai** Alt |
| **Tick `k` Ramp Share** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (FR × T_rise))` | Default `Floor = 0.20`, `T_rise = 0.6 s`; `Floor = 1.0` skips ramp (**Furis Incarnon**, **Vermisplicer Secondary**, **Onos Incarnon**) |
| **Hold & Decay** | Hold `0.8 s` after idle → linear decay to `0` over `1.2 s` (`2.0 s` total) | Independent clock per enemy; mid-decay fire triggers warm restart |
| **Merged Multishot** | Direct `× M` · Status `× M` · Crit `1×` → **DoT `× M²`** | Outer-only on **Phantasma** / **Phage**: `1 + (B - 1) × (1 + MS)` |
| **Punch Through Gate** | `radius > 0` ⇒ Punch Through depth clamped to `0` | Infinite body pierce (**Ignis**, **Phantasma**, **Cortege**, **Onos**, **Athodai Alt**) is a separate flag |

---

## 1. How a Beam Tick Works {#definition}

A **beam weapon** (`Held` trigger) does not fire discrete bullets. While you hold fire, it resolves one damage tick every `1 ÷ Fire Rate` seconds and merges all rolled multishot beams hitting the same target into a single tick.

:::diagram beam-pipeline

### Fire Rate & Ammo Economy {#fire-rate}

* **Ticks per second** equal modded **Fire Rate**.
* **Ticks per magazine** = `Magazine Size ÷ Ammo per Tick` (`0.5` on most beams; `1.0` on exceptions).
* **Secondary hits are free**: chains, terminal spheres, and auto-lock beams consume **0 extra ammo**.
* **1.0 ammo/tick exceptions**: Base **Ignis** (**Ignis Wraith** is `0.5`), **Atomos**, base **Nukor**, **Basmu** (Alt-Fire), **Athodai / Athodai Prime** (Alt-Fire), Sentinel **Verglas / Verglas Prime**, and **all Incarnon beam charge bars**.

:::example Worked Example: Magazine & Incarnon Charge Duration
* **Tenet Glaxion** (`0.5` ammo/tick): `90` mag ÷ `0.5` = `180` ticks ÷ `12` FR = **`15.0 s`** continuous fire.
* **Verglas Prime** (`1.0` ammo/tick): `80` mag ÷ `12` FR = **`6.67 s`** (not `13.33 s`).
* **Torid (Incarnon)** (`1.0` charge/tick): `170` charge ÷ `8` FR = **`21.25 s`**. Incarnon charge bars ignore Magazine Capacity and Ammo Efficiency (e.g., the ammo efficiency half of Primary Crux does not apply, though its status bonus still does).
:::

### Merged Multishot & Quadratic (`M²`) Status DoTs {#multishot}

On a standard rifle, `3.0` multishot fires 3 separate bullets that roll crit and status independently. On a beam hitting one target, the rolled integer multishot `M` (for example, `2.8` rolls `M = 2` 20% of the time and `M = 3` 80% of the time) **merges into one tick**:

| Stat on Target | Standard Rifle (`M` pellets) | Beam Weapon (1 merged tick) |
| --- | :---: | :---: |
| **Direct Damage** | `M` hits × `1×` damage = **`M×`** | `1` hit × `M×` damage = **`M×`** |
| **Status Procs / Trigger** | `M` rolls × `SC` = **`M×`** | `1` tick × `(M × SC)` = **`M×`** (`>100%` multi-procs) |
| **Base Damage per DoT Stack** | `1×` single-pellet base | **`M×` merged base** |
| **Expected DoT DPS (Heat/Toxin/Elec/Gas/Slash)** | **`M×`** | **`M²`** (`×M` procs × `×M` base) |
| **Critical Rolls** | `M` independent rolls | **1 roll** for the entire tick (same mean, higher variance) |

**Two critical multishot exceptions:**
1. **Center-beam shotguns (**Phantasma / Phantasma Prime**, **Phage**)**: Multishot scales **only the outer beams**, leaving the 1 center beam fixed:
   ```text
   Actual Beams = (Base Beams - 1) × (1 + Multishot Bonus) + 1
   ```
2. **Sphere-edge hits ignore multishot**: Main-beam direct hits, Punch-Through hits, chains from direct hits, **Boar Incarnon** auto-lock beams & chains, and **Ocucor** tendrils all scale with multishot. Non-direct targets caught inside a terminal **damage sphere (`radius > 0`)** — and any chains spawned from them — do **not** scale with multishot (`1×` only).

> [!BUILD]
> Multishot is the single highest-value stat on any DoT beam weapon because it squares status DPS (`M²`). Even on **Phantasma Prime**, `+120%` multishot jumps from `6` to `12` beams (`2×`) — which still **quadruples (`4×`)** full-ramp Heat DPS.

:::example Worked Proofs: M² Heat Scaling, Hunter Munitions & Center-Beam Math
**1. Rifle vs. Beam Heat DoT (`100` base, `+100% Heat`, `30%` status, `M = 3`)**
* **Rifle**: `3 × 30% = 0.9` procs × `100` tick damage (`100 × 0.5 × 2.0`) = **`90`** expected Heat tick (`3×`).
* **Beam**: `90%` merged status (`0.9` procs) × `300` tick damage (`300 × 0.5 × 2.0`) = **`270`** expected Heat tick (**`9×` — 3× higher than the rifle**).

**2. Forced-proc mods (Hunter Munitions, Internal Bleeding) at 100% crit, `M = 3`, `30%` Slash**
* **Rifle**: `3` rolls × `30%` = `0.9` stacks × `100` base = **`90`**.
* **Beam**: `1` merged roll × `30%` = `0.3` stacks × `300` merged base = **`90`**.
* Expected DPS is **identical** — beams simply produce fewer, 3× larger Slash procs.

**3. Outer-only center beam at `+120%` Multishot (`2.2×`)**
* **Phantasma Prime** (5 outer + 1 center): `5 × 2.2 + 1 =` **`12.0` beams** (not `13.2`).
* **Phage** (6 outer + 1 center): `6 × 2.2 + 1 =` **`14.2` beams** (not `15.4`).
:::

### Exact Single-Tick Direct & DoT Formulas {#formulas}

```text
Direct Tick = Single-Beam Modded Damage × M × Ramp × Crit × Part × Faction × Final × Armor/Res

DoT Tick    = Single-Beam Base Damage × M × Ramp × Crit × Part × Faction
            × StatusCoeff × (1 + MatchingElement%) × Faction × (1 + StatusDamage%)
```

| Term | Meaning |
| --- | --- |
| `Single-Beam Base Damage` | Base weapon damage × base damage mods only (no elemental mods) |
| `M` | Rolled integer multishot for that tick |
| `Ramp` | Target's current ramp multiplier (`Floor` to `1.0`), **snapshotted permanently** by every DoT stack |
| `Crit` | `1 + CritTier × (CritDamage - 1)` (headshot crits double crit damage: `1 + k × (2×CD - 1)`) |
| `StatusCoeff` | `0.35` for Slash · `0.50` for Heat, Toxin, Electricity, and Gas (`MatchingElement% = 0` for Slash) |
| `Faction` | `1 + FactionMod + Roar` — enters **twice (`F²`)** on DoT ticks |

---

## 2. Damage Ramp-Up Lifecycle {#ramp-up}

Damage ramp-up is not a simple "20% → 100%" bar. It is a **5-stage state machine tracked independently on every enemy**:

:::diagram beam-ramp-curve

:::widget beam-ramp

### Stage 1: Why Tick 1 Scales with Fire Rate (Pre-Advance) {#first-tick}

When a beam touches a fresh target, the first tick waits `1 ÷ Fire Rate` seconds — and the engine **advances the ramp clock by `1 ÷ Fire Rate` before resolving Tick 1**:

```text
Tick k Ramp Progress   = min(1, k ÷ (Fire Rate × T_rise))
Tick k Ramp Multiplier = Floor + (1 - Floor) × min(1, k ÷ (Fire Rate × T_rise))
```

Raising Fire Rate lowers the *percentage* on Tick 1 only because Tick 1 lands earlier (`0.066 s` vs `0.156 s`). Over the full `0.6 s` ramp window, higher Fire Rate still lands more ticks and deals more total damage.

:::example Worked Examples: Torid Incarnon & Phantasma Prime First Tick
**Torid (Incarnon)** (`Floor = 20%`, `T_rise = 0.6 s`):
* **`6.4` FR** (interval `0.156 s`): `1 ÷ (6.4 × 0.6) = 26.04%` progress → Tick 1 = **`40.8%`**.
* **`8.0` FR** (base, `0.125 s`): Tick 1 **`36.7%`** → Tick 2 **`53.3%`** → Tick 3 **`70.0%`** → Tick 4 **`86.7%`** → Tick 5 (`0.625 s`) **`100.0%`**.
* **`15.2` FR** (`+90%` FR, `0.066 s`): `1 ÷ (15.2 × 0.6) = 10.96%` progress → Tick 1 = **`28.8%`** (full on Tick 10 at `0.658 s`).

**Phantasma / Phantasma Prime** (`Floor = 2%`, `T_rise = 0.6 s`):
* Base **`12` FR**: `1 ÷ 7.2 = 13.89%` → Tick 1 = `2% + 98% × 13.89% =` **`15.61%`** (explaining the commonly cited "~15% opening tick").
* Modded **`24` FR**: `1 ÷ 14.4 = 6.94%` → Tick 1 = **`8.81%`**.
:::

### Stage 2: Status DoT Snapshotting {#dot-snapshot}

Every Heat, Toxin, Electricity, Gas, or Slash proc applied while ramping **permanently locks that tick's ramp multiplier** into its base damage. Reaching 100% ramp later never upgrades earlier stacks.

:::example Worked Example: Phantasma Prime Stacking Heat Across the Ramp Window
Base `12` FR, `2%` floor, `90` total base damage, `+90%` Heat:
* Tick 1 (`0.083 s`, **`15.6%`**) → stack base `14.05`
* Tick 2 (`0.167 s`, **`29.2%`**) → stack base `26.30`
* Tick 4 (`0.333 s`, **`56.4%`**) → stack base `50.80`
* Tick 7 (`0.583 s`, **`97.3%`**) → stack base `87.55`
* Tick 8+ (`0.667 s`, **`100.0%`**) → stack base `90.00`

Result: the first 10 Heat stacks applied from cold tick for **`669–690`** total (far below the fully ramped `855`), while the *next* 10 stacks applied at 100% ramp add the full **`+855`** (`687 → 1,542`).
:::

### Stages 3 & 4: Grace Hold, Decay & Warm Restart {#cooldown-decay}

When fire stops (reloading, dodging, switching aim), the target's clock checks the **idle gap**:

```text
idle = Current Hit Time - Last Hit Time - (1 ÷ Fire Rate)

If idle ≤ Grace Delay (default 0.8 s):
    progress unchanged  → 100% preserved (zero decay)

If idle > Grace Delay:
    decay_duration = T_rise × Decay Divisor  (default 0.6 × 2 = 1.2 s; 2.0 s total with delay)
    progress = max(0, prev_progress - (idle - Grace Delay) ÷ decay_duration)
```

Resuming fire mid-decay triggers a **warm restart** from the remaining progress (plus one `1 ÷ FR` pre-advance):
* **Phantasma Prime (`0.5 s` reload)**: `idle ≈ 0.5 s ≤ 0.8 s` → resumes at **100% ramp with zero loss**.
* **Tenet Glaxion (`2.0 s` reload)**: `idle ≈ 2.0 s` exhausts both `0.8 s` delay and `1.2 s` decay → resets cold to **`31.1%`**.

### Stage 5: Per-Target Clocks in Crowds {#multi-target}

1. **One clock per enemy**: Every enemy keeps its own ramp timer (rare exceptions **Tazicor** and **Panthera Alt-Fire** share one beam-wide clock).
2. **All hit parts share that enemy's clock**: Main beam, terminal sphere, Punch Through, and chains all advance the same timer on Enemy X.
3. **Simultaneous chains advance the clock only once**: Even if 3 chain origins strike Enemy B on the same tick, Enemy B advances by one `1 ÷ FR` step — never 3×.
4. **Death destroys the clock**: Fresh spawns always start cold at `progress = 0`.

:::example Worked Timeline: 4-Enemy Torid Incarnon Fight (Warm Restart vs. Cold Reset)
**Setup**: **Torid (Incarnon)** at `8` FR (`0.125 s/tick`, `+20.83%` progress/tick), `20%` floor, `0.6 s` rise, `0.8 s` delay, `1.2 s` decay.
**Targets**: **A** (main direct) · **B** (`2 m` away, inside `2.3 m` sphere + struck by A's `75%` chain) · **C** (`5 m`, hit by B's `75%` chain) · **D** (`12 m`, walks into B's `56.25%` 2nd-hop range at `t = 0.750 s`).

| Time & Event | Enemy A (Direct) | Enemy B (Sphere + Chain) | Enemy C (75% Chain) | Enemy D (Late Arrival) |
| --- | --- | --- | --- | --- |
| **`0.125 s` (Tick 1)** Start firing on A | `20.8%` prog → **36.7%** | Double-hit advances **once** → **36.7%** (chain `27.5%`) | `20.8%` prog → **36.7%** (`27.5%`) | Unhit |
| **`0.625 s` (Tick 5)** Sustained fire | **100.0%** | **100.0%** | **100.0%** | Unhit |
| **`0.750 s` (Tick 6)** A dies; aim moves to B; D enters | **Dead** (new spawn starts cold) | Becomes main target; **keeps 100.0%** | Keeps **100.0%** (`75.0%`) | Cold start → **36.7%** (`20.6%`) |
| **`1.250 s` (`0.5 s` pause)** `idle = 0.375 s ≤ 0.8 s` | — | **Zero decay → 100.0%** | **Zero decay → 100.0%** | Zero decay → `41.7%` prog → **53.3%** |
| **`2.750 s` (`1.5 s` pause)** `-47.9%` prog decay | — | `52.1% + 20.8%` → **Warm 78.3%** | **Warm 78.3%** | `0% + 20.8%` → **Cold 36.7%** |

After the exact same `1.5 s` pause, fully ramped Enemies B & C recover at **78.3%** (back to 100% in 2 ticks), while Enemy D (which only had 2 ticks) bottoms out back to **36.7%**.
:::

### Ramp-Up Floors Across Beam Weapons {#ramp-floors}

| Base Floor | Representative Weapons | Special Curve Parameters (Default: `0.6 s` rise / `0.8 s` hold / `1.2 s` decay) |
| :---: | --- | --- |
| **100% (No Ramp)** | **Furis / MK1-Furis (Incarnon)**, **Vermisplicer (Secondary)**, **Onos (Incarnon)** | Full 100% damage starting on Tick 1 |
| **2%** | **Phantasma / Phantasma Prime** | Base `12` FR → **15.6%** Tick 1 · `24` FR → **8.8%** Tick 1 |
| **10%** | **Panthera / Panthera Prime (Alt-Fire)** | `0.8 s` rise, `0 s` delay, shared beam-wide clock |
| **20%** | **Torid (Incarnon)**, **Boar (Incarnon)**, **Amprex**, **Kuva Nukor**, **Nukor**, **Spectra / Vandal**, **Tenet Glaxion**, **Tenet Cycron**, **Ignis / Wraith**, **Ocucor**, **Athodai / Prime (Alt-Fire)**, **Larkspur / Prime**, **Verglas / Prime** | **Basmu** Alt-Fire uses `0.5 s` rise (`1.0 s` decay); **Tazicor** uses a shared beam-wide clock |
| **30%** | **Embolist** | Standard `0.6 s` curve |
| **40%** | **Enkaus** | Standard `0.6 s` curve |
| **50%** | **Tenet Quanta** | **`1.0 s` rise**, **`2.0 s` grace hold**, **`2.0 s` decay** |
| **60% / 80%** | **Convectrix** (Primary `60%` / Alt-Fire `80%`) | Standard `0.6 s` curve |
| **70%** | **Phage** | Highest floor among beams that still ramp |

> [!BUILD]
> Against swarms that die in 1–2 ticks, low-floor beams spend most of their time below 100% — which makes **Furis (Incarnon)** (`100%` floor) and fast-reloading **Phantasma Prime** (`0.5 s ≤ 0.8 s` grace hold) dramatically punch above paper DPS.

---

## 3. Range, Punch Through & Chain Targeting {#range-punch-through}

### Hard Range Cutoff & Rare Falloff
* Nearly every beam deals **100% damage** up to max range and drops immediately to **0** past it.
* **Rare distance falloff beams**: **Furis (Incarnon)** (linear falloff `10–16 m`), **Catabolyst / Coda Catabolyst** (`9–19 m` down to ~`2%`).
* **Sinister Reach / Ruinous Extension** extend main beam length (and **Ocucor** tendrils) only — **never chain hop distance**.

### The Two Separate Punch Through Rules

| Mechanism | How It Works | Weapons Affected |
| --- | --- | --- |
| **Terminal-Radius Gate (`radius > 0`)** | Hard-clamps Punch Through depth to **`0`** — overriding both innate and modded PT. | **Torid (Incarnon)**, **Ignis / Wraith**, **Glaxion Vandal**, **Gaze (Primary)**, **Catabolyst / Coda**, **Embolist**, **Cortege**. (**Boar Incarnon** also disables PT.) |
| **Innate Infinite Body Pierce** | Separate collision-ignore flag that pierces unlimited bodies without using PT depth (still stops at walls unless `radius == 0` with terrain PT). | **Ignis / Wraith**, **Cortege**, **Phantasma / Prime**, **Onos (Incarnon)**, **Athodai / Prime (Alt-Fire)** (`+2 m` terrain PT). |
| **Multi-Origin PT Chaining (`radius == 0`)** | Humanoid torsos are ~`0.5 m` thick. Every pierced enemy counts as a **direct hit** (gets multishot, can headshot) and **spawns its own full chain set**. | **Amprex**, **Tenet Glaxion**, **Tenet Cycron**, **Kuva Nukor**, **Larkspur / Prime**. |

### Headshot Boundary
**Only main-beam direct hits (including Punch Through) can headshot** (**Athodai / Prime Alt-Fire** is locked to `1×`). Terminal spheres, chains, auto-lock secondary beams, and kill tendrils always lock to body.

### Chain Pathfinding Rules {#chain-rules}
1. **Ignores terrain & line-of-sight**: checks 3D enemy-to-enemy distance against hop range only.
2. **Fresh targets first, then nearest**: when multiple origins chain on the same tick, each chain prefers enemies not yet struck by any chain that tick (closest first); only if none remain in range may it re-hit an already-struck enemy.
3. **One chain never doubles back**: repeat hits on the same target can only come from **different origins**.
4. **Static positions are deterministic**.

> [!BUILD]
> Never slot Punch Through on **Torid (Incarnon)**, **Boar (Incarnon)**, or **Ignis Wraith** — it adds zero chain origins. Conversely, **+2.2 m Punch Through** on **Amprex**, **Tenet Glaxion**, **Tenet Cycron**, or **Kuva Nukor** can triple total crowd output by creating 3 independent direct-hit chain origins through lined-up enemies.

---

## 4. The 6 Beam Archetypes {#taxonomy}

| Type | Spread Mechanic | Secondary Multishot? | Headshots? | PT Mods? | Representative Weapons |
| --- | --- | :---: | :---: | :---: | --- |
| **1. Direct / Wide** | Single beam (some wide sweep or body pierce) | Main only | Main only | Yes | **Furis (Incarnon)**, **Synapse**, **Verglas Prime**, **Athodai Prime (Alt)** |
| **2. Innate Multi-Beam** | `2–7` beams merge on one target | Full (2A) / Outer-only (2B) | Main only | Yes | **Phantasma Prime**, **Phage**, **Convectrix**, **Tenet Quanta**, **Vermisplicer (Secondary)** |
| **3. Terminal Sphere** | `radius > 0` sphere at contact point | **No** (sphere edge `1×`) | Main only | **No** (`0`) | **Ignis Wraith**, **Glaxion Vandal**, **Gaze (Primary)**, **Catabolyst**, **Embolist** |
| **4. Chaining** | Geometric (4A), Fixed (4B), or Fan-Fork (4C) | **Yes** (from direct origins) | Main only | **Yes** | **Amprex**, **Tenet Glaxion**, **Kuva Nukor**, **Tenet Cycron**, **Larkspur Prime**, **Vermisplicer (Primary)** |
| **5. Hybrid Multi-Origin** | Sphere + Chains (5A) or Auto-Lock + Chains (5B) | Direct/Lock: **Yes** · Sphere edge: **No** | Reticle only | **No** | **Torid (Incarnon)**, **Boar Prime (Incarnon)** |
| **6. Kill Tendrils** | Kills spawn independent 100% beams | **Yes** | Main only | Yes | **Ocucor** |

### Type 1: Direct & Wide Beams {#type-single}
* **Primary**: **Synapse / Coda Synapse**, **Flux Rifle**, base **Glaxion**, **Enkaus**
* **Secondary**: **Furis / MK1-Furis (Incarnon)** (`0.48 m` sweep on Furis, ray on MK1, `10–16 m` falloff, **no ramp**), **Athodai / Athodai Prime (Alt-Fire)** (`1.6 m` / `4.0 m` wide mag-dump, `2 m` terrain PT + infinite body pierce, `1×` head), **Gammacor / Synoid Gammacor**, **Spectra / Vandal**, base **Cycron** (battery), base **Nukor**
* **Sentinel / Archgun**: **Verglas / Verglas Prime**, **Artax**, **Cortege** (infinite body pierce)

### Type 2: Innate Multi-Beam Merged Weapons {#type-multi-beam}
* **2A · Full-Beam Scaling**: **Quanta / Vandal / Tenet Quanta** (`2` beams, `50 m` range), **Convectrix** (`2` Slash beams, `60% / 80%` floor, `45%` status), **Vermisplicer (Secondary Kitgun)** (`5` auto-seeking tendrils, `1 m` PT, **no ramp**; splits base status budget across the 5 tendrils — e.g. `39% → 7.8%` each; added multishot does not dilute per-tendril status).
* **2B · Outer-Only Center-Beam Exception**: **Phantasma / Phantasma Prime** (`5` outer + `1` center = `6`, infinite body pierce, `2%` floor), **Phage** (`6` outer + `1` center = `7`, innate Viral, `70%` floor).

### Type 3: Terminal Damage-Sphere Beams {#type-terminal-sphere}
Generates a spherical zone (`radius > 0`) at impact or max range: not a separate explosion, no radial falloff, direct target hit once, sphere-edge targets get **no multishot and no headshots**, Punch Through clamped to **`0`**, scales with **Firestorm / Primed Firestorm**, and **Primary Compression has 0% effect**.
* **Weapons**: **Ignis / Ignis Wraith** (`3.0 m` sphere + infinite body pierce), **Glaxion Vandal** (`2.0 m`), **Gaze (Primary)** (`3.0 m`), **Catabolyst / Coda Catabolyst** (`0.7 m` + steep falloff + reload grenade), **Embolist** (`1.0 m`, `30%` floor).

### Type 4: Chaining Beams {#type-chaining}

| Subtype | Chain Rule | Weapons & Exact Parameters |
| --- | --- | --- |
| **4A · Geometric Serial** | Hop `k` deals `decay^k` of origin | **Amprex** (`3` hops / `10 m` / `50%`: `50→25→12.5%`) · **Tenet Glaxion** (`3` / `8 m` / `50%`) · **Atomos** (`3` / `7 m` / `75%`) · **Larkspur / Prime** (`3` / `6 m` / `80%`; `30 m` Archwing) · **Gaze (Secondary)** (`2` / `5 m` / `20%`, `1 m` PT) · **Basmu Alt** (`2` beams + `5` / `7 m` / `50%`) · **Tazicor** (`3` / `5 m`) |
| **4B · Fixed-Ratio Serial** | Every hop deals a **fixed %** (non-compounding) | **Kuva Nukor** (`2` hops / `9 m` / fixed **`50%`** each) · **Tenet Cycron** (`2` hops / `8 m` / fixed **`60%`** each, `1 m` innate PT + battery) |
| **4C · Fan-Fork** | Forks simultaneously from primary target | **Vermisplicer (Primary Kitgun)** (`3` simultaneous forks within `6 m`, each fixed **`70%`**) |

### Type 5: Hybrid Multi-Origin Chaining {#type-hybrid-chain}
* **5A · Sphere + Chains**: **Torid (Incarnon)** — every enemy inside the `2.3 m` terminal sphere spawns its own independent 5-hop chain.
* **5B · Auto-Lock + Chains**: **Boar / Boar Prime (Incarnon)** — locks up to **3 targets** within `10°`, each chaining **2 hops** (`10 m`, `80%` geometric) for up to **9 targets/tick**.

### Type 6: Kill-Spawned Independent Beams {#type-kill-spawned}
* **Ocucor**: Each qualifying kill spawns a **100% independent energy tendril** (up to `4`, `40°` acquire / `60°` hold, `20 m` range, scales with **Ruinous Extension** and multishot, cannot headshot; cleared on reload or empty mag). Against a single target, curving tendrils are purely visual (**0 extra damage, 0 extra status**).

> [!NOTE] Atypical Continuous-Trigger Weapons
> **Onos (Incarnon)** continuously fires physical projectiles (`5 m` PT + infinite body pierce, no ramp). **Panthera / Panthera Prime Alt-Fire** projects a hovering sawblade (`10%` floor, `0.8 s` rise, shared beam clock). Neither follows standard beam chain or sphere rules.

---

## 5. Flagship Weapon Breakdowns {#worked-examples}

### Torid (Incarnon) — Sphere × Chain Geometry & Opposite GunCO {#torid-incarnon}

* **Base Form (Grenade + Cloud)**: `100` Toxin direct hit + `3 m` cloud (`40` Toxin/s × `10 s`); multiple grenades **stack independent clouds**. **5 direct hits** fill the `170` Incarnon bar (`34`/hit; multishot pellets count; clouds don't; no headshots needed).
* **Incarnon Form (Beam)**: `51` Toxin · `29%` CC · `3.1×` CD · `39%` SC · `8` FR · `1.0` charge/tick (`21.25 s` bar) · `37 m` range · `20%` floor (**`36.7%`** Tick 1 at `8` FR) · PT **disabled**.
* **Five Key Quirks**:
  1. **Opposite GunCO rules**: Base Form (grenade + cloud) is **multiplicative** and **includes Evo II flat base**. Incarnon beam is **additive** and **excludes Evo II flat base** (halving GunCO's % gain on the post-Evo panel).
  2. **Evo II Plentiful Mayhem**: Scales bonus multishot by `1.6×` (`3.3` panel MS → `1 + 2.3 × 1.6 = 4.68` effective MS; ~`2.01×` DoT), while consuming ~`3.3` charge/tick (~`6.4 s` bar).
  3. **Punch Through clamped to `0`** by the `2.3 m` sphere gate.
  4. **Mod exclusions**: Cannot equip **Sinister Reach / Combustion Beam**; **Primary Compression** works `100%` on Base clouds and **`0%`** in Incarnon beam mode.
  5. **Magazine perks**: Evo II Final Fusillade last-shot `+3` MS and Evo III Extended Volley `+9` mag apply to Base Form only.

:::example Worked Geometry & GunCO Math for Torid (Incarnon)
**1. `2.3 m` Sphere × Independent 5-Hop Chains (`7 m`, `75%` geometric)**
One full 5-hop origin totals `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`** (6 hits). Using `0.25 m` enemy torso radius (`reach = sphere + 0.25 m`):
* **Single target**: always `1` hit (**`1.00×`**); blast radius mods do nothing.
* **`3×3` grid at `3.0 m` spacing (no radius mod)**: reach `2.55 m < 3.0 m` → **`1` origin** (`6` hits, **`3.29×`**).
* **Same grid with Firestorm (`+24%`) / Primed Firestorm (`+44%`)**: reach `3.10 m` / `3.56 m > 3.0 m` → captures **`4` origins** (`24` hits, **`13.15×`** — exact **`4.00×`** gain). At `2.34 m` spacing, `+44%` hits **`6` origins** (`36` hits, **`19.73×`**).
* **Multishot split at `3×` MS**: Only the 1 direct-hit origin + its 5 chains (`6` hits) get `3×` multishot (`9×` DoT); the 3 sphere-edge origins + their 15 chains (`18` hits) stay at **`1×`**.

**2. Additive GunCO excluding Evo II Final Fusillade (`+51` base)**
Panel reads `102` (`51 + 51`); naked crit (`3.1×`) = `316`. With 1 stack (`+40%`) and 1 status type, hit reads **`380`** = `(102 + 51 × 0.4) × 3.1` (not `443` from scaling `102`).
:::

### Phantasma Prime — 2% Floor, Warm Reload & Center Beam {#phantasma-prime}
* `6` innate beams (`5` outer + `1` center), `15` dmg/beam (`90` total), `22.2%` SC/beam, `12` FR, `0.5` ammo/tick (`11` mag = `1.83 s`), **`0.5 s` reload**, infinite body pierce, **`2%` floor**.
* Because `0.5 s ≤ 0.8 s` grace delay, reloading against the same target preserves **100% ramp**; ramp only drops to `15.6%` on a fresh enemy.

:::example Worked Walkthrough: Phantasma Prime +120% Multishot (Hell's Chamber)
1. **Tick 1 at `12` FR**: `2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → with `+90%` Heat, Tick 1 Heat proc ticks for **`13`** vs **`85.5`** at full ramp.
2. **Adding `+120%` Multishot**: outer-only scaling yields `5 × 2.2 + 1 =` **`12.0` beams** (exact `2×`). Tick status doubles to `266.4%`, full-ramp Heat/stack doubles to `171.0`, and full-ramp Heat DPS jumps **`4.0×`**.
:::

### Kuva Nukor vs. Amprex — Fixed vs. Geometric Chains & Punch Through {#kuva-nukor-amprex}
* **Kuva Nukor (Fixed Chain)**: `2` hops / `9 m` / fixed **`50%`** each → 3-target total `100% + 50% + 50% =` **`200%`** (Hop 2 never drops to `25%`), plus `5.0×` CD, `50%` SC, and hidden permanent **Microwave** status (counts for GunCO).
* **Amprex (Geometric + PT Stacking)**: `3` hops / `10 m` / `50%` geometric → single-origin total `100% + 50% + 25% + 12.5% =` **`187.5%`**. With **`+2.2 m` Punch Through** piercing 3 lined-up humanoids (`0.5 m` each), all 3 become direct-hit chain origins → **`562.5%`** total (**Tenet Glaxion**, **Tenet Cycron**, and **Larkspur / Prime** follow the exact same rule).

### Boar Prime (Incarnon) vs. Ocucor — Auto-Lock vs. Kill Tendrils {#boar-ocucor}

| Dimension | Boar Prime (Incarnon) | Ocucor |
| --- | --- | --- |
| **Activation** | Immediate; zero kills required | `1` tendril per qualifying kill (max `4`); clears on reload / empty mag |
| **Single Target** | `1` main beam only | `1` main beam only (curving tendrils are visual — **`0` extra damage/status**) |
| **Multi-Target** | Locks `3` targets (`10°`), each chains `2` hops (`10 m`, `80%` geo) → up to **`9` targets** (`7.32×` peak) | `4` tendrils hit **`5` targets** (`40°`) at `100%` each (no chains) |
| **Multishot & Headshots** | All `3` beams & chains scale with MS; **reticle target only** headshots | All `4` tendrils scale with MS, **no headshots**; main-beam & any status kills spawn tendrils (direct tendril kills don't) |
| **Punch Through** | **Disabled** | Works on main beam |

### Ignis Wraith vs. Vermisplicer (Primary / Secondary) {#ignis-vermisplicer}
* **Ignis Wraith**: Infinite body pierce across `27 m` (pierced bodies get multishot) + `3.0 m` falloff-free terminal sphere (`30 m` reach; edge ignores MS & headshots); PT depth clamped to **`0`** by the `3 m` radius gate (no wall-pierce, PT mods do nothing).
* **Vermisplicer (Primary)** (Type 4C): `20%` floor (`0.6 s` rise); forks up to `3` beams at fixed `70%` within `6 m`.
* **Vermisplicer (Secondary)** (Type 2A): **No ramp (`100%` floor)**, `5` auto-seeking tendrils + `1 m` PT; splits base status budget across the 5 tendrils (`39% → 7.8%` each; modded multishot does not dilute per-tendril status).

---

## 6. Mainstream Beams at a Glance {#quick-reference}

> [!NOTE]
> **Base Tick 1** uses `Floor + (1 - Floor) × min(1, 1 ÷ (Base FR × T_rise))` and shifts dynamically with modded Fire Rate.

| Weapon | Type | Base FR | Ammo/Tick | Floor → Base Tick 1 | Area Spread | PT Mods? | Key Quirk |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **Torid (Incarnon)** | 5A | 8 | 1.0 (bar) | 20% → **36.7%** | `2.3 m` sphere; each enemy chains 5 hops (`7 m`, 75%) | **No** | Sphere scales with Firestorm; additive GunCO excludes Evo II |
| **Boar Prime (Incarnon)** | 5B | 8 | 1.0 (bar) | 20% → **36.7%** | `10°` auto-lock 3, each chains 2 hops (`10 m`, 80%) | **No** | All 3 beams & chains get MS; reticle target only headshots |
| **Ocucor** | 6 | 12 | 0.5 | 20% → **31.1%** | Up to 4 × 100% kill tendrils (`40°`, `20 m`) | Yes | Tendrils get MS, no headshots; clears on reload/empty |
| **Phantasma Prime** | 2B | 12 | 0.5 | **2%** → **15.6%** | Innate infinite body pierce | Yes (walls) | 5 outer + 1 center = 6 beams; `0.5 s` reload keeps 100% ramp |
| **Phage** | 2B | 12 | 0.5 | **70%** → **74.2%** | Converging beams on aim | Yes | 6 outer + 1 center = 7 beams; innate Viral; highest floor |
| **Convectrix** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | None (`0.6 m` innate PT) | Yes | 2 Slash-heavy beams, `45%` base status |
| **Tenet Quanta** | 2A | 10 | 0.5 | **50%** → **55.0%** | None (`50 m` longest standard range) | Yes | 2 beams; `1.0 s` rise, `2.0 s` grace hold |
| **Kuva Nukor** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 hops / `9 m` / fixed **50%** | Yes | `5.0×` CD; hidden Microwave counts for GunCO |
| **Tenet Cycron** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 hops / `8 m` / fixed **60%** | Yes (`1 m`) | Rechargeable battery; PT multi-origin chaining |
| **Amprex** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 hops / `10 m` / 50% geo | Yes | PT multi-origin chaining |
| **Tenet Glaxion** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 hops / `8 m` / 50% geo | Yes | PT multi-origin chaining; `2.0 s` reload drains full ramp |
| **Larkspur Prime** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 hops / `6 m` / 80% geo (`50 m`) | Yes | Archgun (`30 m` chain in Archwing); PT multi-origin |
| **Ignis Wraith** | 3 | 8 | 0.5 | 20% → **36.7%** | `3.0 m` sphere + infinite body pierce | **No** | Separate body-pierce flag; Firestorm works; Compression 0% |
| **Catabolyst / Coda** | 3 | 12 | 0.5 | 20% → **31.1%** | `0.7 m` sphere + `9–19 m` falloff + grenade | **No** | `0.7 m` radius clamps PT depth to `0` |
| **Furis (Incarnon)** | 1 | 12 | 1.0 (bar) | **100% (No Ramp)** | `0.48 m` wide sweep (`10–16 m` falloff) | Yes | 100% damage on Tick 1; additive GunCO excludes Evo II |
| **Athodai Prime (Alt)** | 1 | 12 | 1.0 | 20% → **31.1%** | `4.0 m` wide + infinite body pierce (`16 m`) | Yes (`2 m`) | Mag-dump; headshot multiplier locked at `1×` |
| **Vermisplicer (Pri/Sec)** | 4C / 2A | 12 | 0.5 | Pri 20%→31.1% / Sec **100%** | Pri: 3 × 70% forks (`6 m`); Sec: 5 tendrils | Yes (Sec `1 m`) | Secondary has no ramp; 5 tendrils split base status |
| **Verglas Prime** | 1 | 12 | **1.0** | 20% → **31.1%** | None | Yes | `1.0` ammo/tick; Sentinel aims body (`0` headshots) |

---

## 7. Common Myths vs. Reality {#misconceptions}

> [!MYTH]
> **Myth**: Tick 1 is always a fixed 20% (or 15% on Phantasma), and letting go of fire resets ramp instantly.
> **Reality**: The ramp clock pre-advances by `1 ÷ Fire Rate` before Tick 1 resolves, so Tick 1 scales dynamically with Fire Rate (**Phantasma**'s true floor is `2%`, giving `15.6%` only at `12` FR). Stopping fire holds 100% ramp for `0.8 s` per target before decaying linearly.

> [!MYTH]
> **Myth**: Multishot scales beams linearly just like rifles.
> **Reality**: Direct hits and proc count scale linearly (`M`), but merged multishot also multiplies per-proc base damage by `M`, making DoTs (Heat/Toxin/Electricity/Gas/Slash) scale **quadratically (`M²`)**. Exceptions: **Phantasma**/**Phage** center beam and terminal-sphere edge hits do not scale.

> [!MYTH]
> **Myth**: Hunter Munitions is weaker on beams because it only rolls once per tick.
> **Reality**: Each merged tick rolls 30% once, but any Slash proc inherits the merged `M×` base damage — delivering identical long-run expected DPS to standard weapons.

> [!MYTH]
> **Myth**: Beam length or blast radius mods extend chain hop distance.
> **Reality**: **Sinister Reach / Ruinous Extension** extend main beam (and **Ocucor** tendril) length only; **Firestorm** enlarges terminal damage spheres only. Neither extends chain hop range.

> [!MYTH]
> **Myth**: Punch Through lets any chaining beam pierce enemies for extra chain origins.
> **Reality**: Any beam with `radius > 0` hard-clamps Punch Through to `0` (including **Torid Incarnon**, **Catabolyst**, **Ignis**), and **Boar Incarnon** also disables PT. Only `radius == 0` chainers (**Amprex**, **Tenet Glaxion**, **Tenet Cycron**, **Kuva Nukor**, **Larkspur**) gain extra chain origins via PT.

> [!MYTH]
> **Myth**: Torid's Base Form and Incarnon Form use the same Condition Overload rule.
> **Reality**: They are exact opposites: Base Form (grenade + cloud) is **multiplicative** and includes Evo II flat base damage; Incarnon Form (beam) is **additive** and excludes Evo II flat base damage.
