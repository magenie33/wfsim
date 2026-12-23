# Special Multishot & Asymmetric Projectiles

:::infobox
Core Rule | Ordinary multishot adds identical instances (`M×`); **6 special classes** alter per-pellet stats, convert multishot into damage, or ignore it
Asymmetric Projectiles | **`MultiShotProjectileType`** swaps pellets `#2+` (or `#11+` on **Tenet Detron**) to a different projectile asset on **4 weapons / 5 forms**
Biggest Trap | **Latron Prime** Incarnon pellets `#2+` drop from `140` radial (`44%/3.4×`) to base **Latron** `80` (`32%/3.0×`) — **Latron Wraith** never drops
Multishot → Damage | **Arbucep** & **Vondar** never spawn extra projectiles; multishot multiplies damage (`M ÷ 6`) linearly into direct, AoE & DoT base (no extra status rolls)
No-Multishot AoE | **17 hitscan AoE forms** (**Braton** / **Burston** / **Zylok** Incarnon, **Trumna**, **Opticor**) fire **1 explosion per pull** regardless of multishot
Runtime Law | Multishot rides each round: a lethal first pellet swallows the rest; **Punch Through** re-rolls multishot per body; Blast drops overflow past 10 stacks
:::

> [!TLDR] At a Glance — 5 Rules That Change How You Mod Multishot
> * **Latron Prime Incarnon's multishot projectiles downgrade to base non-Prime Latron**: Pellet `#1` fires the Prime wave (`140` radial, `44%` CC, `3.4×` CD, `30%` SC), while **every additional multishot projectile (`#2+`) swaps to base Latron stats** (`80` radial, `32%` CC, `3.0×` CD, `24%` SC — only **`38.1%`** of Pellet `#1`'s modded crit radial output). **Latron Wraith** Incarnon has no multishot downgrade and overtakes **Latron Prime** above `M = 1.37` total (`M = 1.58` radial) on crit builds.
> * **Tenet Detron flips sign depending on crit vs. raw builds**: Its 10 base pellets deal `26` Radiation (`18%` CC, `2.0×` CD, `26–52 m` falloff), while every mod-added pellet (`#11+`) switches to base **Detron** (`40` Radiation, `4%` CC, `1.5×` CD, `13–26 m` falloff). Primary fire gains **super-linear `+23%` raw damage** without crit mods, yet loses **`-20.6%`** on crit builds at `+290%` multishot — whereas **Mag Burst alt-fire has no override** and keeps `18% / 2.0×` on every pellet.
> * **Kuva Grattler in Archwing gets super-linear multishot (`+48.8%` per extra shell)**: Pellet `#1` fires `50 + 155 = 205` (`27% / 2.1×`), while pellets `#2+` fire `100 + 205 = 305` (`25% / 2.0×`) — so **Primed Dual Rounds** (`+110%`) delivers **`2.58×`** damage instead of `2.10×`. Base **Grattler** in Archwing suffers the exact opposite (`535 → 305`, `-43.0%`).
> * **Hitscan AoE explosions ignore multishot (Arsenal UI lies)**: Across **17 hitscan AoE forms** — including **Braton Prime**, **Burston Prime**, and **Zylok Prime** Incarnon, **Trumna Prime**, and **Opticor Vandal** — the Arsenal multiplies explosion damage by multishot, yet in-game each trigger pull fires **exactly 1 explosion**. At `M = 3.3`, **Zylok Prime** Incarnon gains only **`1.96×`** total damage (`-40.7%` loss).
> * **Arbucep & Vondar turn multishot into a continuous damage multiplier (zero extra status rolls)**: Neither adds a 7th projectile; multishot multiplies direct, explosion, and DoT `Modded Base` by `M ÷ 6` deterministically (no fractional roll variance), without multiplying status proc frequency.

## Key Formulas {#key-formulas}

| Special Class | Effective Scaling Formula | Scope & Exceptions |
| --- | --- | --- |
| **Asymmetric `MultiShotProjectileType`** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **4 weapons / 5 forms** (**Latron Prime** Incarnon, **Tenet Detron** primary, **Kuva Grattler** Atmo/AW, **Grattler** AW); **23** other weapons use VFX-only clones with identical stats |
| **Multishot → Damage** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **Arbucep** (`B = 6`), **Vondar** primary & alt (`B = 6`); fixed continuous factor reaches DoT base, never rolls extra procs |
| **Hitscan AoE (`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **17 hitscan AoE forms** (**Braton/Burston/Zylok** Incarnon, **Trumna**, **Opticor**, **Ambassador**, **Battacor**) + **5** thrown/alt attacks |
| **Unscaled Center Beam** | `Beams = 1 + (B - 1) × (1 + MS)` | **Phantasma / Phantasma Prime** (`B = 6`), **Phage** (`B = 7`); center beam stays `1×` |
| **Deployed Single Orb** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | **Grimoire** alt-fire: always 1 orb; multishot buys chained bodies per pulse (`100%` damage/hop) |
| **Merged Beam DoT** | `Direct × M` · `Status × M` → **`DoT × M²`** (sphere edge `1×`) | All continuous beams (see [Beam Weapons](/mechanics/beam-weapons)); **31** terminal spheres stay `1×` |

---

## 1. Ordinary Multishot vs. 6 Special Classes {#overview}

On an ordinary gun with base multishot `B` and modded multishot `M = B × (1 + MS)`:
* Each trigger pull draws `floor(M)` guaranteed projectiles plus a `fract(M)` chance for one more (so `M = 2.3` rolls `2` projectiles `70%` of the time and `3` projectiles `30%` of the time).
* Every projectile carries **identical damage, crit chance, crit multiplier, status chance, falloff, and radial blast**.

In the Evolution Engine, however, **six distinct mechanical classes break uniform `M×` scaling**:

:::diagram multishot-split

| Class | Engine Rule | Direct Hit | Explosion / Spread | Status Frequency | Headline Weapons |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · Asymmetric Projectiles** | `MultiShotProjectileType` on pellets `> B` | Own vs. MS asset | Own vs. MS asset | Own vs. MS `SC` | **Latron Prime** (Incarnon), **Tenet Detron**, **Kuva Grattler**, **Grattler** |
| **2 · Multishot → Damage** | Fixed `M ÷ B` damage factor (`B` shots) | Linear `M` (zero RNG) | Linear `M` (reaches DoT) | **`1×` (unscaled)** | **Arbucep**, **Vondar** |
| **3 · No-Multishot AoE** | `takes_multishot: false` on radial / attack | Scales `M×` | **Fixed `1×` / pull** | Direct `M×`, AoE `1×` | **Braton / Burston / Zylok** Incarnon, **Trumna**, **Opticor**, **Ferrox** |
| **4 · Unscaled Center Beam** | `1 + (B - 1) × (1 + MS)` | Slightly sub-linear | — | Scales with beams (`M²` DoT) | **Phantasma / Prime**, **Phage** |
| **5 · Single Orb / Blob Cap** | `1` orb buys chain / cap discards overflow | `1` entity | `floor(3 × M)` chains / cap | Per-chain / capped | **Grimoire** alt, **Stug / Incarnon** |
| **6 · Merged Beam & Sphere** | Same-target merge; `radius_takes_multishot: false` | `M×` (1 crit roll) | Sphere edge **`1×`** | **`M²` DoT** on direct | **Torid** Incarnon, **Ignis Wraith**, **Boar Prime** Incarnon |

---

## 2. Asymmetric Multishot Projectiles (`MultiShotProjectileType`) {#asymmetric-projectiles}

Warframe's projectile fire behavior (`LotusWeaponProjectileFireBehavior`) exposes two separate projectile fields:
* **`projectileType`**: spawned for the weapon's own `fireIterations` (`1` through `B`).
* **`MultiShotProjectileType`**: spawned for **every additional projectile created by multishot bonuses** (`B + 1` through `N`).

Why does this field exist? Across **27 player weapons**, developers created stripped-down `...MS` projectile clones to disable heavy particle trails and audio loops on extra multishot pellets. On **23 of those weapons**, the `...MS` clone mirrors the primary projectile's exact combat numbers. On **4 weapons (5 deployment forms)**, however, the `MultiShotProjectileType` points to a **different projectile asset** — typically inherited from an older non-Prime / non-Adversary parent — so extra multishot projectiles fire with **completely different damage, crit, status, or falloff stats**.

:::widget multishot-asymmetry

### Latron Prime (Incarnon Form) vs. Latron Wraith (Incarnon Form) {#latron-prime}

The sharpest trap in the entire arsenal sits on **Latron Prime** Incarnon:
* **Latron Prime** Incarnon sets `projectileType = PrimeLatronIncarnonAltFireWaveProj` and `MultiShotProjectileType = LatronIncAltFireWaveMSProj` (the **base non-Prime Latron** wave!).
* **Latron Wraith** Incarnon leaves `MultiShotProjectileType = ""`, so **every single multishot projectile keeps full Wraith stats** — and its Evolution II base damage perk is also `+12` vs. Prime's `+6`.

| Weapon & Projectile | Direct (Impact) | Radial (Punc + Heat) | Crit Chance | Crit Mult | Status Chance | Avg Modded Crit Radial (`+200%` CC / `+120%` CD) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Latron Prime** Incarnon — **Pellet `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **Latron Prime** Incarnon — **Pellets `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (**`38.1%`** of `#1`!) |
| **Latron Wraith** Incarnon — **All Pellets** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (zero drop!) |
| **Latron** Incarnon — **All Pellets** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **Flat evolutions apply to both halves**: **Riddled Target** (`+6` base damage on Prime) turns Pellet `#1` into `56 + 146` and Pellets `#2+` into `56 + 86`. **Critical Parallel** (`+24%` base CC, `+0.2×` base CD) lifts `#1` to `68% / 3.6×` and `#2+` to `56% / 3.2×`, narrowing the crit gap slightly while leaving the `140` vs. `80` radial damage gap untouched.

:::example Worked Comparison: Latron Prime vs. Latron Wraith Incarnon (+200% CC, +120% CD)
Using **Critical Delay** (`+200%` CC) and **Vital Sense** (`+120%` CD), before base-damage evolutions (`+6` Prime vs. `+12` Wraith) and before Wraith's `+10%` higher fire rate (`3.67` vs. `3.33`):

| Multishot `M` | **Latron Prime** Radial | Prime Scaling vs. `M` | **Latron Wraith** Radial | Wraith vs. Prime (Radial) | Wraith vs. Prime (Total / Shot) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (no multishot / **Primary Acuity**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Split Chamber** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` loss) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Galvanized Chamber** max) | `2,510.7` | **`1.88×`** (`-43.1%` loss) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **Per-shot crossover**: **Latron Wraith** overtakes **Latron Prime** at **`M = 1.37`** total (**`M = 1.58`** radial) — before even **Split Chamber** finishes its bonus. Counting Wraith's `3.67` vs. `3.33` fire rate and `+12` vs. `+6` Evolution II damage widens the sustained DPS lead even further.
:::

> [!BUILD]
> On **Latron Prime** Incarnon, **Galvanized Chamber** (`+230%` multishot) gives only `~2.05×` total damage instead of `3.30×` (`~1.88×` radial). If you want a **multishot + radial bounce** build, **Latron Wraith** Incarnon is strictly stronger past `M = 1.6`. If you stick with **Latron Prime**, **Primary Acuity** (which locks multishot at `1.0`, keeping `100%` of your damage on the full `44% / 3.4×` Pellet `#1`!) or tight weakpoint/armor-strip setups avoid paying the `62%` radial downgrade on pellets `#2+`.

### Tenet Detron: Primary Fire vs. Mag Burst {#tenet-detron}

**Tenet Detron** is the most dramatic **sign-flipping** multishot weapon in Warframe:
* **Primary fire** (`fireIterations = 10`) assigns `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` (base **Detron**!). Pellets **`#1–#10`** fire **Tenet Detron** stats; pellets **`#11+`** fire base **Detron** stats — **higher raw Radiation (`40` vs. `26`, `+53.8%`), drastically lower crit (`4% / 1.5×` vs. `18% / 2.0×`), and half the falloff distance (`13–26 m` vs. `26–52 m`)!**
* **Mag Burst alt-fire** sets `MultiShotProjectileType = ""` — **every single pellet keeps `26` Radiation, `18%` CC, `2.0×` CD, `10%` SC, and `26–52 m` falloff**.
* Both progenitor Valence bonuses and mods apply normally to both pellet types (a `+50%` Heat progenitor turns `#1–#10` into `39` base and `#11+` into `60` base).

| Firing Mode & Pellets | Base Radiation | Crit Chance | Crit Mult | Status | Falloff (Min Dmg) | Unmodded Avg / Pellet | Crit-Modded Avg (`+187%` CC / `+110%` CD) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Primary — Pellets `#1–#10`** (and all **Mag Burst**) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **Primary — Pellets `#11+`** (multishot) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

:::example Worked Comparison: Tenet Detron Non-Crit vs. Crit Builds (+230% and +290% Multishot)
* **Non-crit / Raw / Status build** (no crit mods):
  * At `+230%` multishot (`33` pellets = `10` own + `23` MS): Primary fire averages `10 × 30.68 + 23 × 40.80 =` **`1,245.2`** (`4.06×` of base — **`+23.0%` higher** than Mag Burst's `1,012.4` per round!).
* **Crit build** (**Primed Pistol Gambit** `+187%` + **Primed Target Cracker** `+110%`):
  * At `+290%` multishot (**Galvanized Diffusion** `+230%` + **Lethal Torrent** `+60%` = `39` pellets): **`29` of `39` pellets (`74.4%`) are trapped at `4%` CC / `1.5×` CD**! Primary fire averages `10 × 68.98 + 29 × 49.87 =` **`2,136.1`** (`3.10×`), trailing Mag Burst's `2,690.3` (`3.90×`) by **`-20.6%` per round** — and losing even more past `13 m` due to the shorter `13–26 m` falloff.
:::

> [!BUILD]
> Build **Tenet Detron** primary fire around **raw elemental / status / Cascadia Empowered** (and close `<13 m` range) to exploit the `40` base Radiation on pellets `#11+`; reserve **crit builds** for **Mag Burst** alt-fire (or **Pistol Acuity** if targeting weakpoints), where `100%` of pellets keep `18%` CC and `2.0×` CD.

### Kuva Grattler & Grattler (Atmosphere vs. Archwing) {#grattler-family}

Both Grattler Archguns inherit an Archwing multishot projectile (`GrattlerWavProjSpaceMS`, `100` direct + `205` Blast, `25%` CC, `2.0×` CD, `25%` SC) — producing **opposite effects** on the two variants:

| Variant & Deployment | Pellet `#1` (Direct + Blast) | Pellet `#1` Crit / Status | Pellets `#2+` (Direct + Blast) | Pellets `#2+` Crit / Status | Ratio (`#2+ ÷ #1`) | **Primed Dual Rounds** (`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Kuva Grattler** (Atmosphere) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (near-linear) |
| **Kuva Grattler** (Archwing) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**super-linear!**) | **`2.58×`** (`+22.7%` bonus!) |
| **Grattler** (Archwing) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` loss) | **`1.63×`** (`-22.5%` loss) |
| **Grattler** (Atmosphere) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *No override* | *Identical* | `1.000×` | `2.10×` (exact) |

* In **Archwing**, **Kuva Grattler**'s primary projectile was tuned down to `50 + 155`, yet its `MultiShotProjectileType` still points to `GrattlerWavProjSpaceMS` (`100 + 205`) — turning every multishot shell into a **`+43.4%` stronger** projectile!

### 23 Verified VFX-Only `MultiShotProjectileType` Weapons {#vfx-clones}

Full audit of the client weapon database confirms **23 other player weapons** declare a `MultiShotProjectileType` solely to strip trails/audio while keeping **100% identical damage, crit, status, and falloff**:
* **Primaries (15)**: **Kuva Bramma**, **Drakgoon**, **Mutalist Cernos**, **Bubonico**, **Coda Bubonico**, **Paracyst**, **Basmu**, **Shedu**, **Nataruk** (charged), **Alternox**, **Alternox Prime**, **Panthera Prime**, **Phantasma** (alt), **Phantasma Prime** (alt), **Latron** (Incarnon).
* **Secondaries (8)**: **Detron**, **Mara Detron**, **Kulstar**, **Hystrix** (all 4 quills), **Hystrix Prime** (all 4 quills), **Kompressa**, **Kompressa Prime**, **Laetum** (Incarnon).

If a weapon appears in this VFX-only group, its multishot projectiles have **zero hidden stat penalty**.

---

## 3. Multishot-to-Damage Conversion (`Arbucep` & `Vondar`) {#multishot-to-damage}

Two weapons — **Arbucep** (`B = 6`, six fixed-element missiles: Blast, Corrosive, Gas, Magnetic, Radiation, Viral) and **Vondar** (`B = 6`, both primary shotgun wave and alt-fire homing barrage) — set `multishot_adds_damage: true`:

```text
Projectiles fired = B (always 6 — never 7+)
Per-projectile damage factor = M ÷ B = 1 + MS%   (exact continuous factor, never rolled)
Direct, Explosion & DoT Modded Base × (1 + MS%)
Status Chance per missile = UNCHANGED (1×, NOT multiplied by M)
```

1. **Zero fractional RNG**: At `+110%` multishot (`M = 12.6`), an ordinary 6-pellet weapon rolls `12` (`40%`) or `13` (`60%`) pellets; **Arbucep** fires `6` missiles each multiplied by an exact **`2.10×`**.
2. **Reaches DoT seeds (`Modded Base`)**: In-game testing on **Arbucep** (`+110%` multishot, Gas weakpoint `×1.5`) confirmed the Gas missile explosion jumps from `228 × 1.5 = 342` to `228 × 2.1 × 1.5 =` **`718`**, and its Gas DoT tick jumps to `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`** (matching the full `2.1×` factor inside the DoT base).
3. **No extra status rolls or hit-count triggers**: Unlike beam weapons (whose merged tick multiplies both base damage AND status chance for `M²` DoTs), **Arbucep** and **Vondar** keep each missile's status chance fixed (`34.9%` on **Arbucep**, `11%` on **Vondar**). Multishot scales their direct damage AND DoT damage **linearly (`1 + MS%`)**, without accelerating status stacking or per-hit meter charging.

> [!BUILD]
> Multishot is still a **pure independent multiplicative damage bucket** on **Arbucep** and **Vondar** (including DoTs), so always slot it — just don't expect it to speed up **Vondar**'s 18-hit alt-fire gauge or double status stacks per pull.

---

## 4. Explosions & Attacks That Ignore Multishot (`takes_multishot: false`) {#no-multishot-aoe}

### Hitscan AoE Explosions: 1 Explosion per Trigger Pull {#hitscan-aoe}

Across **17 non-melee hitscan AoE forms**, the direct hitscan ray scales normally with multishot (`M×`), while the **radial explosion fires exactly once per trigger pull (`1×`)** — even though the in-game Arsenal tooltip falsely multiplies the radial damage by `M`:

```text
True Expected Shot = M × D_direct + 1 × D_radial
Multishot Efficiency = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| Weapon Family (17 Forms) | Direct Base | Radial Base (`1×` / pull) | Radius | Nominal `M = 3.3` | **True Scaling at `M = 3.3`** | Efficiency Loss |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Zylok Prime** (Incarnon) · **Zylok** (Incarnon) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **Braton** / **MK1** / **Prime** / **Vandal** (Incarnon) | `50`–`70` | **`50`–`70`** (`50%` share) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Burston** / **Burston Prime** (Incarnon) | `3` · `13` | **`3` · `13`** (`50%` share) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Battacor** (Charged) | `624` | **`624`** (`50%` share) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **Ambassador** (Charged) | `600` | **`800`** (`57%` share) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **Trumna** / **Trumna Prime** (Primary) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **Opticor** / **Opticor Vandal** (Charged & Quick) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **Calibrated in-game**: On **Braton Prime** Incarnon at `M = 2.5`, the shortest two-round burst produces ~`5` direct pellets yet **exactly `2` explosions** — 1 per pull, never 1 per pellet.

### Non-Scaling Thrown / Special Attacks & Beam Spheres {#non-scaling-attacks}

1. **5 whole attacks with `takes_multishot: false`**: **Ferrox** (Thrown), **Tenet Ferrox** (Thrown), **Scourge** (Thrown), **Scourge Prime** (Thrown), and **Enkaus** (Alt-fire) ignore multishot completely — multishot mods add `0%` damage to their spear throw / alt deployment.
2. **31 beam terminal spheres (`radius_takes_multishot: false`)**: On continuous beams with a terminal AoE radius — including **Torid** Incarnon (`2.3 m` sphere), **Ignis Wraith**, **Boar Prime** Incarnon, **Glaxion Vandal**, **Gaze** (Primary), and **Catabolyst** — only the directly struck target takes merged multishot `M`; bystanders hit solely by the sphere edge (and any chains originating from sphere-edge targets) remain fixed at **`1×`**. See [Beam Weapons](/mechanics/beam-weapons) for full beam rules.

> [!BUILD]
> On **Zylok Prime** Incarnon (where `58%` of base damage sits in the `1×` Heat explosion), **Pistol Acuity** (`+350%` weakpoint damage & crit chance, locking multishot at `1.0`) competes far closer with **Galvanized Diffusion** than the Arsenal implies — because multishot only multiplies the `500` direct half while leaving the `700` explosion completely untouched!

---

## 5. Non-Proportional Scaling: Center Beam, Single Orb & Blob Caps {#non-proportional}

### Unscaled Center Beam (`Phantasma` & `Phage`) {#center-beam}

Multi-beam shotguns lock their **central 1 beam** out of multishot scaling; multishot multiplies only the outer ring:

```text
Effective Beams = 1 + (B - 1) × (1 + MS%)
```

| Weapon | Base `B` (Outer + Center) | At `+120%` MS (`2.2×`) | Expected if Linear | At `+230%` MS (`3.3×`) | Expected if Linear |
| --- | :---: | :---: | :---: | :---: | :---: |
| **Phantasma** / **Phantasma Prime** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **Phage** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

Because continuous beams still merge all `12.0` or `17.5` beams into 1 tick (`M²` DoT scaling), multishot remains the strongest single stat on both weapons — just `8–12%` below naive `B × (1 + MS)`.

### Single Orb Multishot-to-Chain (`Grimoire` Alt-Fire) {#grimoire-orb}

**Grimoire**'s alternate fire always throws **exactly 1 orb** (never 2+ orbs) and detonates for **1 unscaled `200` Electricity blast (`takes_multishot: false`)** after `6 s`. Instead of spawning extra orbs, multishot scales the number of enemies struck per `1 s` pulse (including the primary orb target, at undiluted `100%` damage per hop):

```text
Targets Struck per Pulse = floor(3 × M)
```

| Multishot `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Bodies Hit / Pulse (Calibrated)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* On a **single target**, multishot adds `0%` damage to **Grimoire**'s alt-fire orb (each pulse hits that 1 enemy once); in a **crowd**, every `+1.0` multishot adds `3` extra undiluted `280` Electricity strikes + forced Electricity procs per second — and directly multiplies Tome Invocation stack generation!

### Blob Overflow Wait & Loss (`Stug` & `Stug` Incarnon) {#stug-blobs}

On **Stug** (`10`-stack cap) and **Stug** Incarnon (`5`-stack cap), multishot merges into a single attached blob on contact. If a single high-multishot pull exceeds the stack cap at birth (for example `M > 10` on base or `M > 5` on Incarnon), the excess stacks are **discarded rather than triggering an instant detonation**, and the born-full blob still waits out its full `1.5 s` fuse before exploding.

---

## 6. Runtime Rules & Modding Traps {#runtime-rules}

### Multishot Rides the Round (Corpse Swallowing & Punch Through) {#rides-the-round}

In-game testing settled how multishot interacts with target death, bursts, and **Punch Through**:
1. **A dead target swallows the rest of that round**: All multishot instances of one round ride the same trajectory and settle sequentially. If Pellet `#1` kills the enemy, Pellets `#2..N` of that round are swallowed by the dying body and never pass through to enemies behind it (a radial blast from Pellet `#1` still hits standing neighbors).
2. **Bursts count as one shot for corpse swallowing**: A 3-round burst from **Burston** into a 1-HP front enemy spends 3 rounds and kills only the front body unless you have **Punch Through**.
3. **Punch Through re-rolls multishot at every pierced body**: When a round punches through Enemy A into Enemy B, Enemy B rolls its own multishot instances with independent crit and status checks — a dead body in front does not block a punching round.

### High-Multishot Blast Overflow Drop {#blast-overflow}

When a high-multishot pull (such as **Boar Prime** firing `17+` pellets in one frame) fills a target's **10-stack Blast pile** mid-shot:
* The 10th stack detonates the full `5 m` Blast AoE, and **all remaining Blast procs from that same shot are discarded** (leaving `0` leftover stacks instead of starting a new pile).
* **Arcane callbacks still fire**: Those discarded Blast procs still display their icon and still trigger per-proc arcanes like **Cascadia Empowered** (16 procs = 16 flat damage bursts, even when only 10 feed the Blast detonation).

### Evolution Multishot Brackets: Base vs. Additive vs. Ammo Surcharge {#evo-brackets}

Not all Incarnon multishot perks sit in the same math bucket:

| Bracket Type | Formula | Representative Evolutions | Build Takeaway |
| --- | --- | --- | --- |
| **Flat Base Multishot** | `(B + ΔB) × (1 + MS_mods)` | **Bronco / Prime** (*Rain of Lead*) | **Multiplied by all multishot mods** — huge scaling |
| **Additive Mod Bucket** | `B × (1 + MS_mods + ΔMS)` | **Cestra** (*Fortress Salvo*), **Latron** (*Riddled Target*), **Strun** (*Blazing Barrel*) | Adds alongside **Galvanized Chamber** / **Diffusion** |
| **Flat Post-Mod Addition** | `B × (1 + MS_mods) + ΔFlat` | **Torid** (*Final Fusillade* `+3` last round), **Furis** (*Stormburst* `+0.4`/stack) | Unaffected by multishot mods, immune to dilution |
| **Ammo-Consuming Multishot** | Bonus damage applies **only to extra pellets `M - B`** | **Torid** (*Plentiful Mayhem*), **Braton** (*Munitions Grit*) | Worth **`0%`** without multishot mods; extra pellets spend extra ammo/charges (on beams, scales the `(M - 1)` bonus slice) |

---

## 7. Common Myths vs. Reality {#misconceptions}

> [!MYTH]
> **Myth**: Latron Prime Incarnon is strictly stronger than Latron Wraith Incarnon on every build.
> **Reality**: **Latron Prime** Incarnon downgrades every multishot projectile (`#2+`) to base non-Prime **Latron** (`80` radial, `32%` CC, `3.0×` CD, `24%` SC — only `38.1%` of Pellet `#1`'s crit radial output), while **Latron Wraith** has no downgrade and higher Evolution II base damage (`+12` vs. `+6`). Above `M = 1.6`, **Latron Wraith** decisively beats **Latron Prime** (`+35.8%` radial per shot at `M = 3.3`).

> [!MYTH]
> **Myth**: All weapons with a `MultiShotProjectileType` file have nerfed multishot projectiles.
> **Reality**: Out of **27 player weapons** using `MultiShotProjectileType`, **23** (**Kuva Bramma**, **Laetum**, **Bubonico**, **Coda Bubonico**, **Kompressa Prime**, **Nataruk**, **Shedu**, **Mara Detron**, etc.) are pure VFX/audio clones with **100% identical combat stats**. Only **4 weapons / 5 forms** differ — and **Kuva Grattler (Archwing)** actually gets **`+43.4%` stronger** on multishot shells!

> [!MYTH]
> **Myth**: Tenet Detron's multishot bug always lowers its damage.
> **Reality**: Extra pellets (`#11+`) carry **`40` base Radiation** (`+53.8%` over the `26` base pellets) at the cost of `4%` CC / `1.5×` CD and `13–26 m` falloff. On non-crit / raw / status builds within `13 m`, primary fire actually gains **`+23%` more** damage than uniform scaling; it only loses heavily (`-20.6%`) once you invest in crit mods, where **Mag Burst** alt-fire avoids the bug completely.

> [!MYTH]
> **Myth**: The Arsenal UI's explosion damage on Braton / Burston / Zylok Incarnon scales accurately with multishot.
> **Reality**: All **17 hitscan AoE forms** fire **exactly 1 explosion per trigger pull** (`takes_multishot: false`), regardless of how high the Arsenal multiplies the tooltip number.

> [!MYTH]
> **Myth**: Multishot multiplies Arbucep's status procs or Grimoire's orb count.
> **Reality**: **Arbucep** (and **Vondar**) convert multishot into an exact `(1 + MS%)` damage multiplier on their fixed 6 missiles (reaching DoT base, `0%` extra status frequency). **Grimoire** always throws **1 orb**, converting multishot into **`floor(3 × M)`** chained targets per pulse.

> [!MYTH]
> **Myth**: High multishot on a single-target gun automatically spills extra pellets onto enemies standing behind a killed target.
> **Reality**: Multishot rides the round — if Pellet `#1` kills the target, the remaining pellets of that round are swallowed by the corpse. You need **Punch Through** (which re-rolls multishot at every pierced body) or AoE blasts to hit behind the corpse.

---

## 8. Quick Reference Summary {#summary}

| Question | Answer |
| --- | --- |
| Which weapons actually change stats on extra multishot projectiles? | Only **4 weapons / 5 forms**: **Latron Prime** Incarnon (weaker), **Tenet Detron** primary (higher base, crushed crit, shorter falloff), **Kuva Grattler** Atmo (mild `-2%` CC/SC) & Archwing (**stronger `+48.8%` base!**), and **Grattler** Archwing (weaker `-43%`). |
| Why does **Latron Wraith** Incarnon beat **Latron Prime** Incarnon with Galvanized Chamber? | Prime's pellets `#2+` revert to base **Latron** (`80` radial, `32%/3.0×`), whereas Wraith keeps `100` radial & `48%/3.4×` on every projectile. |
| How do I avoid **Tenet Detron**'s `4%` crit multishot pellets? | Use **Mag Burst** alt-fire (`MultiShotProjectileType=""`), or build primary fire for non-crit raw / status / **Cascadia Empowered** within `13 m`. |
| Does multishot boost DoT damage on **Arbucep** and **Vondar**? | **Yes** — exact `(1 + MS%)` multiplier enters direct, explosion, and DoT `Modded Base`, with zero RNG and no extra status proc rolls. |
| Why do **Braton / Burston / Zylok** Incarnon lose 35–41% multishot efficiency? | Their hitscan radial explosion is **`takes_multishot: false`** (always 1 explosion per trigger pull), despite the Arsenal tooltip multiplying it. |
| How does multishot work on **Phantasma / Phage** vs. **Grimoire** alt-fire? | **Phantasma** / **Phage** lock the center beam (`1 + (B - 1) × (1 + MS)`); **Grimoire** keeps 1 orb and scales chain hits per pulse as **`floor(3 × M)`**. |
| Do **Kuva Bramma**, **Laetum**, **Kompressa Prime**, or **Coda Bubonico** have nerfed multishot clones? | **No** — all 23 other `MultiShotProjectileType` weapons are VFX-only clones with 100% identical combat stats. |
