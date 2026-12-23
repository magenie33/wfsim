> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/mechanics/special-multishot | Simulator: https://wfsim.app/mechanics/special-multishot#multishot-calculator | Updated: 2026-12-23 | 中文: https://wfsim.app/zh/mechanics/special-multishot | Reuse: https://wfsim.app/reuse

# Special Multishot & Asymmetric Projectiles

- **Core Rule**: Ordinary multishot adds identical instances (`M×`); **6 special classes** alter per-pellet stats, convert multishot into damage, or ignore it
- **Asymmetric Projectiles**: **`MultiShotProjectileType`** swaps pellets `#2+` (or `#11+` on **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)**) to a different projectile asset on **4 weapons / 5 forms**
- **Sharpest Downgrade**: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon pellets `#2+` drop from `140` radial (`44%/3.4×`) to base **[Latron](https://wfsim.app/weapons/Latron)** `80` (`32%/3.0×`) — **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** never drops
- **Multishot → Damage**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** & **[Vondar](https://wfsim.app/weapons/Vondar)** never spawn extra projectiles; multishot multiplies damage (`M ÷ 6`) linearly into direct, AoE & DoT base (no extra status rolls)
- **No-Multishot AoE**: **17 hitscan AoE forms** (**[Braton](https://wfsim.app/weapons/Braton)** / **[Burston](https://wfsim.app/weapons/Burston)** / **[Zylok](https://wfsim.app/weapons/Zylok)** Incarnon, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**) fire **1 explosion per pull** regardless of multishot
- **Runtime Law**: Multishot rides each round: a lethal first pellet swallows the rest; **Punch Through** re-rolls multishot per body; Blast drops overflow past 10 stacks


> [!TLDR] At a Glance — 5 Rules Behind Non-Uniform Multishot
> * **[Latron Prime](https://wfsim.app/weapons/Latron_Prime) Incarnon's multishot projectiles downgrade to base non-Prime [Latron](https://wfsim.app/weapons/Latron)**: Pellet `#1` fires the Prime wave (`140` radial, `44%` CC, `3.4×` CD, `30%` SC), while **every additional multishot projectile (`#2+`) swaps to base [Latron](https://wfsim.app/weapons/Latron) stats** (`80` radial, `32%` CC, `3.0×` CD, `24%` SC — only **`38.1%`** of Pellet `#1`'s radial output at `+200%` CC / `+120%` CD). **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** Incarnon has no multishot downgrade and overtakes **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** above `M = 1.37` total (`M = 1.58` radial) under those crit bonuses.
> * **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) flips sign between unmodded and crit-scaled shots**: Its 10 base pellets deal `26` Radiation (`18%` CC, `2.0×` CD, `26–52 m` falloff), while every mod-added pellet (`#11+`) switches to base **[Detron](https://wfsim.app/weapons/Detron)** (`40` Radiation, `4%` CC, `1.5×` CD, `13–26 m` falloff). Primary fire gains **super-linear `+23%` raw damage** without crit bonuses, yet loses **`-20.6%`** at `+187%` CC / `+110%` CD and `+290%` multishot — whereas **Mag Burst alt-fire has no override** and keeps `18% / 2.0×` on every pellet.
> * **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) in Archwing gets super-linear multishot (`+48.8%` per extra shell)**: Pellet `#1` fires `50 + 155 = 205` (`27% / 2.1×`), while pellets `#2+` fire `100 + 205 = 305` (`25% / 2.0×`) — so **Primed Dual Rounds** (`+110%`) delivers **`2.58×`** damage instead of `2.10×`. Base **[Grattler](https://wfsim.app/weapons/Grattler)** in Archwing suffers the exact opposite (`535 → 305`, `-43.0%`).
> * **Hitscan AoE explosions ignore multishot (Arsenal UI lies)**: Across **17 hitscan AoE forms** — including **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**, **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**, and **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** Incarnon, **[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)**, and **[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)** — the Arsenal multiplies explosion damage by multishot, yet in-game each trigger pull fires **exactly 1 explosion**. At `M = 3.3`, **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** Incarnon gains only **`1.96×`** total damage (`-40.7%` loss).
> * **[Arbucep](https://wfsim.app/weapons/Arbucep) & [Vondar](https://wfsim.app/weapons/Vondar) turn multishot into a continuous damage multiplier (zero extra status rolls)**: Neither adds a 7th projectile; multishot multiplies direct, explosion, and DoT `Modded Base` by `M ÷ 6` deterministically (no fractional roll variance), without multiplying status proc frequency.

## Key Formulas

| Special Class | Effective Scaling Formula | Scope & Exceptions |
| --- | --- | --- |
| **Asymmetric `MultiShotProjectileType`** | `Shot = B × D_own + (M - B) × D_ms` (`M ≥ B`) | **4 weapons / 5 forms** (**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon, **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** primary, **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** Atmo/AW, **[Grattler](https://wfsim.app/weapons/Grattler)** AW); **23** other weapons use VFX-only clones with identical stats |
| **Multishot → Damage** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = unchanged` | **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`B = 6`), **[Vondar](https://wfsim.app/weapons/Vondar)** primary & alt (`B = 6`); fixed continuous factor reaches DoT base, never rolls extra procs |
| **Hitscan AoE (`takes_multishot: false`)** | `Shot = M × D_direct + 1 × D_radial` | **17 hitscan AoE forms** (**[Braton](https://wfsim.app/weapons/Braton)/[Burston](https://wfsim.app/weapons/Burston)/[Zylok](https://wfsim.app/weapons/Zylok)** Incarnon, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**, **[Ambassador](https://wfsim.app/weapons/Ambassador)**, **[Battacor](https://wfsim.app/weapons/Battacor)**) + **5** thrown/alt attacks |
| **Unscaled Center Beam** | `Beams = 1 + (B - 1) × (1 + MS)` | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (`B = 6`), **[Phage](https://wfsim.app/weapons/Phage)** (`B = 7`); center beam stays `1×` |
| **Deployed Single Orb** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | **[Grimoire](https://wfsim.app/weapons/Grimoire)** alt-fire: always 1 orb; multishot buys chained bodies per pulse (`100%` damage/hop) |
| **Merged Beam DoT** | `Direct × M` · `Status × M` → **`DoT × M²`** (sphere edge `1×`) | All continuous beams (see [Beam Weapons](/mechanics/beam-weapons)); **31** terminal spheres stay `1×` |

---

## 1. Ordinary Multishot vs. 6 Special Classes

On an ordinary gun with base multishot `B` and modded multishot `M = B × (1 + MS)`:
* Each trigger pull draws `floor(M)` guaranteed projectiles plus a `fract(M)` chance for one more (so `M = 2.3` rolls `2` projectiles `70%` of the time and `3` projectiles `30%` of the time).
* Every projectile carries **identical damage, crit chance, crit multiplier, status chance, falloff, and radial blast**.

In the Evolution Engine, however, **six distinct mechanical classes break uniform `M×` scaling**:

```text
Trigger Pull  (Base B, Modded M = B * (1 + MS))
  |-- 1. Asymmetric MultiShotProjectileType (4 weapons / 5 forms)
  |      * Pellets 1..B     -> projectileType          (Latron Prime 140 rad 44%/3.4x | Tenet Detron 26 18%/2.0x)
  |      * Pellets (B+1)..N -> MultiShotProjectileType (Latron Base  80 rad 32%/3.0x  | Base Detron  40 4%/1.5x)
  |-- 2. Multishot -> Damage (Arbucep, Vondar): fixed 6 projectiles, exact (1 + MS) dmg & DoT base, 1x SC
  |-- 3. No-Multishot AoE (17 hitscan AoE + 5 thrown/alt): direct M*x, explosion fixed 1x per pull
  |-- 4. Unscaled Center Beam (Phantasma, Phage): 1 + (B - 1) * (1 + MS)
  |-- 5. Single Orb / Cap (Grimoire: 1 orb -> floor(3 * M) chain bodies | Stug: overflow discarded)
  |-- 6. Merged Beam (Beam Weapons): same-target M^2 DoT, 31 terminal spheres locked at 1x
```

| Class | Engine Rule | Direct Hit | Explosion / Spread | Status Frequency | Headline Weapons |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · Asymmetric Projectiles** | `MultiShotProjectileType` on pellets `> B` | Own vs. MS asset | Own vs. MS asset | Own vs. MS `SC` | **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (Incarnon), **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)**, **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)**, **[Grattler](https://wfsim.app/weapons/Grattler)** |
| **2 · Multishot → Damage** | Fixed `M ÷ B` damage factor (`B` shots) | Linear `M` (zero RNG) | Linear `M` (reaches DoT) | **`1×` (unscaled)** | **[Arbucep](https://wfsim.app/weapons/Arbucep)**, **[Vondar](https://wfsim.app/weapons/Vondar)** |
| **3 · No-Multishot AoE** | `takes_multishot: false` on radial / attack | Scales `M×` | **Fixed `1×` / pull** | Direct `M×`, AoE `1×` | **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** Incarnon, **[Trumna](https://wfsim.app/weapons/Trumna)**, **[Opticor](https://wfsim.app/weapons/Opticor)**, **[Ferrox](https://wfsim.app/weapons/Ferrox)** |
| **4 · Unscaled Center Beam** | `1 + (B - 1) × (1 + MS)` | Slightly sub-linear | — | Scales with beams (`M²` DoT) | **[Phantasma](https://wfsim.app/weapons/Phantasma) / Prime**, **[Phage](https://wfsim.app/weapons/Phage)** |
| **5 · Single Orb / Blob Cap** | `1` orb buys chain / cap discards overflow | `1` entity | `floor(3 × M)` chains / cap | Per-chain / capped | **[Grimoire](https://wfsim.app/weapons/Grimoire)** alt, **[Stug](https://wfsim.app/weapons/Stug) / Incarnon** |
| **6 · Merged Beam & Sphere** | Same-target merge; `radius_takes_multishot: false` | `M×` (1 crit roll) | Sphere edge **`1×`** | **`M²` DoT** on direct | **[Torid](https://wfsim.app/weapons/Torid)** Incarnon, **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** Incarnon |

---

## 2. Asymmetric Multishot Projectiles (`MultiShotProjectileType`)

Warframe's projectile fire behavior (`LotusWeaponProjectileFireBehavior`) exposes two separate projectile fields:
* **`projectileType`**: spawned for the weapon's own `fireIterations` (`1` through `B`).
* **`MultiShotProjectileType`**: spawned for **every additional projectile created by multishot bonuses** (`B + 1` through `N`).

Why does this field exist? Across **27 player weapons**, developers created stripped-down `...MS` projectile clones to disable heavy particle trails and audio loops on extra multishot pellets. On **23 of those weapons**, the `...MS` clone mirrors the primary projectile's exact combat numbers. On **4 weapons (5 deployment forms)**, however, the `MultiShotProjectileType` points to a **different projectile asset** — typically inherited from an older non-Prime / non-Adversary parent — so extra multishot projectiles fire with **completely different damage, crit, status, or falloff stats**.


### Latron Prime (Incarnon Form) vs. Latron Wraith (Incarnon Form)

The sharpest trap in the entire arsenal sits on **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon:
* **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon sets `projectileType = PrimeLatronIncarnonAltFireWaveProj` and `MultiShotProjectileType = LatronIncAltFireWaveMSProj` (the **base non-Prime [Latron](https://wfsim.app/weapons/Latron)** wave!).
* **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** Incarnon leaves `MultiShotProjectileType = ""`, so **every single multishot projectile keeps full Wraith stats** — and its Evolution II base damage perk is also `+12` vs. Prime's `+6`.

| Weapon & Projectile | Direct (Impact) | Radial (Punc + Heat) | Crit Chance | Crit Mult | Status Chance | Avg Crit Radial (`+200%` CC / `+120%` CD) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon — **Pellet `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon — **Pellets `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** (**`38.1%`** of `#1`!) |
| **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** Incarnon — **All Pellets** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (zero drop!) |
| **[Latron](https://wfsim.app/weapons/Latron)** Incarnon — **All Pellets** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **Flat evolutions apply to both halves**: **Riddled Target** (`+6` base damage on Prime) turns Pellet `#1` into `56 + 146` and Pellets `#2+` into `56 + 86`. **Critical Parallel** (`+24%` base CC, `+0.2×` base CD) lifts `#1` to `68% / 3.6×` and `#2+` to `56% / 3.2×`, narrowing the crit gap slightly while leaving the `140` vs. `80` radial damage gap untouched.

#### Worked Comparison: Latron Prime vs. Latron Wraith Incarnon (+200% CC, +120% CD)

Using **Critical Delay** (`+200%` CC) and **Vital Sense** (`+120%` CD), before base-damage evolutions (`+6` Prime vs. `+12` Wraith) and before Wraith's `+10%` higher fire rate (`3.67` vs. `3.33`):

| Multishot `M` | **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Radial | Prime Scaling vs. `M` | **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** Radial | Wraith vs. Prime (Radial) | Wraith vs. Prime (Total / Shot) |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (no multishot / **Primary Acuity**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Split Chamber** `+90%`) | `1,796.6` | `1.34×` (`-29.3%` loss) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Galvanized Chamber** max) | `2,510.7` | **`1.88×`** (`-43.1%` loss) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **Per-shot crossover**: **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** overtakes **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** at **`M = 1.37`** total (**`M = 1.58`** radial) — before even **Split Chamber** finishes its bonus. Counting Wraith's `3.67` vs. `3.33` fire rate and `+12` vs. `+6` Evolution II damage widens the sustained DPS gap even further.


### Tenet Detron: Primary Fire vs. Mag Burst

**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** is the most dramatic **sign-flipping** multishot weapon in Warframe:
* **Primary fire** (`fireIterations = 10`) assigns `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` (base **[Detron](https://wfsim.app/weapons/Detron)**!). Pellets **`#1–#10`** fire **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** stats; pellets **`#11+`** fire base **[Detron](https://wfsim.app/weapons/Detron)** stats — **higher raw Radiation (`40` vs. `26`, `+53.8%`), drastically lower crit (`4% / 1.5×` vs. `18% / 2.0×`), and half the falloff distance (`13–26 m` vs. `26–52 m`)!**
* **Mag Burst alt-fire** sets `MultiShotProjectileType = ""` — **every single pellet keeps `26` Radiation, `18%` CC, `2.0×` CD, `10%` SC, and `26–52 m` falloff**.
* Both progenitor Valence bonuses and mods apply normally to both pellet types (a `+50%` Heat progenitor turns `#1–#10` into `39` base and `#11+` into `60` base).

| Firing Mode & Pellets | Base Radiation | Crit Chance | Crit Mult | Status | Falloff (Min Dmg) | Unmodded Avg / Pellet | Crit-Modded Avg (`+187%` CC / `+110%` CD) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Primary — Pellets `#1–#10`** (and all **Mag Burst**) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **Primary — Pellets `#11+`** (multishot) | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

#### Worked Comparison: Tenet Detron Without vs. With Crit Bonuses (+230% and +290% Multishot)

* **Without crit bonuses** (`0%` CC / `0%` CD):
  * At `+230%` multishot (`33` pellets = `10` own + `23` MS): Primary fire averages `10 × 30.68 + 23 × 40.80 =` **`1,245.2`** (`4.06×` of base — **`+23.0%` higher** than Mag Burst's `1,012.4` per round!).
* **With crit bonuses** (**Primed Pistol Gambit** `+187%` + **Primed Target Cracker** `+110%`):
  * At `+290%` multishot (**Galvanized Diffusion** `+230%` + **Lethal Torrent** `+60%` = `39` pellets): **`29` of `39` pellets (`74.4%`) roll at `4%` CC / `1.5×` CD**. Primary fire averages `10 × 68.98 + 29 × 49.87 =` **`2,136.1`** (`3.10×`), trailing Mag Burst's `2,690.3` (`3.90×`) by **`-20.6%` per round** — and losing further past `13 m` due to the shorter `13–26 m` falloff.


### Kuva Grattler & Grattler (Atmosphere vs. Archwing)

Both [Grattler](https://wfsim.app/weapons/Grattler) Archguns inherit an Archwing multishot projectile (`GrattlerWavProjSpaceMS`, `100` direct + `205` Blast, `25%` CC, `2.0×` CD, `25%` SC) — producing **opposite effects** on the two variants:

| Variant & Deployment | Pellet `#1` (Direct + Blast) | Pellet `#1` Crit / Status | Pellets `#2+` (Direct + Blast) | Pellets `#2+` Crit / Status | Ratio (`#2+ ÷ #1`) | **Primed Dual Rounds** (`+110%`, `M = 2.1`) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** (Atmosphere) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (near-linear) |
| **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** (Archwing) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**super-linear!**) | **`2.58×`** (`+22.7%` bonus!) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (Archwing) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%` loss) | **`1.63×`** (`-22.5%` loss) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (Atmosphere) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *No override* | *Identical* | `1.000×` | `2.10×` (exact) |

* In **Archwing**, **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)**'s primary projectile was tuned down to `50 + 155`, yet its `MultiShotProjectileType` still points to `GrattlerWavProjSpaceMS` (`100 + 205`) — turning every multishot shell into a **`+43.4%` stronger** projectile!

### 23 Verified VFX-Only `MultiShotProjectileType` Weapons

Full audit of the client weapon database confirms **23 other player weapons** declare a `MultiShotProjectileType` solely to strip trails/audio while keeping **100% identical damage, crit, status, and falloff**:
* **Primaries (15)**: **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Drakgoon](https://wfsim.app/weapons/Drakgoon)**, **[Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos)**, **[Bubonico](https://wfsim.app/weapons/Bubonico)**, **[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**, **[Paracyst](https://wfsim.app/weapons/Paracyst)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)** (charged), **[Alternox](https://wfsim.app/weapons/Alternox)**, **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**, **[Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)**, **[Phantasma](https://wfsim.app/weapons/Phantasma)** (alt), **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** (alt), **[Latron](https://wfsim.app/weapons/Latron)** (Incarnon).
* **Secondaries (8)**: **[Detron](https://wfsim.app/weapons/Detron)**, **[Mara Detron](https://wfsim.app/weapons/Mara_Detron)**, **[Kulstar](https://wfsim.app/weapons/Kulstar)**, **[Hystrix](https://wfsim.app/weapons/Hystrix)** (all 4 quills), **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)** (all 4 quills), **[Kompressa](https://wfsim.app/weapons/Kompressa)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Laetum](https://wfsim.app/weapons/Laetum)** (Incarnon).

If a weapon appears in this VFX-only group, its multishot projectiles have **zero hidden stat penalty**.

---

## 3. Multishot-to-Damage Conversion (`Arbucep` & `Vondar`)

Two weapons — **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`B = 6`, six fixed-element missiles: Blast, Corrosive, Gas, Magnetic, Radiation, Viral) and **[Vondar](https://wfsim.app/weapons/Vondar)** (`B = 6`, both primary shotgun wave and alt-fire homing barrage) — set `multishot_adds_damage: true`:

```text
Projectiles fired = B (always 6 — never 7+)
Per-projectile damage factor = M ÷ B = 1 + MS%   (exact continuous factor, never rolled)
Direct, Explosion & DoT Modded Base × (1 + MS%)
Status Chance per missile = UNCHANGED (1×, NOT multiplied by M)
```

1. **Zero fractional RNG**: At `+110%` multishot (`M = 12.6`), an ordinary 6-pellet weapon rolls `12` (`40%`) or `13` (`60%`) pellets; **[Arbucep](https://wfsim.app/weapons/Arbucep)** fires `6` missiles each multiplied by an exact **`2.10×`**.
2. **Reaches DoT seeds (`Modded Base`)**: In-game testing on **[Arbucep](https://wfsim.app/weapons/Arbucep)** (`+110%` multishot, Gas weakpoint `×1.5`) confirmed the Gas missile explosion jumps from `228 × 1.5 = 342` to `228 × 2.1 × 1.5 =` **`718`**, and its Gas DoT tick jumps to `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`** (matching the full `2.1×` factor inside the DoT base).
3. **No extra status rolls or hit-count triggers**: Unlike beam weapons (whose merged tick multiplies both base damage AND status chance for `M²` DoTs), **[Arbucep](https://wfsim.app/weapons/Arbucep)** and **[Vondar](https://wfsim.app/weapons/Vondar)** keep each missile's status chance fixed (`34.9%` on **[Arbucep](https://wfsim.app/weapons/Arbucep)**, `11%` on **[Vondar](https://wfsim.app/weapons/Vondar)**). Multishot scales their direct damage AND DoT damage **linearly (`1 + MS%`)**, without accelerating status stacking or per-hit meter charging (such as **[Vondar](https://wfsim.app/weapons/Vondar)**'s 18-hit alt-fire gauge).

---

## 4. Explosions & Attacks That Ignore Multishot (`takes_multishot: false`)

### Hitscan AoE Explosions: 1 Explosion per Trigger Pull

Across **17 non-melee hitscan AoE forms**, the direct hitscan ray scales normally with multishot (`M×`), while the **radial explosion fires exactly once per trigger pull (`1×`)** — even though the in-game Arsenal tooltip falsely multiplies the radial damage by `M`:

```text
True Expected Shot = M × D_direct + 1 × D_radial
Multishot Efficiency = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| Weapon Family (17 Forms) | Direct Base | Radial Base (`1×` / pull) | Radius | Nominal `M = 3.3` | **True Scaling at `M = 3.3`** | Efficiency Loss |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** (Incarnon) · **[Zylok](https://wfsim.app/weapons/Zylok)** (Incarnon) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[Braton](https://wfsim.app/weapons/Braton)** / **MK1** / **Prime** / **Vandal** (Incarnon) | `50`–`70` | **`50`–`70`** (`50%` share) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Burston](https://wfsim.app/weapons/Burston)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** (Incarnon) | `3` · `13` | **`3` · `13`** (`50%` share) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Battacor](https://wfsim.app/weapons/Battacor)** (Charged) | `624` | **`624`** (`50%` share) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Ambassador](https://wfsim.app/weapons/Ambassador)** (Charged) | `600` | **`800`** (`57%` share) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[Trumna](https://wfsim.app/weapons/Trumna)** / **[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)** (Primary) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[Opticor](https://wfsim.app/weapons/Opticor)** / **[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)** (Charged & Quick) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **Calibrated in-game**: On **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)** Incarnon at `M = 2.5`, the shortest two-round burst produces ~`5` direct pellets yet **exactly `2` explosions** — 1 per pull, never 1 per pellet.

### Non-Scaling Thrown / Special Attacks & Beam Spheres

1. **5 whole attacks with `takes_multishot: false`**: **[Ferrox](https://wfsim.app/weapons/Ferrox)** (Thrown), **[Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox)** (Thrown), **[Scourge](https://wfsim.app/weapons/Scourge)** (Thrown), **[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)** (Thrown), and **[Enkaus](https://wfsim.app/weapons/Enkaus)** (Alt-fire) ignore multishot completely — multishot mods add `0%` damage to their spear throw / alt deployment.
2. **31 beam terminal spheres (`radius_takes_multishot: false`)**: On continuous beams with a terminal AoE radius — including **[Torid](https://wfsim.app/weapons/Torid)** Incarnon (`2.3 m` sphere), **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**, **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** Incarnon, **[Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal)**, **[Gaze](https://wfsim.app/weapons/gaze_secondary)** (Primary), and **[Catabolyst](https://wfsim.app/weapons/Catabolyst)** — only the directly struck target takes merged multishot `M`; bystanders hit solely by the sphere edge (and any chains originating from sphere-edge targets) remain fixed at **`1×`**. See [Beam Weapons](/mechanics/beam-weapons) for full beam rules.

---

## 5. Non-Proportional Scaling: Center Beam, Single Orb & Blob Caps

### Unscaled Center Beam (`Phantasma` & `Phage`)

Multi-beam shotguns lock their **central 1 beam** out of multishot scaling; multishot multiplies only the outer ring:

```text
Effective Beams = 1 + (B - 1) × (1 + MS%)
```

| Weapon | Base `B` (Outer + Center) | At `+120%` MS (`2.2×`) | Expected if Linear | At `+230%` MS (`3.3×`) | Expected if Linear |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **[Phage](https://wfsim.app/weapons/Phage)** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

Because continuous beams still merge all `12.0` or `17.5` beams into 1 tick (`M²` DoT scaling), the fixed center beam trims effective beam count by `8–12%` below naive `B × (1 + MS)` while keeping merged beam tick behavior intact.

### Single Orb Multishot-to-Chain (`Grimoire` Alt-Fire)

**[Grimoire](https://wfsim.app/weapons/Grimoire)**'s alternate fire always throws **exactly 1 orb** (never 2+ orbs) and detonates for **1 unscaled `200` Electricity blast (`takes_multishot: false`)** after `6 s`. Instead of spawning extra orbs, multishot scales the number of enemies struck per `1 s` pulse (including the primary orb target, at undiluted `100%` damage per hop):

```text
Targets Struck per Pulse = floor(3 × M)
```

| Multishot `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Bodies Hit / Pulse (Calibrated)** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* On a **single target**, multishot adds `0%` damage to **[Grimoire](https://wfsim.app/weapons/Grimoire)**'s alt-fire orb (each pulse hits that 1 enemy once); in a **crowd**, every `+1.0` multishot adds `3` extra undiluted `280` Electricity strikes + forced Electricity procs per second — and directly multiplies Tome Invocation stack generation!

### Blob Overflow Wait & Loss (`Stug` & `Stug` Incarnon)

On **[Stug](https://wfsim.app/weapons/Stug)** (`10`-stack cap) and **[Stug](https://wfsim.app/weapons/Stug)** Incarnon (`5`-stack cap), multishot merges into a single attached blob on contact. If a single high-multishot pull exceeds the stack cap at birth (for example `M > 10` on base or `M > 5` on Incarnon), the excess stacks are **discarded rather than triggering an instant detonation**, and the born-full blob still waits out its full `1.5 s` fuse before exploding.

---

## 6. Runtime Resolution Laws

### Multishot Rides the Round (Corpse Swallowing & Punch Through)

In-game testing settled how multishot interacts with target death, bursts, and **Punch Through**:
1. **A dead target swallows the rest of that round**: All multishot instances of one round ride the same trajectory and settle sequentially. If Pellet `#1` kills the enemy, Pellets `#2..N` of that round are swallowed by the dying body and never pass through to enemies behind it (a radial blast from Pellet `#1` still hits standing neighbors).
2. **Bursts count as one shot for corpse swallowing**: A 3-round burst from **[Burston](https://wfsim.app/weapons/Burston)** into a 1-HP front enemy spends 3 rounds and kills only the front body unless you have **Punch Through**.
3. **Punch Through re-rolls multishot at every pierced body**: When a round punches through Enemy A into Enemy B, Enemy B rolls its own multishot instances with independent crit and status checks — a dead body in front does not block a punching round.

### High-Multishot Blast Overflow Drop

When a high-multishot pull (such as **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** firing `17+` pellets in one frame) fills a target's **10-stack Blast pile** mid-shot:
* The 10th stack detonates the full `5 m` Blast AoE, and **all remaining Blast procs from that same shot are discarded** (leaving `0` leftover stacks instead of starting a new pile).
* **Arcane callbacks still fire**: Those discarded Blast procs still display their icon and still trigger per-proc arcanes like **Cascadia Empowered** (16 procs = 16 flat damage bursts, even when only 10 feed the Blast detonation).

### Evolution Multishot Brackets: Base vs. Additive vs. Ammo Surcharge

Not all Incarnon multishot perks sit in the same math bucket:

| Bracket Type | Formula | Representative Evolutions | Scaling Behavior |
| --- | --- | --- | --- |
| **Flat Base Multishot** | `(B + ΔB) × (1 + MS_mods)` | **[Bronco](https://wfsim.app/weapons/Bronco) / Prime** (*Rain of Lead*) | Multiplied by all multishot mods |
| **Additive Mod Bucket** | `B × (1 + MS_mods + ΔMS)` | **[Cestra](https://wfsim.app/weapons/Cestra)** (*Fortress Salvo*), **[Latron](https://wfsim.app/weapons/Latron)** (*Riddled Target*), **[Strun](https://wfsim.app/weapons/Strun)** (*Blazing Barrel*) | Adds directly into the multishot mod bracket |
| **Flat Post-Mod Addition** | `B × (1 + MS_mods) + ΔFlat` | **[Torid](https://wfsim.app/weapons/Torid)** (*Final Fusillade* `+3` last round), **[Furis](https://wfsim.app/weapons/Furis)** (*Stormburst* `+0.4`/stack) | Added after multishot mods; unaffected by mod scaling or dilution |
| **Ammo-Consuming Multishot** | Bonus damage applies **only to extra pellets `M - B`** | **[Torid](https://wfsim.app/weapons/Torid)** (*Plentiful Mayhem*), **[Braton](https://wfsim.app/weapons/Braton)** (*Munitions Grit*) | Contributes `0%` at `M = B`; extra pellets consume extra ammo/charges (on beams, scales the `(M - 1)` bonus slice) |

---

## 7. Common Myths vs. Reality

> [!MYTH]
> **Myth**: [Latron Prime](https://wfsim.app/weapons/Latron_Prime) Incarnon always outdamages [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith) Incarnon regardless of multishot.
> **Reality**: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon downgrades every multishot projectile (`#2+`) to base non-Prime **[Latron](https://wfsim.app/weapons/Latron)** (`80` radial, `32%` CC, `3.0×` CD, `24%` SC — only `38.1%` of Pellet `#1`'s radial output at `+200%` CC / `+120%` CD), while **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** has no downgrade and higher Evolution II base damage (`+12` vs. `+6`). Above `M = 1.6`, **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** overtakes **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** (`+35.8%` radial per shot at `M = 3.3`).

> [!MYTH]
> **Myth**: All weapons with a `MultiShotProjectileType` file have nerfed multishot projectiles.
> **Reality**: Out of **27 player weapons** using `MultiShotProjectileType`, **23** (**[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Bubonico](https://wfsim.app/weapons/Bubonico)**, **[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Mara Detron](https://wfsim.app/weapons/Mara_Detron)**, etc.) are pure VFX/audio clones with **100% identical combat stats**. Only **4 weapons / 5 forms** differ — and **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) (Archwing)** actually gets **`+43.4%` stronger** on multishot shells!

> [!MYTH]
> **Myth**: [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)'s multishot bug always lowers its damage.
> **Reality**: Extra pellets (`#11+`) carry **`40` base Radiation** (`+53.8%` over the `26` base pellets) at the cost of `4%` CC / `1.5×` CD and `13–26 m` falloff. Without crit bonuses within `13 m`, primary fire gains **`+23%` more** damage than uniform scaling; under high crit bonuses (`+187%` CC / `+110%` CD), it drops **`-20.6%`** behind **Mag Burst** alt-fire, which has no override.

> [!MYTH]
> **Myth**: The Arsenal UI's explosion damage on [Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok) Incarnon scales accurately with multishot.
> **Reality**: All **17 hitscan AoE forms** fire **exactly 1 explosion per trigger pull** (`takes_multishot: false`), regardless of how high the Arsenal multiplies the tooltip number.

> [!MYTH]
> **Myth**: Multishot multiplies [Arbucep](https://wfsim.app/weapons/Arbucep)'s status procs or [Grimoire](https://wfsim.app/weapons/Grimoire)'s orb count.
> **Reality**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** (and **[Vondar](https://wfsim.app/weapons/Vondar)**) convert multishot into an exact `(1 + MS%)` damage multiplier on their fixed 6 missiles (reaching DoT base, `0%` extra status frequency). **[Grimoire](https://wfsim.app/weapons/Grimoire)** always throws **1 orb**, converting multishot into **`floor(3 × M)`** chained targets per pulse.

> [!MYTH]
> **Myth**: High multishot on a single-target gun automatically spills extra pellets onto enemies standing behind a killed target.
> **Reality**: Multishot rides the round — if Pellet `#1` kills the target, the remaining pellets of that round are swallowed by the corpse. You need **Punch Through** (which re-rolls multishot at every pierced body) or AoE blasts to hit behind the corpse.

---

## 8. Quick Reference Summary

| Question | Answer |
| --- | --- |
| Which weapons actually change stats on extra multishot projectiles? | Only **4 weapons / 5 forms**: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon (weaker), **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** primary (higher base, crushed crit, shorter falloff), **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** Atmo (mild `-2%` CC/SC) & Archwing (**stronger `+48.8%` base!**), and **[Grattler](https://wfsim.app/weapons/Grattler)** Archwing (weaker `-43%`). |
| Why does **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** Incarnon beat **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** Incarnon with Galvanized Chamber? | Prime's pellets `#2+` revert to base **[Latron](https://wfsim.app/weapons/Latron)** (`80` radial, `32%/3.0×`), whereas Wraith keeps `100` radial & `48%/3.4×` on every projectile. |
| How does **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)**'s **Mag Burst** alt-fire differ from primary fire? | **Mag Burst** leaves `MultiShotProjectileType=""`, so `100%` of pellets keep `26` Radiation, `18%` CC, `2.0×` CD, and `26–52 m` falloff; primary fire swaps pellets `#11+` to `40` Radiation, `4%` CC, `1.5×` CD, and `13–26 m` falloff. |
| Does multishot boost DoT damage on **[Arbucep](https://wfsim.app/weapons/Arbucep)** and **[Vondar](https://wfsim.app/weapons/Vondar)**? | **Yes** — exact `(1 + MS%)` multiplier enters direct, explosion, and DoT `Modded Base`, with zero RNG and no extra status proc rolls. |
| Why do **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** Incarnon lose 35–41% multishot efficiency? | Their hitscan radial explosion is **`takes_multishot: false`** (always 1 explosion per trigger pull), despite the Arsenal tooltip multiplying it. |
| How does multishot work on **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phage](https://wfsim.app/weapons/Phage)** vs. **[Grimoire](https://wfsim.app/weapons/Grimoire)** alt-fire? | **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phage](https://wfsim.app/weapons/Phage)** lock the center beam (`1 + (B - 1) × (1 + MS)`); **[Grimoire](https://wfsim.app/weapons/Grimoire)** keeps 1 orb and scales chain hits per pulse as **`floor(3 × M)`**. |
| Do **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Laetum](https://wfsim.app/weapons/Laetum)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, or **[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)** have nerfed multishot clones? | **No** — all 23 other `MultiShotProjectileType` weapons are VFX-only clones with 100% identical combat stats. |

## Appendix: Complete Special Multishot & VFX-Clone Weapon Index

### Asymmetric MultiShotProjectileType (4 Weapons / 5 Forms) (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Latron Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Form | Pellet #1: 50+140, 44%/3.4×/30% → #2+: 50+80 (-42.9% AoE), 32%/3.0×/24% |
| [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) | Primary Fire | Pellets #1–#10: 26 Rad, 18%/2.0×, 26–52 m → #11+: 40 Rad (+53.8%), 4%/1.5×, 13–26 m (Mag Burst unaffected) |
| [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) | Atmosphere | Pellet #1: 27% CC / 27% SC → #2+: 25% CC / 25% SC (same 140+235 damage) |
| [Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) | Archwing | Pellet #1: 50+155 (27%/2.1×) → #2+: 100+205 (+48.8% base!, 25%/2.0×) |
| [Grattler](https://wfsim.app/weapons/Grattler) | Archwing | Pellet #1: 225+310 → #2+: 100+205 (-43.0% base; Atmosphere unaffected) |

### Multishot-to-Damage Conversion (2 Weapons) (2)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Arbucep](https://wfsim.app/weapons/Arbucep) | Atmosphere & Archwing | Fixed 6 missiles; exact (1+MS) multiplier on direct, explosion & DoT base; 1× status frequency |
| [Vondar](https://wfsim.app/weapons/Vondar) | Primary & Alt-Fire | Fixed 6 projectiles; exact (1+MS) multiplier on direct & DoT base; 1× status frequency & gauge hits |

### No-Multishot Explosions & Attacks — takes_multishot: false (19)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Zylok Prime](https://wfsim.app/weapons/Zylok_Prime) | Incarnon Form | 500 direct (M×) + 700 Heat blast (fixed 1× / pull; -40.7% eff. at M=3.3) |
| [Zylok](https://wfsim.app/weapons/Zylok) | Incarnon Form | 400 direct (M×) + 600 Heat blast (fixed 1× / pull) |
| [Braton Prime](https://wfsim.app/weapons/Braton_Prime) | Incarnon Form | 70 direct (M×) + 70 Heat blast (fixed 1× / pull, M41 calibrated) |
| [Braton Vandal](https://wfsim.app/weapons/Braton_Vandal) | Incarnon Form | 65 direct (M×) + 65 Heat blast (fixed 1× / pull) |
| [Braton](https://wfsim.app/weapons/Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [MK1-Braton](https://wfsim.app/weapons/MK1-Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Burston Prime](https://wfsim.app/weapons/Burston_Prime) | Incarnon Form | 13 direct (M×) + 13 Heat blast (fixed 1× / pull) |
| [Burston](https://wfsim.app/weapons/Burston) | Incarnon Form | 3 direct (M×) + 3 Heat blast (fixed 1× / pull) |
| [Trumna Prime](https://wfsim.app/weapons/Trumna_Prime) | Primary Fire | 85 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Trumna](https://wfsim.app/weapons/Trumna) | Primary Fire | 82 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal) | Charged & Quick | 400/160 direct (M×) + 200/80 Magnetic blast (fixed 1× / pull) |
| [Opticor](https://wfsim.app/weapons/Opticor) | Charged & Quick | 1000/400 direct (M×) + 400/160 Magnetic blast (fixed 1× / pull) |
| [Ambassador](https://wfsim.app/weapons/Ambassador) | Charged Shot | 600 direct (M×) + 800 Electricity blast (fixed 1× / pull) |
| [Battacor](https://wfsim.app/weapons/Battacor) | Charged Shot | 624 direct (M×) + 624 Radiation blast (fixed 1× / pull) |
| [Ferrox](https://wfsim.app/weapons/Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Scourge](https://wfsim.app/weapons/Scourge) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Scourge Prime](https://wfsim.app/weapons/Scourge_Prime) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Whole alt-fire attack & radial ignore multishot |

### Unscaled Center Beam, Single Orb & Blob Caps (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [Phage](https://wfsim.app/weapons/Phage) | Primary Beam | Center 1 beam fixed; 6 outer beams scale: 1 + 6 × (1 + MS) |
| [Grimoire](https://wfsim.app/weapons/Grimoire) | Alt-Fire Orb | Always 1 orb & 1× final blast; pulse chains to floor(3 × M) bodies at 100% damage |
| [Stug](https://wfsim.app/weapons/Stug) | Base & Incarnon | Single-pull stacks past cap (10 base / 5 Incarnon) are discarded and wait 1.5 s fuse |

### Verified VFX-Only MultiShotProjectileType Clones (23 Weapons — Identical Stats) (23)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Drakgoon](https://wfsim.app/weapons/Drakgoon) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Bubonico](https://wfsim.app/weapons/Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Paracyst](https://wfsim.app/weapons/Paracyst) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Basmu](https://wfsim.app/weapons/Basmu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Shedu](https://wfsim.app/weapons/Shedu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Nataruk](https://wfsim.app/weapons/Nataruk) | Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Alternox](https://wfsim.app/weapons/Alternox) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Alternox Prime](https://wfsim.app/weapons/Alternox_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Latron](https://wfsim.app/weapons/Latron) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Detron](https://wfsim.app/weapons/Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Mara Detron](https://wfsim.app/weapons/Mara_Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kulstar](https://wfsim.app/weapons/Kulstar) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Hystrix](https://wfsim.app/weapons/Hystrix) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kompressa](https://wfsim.app/weapons/Kompressa) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [Laetum](https://wfsim.app/weapons/Laetum) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |

