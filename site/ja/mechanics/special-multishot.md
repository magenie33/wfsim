> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ja/mechanics/special-multishot | Simulator: https://wfsim.app/ja/mechanics/special-multishot#multishot-calculator | Updated: 2026-12-23 | English: https://wfsim.app/mechanics/special-multishot | Reuse: https://wfsim.app/ja/reuse

# 特殊なマルチショットと追加弾の性能差

- **基本原則**: 通常は同じ弾が増えて `M×` になる。例外は**6 種類**あり、弾の性能が変わる、ダメージに変換される、効果が適用されないなどの違いがある
- **追加弾の性能差**: **4 武器 / 5 形態**で **`MultiShotProjectileType`** により `#2+`（**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** は `#11+`）が別の投射物に切り替わる
- **最大の性能低下**: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノンの `#2+` は範囲ダメージ `140`（`44%/3.4×`）から通常版 **[Latron](https://wfsim.app/weapons/Latron)** の `80`（`32%/3.0×`）に低下。**[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** は低下なし
- **ダメージ変換**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** と **[Vondar](https://wfsim.app/weapons/Vondar)** は弾数が固定。直撃・爆発・DoT の基礎に `M ÷ 6` が掛かり、状態異常の抽選回数は増えない
- **爆発回数固定**: **ヒットスキャンの範囲攻撃 17 形態**（**[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** インカーノン、**[Trumna](https://wfsim.app/weapons/Trumna)**、**[Opticor](https://wfsim.app/weapons/Opticor)** など）は**射撃 1 回につき爆発 1 回**
- **命中時の処理**: 初弾で倒すと残弾は死体に吸収される。**貫通距離**があれば敵ごとに再抽選。爆発異常は 10 スタックを超えた分が消える


> [!TLDR] マルチショットの効果が一様にならない 5 つのルール
> * **[Latron Prime](https://wfsim.app/weapons/Latron_Prime) インカーノンの追加弾は通常版 [Latron](https://wfsim.app/weapons/Latron) の性能になります**。`#1` は Prime の波動弾（範囲 `140`、クリティカル率 `44%`、倍率 `3.4×`、状態異常率 `30%`）です。**`#2+` はすべて通常版**（範囲 `80`、クリティカル率 `32%`、倍率 `3.0×`、状態異常率 `24%`）で、クリティカル率 `+200%`、クリティカルダメージ `+120%` での範囲ダメージ期待値は初弾 `#1` の **`38.1%`**。性能が落ちない **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** インカーノンが、総ダメージで `M = 1.37`、範囲で `M = 1.58` を超えると **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** を上回ります。
> * **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) はクリティカル補正によってダメージが比例計算を上回る場合と下回る場合があります**。基本の 10 発は放射線 `26`（クリティカル率 `18%`、倍率 `2.0×`、減衰 `26–52 m`）。MOD による追加弾（`#11+`）は通常版 **[Detron](https://wfsim.app/weapons/Detron)**（放射線 `40`、クリティカル率 `4%`、倍率 `1.5×`、減衰 `13–26 m`）です。プライマリ射撃はクリティカル補正なしで比例計算より **`+23%`**、クリティカル率 `+187%`、クリティカルダメージ `+110%`、マルチショット `+290%` なら **`-20.6%`**。**セカンダリ射撃のマガジン一斉射撃**は全弾が `18% / 2.0×` を維持します。
> * **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler) のアークウイング時は追加弾の基礎ダメージが `+48.8%`**。`#1` は `50 + 155 = 205`（`27% / 2.1×`）、`#2+` は `100 + 205 = 305`（`25% / 2.0×`）。**Primed Dual Rounds**（`+110%`）の効果は予想の `2.10×` を超えて **`2.58×`** に達します。通常版 **[Grattler](https://wfsim.app/weapons/Grattler)** のアークウイング時は逆に低下します（`535 → 305`、`-43.0%`）。
> * **ヒットスキャンの爆発にマルチショットは適用されません**。**[Braton Prime](https://wfsim.app/weapons/Braton_Prime)**、**[Burston Prime](https://wfsim.app/weapons/Burston_Prime)**、**[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** のインカーノン、**[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)**、**[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)** を含む **17 形態**では、アーセナルの爆発ダメージ表示にマルチショットが掛かりますが、実戦では**トリガーを引くたびに爆発は 1 回だけ**です。`M = 3.3` で **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** インカーノンの総ダメージは **`1.96×`**（効率 **`-40.7%`**）です。
> * **[Arbucep](https://wfsim.app/weapons/Arbucep) と [Vondar](https://wfsim.app/weapons/Vondar) はマルチショットを連続的なダメージ倍率に変換します**。7 発目は発射されず、直撃・爆発・DoT の `Modded Base` に正確に `M ÷ 6` が掛かります。小数部分の抽選によるばらつきはなく、状態異常の抽選回数も増えません。

## 主要な計算式

| 種類 | 実効倍率の計算式 | 適用範囲と例外 |
| --- | --- | --- |
| **追加弾の性能差 `MultiShotProjectileType`** | `Shot = B × D_own + (M - B) × D_ms`（`M ≥ B`） | **4 武器 / 5 形態**（**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノン、**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** プライマリ、**[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** 大気圏内・アークウイング、**[Grattler](https://wfsim.app/weapons/Grattler)** アークウイング）。他の **23** 武器は演出のみ変更 |
| **ダメージ変換** | `Dmg_per_missile = Base × (M ÷ B)` · `SC = 変化なし` | **[Arbucep](https://wfsim.app/weapons/Arbucep)**（`B = 6`）、**[Vondar](https://wfsim.app/weapons/Vondar)** 両射撃（`B = 6`）。DoT 基礎にも適用、状態異常の追加抽選なし |
| **ヒットスキャン範囲攻撃（`takes_multishot: false`）** | `Shot = M × D_direct + 1 × D_radial` | **17 形態**（**[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** インカーノン、**[Trumna](https://wfsim.app/weapons/Trumna)**、**[Opticor](https://wfsim.app/weapons/Opticor)**、**[Ambassador](https://wfsim.app/weapons/Ambassador)**、**[Battacor](https://wfsim.app/weapons/Battacor)**）と投擲・セカンダリ攻撃 **5** 種 |
| **中央ビーム固定** | `Beams = 1 + (B - 1) × (1 + MS)` | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`B = 6`）、**[Phage](https://wfsim.app/weapons/Phage)**（`B = 7`）。中央は `1×` |
| **オーブ 1 個固定** | `Orbs = 1` · `Bodies_per_pulse = floor(3 × M)` · `Blast = 1×` | **[Grimoire](https://wfsim.app/weapons/Grimoire)** セカンダリは常に 1 個。パルスごとの連鎖対象数が増加（各対象に `100%`） |
| **合算ビームの DoT** | `直撃 × M` · `状態異常率 × M` → **`DoT × M²`**（球体外縁 `1×`） | 全持続ビーム（[ビーム武器](/ja/mechanics/beam-weapons)参照）。**31** 種の先端球体は `1×` |

---

## 1. 通常のマルチショットと 6 種類の例外

通常の銃では、基礎マルチショットを `B`、MOD 適用後を `M = B × (1 + MS)` とすると、次のように処理されます。
* トリガーを引くと必ず `floor(M)` 発が出て、確率 `fract(M)` でさらに 1 発出ます。`M = 2.3` なら `70%` で `2` 発、`30%` で `3` 発です。
* 全弾の**ダメージ、クリティカル率、クリティカル倍率、状態異常率、距離減衰、範囲爆発は同じ**です。

Evolution Engine には、一律の `M×` 計算が当てはまらない**例外が 6 種類**あります。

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

| 種類 | 処理 | 直撃 | 爆発・拡散 | 状態異常頻度 | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · 追加弾の性能差** | `> B` の弾に `MultiShotProjectileType` | 基本弾と追加弾で異なる | 同左 | 各弾の `SC` | **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)**（インカーノン）、**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)**、**[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)**、**[Grattler](https://wfsim.app/weapons/Grattler)** |
| **2 · ダメージ変換** | `B` 発固定で倍率 `M ÷ B` | `M` に比例（抽選なし） | `M` に比例（DoT も） | **`1×` 固定** | **[Arbucep](https://wfsim.app/weapons/Arbucep)**、**[Vondar](https://wfsim.app/weapons/Vondar)** |
| **3 · 範囲攻撃固定** | 爆発または攻撃全体が `takes_multishot: false` | `M×` | **射撃ごとに `1×`** | 直撃 `M×`、範囲 `1×` | **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** インカーノン、**[Trumna](https://wfsim.app/weapons/Trumna)**、**[Opticor](https://wfsim.app/weapons/Opticor)**、**[Ferrox](https://wfsim.app/weapons/Ferrox)** |
| **4 · 中央ビーム固定** | `1 + (B - 1) × (1 + MS)` | 比例値をやや下回る | — | 本数に応じて合算（`M²` DoT） | **[Phantasma](https://wfsim.app/weapons/Phantasma) / Prime**、**[Phage](https://wfsim.app/weapons/Phage)** |
| **5 · 単一オーブ・粘液の上限** | `1` 個から連鎖・超過分は破棄 | `1` 個 | `floor(3 × M)` 体に連鎖・上限あり | 連鎖ごと・上限あり | **[Grimoire](https://wfsim.app/weapons/Grimoire)** セカンダリ、**[Stug](https://wfsim.app/weapons/Stug) / インカーノン** |
| **6 · ビーム合算と球体** | 同一対象で合算、`radius_takes_multishot: false` | `M×`（クリティカル判定 1 回） | 球体外縁 **`1×`** | 直撃 **`M²` DoT** | **[Torid](https://wfsim.app/weapons/Torid)** インカーノン、**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**、**[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** インカーノン |

---

## 2. 追加弾の性能が変わる仕組み（`MultiShotProjectileType`）

Warframe の投射物発射処理（`LotusWeaponProjectileFireBehavior`）には 2 つの投射物欄があります。
* **`projectileType`** は武器固有の `fireIterations`（`1` 発目から `B` 発目）に使われます。
* **`MultiShotProjectileType`** は**マルチショットで増えたすべての弾**（`B + 1` 発目から `N` 発目）に使われます。

**プレイヤー武器 27 種**には追加弾の重い粒子の軌跡やループ音を省くため、簡略版の `...MS` が用意されています。**23 種**は元の弾と戦闘性能が一致します。一方、**4 武器（5 形態）**では `MultiShotProjectileType` が別の投射物を参照します。多くは Prime 化や宿敵武器化する前の通常版に由来し、**追加弾のダメージ、クリティカル、状態異常率、減衰距離が変わります**。


### Latron Prime と Latron Wraith のインカーノン形態

特に注意したいのが **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノンです。
* **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** は `projectileType = PrimeLatronIncarnonAltFireWaveProj`、`MultiShotProjectileType = LatronIncAltFireWaveMSProj` で、追加弾は**通常版 [Latron](https://wfsim.app/weapons/Latron) の波動弾**です。
* **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** は `MultiShotProjectileType = ""` なので**全弾が Wraith の性能を維持**します。進化 II の基礎ダメージも Prime の `+6` に対し `+12` です。

| 武器と弾 | 直撃（衝撃） | 範囲（貫通 + 火炎） | クリティカル率 | 倍率 | 状態異常率 | 範囲期待値（クリティカル率 `+200%` / ダメージ `+120%`） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノン — **弾 `#1`** | `50` | **`140`** (`70 + 70`) | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`** (`100%`) |
| **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノン — **弾 `#2+`** | `50` | **`80`** (`40 + 40`, **`-42.9%`**) | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`** （`#1` の **`38.1%`**） |
| **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** インカーノン — **全弾** | `50` | **`100`** (`50 + 50`) | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`** (低下なし) |
| **[Latron](https://wfsim.app/weapons/Latron)** インカーノン — **全弾** | `50` | `80` (`40 + 40`) | `32%` | `3.0×` | `24%` | `510.1` |

* **進化の固定加算は両方の弾に適用**されます。**Riddled Target**（Prime の基礎ダメージ `+6`）で `#1` は `56 + 146`、`#2+` は `56 + 86`。**Critical Parallel**（基礎クリティカル率 `+24%`、基礎倍率 `+0.2×`）で `#1` は `68% / 3.6×`、`#2+` は `56% / 3.2×` になります。クリティカルの差は少し縮まりますが、範囲の `140` と `80` の差は変わりません。

#### 計算例　Latron Prime と Latron Wraith のインカーノン比較（クリティカル率 +200%、ダメージ +120%）

**Critical Delay**（クリティカル率 `+200%`）と **Vital Sense**（クリティカルダメージ `+120%`）の補正で計算します。基礎ダメージ進化（Prime `+6`、Wraith `+12`）と Wraith の発射速度差 `+10%`（`3.67` 対 `3.33`）は含めません。

| マルチショット `M` | **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** 範囲 | Prime 実効倍率と `M` の差 | **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** 範囲 | Wraith の対 Prime 比（範囲） | 同（1 射の合計） |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`** (追加なし / **Primary Acuity**) | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`** (**Split Chamber** `+90%`) | `1,796.6` | `1.34×` (`-29.3%`) | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`** (**Galvanized Chamber** 最大時) | `2,510.7` | **`1.88×`** (`-43.1%`) | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **1 射あたりの逆転点**は総ダメージで **`M = 1.37`**、範囲で **`M = 1.58`** です。**Split Chamber** の最大値に届く前に **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** が **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** を上回ります。発射速度（`3.67` 対 `3.33`）と進化 II（`+12` 対 `+6`）を含めると持続 DPS の差はさらに広がります。


### Tenet Detron のプライマリ射撃とマガジン一斉射撃

**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** では、クリティカル補正によってマルチショットの効果が比例計算を上回るか下回るかが**逆転**します。
* **プライマリ射撃**（`fireIterations = 10`）は `MultiShotProjectileType = .../CorpusHandShotgun/CannonProjectileMS` を指定します。**`#1–#10`** は **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)**、**`#11+`** は通常版 **[Detron](https://wfsim.app/weapons/Detron)** です。**放射線は `26` から `40`（`+53.8%`）に増えますが、クリティカルは `18% / 2.0×` から `4% / 1.5×` に低下し、減衰距離も `26–52 m` から `13–26 m` に半減します**。
* **セカンダリのマガジン一斉射撃**は `MultiShotProjectileType = ""`。**全弾が放射線 `26`、クリティカル率 `18%`、倍率 `2.0×`、状態異常率 `10%`、減衰 `26–52 m` を維持**します。
* 生成時の属性ボーナスと MOD は両方の弾に適用されます。火炎 `+50%` なら `#1–#10` の基礎は `39`、`#11+` は `60` です。

| 射撃モードと弾 | 基礎放射線 | クリティカル率 | 倍率 | 状態異常率 | 減衰（最低ダメージ） | MOD なしの平均 | クリティカル MOD 装着時の平均（率 `+187%` / ダメージ `+110%`） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **プライマリ — 弾 `#1–#10`** (**一斉射撃**は全弾) | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m` (`18`) | `30.68` | **`68.98`** |
| **プライマリ — 弾 `#11+`** （追加弾） | **`40`** (`+53.8%`) | **`4%`** (`-78%`) | **`1.5×`** | `9%` | **`13–26 m`** (`14`) | **`40.80`** (`+33.0%`) | **`49.87`** (`-27.7%`) |

#### 計算例　Tenet Detron のクリティカル補正の有無の比較（マルチショット +230% と +290%）

* **クリティカル補正なし**（率 `0%`、ダメージ `0%`）
  * マルチショット `+230%`（基本 `10` 発 + 追加 `23` 発 = `33` 発）でプライマリの平均は `10 × 30.68 + 23 × 40.80 =` **`1,245.2`**。基礎の `4.06×` で、一斉射撃の弾薬 1 発あたり `1,012.4` を **`+23.0%`** 上回ります。
* **クリティカル補正あり**（**Primed Pistol Gambit** `+187%` + **Primed Target Cracker** `+110%`）
  * マルチショット `+290%`（**Galvanized Diffusion** `+230%` + **Lethal Torrent** `+60%` = `39` 発）では、**`39` 発中 `29` 発（`74.4%`）のクリティカル率が `4%`、倍率が `1.5×`**。プライマリの平均は `10 × 68.98 + 29 × 49.87 =` **`2,136.1`**（`3.10×`）で、一斉射撃の `2,690.3`（`3.90×`）に対し **1 発あたり `-20.6%`**。減衰が `13–26 m` なので `13 m` を超えると差が広がります。


### Kuva Grattler と Grattler（大気圏内とアークウイング）

両アークウイングガンは宇宙で同じ追加弾（`GrattlerWavProjSpaceMS`、直撃 `100` + 爆発 `205`、クリティカル率 `25%`、倍率 `2.0×`、状態異常率 `25%`）を使い、**正反対の結果**になります。

| 武器と使用環境 | `#1`（直撃 + 爆発） | `#1` クリティカル / 異常 | `#2+`（直撃 + 爆発） | `#2+` クリティカル / 異常 | 比率（`#2+ ÷ #1`） | **Primed Dual Rounds**（`+110%`、`M = 2.1`） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** (大気圏内) | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×` (`-1.6%`) | `2.08×` (ほぼ比例) |
| **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** (アークウイング) | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`** (`+48.8%`) | `25% / 2.0× / 25%` | **`1.434×`** (**比例値を上回る**) | **`2.58×`** (`+22.7%`) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (アークウイング) | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`** (`-43.0%`) | `25% / 2.0× / 25%` | **`0.570×`** (`-43.0%`) | **`1.63×`** (`-22.5%`) |
| **[Grattler](https://wfsim.app/weapons/Grattler)** (大気圏内) | `225 + 310 = 535` | `25% / 2.0× / 25%` | *置換なし* | *同じ* | `1.000×` | `2.10×` (比例値どおり) |

* **アークウイング**時の **[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** は基本弾が `50 + 155` でも、`MultiShotProjectileType` は `GrattlerWavProjSpaceMS`（`100 + 205`）です。クリティカル込みの追加弾の期待値は **`+43.4%`** になります。

### 演出だけが変わる `MultiShotProjectileType` の 23 武器

クライアントの武器データを照合すると、他の **23 武器**は `MultiShotProjectileType` で軌跡と音声を省くだけで、**ダメージ、クリティカル、状態異常率、距離減衰は 100% 一致**します。
* **プライマリ（15 形態）**: **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**, **[Drakgoon](https://wfsim.app/weapons/Drakgoon)**, **[Mutalist Cernos](https://wfsim.app/weapons/Mutalist_Cernos)**, **[Bubonico](https://wfsim.app/weapons/Bubonico)**, **[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**, **[Paracyst](https://wfsim.app/weapons/Paracyst)**, **[Basmu](https://wfsim.app/weapons/Basmu)**, **[Shedu](https://wfsim.app/weapons/Shedu)**, **[Nataruk](https://wfsim.app/weapons/Nataruk)**（チャージ）, **[Alternox](https://wfsim.app/weapons/Alternox)**, **[Alternox Prime](https://wfsim.app/weapons/Alternox_Prime)**, **[Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)**, **[Phantasma](https://wfsim.app/weapons/Phantasma)**（セカンダリ）, **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（セカンダリ）, **[Latron](https://wfsim.app/weapons/Latron)** (インカーノン).
* **セカンダリ（8 種）**: **[Detron](https://wfsim.app/weapons/Detron)**, **[Mara Detron](https://wfsim.app/weapons/Mara_Detron)**, **[Kulstar](https://wfsim.app/weapons/Kulstar)**, **[Hystrix](https://wfsim.app/weapons/Hystrix)** (全 4 種の針), **[Hystrix Prime](https://wfsim.app/weapons/Hystrix_Prime)** (全 4 種の針), **[Kompressa](https://wfsim.app/weapons/Kompressa)**, **[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**, **[Laetum](https://wfsim.app/weapons/Laetum)** (インカーノン).

この一覧の武器では、追加弾に**隠れた性能低下はありません**。

---

## 3. マルチショットのダメージ変換（Arbucep と Vondar）

**[Arbucep](https://wfsim.app/weapons/Arbucep)**（`B = 6`、爆発・腐食・ガス・磁気・放射線・感染の属性固定ミサイル 6 発）と **[Vondar](https://wfsim.app/weapons/Vondar)**（`B = 6`、プライマリの散弾状の波動とセカンダリの追尾斉射）は `multishot_adds_damage: true` を使います。

```text
発射数 = B（常に 6 発、7 発以上にはならない）
1 発あたりのダメージ倍率 = M ÷ B = 1 + MS%（連続値、抽選なし）
直撃・爆発・DoT の Modded Base × (1 + MS%)
各ミサイルの状態異常率 = 変化なし（1×、M 倍されない）
```

1. **小数部分の抽選なし**。マルチショット `+110%`（`M = 12.6`）では、通常の 6 発武器は `12` 発（`40%`）か `13` 発（`60%`）になります。**[Arbucep](https://wfsim.app/weapons/Arbucep)** は `6` 発固定で、各弾に正確に **`2.10×`** が掛かります。
2. **DoT の基礎（`Modded Base`）にも適用**。**[Arbucep](https://wfsim.app/weapons/Arbucep)** の実測（マルチショット `+110%`、ガス弱点 `×1.5`）ではガス弾の爆発が `228 × 1.5 = 342` から `228 × 2.1 × 1.5 =` **`718`** に、ガス DoT の 1 ティックが `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`** に上がり、基礎に `2.1×` が入る計算と一致します。
3. **状態異常の抽選や命中回数は増えません**。ビームは合算時に基礎と状態異常率が両方増えて DoT が `M²` になります。**[Arbucep](https://wfsim.app/weapons/Arbucep)** は各弾の状態異常率が `34.9%`、**[Vondar](https://wfsim.app/weapons/Vondar)** は `11%` で固定です。直撃と DoT がともに **`1 + MS%` に比例**し、異常の蓄積速度や命中によるゲージ上昇速度は変わりません。**[Vondar](https://wfsim.app/weapons/Vondar)** のセカンダリ射撃のチャージにも 18 ヒットが必要です。

---

## 4. マルチショットが適用されない爆発と攻撃（`takes_multishot: false`）

### ヒットスキャンの範囲攻撃は射撃 1 回につき爆発 1 回

近接を除く**ヒットスキャンの範囲攻撃 17 形態**は、直撃が通常どおり `M×` になり、**爆発はトリガーを引くたびに 1 回（`1×`）**です。アーセナルでは範囲ダメージにも誤って `M` が掛かります。

```text
1 射の期待値 = M × D_direct + 1 × D_radial
マルチショット効率 = (M × D_direct + D_radial) ÷ (M × (D_direct + D_radial))
```

| 武器系統（17 形態） | 直撃基礎 | 範囲基礎（1 射 `1×`） | 半径 | 公称 `M = 3.3` | **`M = 3.3` の実効倍率** | 効率の低下 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[Zylok Prime](https://wfsim.app/weapons/Zylok_Prime)** (インカーノン) · **[Zylok](https://wfsim.app/weapons/Zylok)** (インカーノン) | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[Braton](https://wfsim.app/weapons/Braton)** / **MK1** / **Prime** / **Vandal** (インカーノン) | `50`–`70` | **`50`–`70`** (`50%` 相当) | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Burston](https://wfsim.app/weapons/Burston)** / **[Burston Prime](https://wfsim.app/weapons/Burston_Prime)** (インカーノン) | `3` · `13` | **`3` · `13`** (`50%` 相当) | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Battacor](https://wfsim.app/weapons/Battacor)** (チャージ) | `624` | **`624`** (`50%` 相当) | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[Ambassador](https://wfsim.app/weapons/Ambassador)** (チャージ) | `600` | **`800`** (`57%` 相当) | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[Trumna](https://wfsim.app/weapons/Trumna)** / **[Trumna Prime](https://wfsim.app/weapons/Trumna_Prime)** (プライマリ) | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[Opticor](https://wfsim.app/weapons/Opticor)** / **[Opticor Vandal](https://wfsim.app/weapons/Opticor_Vandal)** (チャージ・速射) | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **ゲーム内実測**では **[Braton Prime](https://wfsim.app/weapons/Braton_Prime)** インカーノンを `M = 2.5` で最短の 2 発だけ撃つと、直撃は約 `5` 発、**爆発は必ず `2` 回**です。爆発は射撃 1 回につき 1 回です。

### 投擲・特殊攻撃とビーム先端の球体

1. **攻撃全体が `takes_multishot: false` の 5 形態**。**[Ferrox](https://wfsim.app/weapons/Ferrox)**、**[Tenet Ferrox](https://wfsim.app/weapons/Tenet_Ferrox)**、**[Scourge](https://wfsim.app/weapons/Scourge)**、**[Scourge Prime](https://wfsim.app/weapons/Scourge_Prime)** の投擲と **[Enkaus](https://wfsim.app/weapons/Enkaus)** のセカンダリは、マルチショット MOD によるダメージ増加が `0%` です。
2. **ビーム先端の球体 31 種（`radius_takes_multishot: false`）**。**[Torid](https://wfsim.app/weapons/Torid)** インカーノン（半径 `2.3 m`）、**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**、**[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** インカーノン、**[Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal)**、**[Gaze](https://wfsim.app/weapons/gaze_primary)**（プライマリ）、**[Catabolyst](https://wfsim.app/weapons/Catabolyst)** などは、直撃した敵だけに合算した `M` が適用されます。球体の外縁だけに触れた敵と、そこからの連鎖は **`1×`** 固定です。詳細は[ビーム武器](/ja/mechanics/beam-weapons)を参照してください。

---

## 5. 比例しないケース　中央ビーム・単一オーブ・粘液の上限

### 中央ビームの本数固定（Phantasma と Phage）

複数のビームを放つショットガンは**中央の 1 本**が固定され、外周のビームだけが増えます。

```text
実効ビーム数 = 1 + (B - 1) × (1 + MS%)
```

| 武器 | 基礎 `B`（外周 + 中央） | マルチショット `+120%`（`2.2×`） | 比例値 | マルチショット `+230%`（`3.3×`） | 比例値 |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | `6` (`5 + 1`) | **`12.0`** (`2.00×`) | `13.2` (`-9.1%`) | **`17.5`** (`2.92×`) | `19.8` (`-11.6%`) |
| **[Phage](https://wfsim.app/weapons/Phage)** | `7` (`6 + 1`) | **`14.2`** (`2.03×`) | `15.4` (`-7.8%`) | **`20.8`** (`2.97×`) | `23.1` (`-10.0%`) |

中央の 1 本が固定されるため、実際の本数は単純計算の `B × (1 + MS)` より `8–12%` 少なくなります。合算の仕組みは変わらず、`12.0` 本や `17.5` 本が 1 ティックにまとまり、DoT は `M²` に比例します。

### オーブの連鎖対象数に変換（Grimoire セカンダリ）

**[Grimoire](https://wfsim.app/weapons/Grimoire)** のセカンダリは必ず**オーブを 1 個**だけ放ち、2 個以上にはなりません。`6 s` 後に**電気ダメージ `200` の爆発が 1 回（`takes_multishot: false`）**発生します。マルチショットで増えるのは `1 s` ごとのパルスが命中する敵の数です。最初の敵も含め、連鎖ごとに `100%` のダメージが入ります。

```text
パルスごとの命中対象数 = floor(3 × M)
```

| マルチショット `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **パルスあたりの命中数（実測）** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* **単体**には各パルスが 1 回ずつ命中するので、**[Grimoire](https://wfsim.app/weapons/Grimoire)** のセカンダリのダメージ増加は `0%` です。**集団**ではマルチショット `+1.0` ごとに毎秒 `3` 体多く命中し、各対象に電気 `280` と強制電気異常を与えます。魔導書の Invocation MOD のスタックも速く貯まります。

### 粘液の上限超過と起爆待ち（Stug と Stug インカーノン）

**[Stug](https://wfsim.app/weapons/Stug)**（上限 `10`）と **[Stug](https://wfsim.app/weapons/Stug)** インカーノン（上限 `5`）は、着弾時に追加弾も 1 個の粘液にまとまります。1 射で上限を超えると（通常版 `M > 10`、インカーノン `M > 5`）、**超過分は破棄され、即時起爆しません**。付着した時点で満タンでも `1.5 s` 後に爆発します。

---

## 6. 射撃時の処理規則

### 同じ弾道を進む追加弾と死体・貫通の関係

ゲーム内で敵の死亡、バースト射撃、**貫通距離**との関係を検証した結果は次のとおりです。
1. **倒れた敵が同じ射撃の残りの弾を吸収します**。弾薬 1 発分の弾は同じ弾道を進み、順番に判定されます。`#1` で敵を倒すと `#2..N` は死体に吸収され、後ろの敵に届きません。`#1` の範囲爆発は周囲の敵にも当たります。
2. **バーストは死体への吸収判定で 1 射扱い**です。**[Burston](https://wfsim.app/weapons/Burston)** の 3 点バーストを HP 1 の前列の敵に撃つと、**貫通距離**がなければ 3 発を消費して倒せるのは手前の敵だけです。
3. **貫通すると敵ごとにマルチショットを再抽選します**。敵 A を貫いて敵 B に当たると、B に対してマルチショット、クリティカル、状態異常を独立して判定します。手前の死体は貫通弾を遮りません。

### マルチショットが多いときの爆発異常の上限

**[Boar Prime](https://wfsim.app/weapons/Boar_Prime)** が 1 フレームに `17+` 発を放つ場合など、1 射の途中で敵の**爆発異常が 10 スタック**に達すると、次のように処理されます。
* 10 スタック目で半径 `5 m` の範囲爆発が起こり、**同じ射撃の残りの爆発異常はすべて破棄**されます。次の蓄積には持ち越されず、残りは `0` です。
* **アルケインは引き続き発動**します。破棄された分もアイコンが表示され、**カスケイディア エンパワード**など状態異常ごとに発動する効果が適用されます。16 回発生して起爆に使うのが 10 回でも、固定ダメージは 16 回入ります。

### インカーノン進化のマルチショットと弾薬消費

進化によるマルチショットの効果は、計算のどの段階に入るかで変わります。

| 種類 | 計算式 | 代表的な進化 | 倍率の適用方法 |
| --- | --- | --- | --- |
| **基礎への固定加算** | `(B + ΔB) × (1 + MS_mods)` | **[Bronco](https://wfsim.app/weapons/Bronco) / Prime**（*Rain of Lead*） | **すべてのマルチショット MOD が乗る** |
| **MOD と加算** | `B × (1 + MS_mods + ΔMS)` | **[Cestra](https://wfsim.app/weapons/Cestra)**（*Fortress Salvo*）、**[Latron](https://wfsim.app/weapons/Latron)**（*Riddled Target*）、**[Strun](https://wfsim.app/weapons/Strun)**（*Blazing Barrel*） | マルチショット MOD の補正値に直接加算 |
| **MOD 適用後に固定加算** | `B × (1 + MS_mods) + ΔFlat` | **[Torid](https://wfsim.app/weapons/Torid)**（*Final Fusillade* 最終弾 `+3`）、**[Furis](https://wfsim.app/weapons/Furis)**（*Stormburst* 1 スタック `+0.4`） | マルチショット MOD で増幅も希釈もされない |
| **弾薬消費型** | ダメージ増加は**追加弾 `M - B` のみ** | **[Torid](https://wfsim.app/weapons/Torid)**（*Plentiful Mayhem*）、**[Braton](https://wfsim.app/weapons/Braton)**（*Munitions Grit*） | `M = B` では **`0%`**。追加弾は弾薬・チャージを追加消費し、ビームでは `(M - 1)` の部分を強化 |

---

## 7. よくある誤解と実際の挙動

> [!MYTH]
> **Myth**: インカーノン形態の [Latron Prime](https://wfsim.app/weapons/Latron_Prime) はマルチショットの値にかかわらず [Latron Wraith](https://wfsim.app/weapons/Latron_Wraith) より 1 射のダメージが高い。
> **Reality**: **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノンの追加弾（`#2+`）は通常版 **[Latron](https://wfsim.app/weapons/Latron)**（範囲 `80`、クリティカル率 `32%`、倍率 `3.0×`、状態異常率 `24%`）になり、クリティカル率 `+200%`、クリティカルダメージ `+120%` での範囲期待値は `#1` の `38.1%` です。**[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** は性能低下がなく、進化 II の基礎も高いため（`+12` 対 `+6`）、`M = 1.6` を超えると **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** を上回ります（`M = 3.3` で 1 射の範囲ダメージが `+35.8%`）。

> [!MYTH]
> **Myth**: `MultiShotProjectileType` が設定された武器はすべて追加弾が弱い。
> **Reality**: `MultiShotProjectileType` を使う **27 武器**のうち **23 種**（**[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**、**[Laetum](https://wfsim.app/weapons/Laetum)**、**[Bubonico](https://wfsim.app/weapons/Bubonico)**、**[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)**、**[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[Nataruk](https://wfsim.app/weapons/Nataruk)**、**[Shedu](https://wfsim.app/weapons/Shedu)**、**[Mara Detron](https://wfsim.app/weapons/Mara_Detron)** など）は映像と音だけが違い、**戦闘性能は 100% 同じ**です。差があるのは **4 武器 / 5 形態**で、**[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)（アークウイング）**は追加弾の期待値が **`+43.4%`** 上がります。

> [!MYTH]
> **Myth**: [Tenet Detron](https://wfsim.app/weapons/Tenet_Detron) の追加弾の不具合は必ずダメージを下げる。
> **Reality**: `#11+` はクリティカル率 `4%`、倍率 `1.5×`、減衰 `13–26 m` ですが、**基礎放射線 `40`** は基本弾の `26` より `+53.8%` 高い値です。`13 m` 以内でクリティカル補正がない場合、プライマリは比例計算より **`+23%`**。クリティカル率 `+187%`、クリティカルダメージ `+110%` では、弾の置き換えがない**マガジン一斉射撃**に対して **`-20.6%`** です。

> [!MYTH]
> **Myth**: [Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok) インカーノンの爆発はアーセナル表示どおりマルチショットで増える。
> **Reality**: アーセナルの表示にかかわらず、**ヒットスキャンの範囲攻撃 17 形態**はすべて**トリガーを引くたびに爆発が 1 回**です（`takes_multishot: false`）。

> [!MYTH]
> **Myth**: マルチショットで [Arbucep](https://wfsim.app/weapons/Arbucep) の状態異常回数や [Grimoire](https://wfsim.app/weapons/Grimoire) のオーブ数が増える。
> **Reality**: **[Arbucep](https://wfsim.app/weapons/Arbucep)** と **[Vondar](https://wfsim.app/weapons/Vondar)** は固定の 6 発に正確に `(1 + MS%)` が掛かります。DoT 基礎にも適用され、状態異常の頻度増加は `0%` です。**[Grimoire](https://wfsim.app/weapons/Grimoire)** は常に **1 個**で、パルスごとの連鎖対象が **`floor(3 × M)`** 体になります。

> [!MYTH]
> **Myth**: 単体攻撃の銃でマルチショットを増やせば、敵を倒した後に余った弾が後ろの敵に当たる。
> **Reality**: 追加弾も同じ弾道を進むため、`#1` で倒すと残りは死体に吸収されます。後ろの敵に当てるには**貫通距離**（敵ごとにマルチショットを再抽選）か範囲爆発が必要です。

---

## 8. 早見表

| 質問 | 回答 |
| --- | --- |
| 追加弾の性能が変わる武器は？ | **4 武器 / 5 形態**。**[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** インカーノン（低下）、**[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** プライマリ（基礎上昇、クリティカル低下、減衰距離短縮）、**[Kuva Grattler](https://wfsim.app/weapons/Kuva_Grattler)** 大気圏内（クリティカル率・状態異常率 `-2%`）とアークウイング（**基礎 `+48.8%`**）、**[Grattler](https://wfsim.app/weapons/Grattler)** アークウイング（`-43%`）。 |
| Galvanized Chamber 装着時に **[Latron Wraith](https://wfsim.app/weapons/Latron_Wraith)** インカーノンが **[Latron Prime](https://wfsim.app/weapons/Latron_Prime)** を上回る理由は？ | Prime の `#2+` は通常版 **[Latron](https://wfsim.app/weapons/Latron)**（範囲 `80`、`32%/3.0×`）になり、Wraith は全弾が範囲 `100`、`48%/3.4×` を維持します。 |
| **[Tenet Detron](https://wfsim.app/weapons/Tenet_Detron)** の**マガジン一斉射撃**とプライマリ射撃でマルチショットの処理はどう違いますか？ | **マガジン一斉射撃**は `MultiShotProjectileType=""` のため、全弾（`100%`）が放射線 `26`、クリティカル率 `18%`、倍率 `2.0×`、減衰 `26–52 m` を維持します。プライマリ射撃の `#11+` は放射線 `40`、クリティカル率 `4%`、倍率 `1.5×`、減衰 `13–26 m` に変わります。 |
| **[Arbucep](https://wfsim.app/weapons/Arbucep)** と **[Vondar](https://wfsim.app/weapons/Vondar)** の DoT は増える？ | **はい**。直撃・爆発・DoT の `Modded Base` に `(1 + MS%)` が掛かります。ばらつきも追加の状態異常抽選もありません。 |
| **[Braton](https://wfsim.app/weapons/Braton) / [Burston](https://wfsim.app/weapons/Burston) / [Zylok](https://wfsim.app/weapons/Zylok)** インカーノンの効率が 35–41% 落ちる理由は？ | アーセナル表示と違い、ヒットスキャンの爆発は **`takes_multishot: false`** で 1 射につき 1 回です。 |
| **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phage](https://wfsim.app/weapons/Phage)** と **[Grimoire](https://wfsim.app/weapons/Grimoire)** セカンダリの違いは？ | **[Phantasma](https://wfsim.app/weapons/Phantasma)** / **[Phage](https://wfsim.app/weapons/Phage)** は中央固定（`1 + (B - 1) × (1 + MS)`）。**[Grimoire](https://wfsim.app/weapons/Grimoire)** はオーブ 1 個で、パルスごとに **`floor(3 × M)`** 体に連鎖します。 |
| **[Kuva Bramma](https://wfsim.app/weapons/Kuva_Bramma)**、**[Laetum](https://wfsim.app/weapons/Laetum)**、**[Kompressa Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[Coda Bubonico](https://wfsim.app/weapons/Coda_Bubonico)** の追加弾は弱い？ | **いいえ**。`MultiShotProjectileType` が演出だけを変える 23 武器は戦闘性能が 100% 一致します。 |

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

