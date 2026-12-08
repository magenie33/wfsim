# Magnetic & Electricity Status

:::infobox
Elements Covered | **Magnetic** (Cold + Electricity) · **Electricity** (Primary) · **Gas** (shared radial pool model)
Electricity / Gas Clock | **0 s** instant first tick (`t = 0..5 s`, **6 ticks**), merged tick with **independent 6 s timers** (no refresh)
Magnetic Pre-Break | **+100%** at 1 stack, `+25%`/stack up to **+325%** (`4.25×`) at 10 stacks vs. Shields & Overguard
Magnetic Break Base | `Q = MaxPool × 0.5% × N`, normalized by `÷ (1 + max(W, 0) × V) × A` (**lower `W` = higher damage**)
Status Damage Scaling | **Quadratic `S²`** on Magnetic break's forced Electricity DoT (applies in Stage 1 and again in Stage 2)
Headshot Anchor `L` | Latest Electricity / Gas stack sets **`L = 1 + Headshot%`** and headshot-kill credit for the **entire pool**
:::

> [!TLDR] At a Glance — 5 Rules That Change How You Build Magnetic & Electricity
> * **Breaking Shields/Overguard under Magnetic spawns Electricity**: Breaking with `N` Magnetic stacks triggers a 1-shot Electric break packet *plus* forces 1 ordinary Electricity proc into the target's shared Electricity pool — using **only the breaking weapon's mods** (`+Electricity%`, Status Damage, Faction, Status Duration; `+Magnetic%` does nothing).
> * **Lower innate weakpoint bonus `W` deals MORE Magnetic break damage**: Because `W` sits in the denominator (`2 ÷ (1 + W)` on humanoids), `W = 0` weapons (**all melee**, **Kuva Nukor**, **Amprex**) deal **exactly 2×** the Magnetic break damage of `W = 1.0` weapons (**Lanka**, **Rubico Prime**, **Nataruk**). Headshot mods never change `W`.
> * **`+Status Damage` double-dips (`S²`) on Magnetic break DoTs**: Stage 1 multiplies by `S`, and the Stage 2 forced Electricity proc multiplies by `S` a second time — **`+90%` Status Damage (`S = 1.9`) boosts break DoT ticks by `3.61×`**.
> * **The LATEST Electricity (or Gas) hit anchors the entire pool's headshot bonus `L`**: Old headshot seeds stay intact, but one stray body proc drops the whole pool's second multiplier to `L = 1.0` and disables headshot-kill credit — whereas landing one headshot Electricity proc *after* a Magnetic break pulls the huge break seed onto **`L = 1 + Headshot%`**.
> * **Electricity does NOT refresh like Heat**: All stacks merge into one tick number, but every stack expires on its own 6 s timer, and its ~3 s host stun cannot refresh while active.

## Key Formulas {#key-formulas}

| Mechanic | Formula / Constant | Scope & Exceptions |
| --- | --- | --- |
| **Electricity Stack Seed** | `Seed_i = 0.5 × ModdedBase × Crit × HitPart_i × Faction × (1 + ElecMod) × S` | Snapshotted per proc; 6 ticks over 6 s (`t = 0..5 s`, 3 m AoE) |
| **Electricity / Gas Tick** | `Tick(t) = (∑ Seed_i) × Faction × L_latest × Mitigation(t)` | `L_latest` uses the **most recent** stack's hit part (`1 + Headshot%` vs `1.0`) |
| **Magnetic Pre-Break** | `+100%` (1 stack) + `25%`/extra stack → **`+325%` at 10 stacks** | Multiplicative vs. Shields & Overguard only (never Health); blocks regen |
| **Magnetic Break Stage 1** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoids `(V=1, A=2)` → net **`2 ÷ (1 + W)`** |
| **Magnetic Break Stage 2** | Forced 1-stack Electricity (body hit, sets `L_latest = 1.0`): `Tick = 0.5 × Packet1 × S × (1 + ElecMod) × F` | **`S²` double-dip** on `+Status Damage`; ignores `+Magnetic%` |

---

## 1. Why Magnetic and Electricity Share One Pipeline {#overview}

**Electricity** is a primary element and **Magnetic** (Cold + Electricity) is a combined element, yet at the engine level they are tightly coupled:

1. **Breaking Shields or Overguard under Magnetic generates Electricity directly**: one immediate pure Electricity break packet **plus** one forced stack of ordinary Electricity status.
2. **Both enter the exact same consolidated Electricity pool**: the forced break proc shares the pool's clock and accumulator — and temporarily resets the entire pool's body-part anchor `L` to body (`1.0`).
3. **Electricity and Gas share the "second headshot landing layer"**: they are the only two DoT statuses whose ticks land on a physical body part, so mastering Electricity's latest-stack anchor rules explains Gas at the same time.

:::diagram mag-elec-pool

---

## 2. Electricity Status (Tesla Chain) {#electricity}

### Base Properties & the Third DoT Model {#electricity-base}

Warframe's DoT statuses use **three** distinct engine models — Electricity (and Gas) use Model 3:

| Engine Model | Statuses | Tick Display | Duration Timers |
| --- | --- | --- | --- |
| **1 · Independent** | Slash, Toxin | Separate number per stack | Independent 6 s timer per stack |
| **2 · Merged + Refresh** | Heat | 1 merged tick/s | Every new stack **refreshes all old stacks** |
| **3 · Merged, No Refresh** | **Electricity, Gas** | 1 merged tick/s | **Independent 6 s timers — older stacks never refresh** |

Five hard parameters of Electricity:
* **0-second delay (instant Tick 1)**: Ticks at `t = 0, 1, 2, 3, 4, 5 s` (**6 ticks** over base 6 s; even strongly negative Status Duration still fires the `t = 0` tick).
* **Unlimited stacks** with a fixed **3 m** arc radius around the host.
* **Non-refreshing ~3 s stun**: Only the afflicted host is stunned (3 m neighbors take damage only). Stun duration ignores Status Duration and **cannot refresh while active**.

### Exact Electricity Damage Formula {#electricity-formula}

```text
Stack Seed S(i)   = Modded Base × Crit × Hit-Part × Faction × Status Damage S
Base Tick Damage  = 0.5 × (Σ S(i)) × (1 + Electricity Mod%) × Faction
Final Tick Damage = Base Tick Damage × Landing Multiplier L × Live Armor / Resistances / Viral
```

| Term | Meaning |
| --- | --- |
| `Modded Base` | Base damage × base damage mods only (no elemental mods; beams also multiply by merged multishot `M` and current ramp) |
| `Hit-Part` | `1.0` body · `3 × (1 + Headshot%)` on standard heads (headshot crits double crit damage: `1 + k × (2×CD - 1)`) |
| `Faction` | Enters **twice (`F²`)** — once in `S(i)` and again on the pooled tick |
| `L` | `1 + Headshot%` when the pool is head-anchored · `1.0` when body-anchored |

### Second Headshot Landing Layer `L` & Latest-Stack Anchor {#headshot-anchor}

Toxin, Heat, Slash, and Blast ticks do not land on a body part — headshot bonuses apply only once inside the initial seed. **Only Electricity and Gas ticks land on a body part**, multiplying the *entire consolidated pool* a second time by **`L = 1 + Headshot%`** when head-anchored (Deadhead arcanes, Incarnon headshot evolutions; excludes weakpoint-acuity mods).

* **Example (`+80%` headshot damage)**: standard head hit = `3 × 1.8 = 5.4×`. Toxin/Heat headshots stay **`5.4×`**, whereas Electricity and Gas headshots reach `5.4 × 1.8 =` **`9.72×`**.
* **Latest-stack anchor rule**:
  1. **Old seeds never shrink**: earlier headshot or headshot-crit seeds keep their full snapshot.
  2. **The most recently applied stack sets `L` and headshot-kill credit for the entire pool**: 10 head procs followed by 1 body proc instantly drops the whole pool to `L = 1.0` (no headshot-kill credit); 10 body procs followed by 1 head proc lifts all 11 stacks onto `L = 1 + Headshot%` (and counts lethal ticks as headshot kills).
* **3 m neighbor arcs**: Neighbors take the host's full consolidated seed (including head-seeded damage) without gaining a status icon. Whether a neighbor also receives `L` depends on 3D geometry from the host's latest proc part to the neighbor's closest hit part (~**5%** on head-anchored crowd poses; **0%** / `L = 1.0` on body-anchored or Magnetic-break arcs on level ground). Electricity arcs stop immediately on host death.

> [!BUILD]
> On headshot-focused Electricity or Gas weapons (like **Laetum** with Deadhead), keep your final proc on the head: identical hit counts (`2` head + `1` body) differ by a full **`1.8×`** depending solely on whether the last proc landed on head or body.

:::example Worked Example: Mixed Head/Body Order Shifts Electricity Ticks by 1.8×
**Setup**: **Laetum** base form (`160` modded base, `2.2×` base CD), `+80%` headshot (`P = 5.4`, `L = 1.8`), `+200%` Electricity (`×3`), unarmored target.
Per-stack seed (`× 0.5`): body non-crit **`80`** · head non-crit **`432`** · head yellow crit **`1,900.8`**.

| Proc Sequence | Pooled Formula | Displayed Tick | Headshot Kill? |
| --- | --- | :---: | :---: |
| **Head → Head → Body** (non-crit) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **No** (last = body) |
| **Body → Head → Head** (non-crit) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Yes** (last = head) |
| **Head (crit) → Head → Body** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **No** (keeps crit seed, loses `1.8×`) |
| **Body → Body → Head (crit)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Yes** (whole pool gets `1.8×`) |

Gas follows the exact same math.
:::

---

## 3. Gas vs. Electricity {#gas-vs-electricity}

Gas (Heat + Toxin) shares Electricity's **0 s instant first tick**, **merged tick / independent 6 s timers**, **latest-stack `L` anchor**, and **weapon kill credit**, with 4 key differences:

| Dimension | Electricity | Gas |
| --- | --- | --- |
| **Elemental Mod Scaling** | **Yes** — `(1 + Electricity%)` | **No** — ignores Heat and Toxin mods |
| **Stack Cap & Radius** | **Unlimited** · fixed **3 m** | **10 stacks** · **3 m** + `0.3 m`/stack (max **6 m**) |
| **After Host Dies** | Arcs vanish immediately | **Cloud stays anchored and finishes ticking** |
| **Crowd Control** | ~3 s host stun (non-refreshing) | None |

---

## 4. Magnetic Status & Two-Stage Break Procs {#magnetic}

Magnetic resolves in two distinct phases: **pre-break amplification** and the **two-stage break burst**.

:::widget magnetic-break

### Phase 1: Pre-Break (Magnetic Disrupt Stacks) {#magnetic-disrupt}
* **Duration & Cap**: **6 s** per stack, capped at **10 stacks** (FIFO replacement across all sources).
* **Shield & Overguard Multiplier**: **+100%** (`2.00×`) at 1 stack, **+25%** per extra stack, up to **+325% (`4.25×`) at 10 stacks**; also halts natural shield recharge. Applies strictly to Shields and Overguard — never Health.

### Phase 2: The Break Moment (4-Step Formula) {#magnetic-break}

The instant Shields or Overguard break while carrying `N` Magnetic stacks (`1 ≤ N ≤ 10`), the engine **snapshots `N`** and attributes **every modifier (`W`, `+Electricity%`, Status Damage, Status Duration, Faction) to the breaking weapon** — even if another primer weapon applied all 10 Magnetic stacks:

```text
Step 1 · Raw Source:        Q = Max Shield or Overguard × 0.5% × N
Step 2 · Weakness Norm:     Norm = Q ÷ (1 + max(W, 0) × V)
                            Break Base Seed = Norm × S (1st) × Target Factor A × Final Buff
Step 3 · Stage 1 Packet:    Packet1 = Break Base Seed × Faction × Armor / Resistances
Step 4 · Stage 2 Elec Proc: Forced Seed = Break Base Seed × S (2nd → S²) × Faction
```

* **Stage 1 (One-Shot Break Packet)**: Fixed body hit, cannot crit, ignores headshot bonuses and `+Magnetic%`, still deals damage even if the target is immune to Electricity *procs*, and **cascades** into a second Magnetic break if an Overguard break packet shatters Shields underneath.
* **Stage 2 (Forced Electricity Proc — `S²` Double-Dip)**: Pushes 1 ordinary Electricity stack into the shared pool (`0 s` first tick, `6 s`, `3 m` arc). Because `S` applies in Step 2 and again in Step 4, **Status Damage scales the DoT quadratically (`S²`)** — `+90%` Status Damage (`S = 1.9`) multiplies break DoT ticks by **`3.61×`**. Uses the breaking weapon's **`+Electricity%`**, Status Duration, and Faction (`F²`), ignoring `+Magnetic%`.

### All 5 Innate Weakpoint (`W`) Weapon Tiers {#weakpoint-tiers}

**`W`** is a hidden innate property baked into every weapon's base profile (inherited by Incarnon forms and alt-fires; **completely unaffected by headshot mods, Deadhead, or evolutions**). Because `W` sits in the denominator `1 + max(W, 0) × V`, **lower `W` yields higher Magnetic break damage**:

:::diagram mag-w-tiers

| Native `W` | Humanoid Mult `2÷(1+W)` | 10-Stack Pool % | Class Pattern & Representative Weapons |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **All Melee** (**Glaive Prime**, **Xoris**, **Harmony**, **Hate**, **Okina Prime**), most Archguns (**Grattler**, **Imperator Vandal**, **Kuva Ayanga**, **Corvas Prime**), non-weakpoint beams/launchers (**Amprex**, **Ignis Wraith**, **Tenet Arca Plasmor**, **Kuva Ogris**, **Kuva Tonkor**, **Tenet Envoy**, **Stahlta**, **Scourge Prime**, **Kuva Nukor**, **Atomos**, **Gammacor**, **Kompressa Prime**, **Spectra Vandal**, **Coda Pox**, **Prisma Angstrum**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Auto rifles, shotguns, full-auto pistols, Sentinel guns (**Torid**, **Tenet Glaxion**, **Phantasma Prime**, **Boar Prime**, **Strun Prime**, **Felarx**, **Cedo Prime**, **Kuva Sobek**, **Kuva Bramma**, **Kuva Zarr**, **Kuva Chakkhurr**, **Braton Prime**, **Boltor Prime**, **Soma Prime**, **Tenet Cycron**, **Ocucor**, **Furis**, **Dual Toxocyst**, **Epitaph Prime**, **Verglas Prime**, **Helstrum**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exactly 6 classic snipers**: **Vectis / Vectis Prime**, **Vulkar / Vulkar Wraith**, **Snipetron / Snipetron Vandal** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Semi/burst rifles, precision pistols, throwing knives (**Phenmor**, **Burston Prime**, **Latron Prime**, **Sybaris Prime**, **Tiberon Prime**, **Lenz**, **Ferrox**, **Laetum**, **Lex Prime**, **Sicarus Prime**, **Knell Prime**, **Tenet Plinx**, **Coda Catabolyst**, **Athodai Prime**, **Grimoire**, **Marelok**, **Mausolon**, **Cyngas**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Bows, high-tier snipers/railguns & select explosive outliers (**Lanka**, **Rubico / Rubico Prime**, **Perigale Prime**, **Opticor Vandal**, **Nataruk**, **Dread**, **Paris Prime**, **Cernos Prime**, **Daikyu Prime**, **Cinta**, **Miter**, **Acceltra Prime**, **Akarius Prime**) |

**Target Weakpoint Factors `(V, A)`**:
* **Standard Humanoids** (Heavy Gunner, Crewman, Thrax, Legacyte): `V = 1.0, A = 2.0` → full `2×` spread from `W = 0.0` to `W = 1.0`.
* **Demolisher Devourer**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (all 5 tiers stay within 5% of `2.00 × Q`).
* **Techrot Babau & Acolytes**: Skip normalization → flat **`1.00 × Q`** regardless of `W`.

### Interaction with Headshot Electricity Pools {#headshot-pool-interaction}

Because the Stage 2 forced Electricity proc enters the shared pool as a **body hit**:
1. Breaking temporarily pulls an existing head-anchored Electricity pool down to `L = 1.0` (earlier head seeds stay intact).
2. Landing **1 ordinary headshot Electricity proc after the break** flips the entire pool back to `L = 1 + Headshot%` — **amplifying even the massive Shield/Overguard-derived Magnetic break seed by your headshot bonus**.

> [!BUILD]
> To maximize Magnetic break damage against Steel Path Eximus Overguard: break with a **`W = 0.0` or `W = 0.2`** weapon carrying **`+Status Damage` (`S²`)** and **`+Electricity%`** (never stack `+Magnetic%` expecting bigger breaks), then land one headshot Electricity proc if you run Deadhead.

---

## 5. Worked Calculation Examples {#worked-examples}

:::example Step-by-Step Overguard Break: Laetum (W=0.5) from Naked to S² + Faction + Post-Break Head Pull
**Target**: Lv50 SP Corrupted Heavy Gunner Eximus (armor-stripped, max Overguard **`103,623`**, `V=1, A=2`) at **10 Magnetic stacks**.
**Breaking Weapon**: **Laetum** (`W = 0.5`, `+80%` headshot, `+200%` Magnetic).

1. **Raw source**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Weakness norm**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Layer-by-layer progression**:
   * **Naked** (no Elec, no S, no Faction): Stage 1 **`6,908`** · Stage 2 tick **`3,454`** (6 ticks = `20,724`; `+200%` Magnetic & `+80%` headshot have 0 effect here).
   * **`+165%` Electricity**: Stage 1 still **`6,908`** · Stage 2 tick `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Add `+90%` Status Damage (`S = 1.9`)**: Stage 1 **`13,126`** (`1× S`) · Stage 2 tick **`33,044`** (`1.9² = 3.61×` over `9,153`).
   * **Add `+55%` Faction (`F = 1.55`)**: Stage 1 **`20,345`** · Stage 2 tick **`79,387`** (`F²`).
   * **With `900` Armor** (`51.96%` DR, `× 0.4804`): Stage 1 **`9,774`** · Stage 2 tick **`38,138`**.
   * **Armor-stripped + 1 post-break headshot Electricity proc (`L = 1.8`)**: Break seed alone jumps to **`142,897`/tick**.
:::

:::example All 5 W Tiers Breaking the Same Lv100 SP Crewman Shield (Max Shield 19,157 · 10 Stacks · Q = 957.85)
| Breaking Weapon Tier | Norm `Q÷(1+W)` | Naked Stage 1 | Naked Elec Tick | `+165% Elec +90% S`: Stage 1 | `+165% Elec +90% S`: Tick (`S²`) | Ratio vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **Kuva Nukor** / **Glaive Prime** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **Torid** / **Tenet Cycron** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **Vectis Prime** / **Vulkar Wraith** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **Laetum** / **Burston Prime** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **Lanka** / **Rubico Prime** / **Nataruk** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Cross-level & 1-stack spot checks: **Kuva Nukor** (`W = 0`, 10 stacks) ticks `806` at Lv80 (`16,128` shield), `661` with `-18%` Shield Disruption (`13,225`), `958` at Lv100 (`19,157`), and `1,097` at Lv120 (`21,948`). At 1 stack on a `14,789`-shield Crewman (`Q = 73.95`), **Gammacor** (`W = 0`) ticks **`74`** vs **Lanka** (`W = 1.0`) **`37`** (and `92` vs `46` on an `18,486`-shield Elite Crewman).
:::

:::example Comparing Target Classes (Humanoid vs. Demolisher Devourer vs. Babau/Acolyte · 100k Pool · 900 Armor)
**Setup**: `100,000` Shield/Overguard, 10 Magnetic stacks (`Q = 5,000`), `+165%` Elec, `+90%` Status Damage (`S = 1.9`), `+55%` Faction (`1.55`), `+80%` Headshot (`L = 1.8`), `900` Armor (`× 0.4804`).

| Target Class `(V, A)` | Weapon `W` | Norm | Stage 1 (Post-Armor) | Stage 2 Body Tick | Post-Break Head Pull (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Standard Humanoid** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Same | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Same | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolisher Devourer** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Techrot Babau / Acolytes** (`1.0 × Q`) | Any `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |
:::

---

## 6. Quick-Reference Comparison {#quick-reference}

| Dimension | Magnetic (Disrupt + Break) | Electricity (Tesla Chain) | Gas (Gas Cloud) |
| --- | --- | --- | --- |
| **Elements** | Cold + Electricity | Primary (Electricity) | Heat + Toxin |
| **First Tick & Duration** | Instant packet + `0 s` forced Elec (`6 s`) | **`0 s`** (`0..5 s`, 6 ticks) | **`0 s`** (`0..5 s`, 6 ticks) |
| **Stack Cap** | `10` stacks (FIFO) | **Unlimited** | **`10` stacks** |
| **Timer Model** | Snapshots `N` on break; joins Elec pool | Merged tick, independent timers (no refresh) | Merged tick, independent timers (no refresh) |
| **Elemental Mod Scaling** | Ignores Magnetic%; **uses breaker's Electricity%** | **Yes** `(1 + Electricity%)` | **No** (ignores Heat & Toxin) |
| **Status Damage** | Packet `1×`, forced Elec **`S²` double-dip** | `1×` (`S`) | `1×` (`S`) |
| **Innate Weakpoint `W`** | **Inverse**: `2÷(1+W)` on humanoids | None | None |
| **2nd Landing Layer `L`** | Enters as body; anchored by latest Elec stack | **Yes** (latest stack sets whole pool) | **Yes** (latest stack sets whole pool) |
| **Area & Death** | Inherits 3 m arc; vanishes on death | Fixed **3 m**; vanishes on host death | **3 m → 6 m**; **persists after host death** |
| **CC / Utility** | `+100%–+325%` vs. Shield/OG, stops regen | ~3 s host stun (**non-refreshing**) | None |

---

## 7. Common Myths vs. Reality {#misconceptions}

> [!MYTH]
> **Myth**: Magnetic break always deals 3%/stack of max Shield/Overguard, identically across all weapons.
> **Reality**: Base coefficient is **0.5%/stack**, divided by `1 + max(W, 0) × V` and multiplied by target factor `A`. On humanoids (`2 ÷ (1 + W)`), **`W = 0` weapons (all melee, Kuva Nukor) deal 2×** the break damage of **`W = 1.0` weapons (Lanka, Rubico Prime)**.

> [!MYTH]
> **Myth**: Equipping Deadhead or headshot mods increases `W` and hurts Magnetic break damage.
> **Reality**: `W` is a fixed innate weapon stat unaffected by any mod, arcane, or evolution. Headshot damage never reduces Magnetic breaks — and boosts them once a post-break headshot Electricity proc anchors the pool to `L`.

> [!MYTH]
> **Myth**: Magnetic break uses the Magnetic primer's mods and scales with `+Magnetic%`.
> **Reality**: Every stat comes from the **weapon that breaks the Shield or Overguard**. Stage 2 ignores `+Magnetic%` and scales with the breaker's **`+Electricity%`**, Status Duration, Faction, and Status Damage.

> [!MYTH]
> **Myth**: Status Damage only applies once to Magnetic break Electricity procs.
> **Reality**: Stage 1 multiplies by `S`, and the Stage 2 forced Electricity proc multiplies by `S` a second time — giving **`S²` quadratic scaling** (`+90%` Status Damage = `3.61×` tick damage).

> [!MYTH]
> **Myth**: Electricity refreshes duration and stun indefinitely like Heat.
> **Reality**: Electricity merges into one displayed number, but **every stack expires on its own 6 s timer**, and its ~3 s stun **cannot refresh while active**.

> [!MYTH]
> **Myth**: Hitting body after headshots doesn't affect earlier headshot Electricity or Gas stacks.
> **Reality**: Earlier headshot seeds stay intact, but **the latest proc's body part immediately sets the entire pool's landing multiplier `L` and headshot-kill credit** (`Head → Head → Body` vs `Body → Head → Head` differs by `1 + Headshot%`).
