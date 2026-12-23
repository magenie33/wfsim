> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/mechanics/magnetic-electricity | Simulator: https://wfsim.app/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | 中文: https://wfsim.app/zh/mechanics/magnetic-electricity | Reuse: https://wfsim.app/reuse

# Magnetic & Electricity Status

- **Elements Covered**: **Magnetic** (Cold + Electricity) · **Electricity** (Primary) · **Gas** (shared radial pool model)
- **Electricity / Gas Clock**: **0 s** instant first tick (`t = 0..5 s`, **6 ticks**), merged tick with **independent 6 s timers** (no refresh)
- **Magnetic Pre-Break**: **+100%** at 1 stack, `+25%`/stack up to **+325%** (`4.25×`) at 10 stacks vs. Shields & Overguard
- **Magnetic Break Base**: `Q = MaxPool × 0.5% × N`, normalized by `÷ (1 + max(W, 0) × V) × A` (**lower `W` = higher damage**)
- **Status Damage Scaling**: **Quadratic `S²`** on Magnetic break's forced Electricity DoT (applies in Stage 1 and again in Stage 2)
- **Headshot Anchor `L`**: Latest Electricity / Gas stack sets **`L = 1 + Headshot%`** and headshot-kill credit for the **entire pool**


> [!TLDR] At a Glance — 5 Rules That Change How You Build Magnetic & Electricity
> * **Breaking Shields/Overguard under Magnetic spawns Electricity**: Breaking with `N` Magnetic stacks triggers a 1-shot Electric break packet *plus* forces 1 ordinary Electricity proc into the target's shared Electricity pool — using **only the breaking weapon's mods** (`+Electricity%`, Status Damage, Faction, Status Duration; `+Magnetic%` does nothing).
> * **Lower innate weakpoint bonus `W` deals MORE Magnetic break damage**: Because `W` sits in the denominator (`2 ÷ (1 + W)` on humanoids), `W = 0` weapons (**all melee**, **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**, **[Amprex](https://wfsim.app/weapons/Amprex)**) deal **exactly 2×** the Magnetic break damage of `W = 1.0` weapons (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**). Headshot mods never change `W`.
> * **`+Status Damage` double-dips (`S²`) on Magnetic break DoTs**: Stage 1 multiplies by `S`, and the Stage 2 forced Electricity proc multiplies by `S` a second time — **`+90%` Status Damage (`S = 1.9`) boosts break DoT ticks by `3.61×`**.
> * **The LATEST Electricity (or Gas) hit anchors the entire pool's headshot bonus `L`**: Old headshot seeds stay intact, but one stray body proc drops the whole pool's second multiplier to `L = 1.0` and disables headshot-kill credit — whereas landing one headshot Electricity proc *after* a Magnetic break pulls the huge break seed onto **`L = 1 + Headshot%`**.
> * **Electricity does NOT refresh like Heat**: All stacks merge into one tick number, but every stack expires on its own 6 s timer, and its ~3 s host stun cannot refresh while active.

## Key Formulas

| Mechanic | Formula / Constant | Scope & Exceptions |
| --- | --- | --- |
| **Electricity Stack Seed** | `Seed_i = 0.5 × ModdedBase × Crit × HitPart_i × Faction × (1 + ElecMod) × S` | Snapshotted per proc; 6 ticks over 6 s (`t = 0..5 s`, 3 m AoE) |
| **Electricity / Gas Tick** | `Tick(t) = (∑ Seed_i) × Faction × L_latest × Mitigation(t)` | `L_latest` uses the **most recent** stack's hit part (`1 + Headshot%` vs `1.0`) |
| **Magnetic Pre-Break** | `+100%` (1 stack) + `25%`/extra stack → **`+325%` at 10 stacks** | Multiplicative vs. Shields & Overguard only (never Health); blocks regen |
| **Magnetic Break Stage 1** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`; humanoids `(V=1, A=2)` → net **`2 ÷ (1 + W)`** |
| **Magnetic Break Stage 2** | Forced 1-stack Electricity (body hit, sets `L_latest = 1.0`): `Tick = 0.5 × Packet1 × S × (1 + ElecMod) × F` | **`S²` double-dip** on `+Status Damage`; ignores `+Magnetic%` |

---

## 1. Why Magnetic and Electricity Share One Pipeline

**Electricity** is a primary element and **Magnetic** (Cold + Electricity) is a combined element, yet at the engine level they are tightly coupled:

1. **Breaking Shields or Overguard under Magnetic generates Electricity directly**: one immediate pure Electricity break packet **plus** one forced stack of ordinary Electricity status.
2. **Both enter the exact same consolidated Electricity pool**: the forced break proc shares the pool's clock and accumulator — and temporarily resets the entire pool's body-part anchor `L` to body (`1.0`).
3. **Electricity and Gas share the "second headshot landing layer"**: they are the only two DoT statuses whose ticks land on a physical body part, so mastering Electricity's latest-stack anchor rules explains Gas at the same time.

```text
Weapon Electricity Proc --> Snapshot Stack Seed S(i)
                                |
Magnetic Break (N stacks)       v
  -> Stage 1: Packet = Q / (1 + max(W,0)*V) * S * A * F   (body hit)
  -> Stage 2: Forced 1-stack Electricity (S^2 double-dip, body landing)
                                |
                                v
Target's Single Electricity Pool (1 tick/s, independent 6s timers, no refresh)
  -> 3m Tesla Arc = 0.5 * sum(S_i) * (1 + Elec%) * F * L_latest
     (Latest stack's hit part anchors L & headshot-kill credit for the whole pool)
```

---

## 2. Electricity Status (Tesla Chain)

### Base Properties & the Third DoT Model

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

### Exact Electricity Damage Formula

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

### Second Headshot Landing Layer `L` & Latest-Stack Anchor

Toxin, Heat, Slash, and Blast ticks do not land on a body part — headshot bonuses apply only once inside the initial seed. **Only Electricity and Gas ticks land on a body part**, multiplying the *entire consolidated pool* a second time by **`L = 1 + Headshot%`** when head-anchored (Deadhead arcanes, Incarnon headshot evolutions; excludes weakpoint-acuity mods).

* **Example (`+80%` headshot damage)**: standard head hit = `3 × 1.8 = 5.4×`. Toxin/Heat headshots stay **`5.4×`**, whereas Electricity and Gas headshots reach `5.4 × 1.8 =` **`9.72×`**.
* **Latest-stack anchor rule**:
  1. **Old seeds never shrink**: earlier headshot or headshot-crit seeds keep their full snapshot.
  2. **The most recently applied stack sets `L` and headshot-kill credit for the entire pool**: 10 head procs followed by 1 body proc instantly drops the whole pool to `L = 1.0` (no headshot-kill credit); 10 body procs followed by 1 head proc lifts all 11 stacks onto `L = 1 + Headshot%` (and counts lethal ticks as headshot kills).
* **3 m neighbor arcs**: Neighbors take the host's full consolidated seed (including head-seeded damage) without gaining a status icon. Whether a neighbor also receives `L` depends on 3D geometry from the host's latest proc part to the neighbor's closest hit part (~**5%** on head-anchored crowd poses; **0%** / `L = 1.0` on body-anchored or Magnetic-break arcs on level ground). Electricity arcs stop immediately on host death.

> [!BUILD]
> On headshot-focused Electricity or Gas weapons (like **[Laetum](https://wfsim.app/weapons/Laetum)** with Deadhead), keep your final proc on the head: identical hit counts (`2` head + `1` body) differ by a full **`1.8×`** depending solely on whether the last proc landed on head or body.

#### Worked Example: Mixed Head/Body Order Shifts Electricity Ticks by 1.8×

**Setup**: **[Laetum](https://wfsim.app/weapons/Laetum)** base form (`160` modded base, `2.2×` base CD), `+80%` headshot (`P = 5.4`, `L = 1.8`), `+200%` Electricity (`×3`), unarmored target.
Per-stack seed (`× 0.5`): body non-crit **`80`** · head non-crit **`432`** · head yellow crit **`1,900.8`**.

| Proc Sequence | Pooled Formula | Displayed Tick | Headshot Kill? |
| --- | --- | :---: | :---: |
| **Head → Head → Body** (non-crit) | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **No** (last = body) |
| **Body → Head → Head** (non-crit) | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **Yes** (last = head) |
| **Head (crit) → Head → Body** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **No** (keeps crit seed, loses `1.8×`) |
| **Body → Body → Head (crit)** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **Yes** (whole pool gets `1.8×`) |

Gas follows the exact same math.


---

## 3. Gas vs. Electricity

Gas (Heat + Toxin) shares Electricity's **0 s instant first tick**, **merged tick / independent 6 s timers**, **latest-stack `L` anchor**, and **weapon kill credit**, with 4 key differences:

| Dimension | Electricity | Gas |
| --- | --- | --- |
| **Elemental Mod Scaling** | **Yes** — `(1 + Electricity%)` | **No** — ignores Heat and Toxin mods |
| **Stack Cap & Radius** | **Unlimited** · fixed **3 m** | **10 stacks** · **3 m** + `0.3 m`/stack (max **6 m**) |
| **After Host Dies** | Arcs vanish immediately | **Cloud stays anchored and finishes ticking** |
| **Crowd Control** | ~3 s host stun (non-refreshing) | None |

---

## 4. Magnetic Status & Two-Stage Break Procs

Magnetic resolves in two distinct phases: **pre-break amplification** and the **two-stage break burst**.


### Phase 1: Pre-Break (Magnetic Disrupt Stacks)
* **Duration & Cap**: **6 s** per stack, capped at **10 stacks** (FIFO replacement across all sources).
* **Shield & Overguard Multiplier**: **+100%** (`2.00×`) at 1 stack, **+25%** per extra stack, up to **+325% (`4.25×`) at 10 stacks**; also halts natural shield recharge. Applies strictly to Shields and Overguard — never Health.

### Phase 2: The Break Moment (4-Step Formula)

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

### All 5 Innate Weakpoint (`W`) Weapon Tiers

**`W`** is a hidden innate property baked into every weapon's base profile (inherited by Incarnon forms and alt-fires; **completely unaffected by headshot mods, Deadhead, or evolutions**). Because `W` sits in the denominator `1 + max(W, 0) × V`, **lower `W` yields higher Magnetic break damage**:

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| Native `W` | Humanoid Mult `2÷(1+W)` | 10-Stack Pool % | Class Pattern & Representative Weapons |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **All Melee** (**[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)**, **[Xoris](https://wfsim.app/weapons/Xoris)**, **[Harmony](https://wfsim.app/weapons/Harmony)**, **[Hate](https://wfsim.app/weapons/Hate)**, **[Okina Prime](https://wfsim.app/weapons/Okina_Prime)**), most Archguns (**[Grattler](https://wfsim.app/weapons/Grattler)**, **[Imperator Vandal](https://wfsim.app/weapons/Imperator_Vandal)**, **[Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga)**, **[Corvas Prime](https://wfsim.app/weapons/Corvas_Prime)**), non-weakpoint beams/launchers (**[Amprex](https://wfsim.app/weapons/Amprex)**, **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**, **[Tenet Arca Plasmor](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**, **[Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris)**, **[Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor)**, **[Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy)**, **[Stahlta](https://wfsim.app/weapons/Stahlta)**, **[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)**, **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**, **[Atomos](https://wfsim.app/weapons/Atomos)**, **[Gammacor](https://wfsim.app/weapons/Gammacor)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Spectra Vandal](https://wfsim.app/weapons/Spectra_Vandal)**, **[Coda Pox](https://wfsim.app/weapons/Coda_Pox)**, **[Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum)**) |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | Auto rifles, shotguns, full-auto pistols, Sentinel guns (**[Torid](https://wfsim.app/weapons/Torid)**, **[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**, **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)**, **[Strun Prime](https://wfsim.app/weapons/Strun_Prime)**, **[Felarx](https://wfsim.app/weapons/Felarx)**, **[Cedo Prime](https://wfsim.app/weapons/Cedo_Prime)**, **[Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek)**, **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr)**, **[Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr)**, **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**, **[Boltor Prime](https://wfsim.app/weapons/Boltor_Prime)**, **[Soma Prime](https://wfsim.app/weapons/Soma_Prime)**, **[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**, **[Ocucor](https://wfsim.app/weapons/Ocucor)**, **[Furis](https://wfsim.app/weapons/Furis)**, **[Dual Toxocyst](https://wfsim.app/weapons/Dual_Toxocyst)**, **[Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime)**, **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**, **[Helstrum](https://wfsim.app/weapons/Helstrum)**) |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **Exactly 6 classic snipers**: **[Vectis](https://wfsim.app/weapons/Vectis) / [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)**, **[Vulkar](https://wfsim.app/weapons/Vulkar) / [Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)**, **[Snipetron](https://wfsim.app/weapons/Snipetron) / [Snipetron Vandal](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | Semi/burst rifles, precision pistols, throwing knives (**[Phenmor](https://wfsim.app/weapons/Phenmor)**, **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**, **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**, **[Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime)**, **[Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime)**, **[Lenz](https://wfsim.app/weapons/Lenz)**, **[Ferrox](https://wfsim.app/weapons/Ferrox)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Lex Prime](https://wfsim.app/weapons/Lex_Prime)**, **[Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime)**, **[Knell Prime](https://wfsim.app/weapons/Knell_Prime)**, **[Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx)**, **[Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst)**, **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)**, **[Grimoire](https://wfsim.app/weapons/Grimoire)**, **[Marelok](https://wfsim.app/weapons/Marelok)**, **[Mausolon](https://wfsim.app/weapons/Mausolon)**, **[Cyngas](https://wfsim.app/weapons/Cyngas)**) |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | Bows, high-tier snipers/railguns & select explosive outliers (**[Lanka](https://wfsim.app/weapons/Lanka)**, **[Rubico](https://wfsim.app/weapons/Rubico) / [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)**, **[Perigale Prime](https://wfsim.app/weapons/Perigale_Prime)**, **[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Dread](https://wfsim.app/weapons/Dread)**, **[Paris Prime](https://wfsim.app/weapons/Paris_Prime)**, **[Cernos Prime](https://wfsim.app/weapons/Cernos_Prime)**, **[Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime)**, **[Cinta](https://wfsim.app/weapons/Cinta)**, **[Miter](https://wfsim.app/weapons/Miter)**, **[Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime)**, **[Akarius Prime](https://wfsim.app/weapons/Akarius_Prime)**) |

**Target Weakpoint Factors `(V, A)`**:
* **Standard Humanoids** (Heavy Gunner, Crewman, Thrax, Legacyte): `V = 1.0, A = 2.0` → full `2×` spread from `W = 0.0` to `W = 1.0`.
* **Demolisher Devourer**: `V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)` (all 5 tiers stay within 5% of `2.00 × Q`).
* **Techrot Babau & Acolytes**: Skip normalization → flat **`1.00 × Q`** regardless of `W`.

### Interaction with Headshot Electricity Pools

Because the Stage 2 forced Electricity proc enters the shared pool as a **body hit**:
1. Breaking temporarily pulls an existing head-anchored Electricity pool down to `L = 1.0` (earlier head seeds stay intact).
2. Landing **1 ordinary headshot Electricity proc after the break** flips the entire pool back to `L = 1 + Headshot%` — **amplifying even the massive Shield/Overguard-derived Magnetic break seed by your headshot bonus**.

> [!BUILD]
> To maximize Magnetic break damage against Steel Path Eximus Overguard: break with a **`W = 0.0` or `W = 0.2`** weapon carrying **`+Status Damage` (`S²`)** and **`+Electricity%`** (never stack `+Magnetic%` expecting bigger breaks), then land one headshot Electricity proc if you run Deadhead.

---

## 5. Worked Calculation Examples

#### Step-by-Step Overguard Break: Laetum (W=0.5) from Naked to S² + Faction + Post-Break Head Pull

**Target**: Lv50 SP Corrupted Heavy Gunner Eximus (armor-stripped, max Overguard **`103,623`**, `V=1, A=2`) at **10 Magnetic stacks**.
**Breaking Weapon**: **[Laetum](https://wfsim.app/weapons/Laetum)** (`W = 0.5`, `+80%` headshot, `+200%` Magnetic).

1. **Raw source**: `Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **Weakness norm**: `5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **Layer-by-layer progression**:
   * **Naked** (no Elec, no S, no Faction): Stage 1 **`6,908`** · Stage 2 tick **`3,454`** (6 ticks = `20,724`; `+200%` Magnetic & `+80%` headshot have 0 effect here).
   * **`+165%` Electricity**: Stage 1 still **`6,908`** · Stage 2 tick `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**.
   * **Add `+90%` Status Damage (`S = 1.9`)**: Stage 1 **`13,126`** (`1× S`) · Stage 2 tick **`33,044`** (`1.9² = 3.61×` over `9,153`).
   * **Add `+55%` Faction (`F = 1.55`)**: Stage 1 **`20,345`** · Stage 2 tick **`79,387`** (`F²`).
   * **With `900` Armor** (`51.96%` DR, `× 0.4804`): Stage 1 **`9,774`** · Stage 2 tick **`38,138`**.
   * **Armor-stripped + 1 post-break headshot Electricity proc (`L = 1.8`)**: Break seed alone jumps to **`142,897`/tick**.


#### All 5 W Tiers Breaking the Same Lv100 SP Crewman Shield (Max Shield 19,157 · 10 Stacks · Q = 957.85)

| Breaking Weapon Tier | Norm `Q÷(1+W)` | Naked Stage 1 | Naked Elec Tick | `+165% Elec +90% S`: Stage 1 | `+165% Elec +90% S`: Tick (`S²`) | Ratio vs. `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**: **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)** / **[Glaive Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**: **[Torid](https://wfsim.app/weapons/Torid)** / **[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**: **[Vectis Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**: **[Laetum](https://wfsim.app/weapons/Laetum)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**: **[Lanka](https://wfsim.app/weapons/Lanka)** / **[Rubico Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[Nataruk](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

Cross-level & 1-stack spot checks: **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)** (`W = 0`, 10 stacks) ticks `806` at Lv80 (`16,128` shield), `661` with `-18%` Shield Disruption (`13,225`), `958` at Lv100 (`19,157`), and `1,097` at Lv120 (`21,948`). At 1 stack on a `14,789`-shield Crewman (`Q = 73.95`), **[Gammacor](https://wfsim.app/weapons/Gammacor)** (`W = 0`) ticks **`74`** vs **[Lanka](https://wfsim.app/weapons/Lanka)** (`W = 1.0`) **`37`** (and `92` vs `46` on an `18,486`-shield Elite Crewman).


#### Comparing Target Classes (Humanoid vs. Demolisher Devourer vs. Babau/Acolyte · 100k Pool · 900 Armor)

**Setup**: `100,000` Shield/Overguard, 10 Magnetic stacks (`Q = 5,000`), `+165%` Elec, `+90%` Status Damage (`S = 1.9`), `+55%` Faction (`1.55`), `+80%` Headshot (`L = 1.8`), `900` Armor (`× 0.4804`).

| Target Class `(V, A)` | Weapon `W` | Norm | Stage 1 (Post-Armor) | Stage 2 Body Tick | Post-Break Head Pull (`L=1.8`) |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Standard Humanoid** (`V=1.0, A=2.0`) | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| Same | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| Same | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **Demolisher Devourer** (`V=0.05, A=2.0`) | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Techrot Babau / Acolytes** (`1.0 × Q`) | Any `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 6. Quick-Reference Comparison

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

## 7. Common Myths vs. Reality

> [!MYTH]
> **Myth**: Magnetic break always deals 3%/stack of max Shield/Overguard, identically across all weapons.
> **Reality**: Base coefficient is **0.5%/stack**, divided by `1 + max(W, 0) × V` and multiplied by target factor `A`. On humanoids (`2 ÷ (1 + W)`), **`W = 0` weapons (all melee, [Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)) deal 2×** the break damage of **`W = 1.0` weapons ([Lanka](https://wfsim.app/weapons/Lanka), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime))**.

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

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Aegrit](https://wfsim.app/weapons/Aegrit), [Afentis](https://wfsim.app/weapons/Afentis), [Afentis Prime](https://wfsim.app/weapons/Afentis_Prime), [Amprex](https://wfsim.app/weapons/Amprex), [Angstrum](https://wfsim.app/weapons/Angstrum), [Arca Plasmor](https://wfsim.app/weapons/Arca_Plasmor), [Artemis Bow](https://wfsim.app/weapons/Artemis_Bow), [Atomos](https://wfsim.app/weapons/Atomos), [Balefire Charger](https://wfsim.app/weapons/Balefire_Charger), [Cantare](https://wfsim.app/weapons/Cantare), [Carmine Penta](https://wfsim.app/weapons/Carmine_Penta), [Castanas](https://wfsim.app/weapons/Castanas), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Coda Pox](https://wfsim.app/weapons/Coda_Pox), [Corecracker](https://wfsim.app/weapons/Corecracker), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Deconstructor](https://wfsim.app/weapons/Deconstructor), [Deconstructor Prime](https://wfsim.app/weapons/Deconstructor_Prime), [Desert Wind](https://wfsim.app/weapons/Desert_Wind), [Dex Pixia](https://wfsim.app/weapons/Dex_Pixia), [Diwata](https://wfsim.app/weapons/Diwata), [Embolist](https://wfsim.app/weapons/Embolist), [Exalted Blade](https://wfsim.app/weapons/Exalted_Blade), [Exergis](https://wfsim.app/weapons/Exergis), [Gammacor](https://wfsim.app/weapons/Gammacor), [Garuda Prime Talons](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garuda Talons](https://wfsim.app/weapons/Garuda_Talons), [Glory](https://wfsim.app/weapons/Glory), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Ignis](https://wfsim.app/weapons/Ignis), [Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith), [Iron Staff](https://wfsim.app/weapons/Iron_Staff), [Javlok](https://wfsim.app/weapons/Javlok), [Kompressa](https://wfsim.app/weapons/Kompressa), [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime), [Kulstar](https://wfsim.app/weapons/Kulstar), [Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor), [Kuva Ogris](https://wfsim.app/weapons/Kuva_Ogris), [Kuva Seer](https://wfsim.app/weapons/Kuva_Seer), [Kuva Tonkor](https://wfsim.app/weapons/Kuva_Tonkor), [Landslide Fists](https://wfsim.app/weapons/Landslide_Fists), [Lizzie](https://wfsim.app/weapons/Lizzie), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Noctua](https://wfsim.app/weapons/Noctua), [Nukor](https://wfsim.app/weapons/Nukor), [Ogris](https://wfsim.app/weapons/Ogris), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Penta](https://wfsim.app/weapons/Penta), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Pox](https://wfsim.app/weapons/Pox), [Prisma Angstrum](https://wfsim.app/weapons/Prisma_Angstrum), [Purgator 1](https://wfsim.app/weapons/Purgator_1), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Regulators](https://wfsim.app/weapons/Regulators), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sancti Castanas](https://wfsim.app/weapons/Sancti_Castanas), [Scourge](https://wfsim.app/weapons/Scourge), [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime), [Scyotid](https://wfsim.app/weapons/Scyotid), [Secura Penta](https://wfsim.app/weapons/Secura_Penta), [Seer](https://wfsim.app/weapons/Seer), [Shadow Claws](https://wfsim.app/weapons/Shadow_Claws), [Shadow Clones](https://wfsim.app/weapons/Shadow_Clones), [Shattered Lash](https://wfsim.app/weapons/Shattered_Lash), [Simulor](https://wfsim.app/weapons/Simulor), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Spectra](https://wfsim.app/weapons/Spectra), [Spectra Vandal](https://wfsim.app/weapons/Spectra_Vandal), [Stahlta](https://wfsim.app/weapons/Stahlta), [Staticor](https://wfsim.app/weapons/Staticor), [Stug](https://wfsim.app/weapons/Stug), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor), [Synoid Simulor](https://wfsim.app/weapons/Synoid_Simulor), [Talons](https://wfsim.app/weapons/Talons), [Tenet Arca Plasmor](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [Tenet Envoy](https://wfsim.app/weapons/Tenet_Envoy), [Tonkor](https://wfsim.app/weapons/Tonkor), [Valkyr Talons](https://wfsim.app/weapons/Valkyr_Talons), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [Whipclaw](https://wfsim.app/weapons/Whipclaw)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[Aeolak](https://wfsim.app/weapons/Aeolak), [Afuris](https://wfsim.app/weapons/Afuris), [Afuris Prime](https://wfsim.app/weapons/Afuris_Prime), [Akbronco](https://wfsim.app/weapons/Akbronco), [Akbronco Prime](https://wfsim.app/weapons/Akbronco_Prime), [Akjagara](https://wfsim.app/weapons/Akjagara), [Akjagara Prime](https://wfsim.app/weapons/Akjagara_Prime), [Aksomati](https://wfsim.app/weapons/Aksomati), [Aksomati Prime](https://wfsim.app/weapons/Aksomati_Prime), [Akstiletto](https://wfsim.app/weapons/Akstiletto), [Akstiletto Prime](https://wfsim.app/weapons/Akstiletto_Prime), [Akzani](https://wfsim.app/weapons/Akzani), [Alternox](https://wfsim.app/weapons/Alternox), [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime), [Arbucep](https://wfsim.app/weapons/Arbucep), [Argonak](https://wfsim.app/weapons/Argonak), [Artax](https://wfsim.app/weapons/Artax), [Astilla](https://wfsim.app/weapons/Astilla), [Astilla Prime](https://wfsim.app/weapons/Astilla_Prime), [AX-52](https://wfsim.app/weapons/AX-52), [Azima](https://wfsim.app/weapons/Azima), [Basmu](https://wfsim.app/weapons/Basmu), [Battacor](https://wfsim.app/weapons/Battacor), [Baza](https://wfsim.app/weapons/Baza), [Baza Prime](https://wfsim.app/weapons/Baza_Prime), [Boar](https://wfsim.app/weapons/Boar), [Boar Prime](https://wfsim.app/weapons/Boar_Prime), [Boltor](https://wfsim.app/weapons/Boltor), [Boltor Prime](https://wfsim.app/weapons/Boltor_Prime), [Brakk](https://wfsim.app/weapons/Brakk), [Braton](https://wfsim.app/weapons/Braton), [Braton Prime](https://wfsim.app/weapons/Braton_Prime), [Braton Vandal](https://wfsim.app/weapons/Braton_Vandal), [Bronco](https://wfsim.app/weapons/Bronco), [Bronco Prime](https://wfsim.app/weapons/Bronco_Prime), [Bubonico](https://wfsim.app/weapons/Bubonico), [Burst Laser](https://wfsim.app/weapons/Burst_Laser), [Burst Laser Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [Buzlok](https://wfsim.app/weapons/Buzlok), [Cedo](https://wfsim.app/weapons/Cedo), [Cedo Prime](https://wfsim.app/weapons/Cedo_Prime), [Cestra](https://wfsim.app/weapons/Cestra), [Coda Bassocyst](https://wfsim.app/weapons/Coda_Bassocyst), [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico), [Coda Hema](https://wfsim.app/weapons/Coda_Hema), [Coda Sporothrix](https://wfsim.app/weapons/Coda_Sporothrix), [Coda Synapse](https://wfsim.app/weapons/Coda_Synapse), [Convectrix](https://wfsim.app/weapons/Convectrix), [Corinth](https://wfsim.app/weapons/Corinth), [Corinth Prime](https://wfsim.app/weapons/Corinth_Prime), [Cortege](https://wfsim.app/weapons/Cortege), [Corvas](https://wfsim.app/weapons/Corvas), [Corvas Prime](https://wfsim.app/weapons/Corvas_Prime), [Cryotra](https://wfsim.app/weapons/Cryotra), [Cyanex](https://wfsim.app/weapons/Cyanex), [Cycron](https://wfsim.app/weapons/Cycron), [Dera](https://wfsim.app/weapons/Dera), [Dera Vandal](https://wfsim.app/weapons/Dera_Vandal), [Deth Machine Rifle](https://wfsim.app/weapons/Deth_Machine_Rifle), [Deth Machine Rifle Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [Detron](https://wfsim.app/weapons/Detron), [Dex Furis](https://wfsim.app/weapons/Dex_Furis), [Drakgoon](https://wfsim.app/weapons/Drakgoon), [Dual Cestra](https://wfsim.app/weapons/Dual_Cestra), [Dual Coda Torxica](https://wfsim.app/weapons/Dual_Coda_Torxica), [Dual Decurion](https://wfsim.app/weapons/Dual_Decurion), [Dual Toxocyst](https://wfsim.app/weapons/Dual_Toxocyst), [EFV-5 Jupiter](https://wfsim.app/weapons/EFV-5_Jupiter), [Enkaus](https://wfsim.app/weapons/Enkaus), [Epitaph](https://wfsim.app/weapons/Epitaph), [Epitaph Prime](https://wfsim.app/weapons/Epitaph_Prime), [Euphona Prime](https://wfsim.app/weapons/Euphona_Prime), [Felarx](https://wfsim.app/weapons/Felarx), [Fluctus](https://wfsim.app/weapons/Fluctus), [Flux Rifle](https://wfsim.app/weapons/Flux_Rifle), [Fulmin](https://wfsim.app/weapons/Fulmin), [Fulmin Prime](https://wfsim.app/weapons/Fulmin_Prime), [Furis](https://wfsim.app/weapons/Furis), [Glaxion](https://wfsim.app/weapons/Glaxion), [Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal), [Gorgon](https://wfsim.app/weapons/Gorgon), [Gorgon Wraith](https://wfsim.app/weapons/Gorgon_Wraith), [Gotva Prime](https://wfsim.app/weapons/Gotva_Prime), [Grakata](https://wfsim.app/weapons/Grakata), [Grattler](https://wfsim.app/weapons/Grattler), [Harpak](https://wfsim.app/weapons/Harpak), [Hek](https://wfsim.app/weapons/Hek), [Helstrum](https://wfsim.app/weapons/Helstrum), [Hema](https://wfsim.app/weapons/Hema), [Higasa](https://wfsim.app/weapons/Higasa), [Hind](https://wfsim.app/weapons/Hind), [Hystrix](https://wfsim.app/weapons/Hystrix), [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime), [Imperator](https://wfsim.app/weapons/Imperator), [Imperator Vandal](https://wfsim.app/weapons/Imperator_Vandal), [Karak](https://wfsim.app/weapons/Karak), [Karak Wraith](https://wfsim.app/weapons/Karak_Wraith), [Kohm](https://wfsim.app/weapons/Kohm), [Kohmak](https://wfsim.app/weapons/Kohmak), [Komorex](https://wfsim.app/weapons/Komorex), [Kuva Ayanga](https://wfsim.app/weapons/Kuva_Ayanga), [Kuva Brakk](https://wfsim.app/weapons/Kuva_Brakk), [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma), [Kuva Chakkhurr](https://wfsim.app/weapons/Kuva_Chakkhurr), [Kuva Drakgoon](https://wfsim.app/weapons/Kuva_Drakgoon), [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler), [Kuva Hek](https://wfsim.app/weapons/Kuva_Hek), [Kuva Hind](https://wfsim.app/weapons/Kuva_Hind), [Kuva Karak](https://wfsim.app/weapons/Kuva_Karak), [Kuva Kohm](https://wfsim.app/weapons/Kuva_Kohm), [Kuva Quartakk](https://wfsim.app/weapons/Kuva_Quartakk), [Kuva Sobek](https://wfsim.app/weapons/Kuva_Sobek), [Kuva Twin Stubbas](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [Kuva Zarr](https://wfsim.app/weapons/Kuva_Zarr), [Larkspur](https://wfsim.app/weapons/Larkspur), [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime), [Laser Rifle](https://wfsim.app/weapons/Laser_Rifle), [Mandonel](https://wfsim.app/weapons/Mandonel), [Mara Detron](https://wfsim.app/weapons/Mara_Detron), [MK1-Braton](https://wfsim.app/weapons/MK1-Braton), [MK1-Furis](https://wfsim.app/weapons/MK1-Furis), [MK1-Strun](https://wfsim.app/weapons/MK1-Strun), [Morgha](https://wfsim.app/weapons/Morgha), [Multron](https://wfsim.app/weapons/Multron), [Mutalist Quanta](https://wfsim.app/weapons/Mutalist_Quanta), [Nagantaka](https://wfsim.app/weapons/Nagantaka), [Nagantaka Prime](https://wfsim.app/weapons/Nagantaka_Prime), [Ocucor](https://wfsim.app/weapons/Ocucor), [Panthera](https://wfsim.app/weapons/Panthera), [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime), [Paracyst](https://wfsim.app/weapons/Paracyst), [Phaedra](https://wfsim.app/weapons/Phaedra), [Phage](https://wfsim.app/weapons/Phage), [Phantasma](https://wfsim.app/weapons/Phantasma), [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime), [Prime Laser Rifle](https://wfsim.app/weapons/Prime_Laser_Rifle), [Prisma Burst Laser](https://wfsim.app/weapons/Prisma_Burst_Laser), [Prisma Dual Decurions](https://wfsim.app/weapons/Prisma_Dual_Decurions), [Prisma Gorgon](https://wfsim.app/weapons/Prisma_Gorgon), [Prisma Grakata](https://wfsim.app/weapons/Prisma_Grakata), [Prisma Tetra](https://wfsim.app/weapons/Prisma_Tetra), [Prisma Twin Gremlins](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [Pyrana](https://wfsim.app/weapons/Pyrana), [Pyrana Prime](https://wfsim.app/weapons/Pyrana_Prime), [Quanta](https://wfsim.app/weapons/Quanta), [Quanta Vandal](https://wfsim.app/weapons/Quanta_Vandal), [Quartakk](https://wfsim.app/weapons/Quartakk), [Quatz](https://wfsim.app/weapons/Quatz), [Rauta](https://wfsim.app/weapons/Rauta), [Rauta Prime](https://wfsim.app/weapons/Rauta_Prime), [Reconifex](https://wfsim.app/weapons/Reconifex), [Sagek Prime](https://wfsim.app/weapons/Sagek_Prime), [Sancti Tigris](https://wfsim.app/weapons/Sancti_Tigris), [Secura Dual Cestra](https://wfsim.app/weapons/Secura_Dual_Cestra), [Shedu](https://wfsim.app/weapons/Shedu), [Sobek](https://wfsim.app/weapons/Sobek), [Soma](https://wfsim.app/weapons/Soma), [Soma Prime](https://wfsim.app/weapons/Soma_Prime), [Sonicor](https://wfsim.app/weapons/Sonicor), [Sporothrix](https://wfsim.app/weapons/Sporothrix), [Stinger](https://wfsim.app/weapons/Stinger), [Stradavar](https://wfsim.app/weapons/Stradavar), [Stradavar Prime](https://wfsim.app/weapons/Stradavar_Prime), [Strun](https://wfsim.app/weapons/Strun), [Strun Prime](https://wfsim.app/weapons/Strun_Prime), [Strun Wraith](https://wfsim.app/weapons/Strun_Wraith), [Stubba](https://wfsim.app/weapons/Stubba), [Supra](https://wfsim.app/weapons/Supra), [Supra Vandal](https://wfsim.app/weapons/Supra_Vandal), [Sweeper](https://wfsim.app/weapons/Sweeper), [Sweeper Prime](https://wfsim.app/weapons/Sweeper_Prime), [Synapse](https://wfsim.app/weapons/Synapse), [Tazicor](https://wfsim.app/weapons/Tazicor), [Telos Boltor](https://wfsim.app/weapons/Telos_Boltor), [Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron), [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron), [Tenet Diplos](https://wfsim.app/weapons/Tenet_Diplos), [Tenet Flux Rifle](https://wfsim.app/weapons/Tenet_Flux_Rifle), [Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion), [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta), [Tenet Spirex](https://wfsim.app/weapons/Tenet_Spirex), [Tenet Tetra](https://wfsim.app/weapons/Tenet_Tetra), [Tenora](https://wfsim.app/weapons/Tenora), [Tenora Prime](https://wfsim.app/weapons/Tenora_Prime), [Tetra](https://wfsim.app/weapons/Tetra), [Tigris](https://wfsim.app/weapons/Tigris), [Tigris Prime](https://wfsim.app/weapons/Tigris_Prime), [Torid](https://wfsim.app/weapons/Torid), [Trumna](https://wfsim.app/weapons/Trumna), [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime), [Twin Grakatas](https://wfsim.app/weapons/Twin_Grakatas), [Twin Gremlins](https://wfsim.app/weapons/Twin_Gremlins), [Twin Kohmak](https://wfsim.app/weapons/Twin_Kohmak), [Twin Rogga](https://wfsim.app/weapons/Twin_Rogga), [Twin Vipers](https://wfsim.app/weapons/Twin_Vipers), [Twin Vipers Wraith](https://wfsim.app/weapons/Twin_Vipers_Wraith), [Vadarya Prime](https://wfsim.app/weapons/Vadarya_Prime), [Vaykor Hek](https://wfsim.app/weapons/Vaykor_Hek), [Velocitus](https://wfsim.app/weapons/Velocitus), [Velox](https://wfsim.app/weapons/Velox), [Velox Prime](https://wfsim.app/weapons/Velox_Prime), [Verglas](https://wfsim.app/weapons/Verglas), [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime), [Vesper 77](https://wfsim.app/weapons/Vesper_77), [Vinquibus](https://wfsim.app/weapons/vinquibus), [Viper](https://wfsim.app/weapons/Viper), [Viper Wraith](https://wfsim.app/weapons/Viper_Wraith), [Vondar](https://wfsim.app/weapons/Vondar), [Vulklok](https://wfsim.app/weapons/Vulklok), [Zarr](https://wfsim.app/weapons/Zarr), [Zenith](https://wfsim.app/weapons/Zenith), [Zhuge](https://wfsim.app/weapons/Zhuge), [Zhuge Prime](https://wfsim.app/weapons/Zhuge_Prime), [Zymos](https://wfsim.app/weapons/Zymos)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[Snipetron](https://wfsim.app/weapons/Snipetron), [Snipetron Vandal](https://wfsim.app/weapons/Snipetron_Vandal), [Vectis](https://wfsim.app/weapons/Vectis), [Vectis Prime](https://wfsim.app/weapons/Vectis_Prime), [Vulkar](https://wfsim.app/weapons/Vulkar), [Vulkar Wraith](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[Acrid](https://wfsim.app/weapons/Acrid), [Akbolto](https://wfsim.app/weapons/Akbolto), [Akbolto Prime](https://wfsim.app/weapons/Akbolto_Prime), [Aklato](https://wfsim.app/weapons/Aklato), [Aklex](https://wfsim.app/weapons/Aklex), [Aklex Prime](https://wfsim.app/weapons/Aklex_Prime), [Akmagnus](https://wfsim.app/weapons/Akmagnus), [Akmagnus Prime](https://wfsim.app/weapons/Akmagnus_Prime), [Aksondol](https://wfsim.app/weapons/Aksondol), [Akvasto](https://wfsim.app/weapons/Akvasto), [Akvasto Prime](https://wfsim.app/weapons/Akvasto_Prime), [Ambassador](https://wfsim.app/weapons/Ambassador), [Arca Scisco](https://wfsim.app/weapons/Arca_Scisco), [Athodai](https://wfsim.app/weapons/Athodai), [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime), [Attica](https://wfsim.app/weapons/Attica), [Ballistica](https://wfsim.app/weapons/Ballistica), [Ballistica Prime](https://wfsim.app/weapons/Ballistica_Prime), [Bolto](https://wfsim.app/weapons/Bolto), [Burston](https://wfsim.app/weapons/Burston), [Burston Prime](https://wfsim.app/weapons/Burston_Prime), [Catabolyst](https://wfsim.app/weapons/Catabolyst), [Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst), [Coda Tysis](https://wfsim.app/weapons/Coda_Tysis), [Cyngas](https://wfsim.app/weapons/Cyngas), [Despair](https://wfsim.app/weapons/Despair), [Dex Sybaris](https://wfsim.app/weapons/Dex_Sybaris), [EFV-8 Mars](https://wfsim.app/weapons/EFV-8_Mars), [Ferrox](https://wfsim.app/weapons/Ferrox), [Fusilai](https://wfsim.app/weapons/Fusilai), [Grimoire](https://wfsim.app/weapons/Grimoire), [Grinlok](https://wfsim.app/weapons/Grinlok), [Haalvu](https://wfsim.app/weapons/Haalvu), [Hikou](https://wfsim.app/weapons/Hikou), [Hikou Prime](https://wfsim.app/weapons/Hikou_Prime), [Knell](https://wfsim.app/weapons/Knell), [Knell Prime](https://wfsim.app/weapons/Knell_Prime), [Kraken](https://wfsim.app/weapons/Kraken), [Kunai](https://wfsim.app/weapons/Kunai), [Kuva Kraken](https://wfsim.app/weapons/Kuva_Kraken), [Laetum](https://wfsim.app/weapons/Laetum), [Lato](https://wfsim.app/weapons/Lato), [Lato Prime](https://wfsim.app/weapons/Lato_Prime), [Lato Vandal](https://wfsim.app/weapons/Lato_Vandal), [Latron](https://wfsim.app/weapons/Latron), [Latron Prime](https://wfsim.app/weapons/Latron_Prime), [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith), [Lenz](https://wfsim.app/weapons/Lenz), [Lex](https://wfsim.app/weapons/Lex), [Lex Prime](https://wfsim.app/weapons/Lex_Prime), [Magnus](https://wfsim.app/weapons/Magnus), [Magnus Prime](https://wfsim.app/weapons/Magnus_Prime), [Marelok](https://wfsim.app/weapons/Marelok), [Mausolon](https://wfsim.app/weapons/Mausolon), [MK1-Kunai](https://wfsim.app/weapons/MK1-Kunai), [Onos](https://wfsim.app/weapons/Onos), [Pandero](https://wfsim.app/weapons/Pandero), [Pandero Prime](https://wfsim.app/weapons/Pandero_Prime), [Phenmor](https://wfsim.app/weapons/Phenmor), [Plinx](https://wfsim.app/weapons/Plinx), [Prisma Grinlok](https://wfsim.app/weapons/Prisma_Grinlok), [Prisma Lenz](https://wfsim.app/weapons/Prisma_Lenz), [Quellor](https://wfsim.app/weapons/Quellor), [Rakta Ballistica](https://wfsim.app/weapons/Rakta_Ballistica), [Riot-848](https://wfsim.app/weapons/Riot-848), [Sepulcrum](https://wfsim.app/weapons/Sepulcrum), [Sicarus](https://wfsim.app/weapons/Sicarus), [Sicarus Prime](https://wfsim.app/weapons/Sicarus_Prime), [Spira](https://wfsim.app/weapons/Spira), [Spira Prime](https://wfsim.app/weapons/Spira_Prime), [Steflos](https://wfsim.app/weapons/Steflos), [Steflos Prime](https://wfsim.app/weapons/Steflos_Prime), [Sybaris](https://wfsim.app/weapons/Sybaris), [Sybaris Prime](https://wfsim.app/weapons/Sybaris_Prime), [Telos Akbolto](https://wfsim.app/weapons/Telos_Akbolto), [Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox), [Tenet Plinx](https://wfsim.app/weapons/Tenet_Plinx), [Thornbak](https://wfsim.app/weapons/Thornbak), [Tiberon](https://wfsim.app/weapons/Tiberon), [Tiberon Prime](https://wfsim.app/weapons/Tiberon_Prime), [Tysis](https://wfsim.app/weapons/Tysis), [Vasto](https://wfsim.app/weapons/Vasto), [Vasto Prime](https://wfsim.app/weapons/Vasto_Prime), [Vaykor Marelok](https://wfsim.app/weapons/Vaykor_Marelok), [Veldt](https://wfsim.app/weapons/Veldt), [Zakti](https://wfsim.app/weapons/Zakti), [Zakti Prime](https://wfsim.app/weapons/Zakti_Prime), [Zylok](https://wfsim.app/weapons/Zylok), [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[Acceltra](https://wfsim.app/weapons/Acceltra), [Acceltra Prime](https://wfsim.app/weapons/Acceltra_Prime), [Akarius](https://wfsim.app/weapons/Akarius), [Akarius Prime](https://wfsim.app/weapons/Akarius_Prime), [Cernos](https://wfsim.app/weapons/Cernos), [Cernos Prime](https://wfsim.app/weapons/Cernos_Prime), [Cinta](https://wfsim.app/weapons/Cinta), [Daikyu](https://wfsim.app/weapons/Daikyu), [Daikyu Prime](https://wfsim.app/weapons/Daikyu_Prime), [Dread](https://wfsim.app/weapons/Dread), [Evensong](https://wfsim.app/weapons/Evensong), [Lanka](https://wfsim.app/weapons/Lanka), [Miter](https://wfsim.app/weapons/Miter), [MK1-Paris](https://wfsim.app/weapons/MK1-Paris), [Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos), [Nunchasa](https://wfsim.app/weapons/Nunchasa), [Opticor](https://wfsim.app/weapons/Opticor), [Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal), [Paris](https://wfsim.app/weapons/Paris), [Paris Prime](https://wfsim.app/weapons/Paris_Prime), [Perigale](https://wfsim.app/weapons/Perigale), [Perigale Prime](https://wfsim.app/weapons/Perigale_Prime), [Proboscis Cernos](https://wfsim.app/weapons/Proboscis_Cernos), [Rakta Cernos](https://wfsim.app/weapons/Rakta_Cernos), [Rubico](https://wfsim.app/weapons/Rubico), [Rubico Prime](https://wfsim.app/weapons/Rubico_Prime), [Vulcax](https://wfsim.app/weapons/Vulcax)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[Neutralizer](https://wfsim.app/weapons/Neutralizer)

