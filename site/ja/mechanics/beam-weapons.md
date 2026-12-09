> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/ja/mechanics/beam-weapons | Simulator: https://wfsim.app/ja/mechanics/beam-weapons#beam-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/beam-weapons | Reuse: https://wfsim.app/ja/reuse

# ビーム武器

- **トリガー種別**: `ホールド`（照射型）— `1 ÷ 発射速度` 秒ごとに 1 ティックのダメージ判定を実行
- **弾薬効率**: 標準 **0.5 発/ティック** · インカーノンゲージおよび一部例外は **1.0/ティック**
- **ランプアップ曲線**: 武器下限（多くは **20%**）から開始し **0.6 秒**で最大到達、射撃停止後 **0.8 秒**維持し **1.2 秒**で減衰
- **マルチショット仕様**: ビームは **1 ティックに統合**：直撃 `× M`、状態異常 `× M`、クリティカル **1 回判定** → **DoT は `M²` 倍**
- **貫通距離**: 終端ダメージ球体（`radius > 0`）を持つビームは貫通距離を **0** に固定
- **ヘッドショット**: メインビーム直撃と貫通ヒットのみ有効（球体・連鎖・触手は胴体固定）


> [!TLDR] 要点まとめ — ビーム武器のビルドを変える 5 つのルール
> * **マルチショットで DoT が二乗（`M²`）に伸びる**：追加のマルチショット分は 1 ティックに統合され、状態異常の発生回数（`× M`）と 1 スタックあたりの基礎ダメージ（`× M`）の両方を掛け合わせます。火炎・毒・電気・ガス・切断では **3 倍マルチショットで DoT DPS が 9 倍**（通常ライフルの 3 倍）になります。
> * **1 ティック目は固定 20% ではない**：1 ティック目の着弾前にランプタイマーが `1 ÷ 発射速度` 秒ぶん事前進行するため、発射速度が高いほど 1 ティック目の着弾が早まり単ティック倍率は低くなります。さらにランプ上昇中に付与した DoT スタックはその低い倍率を永久にスナップショットします。
> * **短いリロードではランプが減衰しない**：射撃停止後も敵ごとに **0.8 秒**間は 100% ランプが維持されます。**[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（リロード 0.5 秒）は 100% を保ったまま撃ち続けられますが、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**（リロード 2.0 秒）は完全に初期状態へリセットされます。
> * **球体ビームでは貫通距離が無効**：終端ダメージ半径（`radius > 0`）を持つビーム — **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**、**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**、**[Catabolyst](https://wfsim.app/weapons/Catabolyst)** など — は貫通距離を強制的に **0** へ制限します。貫通距離 MOD は `radius == 0` の連鎖ビーム（**[Amprex](https://wfsim.app/weapons/Amprex)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Larkspur](https://wfsim.app/weapons/Larkspur)**）に温存しましょう。
> * **ビーム長 ≠ 連鎖距離**：**Sinister Reach**／**Ruinous Extension** が伸ばすのはメインビーム長（および **[Ocucor](https://wfsim.app/weapons/Ocucor)** の触手長）のみ、**Firestorm** が拡大するのは終端球体のみです。どちらも連鎖ホップ距離は延長しません。

## 主な計算式

| 仕様 | 計算式・定数 | 適用範囲と例外 |
| --- | --- | --- |
| **ティック速度と弾薬消費** | `ティック/秒 = 発射速度` · `0.5 発/ティック` | 全インカーノンゲージ、通常 **[Ignis](https://wfsim.app/weapons/Ignis)**、**[Atomos](https://wfsim.app/weapons/Atomos)**、通常 **[Nukor](https://wfsim.app/weapons/Nukor)**、**[Verglas](https://wfsim.app/weapons/Verglas)**、**[Basmu](https://wfsim.app/weapons/Basmu)**／**[Athodai](https://wfsim.app/weapons/Athodai)** セカンダリ射撃は `1.0/ティック` |
| **`k` ティック目のランプ倍率** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (FR × T_rise))` | 標準 `Floor = 0.20`、`T_rise = 0.6 s`；`Floor = 1.0` はランプ無し（**[Furis](https://wfsim.app/weapons/Furis) インカーノン**、**[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) セカンダリ**、**[Onos](https://wfsim.app/weapons/Onos) インカーノン**） |
| **維持猶予と減衰** | 待機 `0.8 s` 維持 → `1.2 s` かけて `0` へ線形減衰（計 `2.0 s`） | 敵ごとに独立したタイマー；減衰途中の再射撃はウォームリスタート |
| **統合マルチショット** | 直撃 `× M` · 状態異常 `× M` · クリティカル `1×` → **DoT `× M²`** | **[Phantasma](https://wfsim.app/weapons/Phantasma)**／**[Phage](https://wfsim.app/weapons/Phage)** は外周ビームのみスケーリング：`1 + (B - 1) × (1 + MS)` |
| **貫通距離ゲート** | `radius > 0` ⇒ 貫通距離を `0` に固定 | 敵体無限貫通（**[Ignis](https://wfsim.app/weapons/Ignis)**、**[Phantasma](https://wfsim.app/weapons/Phantasma)**、**[Cortege](https://wfsim.app/weapons/Cortege)**、**[Onos](https://wfsim.app/weapons/Onos)**、**[Athodai](https://wfsim.app/weapons/Athodai) セカンダリ射撃**）は別フラグ |

---

## 1. ビーム武器のティック処理

**ビーム武器**（`ホールド`トリガー）は個別の弾丸を撃つのではなく、トリガーを押し続けている間 `1 ÷ 発射速度` 秒ごとに 1 回のダメージティックを処理し、同一ターゲットに命中したマルチショット分のビームをすべて 1 ティックへ統合します。

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### 発射速度と弾薬効率

* **1 秒あたりのティック数**は MOD 適用後の**発射速度**と等しくなります。
* **1 マガジンあたりのティック数** = `マガジン容量 ÷ 1 ティック消費弾数`（多くのビームは `0.5`、例外は `1.0`）。
* **副次ヒットは弾薬消費ゼロ**：連鎖・終端球体・自動ロックビームは**追加の弾薬を消費しません**。
* **`1.0` 発/ティックの例外**：通常 **[Ignis](https://wfsim.app/weapons/Ignis)**（**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)** は `0.5`）、**[Atomos](https://wfsim.app/weapons/Atomos)**、通常 **[Nukor](https://wfsim.app/weapons/Nukor)**、**[Basmu](https://wfsim.app/weapons/Basmu)**（セカンダリ射撃）、**[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)**（セカンダリ射撃）、センチネル武器 **[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**、および**全インカーノンビームのチャージゲージ**。

#### 計算例：マガジン持続時間とインカーノンゲージ持続時間

* **[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**（`0.5` 発/ティック）：マガジン `90` ÷ `0.5` = `180` ティック ÷ 発射速度 `12` = **`15.0 秒`** 連続照射。
* **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**（`1.0` 発/ティック）：マガジン `80` ÷ 発射速度 `12` = **`6.67 秒`**（`13.33 秒` ではない）。
* **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**（`1.0` チャージ/ティック）：チャージ `170` ÷ 発射速度 `8` = **`21.25 秒`**。インカーノンゲージはマガジン容量や弾薬効率を無視します（例：プライマリ クラックスの弾薬効率効果は適用されませんが、状態異常確率ボーナスは適用されます）。


### マルチショット統合と状態異常 DoT の二乗（`M²`）スケーリング

通常のライフルではマルチショット `3.0` で 3 発の独立した弾丸が発射され、それぞれがクリティカルと状態異常を個別に判定します。一方、ビーム武器が単一ターゲットに命中する場合、抽選された整数マルチショット `M`（例：`2.8` なら 20% で `M = 2`、80% で `M = 3`）が **1 ティックに統合**されます：

| ターゲット上の性能 | 通常ライフル（`M` 発） | ビーム武器（統合 1 ティック） |
| --- | :---: | :---: |
| **直撃ダメージ** | `M` ヒット × `1×` ダメージ = **`M×`** | `1` ヒット × `M×` ダメージ = **`M×`** |
| **トリガーあたりの状態異常** | `M` 回抽選 × `SC` = **`M×`** | `1` ティック × `(M × SC)` = **`M×`**（`100%` 超で多重付与） |
| **DoT 1 スタックの基礎ダメージ** | 単発 `1×` 基礎ダメージ | **統合後 `M×` 基礎ダメージ** |
| **期待 DoT DPS（火炎／毒／電気／ガス／切断）** | **`M×`** | **`M²`**（発生数 `×M` × 単層基礎 `×M`） |
| **クリティカル判定** | `M` 回の独立抽選 | ティック全体で **1 回抽選**（期待値は同一、ブレは大きい） |

**マルチショットの重要な例外 2 つ：**
1. **中心ビーム固定ショットガン（**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[Phage](https://wfsim.app/weapons/Phage)**）**：マルチショットは**外周ビームのみ**を増やし、中心の 1 本は固定のままです：
   ```text
   実ビーム本数 = (基礎ビーム数 - 1) × (1 + マルチショット増加率) + 1
   ```
2. **終端球体の範囲ヒットはマルチショット無効**：メインビーム直撃、貫通ヒット、直撃起点の連鎖、**[Boar](https://wfsim.app/weapons/Boar) インカーノン**の自動ロックビームおよび連鎖、**[Ocucor](https://wfsim.app/weapons/Ocucor)** の触手はすべてマルチショットが乗ります。一方、終端**ダメージ球体（`radius > 0`）**に巻き込まれた非直撃ターゲット — およびそこから発生した連鎖 — にはマルチショットが乗らず **`1×` 固定**です。

> [!BUILD]
> DoT を主力とするビーム武器では、マルチショットが状態異常 DPS を二乗（`M²`）に押し上げるため最優先ステータスになります。**[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** でも `+120%` マルチショットで `6` 本から `12` 本（`2×`）になり、最大ランプ時の火炎 DPS はしっかり **4 倍（`4×`）** に跳ね上がります。

#### 計算証明：M² 火炎スケーリング、Hunter Munitions、中心ビーム計算

**1. ライフル vs ビームの火炎 DoT（基礎 `100`、`+100% 火炎`、状態異常確率 `30%`、`M = 3`）**
* **ライフル**：`3 × 30% = 0.9` スタック × `100` ティックダメージ（`100 × 0.5 × 2.0`）= 期待火炎ティック **`90`**（`3×`）。
* **ビーム**：統合状態異常 `90%`（`0.9` スタック）× `300` ティックダメージ（`300 × 0.5 × 2.0`）= 期待火炎ティック **`270`**（**`9×` — ライフルの 3 倍**）。

**2. 強制状態異常 MOD（Hunter Munitions、Internal Bleeding）：クリティカル率 100%、`M = 3`、`30%` 切断**
* **ライフル**：`3` 回抽選 × `30%` = `0.9` スタック × 基礎 `100` = **`90`**。
* **ビーム**：統合 `1` 回抽選 × `30%` = `0.3` スタック × 統合基礎 `300` = **`90`**。
* 期待 DPS は**完全一致** — ビームは発生回数が少ない代わりに 1 スタックが 3 倍重い切断になります。

**3. 中心ビーム固定（`+120%` マルチショット = `2.2×`）**
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（外周 5 + 中心 1）：`5 × 2.2 + 1 =` **`12.0` 本**（`13.2` ではない）。
* **[Phage](https://wfsim.app/weapons/Phage)**（外周 6 + 中心 1）：`6 × 2.2 + 1 =` **`14.2` 本**（`15.4` ではない）。


### 単ティック直撃・DoT の厳密計算式

```text
Direct Tick = Single-Beam Modded Damage × M × Ramp × Crit × Part × Faction × Final × Armor/Res

DoT Tick    = Single-Beam Base Damage × M × Ramp × Crit × Part × Faction
            × StatusCoeff × (1 + MatchingElement%) × Faction × (1 + StatusDamage%)
```

| 項 | 意味 |
| --- | --- |
| `Single-Beam Base Damage` | 武器基礎ダメージ × 基礎ダメージ MOD のみ（属性 MOD は含まない） |
| `M` | そのティックで抽選された整数マルチショット |
| `Ramp` | ターゲットの現在ランプ倍率（`Floor`〜`1.0`）。付与された全 DoT スタックが**永久にスナップショット** |
| `Crit` | `1 + CritTier × (CritDamage - 1)`（ヘッドショットクリティカル時はクリティカル倍率が 2 倍：`1 + k × (2×CD - 1)`） |
| `StatusCoeff` | 切断は `0.35` · 火炎・毒・電気・ガスは `0.50`（切断は `MatchingElement% = 0`） |
| `Faction` | `1 + 勢力 MOD + Roar` — DoT ティックでは **2 回（`F²`）** 乗算 |

---

## 2. ダメージ・ランプアップの挙動

ダメージ・ランプアップは単純な「20% → 100%」ゲージではなく、**敵 1 体ごとに独立して追跡される 5 段階のステートマシン**です。

```text
Ramp Multiplier (e.g. Torid Incarnon: 20% floor, 8 FR, 0.6s rise, 0.8s hold, 1.2s decay)
100% |                .--------- (0.8s grace hold) -------.
     |             .*                                      \
     |          .*                                          \  warm restart if
 37% |        *  <-- Tick 1 pre-advances 1/FR                \ fire resumes
 20% | . . . . . . . . . . . . . . . . . . . . . . . . . . . .\ . . floor
  0% +--------+-------+---------------------------------------+-----> Time
     0s    0.125s   0.625s (full)                        +0.8s  +2.0s (cold)
```


### ステージ 1：1 ティック目が発射速度で変動する理由（事前進行）

未ヒットの敵にビームを当てると、最初のティックは `1 ÷ 発射速度` 秒後に発生し、エンジンは **1 ティック目を計算する前にランプタイマーを `1 ÷ 発射速度` 秒ぶん進行させます**：

```text
Tick k Ramp Progress   = min(1, k ÷ (Fire Rate × T_rise))
Tick k Ramp Multiplier = Floor + (1 - Floor) × min(1, k ÷ (Fire Rate × T_rise))
```

発射速度を上げると 1 ティック目の*割合*が下がるのは、1 ティック目の着弾自体が早まるため（`0.066 s` 対 `0.156 s`）に過ぎません。`0.6 s` のランプ区間全体で見れば、発射速度が高いほど多くのティックが入り合計ダメージは増えます。

#### 計算例：Torid（インカーノン）と Phantasma Prime の 1 ティック目

**[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**（`Floor = 20%`、`T_rise = 0.6 s`）：
* **発射速度 `6.4`**（間隔 `0.156 s`）：進行度 `1 ÷ (6.4 × 0.6) = 26.04%` → 1 ティック目 = **`40.8%`**。
* **発射速度 `8.0`**（基礎、`0.125 s`）：1 ティック目 **`36.7%`** → 2 ティック目 **`53.3%`** → 3 ティック目 **`70.0%`** → 4 ティック目 **`86.7%`** → 5 ティック目（`0.625 s`）**`100.0%`**。
* **発射速度 `15.2`**（`+90%` 発射速度、`0.066 s`）：進行度 `1 ÷ (15.2 × 0.6) = 10.96%` → 1 ティック目 = **`28.8%`**（10 ティック目 `0.658 s` で最大到達）。

**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`Floor = 2%`、`T_rise = 0.6 s`）：
* 基礎**発射速度 `12`**：`1 ÷ 7.2 = 13.89%` → 1 ティック目 = `2% + 98% × 13.89% =` **`15.61%`**（俗に「初段約 15%」と言われる理由）。
* MOD 適用**発射速度 `24`**：`1 ÷ 14.4 = 6.94%` → 1 ティック目 = **`8.81%`**。


### ステージ 2：状態異常 DoT のスナップショット

ランプ上昇中に付与された火炎・毒・電気・ガス・切断の各スタックは、**そのティック時点のランプ倍率を基礎ダメージに永久固定**します。後から 100% ランプに到達しても既存スタックの威力は引き上げられません。

#### 計算例：Phantasma Prime のランプ区間における火炎スタック蓄積

基礎発射速度 `12`、下限 `2%`、合計基礎ダメージ `90`、`+90%` 火炎：
* 1 ティック目（`0.083 s`、**`15.6%`**）→ スタック基礎 `14.05`
* 2 ティック目（`0.167 s`、**`29.2%`**）→ スタック基礎 `26.30`
* 4 ティック目（`0.333 s`、**`56.4%`**）→ スタック基礎 `50.80`
* 7 ティック目（`0.583 s`、**`97.3%`**）→ スタック基礎 `87.55`
* 8 ティック目以降（`0.667 s`、**`100.0%`**）→ スタック基礎 `90.00`

結果：コールドスタートから最初の 10 スタック合計の火炎ティックは **`669–690`**（最大ランプ時の `855` より大幅に低い）に留まりますが、100% ランプ後に積む*次の* 10 スタックは満額 **`+855`** を上乗せします（`687 → 1,542`）。


### ステージ 3・4：維持猶予・減衰・ウォームリスタート

射撃が途切れる（リロード・回避・エイム切り替え）と、その敵のタイマーは**待機時間（idle）**を判定します：

```text
idle = Current Hit Time - Last Hit Time - (1 ÷ Fire Rate)

If idle ≤ Grace Delay (default 0.8 s):
    progress unchanged  → 100% preserved (zero decay)

If idle > Grace Delay:
    decay_duration = T_rise × Decay Divisor  (default 0.6 × 2 = 1.2 s; 2.0 s total with delay)
    progress = max(0, prev_progress - (idle - Grace Delay) ÷ decay_duration)
```

減衰途中で照射を再開すると、残存進行度（＋事前進行 `1 ÷ FR`）からの**ウォームリスタート**になります：
* **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)（リロード `0.5 s`）**：`idle ≈ 0.5 s ≤ 0.8 s` → **減衰ゼロで 100% ランプから再開**。
* **[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)（リロード `2.0 s`）**：`idle ≈ 2.0 s` で猶予 `0.8 s` と減衰 `1.2 s` を両方使い切るため、初期状態 **`31.1%`** へ完全リセット。

### ステージ 5：集団戦における敵ごとの独立タイマー

1. **敵 1 体につき 1 タイマー**：ランプ進行度は敵ごとに独立管理されます（例外として **[Tazicor](https://wfsim.app/weapons/Tazicor)** と **[Panthera](https://wfsim.app/weapons/Panthera) セカンダリ射撃**はビーム全体で 1 つのタイマーを共有）。
2. **同一ターゲットの全ヒット部位がタイマーを共有**：メインビーム、終端球体、貫通ヒット、連鎖はいずれも敵 X の同一タイマーを進行させます。
3. **同ティックの多重連鎖でも進行は 1 回のみ**：同じティックで 3 つの連鎖起点から敵 B に当たっても、敵 B の進行度は `1 ÷ FR` の 1 ステップ分しか進みません（3 倍にはならない）。
4. **撃破でタイマー破棄**：新しく湧いた敵は必ず `progress = 0` のコールドスタートになります。

#### タイムライン計算例：Torid（インカーノン）4 体同時戦闘（ウォームリスタート vs コールドリセット）

**条件**：**[Torid](https://wfsim.app/weapons/Torid)（インカーノン）** 発射速度 `8`（`0.125 s/ティック`、1 ティックあたり進行度 `+20.83%`）、下限 `20%`、上昇 `0.6 s`、猶予 `0.8 s`、減衰 `1.2 s`。
**配置**：**敵 A**（メイン直撃）· **敵 B**（`2 m`、`2.3 m` 球体内＋敵 A からの `75%` 連鎖）· **敵 C**（`5 m`、敵 B からの `75%` 連鎖）· **敵 D**（`12 m`、`t = 0.750 s` に敵 B の `56.25%` 2 ホップ圏内へ進入）。

| 時刻とイベント | 敵 A（直撃） | 敵 B（球体＋連鎖） | 敵 C（75% 連鎖） | 敵 D（途中参加） |
| --- | --- | --- | --- | --- |
| **`0.125 s`（1 ティック目）** A へ照射開始 | 進行 `20.8%` → **36.7%** | 2 重ヒットでも進行は **1 回** → **36.7%**（連鎖 `27.5%`） | 進行 `20.8%` → **36.7%**（`27.5%`） | 未命中 |
| **`0.625 s`（5 ティック目）** 継続照射 | **100.0%** | **100.0%** | **100.0%** | 未命中 |
| **`0.750 s`（6 ティック目）** A 撃破・B へ照準移動・D 進入 | **撃破**（新湧きは初期状態） | メイン対象へ移行、**100.0% を維持** | **100.0%** 維持（`75.0%`） | コールド開始 → **36.7%**（`20.6%`） |
| **`1.250 s`（`0.5 s` 中断）** `idle = 0.375 s ≤ 0.8 s` | — | **減衰ゼロ → 100.0%** | **減衰ゼロ → 100.0%** | 減衰ゼロ → 進行 `41.7%` → **53.3%** |
| **`2.750 s`（`1.5 s` 中断）** 進行度 `-47.9%` 減衰 | — | `52.1% + 20.8%` → **ウォーム 78.3%** | **ウォーム 78.3%** | `0% + 20.8%` → **コールド 36.7%** |

まったく同じ `1.5 s` の中断でも、最大到達済みだった敵 B・C は **78.3%** から復帰（2 ティックで 100% 回復）する一方、2 ティックしか当てていなかった敵 D は **36.7%** まで底打ちします。


### ビーム武器別のランプアップ下限

| 基礎下限 | 代表武器 | 特殊カーブ仕様（標準：`0.6 s` 上昇 / `0.8 s` 維持 / `1.2 s` 減衰） |
| :---: | --- | --- |
| **100%（ランプ無し）** | **[Furis](https://wfsim.app/weapons/Furis) / [MK1-Furis](https://wfsim.app/weapons/MK1-Furis)（インカーノン）**、**[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（セカンダリ）**、**[Onos](https://wfsim.app/weapons/Onos)（インカーノン）** | 1 ティック目から常に 100% ダメージ |
| **2%** | **[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 基礎発射速度 `12` → 1 ティック目 **15.6%** · 発射速度 `24` → **8.8%** |
| **10%** | **[Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime)（セカンダリ射撃）** | 上昇 `0.8 s`、猶予 `0 s`、ビーム共通タイマー |
| **20%** | **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**、**[Boar](https://wfsim.app/weapons/Boar)（インカーノン）**、**[Amprex](https://wfsim.app/weapons/Amprex)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Nukor](https://wfsim.app/weapons/Nukor)**、**[Spectra](https://wfsim.app/weapons/Spectra) / Vandal**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Ignis](https://wfsim.app/weapons/Ignis) / Wraith**、**[Ocucor](https://wfsim.app/weapons/Ocucor)**、**[Athodai](https://wfsim.app/weapons/Athodai) / Prime（セカンダリ射撃）**、**[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime**、**[Verglas](https://wfsim.app/weapons/Verglas) / Prime** | **[Basmu](https://wfsim.app/weapons/Basmu)** セカンダリ射撃は上昇 `0.5 s`（減衰 `1.0 s`）；**[Tazicor](https://wfsim.app/weapons/Tazicor)** はビーム共通タイマー |
| **30%** | **[Embolist](https://wfsim.app/weapons/Embolist)** | 標準 `0.6 s` カーブ |
| **40%** | **[Enkaus](https://wfsim.app/weapons/Enkaus)** | 標準 `0.6 s` カーブ |
| **50%** | **[Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta)** | **上昇 `1.0 s`**、**維持猶予 `2.0 s`**、**減衰 `2.0 s`** |
| **60% / 80%** | **[Convectrix](https://wfsim.app/weapons/Convectrix)**（プライマリ `60%`／セカンダリ射撃 `80%`） | 標準 `0.6 s` カーブ |
| **70%** | **[Phage](https://wfsim.app/weapons/Phage)** | ランプ有りビーム中で最も高い下限 |

> [!BUILD]
> 1〜2 ティックで倒れる雑魚集団では、下限の低いビームはほとんどの時間を 100% 未満で戦うことになります。そのため、**[Furis](https://wfsim.app/weapons/Furis)（インカーノン）**（下限 `100%`）や高速リロードの **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`0.5 s ≤ 0.8 s` 猶予内）は、カタログ DPS 以上の実戦火力を発揮します。

---

## 3. 射程・貫通距離・連鎖ターゲティング

### 射程上限と例外的な距離減衰
* ほとんどのビームは最大射程まで **100% ダメージ**を与え、射程を超えた瞬間に **0** になります。
* **例外的な距離減衰ビーム**：**[Furis](https://wfsim.app/weapons/Furis)（インカーノン）**（`10–16 m` 線形減衰）、**[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst)**（`9–19 m` で約 `2%` まで減衰）。
* **Sinister Reach / Ruinous Extension** はメインビーム長（および **[Ocucor](https://wfsim.app/weapons/Ocucor)** の触手長）のみ延長し、**連鎖ホップ距離は一切伸ばしません**。

### 2 種類の独立した貫通仕様

| 仕組み | 動作ルール | 対象武器 |
| --- | --- | --- |
| **終端半径ゲート（`radius > 0`）** | 貫通距離を強制的に **`0`** へ制限（固有・MOD とも無効化）。 | **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**、**[Ignis](https://wfsim.app/weapons/Ignis) / Wraith**、**[Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal)**、**[Gaze](https://wfsim.app/weapons/gaze_primary)（プライマリ）**、**[Catabolyst](https://wfsim.app/weapons/Catabolyst) / Coda**、**[Embolist](https://wfsim.app/weapons/Embolist)**、**[Cortege](https://wfsim.app/weapons/Cortege)**。（**[Boar](https://wfsim.app/weapons/Boar) インカーノン**も貫通無効） |
| **固有の敵体無限貫通** | 貫通距離とは別フラグで敵の体を無制限に貫通（壁は `radius == 0` かつ地形貫通がない限り止まる）。 | **[Ignis](https://wfsim.app/weapons/Ignis) / Wraith**、**[Cortege](https://wfsim.app/weapons/Cortege)**、**[Phantasma](https://wfsim.app/weapons/Phantasma) / Prime**、**[Onos](https://wfsim.app/weapons/Onos)（インカーノン）**、**[Athodai](https://wfsim.app/weapons/Athodai) / Prime（セカンダリ射撃）**（地形貫通 `+2 m`）。 |
| **マルチ起点貫通連鎖（`radius == 0`）** | 人型敵の胴体厚は約 `0.5 m`。貫通した各敵が**直撃扱い**（マルチショット有効・ヘッドショット可能）となり、**それぞれ独立した連鎖セットを発生**させる。 | **[Amprex](https://wfsim.app/weapons/Amprex)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime**。 |

### ヘッドショットの適用境界
**ヘッドショットできるのはメインビーム直撃（貫通ヒット含む）のみ**です（**[Athodai](https://wfsim.app/weapons/Athodai) / Prime セカンダリ射撃**は `1×` 固定）。終端球体、連鎖、自動ロック副ビーム、キル生成触手はすべて胴体固定になります。

### 連鎖経路の決定ルール
1. **地形と視線（LoS）を無視**：3D の敵間距離がホップ射程内かだけで判定します。
2. **未ヒット優先 → 最短距離優先**：同ティックに複数起点が連鎖する際、そのティックでまだどの連鎖にも当たっていない敵を優先（近い順）し、範囲内に残っていない場合のみ既ヒットの敵へ再命中できます。
3. **1 本の連鎖は折り返さない**：同一ターゲットへの重複ヒットは必ず**別々の起点**から発生します。
4. **静止配置なら完全に決定的**に経路が決まります。

> [!BUILD]
> **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**、**[Boar](https://wfsim.app/weapons/Boar)（インカーノン）**、**[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)** に貫通距離 MOD を積んでも連鎖起点は増えません。反対に **[Amprex](https://wfsim.app/weapons/Amprex)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)** へ **`+2.2 m` 貫通距離**を積むと、並んだ敵を貫いて 3 つの独立した直撃連鎖起点を作れるため、集団戦の総火力が最大 3 倍に伸びます。

---

## 4. ビーム武器の 6 類型

| 類型 | 範囲拡散の仕組み | 副次マルチショット | ヘッドショット | 貫通 MOD | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1. 単線・広幅** | 単一ビーム（広幅掃射・敵体貫通あり） | メインのみ | メインのみ | 可 | **[Furis](https://wfsim.app/weapons/Furis)（インカーノン）**、**[Synapse](https://wfsim.app/weapons/Synapse)**、**[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)（セカンダリ射撃）** |
| **2. 固有マルチビーム** | `2–7` 本のビームが単一目標で統合 | 全本（2A）／外周のみ（2B） | メインのみ | 可 | **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[Phage](https://wfsim.app/weapons/Phage)**、**[Convectrix](https://wfsim.app/weapons/Convectrix)**、**[Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta)**、**[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（セカンダリ）** |
| **3. 終端球体** | 着弾点に `radius > 0` のダメージ球体 | **不可**（球体縁は `1×`） | メインのみ | **不可**（`0`） | **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**、**[Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal)**、**[Gaze](https://wfsim.app/weapons/gaze_primary)（プライマリ）**、**[Catabolyst](https://wfsim.app/weapons/Catabolyst)**、**[Embolist](https://wfsim.app/weapons/Embolist)** |
| **4. 連鎖型** | 幾何減衰（4A）／固定比率（4B）／扇状分岐（4C） | **可**（直撃起点） | メインのみ | **可** | **[Amprex](https://wfsim.app/weapons/Amprex)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)**、**[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（プライマリ）** |
| **5. 複合マルチ起点** | 球体＋連鎖（5A）／自動ロック＋連鎖（5B） | 直撃・ロック：**可** · 球体縁：**不可** | 照準目標のみ | **不可** | **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）**、**[Boar Prime](https://wfsim.app/weapons/Boar_Prime)（インカーノン）** |
| **6. キル触手** | キルごとに独立した 100% ビームを生成 | **可** | メインのみ | 可 | **[Ocucor](https://wfsim.app/weapons/Ocucor)** |

### 類型 1：単線・広幅ビーム
* **プライマリ**：**[Synapse](https://wfsim.app/weapons/Synapse) / [Coda Synapse](https://wfsim.app/weapons/Coda_Synapse)**、**[Flux Rifle](https://wfsim.app/weapons/Flux_Rifle)**、通常 **[Glaxion](https://wfsim.app/weapons/Glaxion)**、**[Enkaus](https://wfsim.app/weapons/Enkaus)**
* **セカンダリ**：**[Furis](https://wfsim.app/weapons/Furis) / [MK1-Furis](https://wfsim.app/weapons/MK1-Furis)（インカーノン）**（[Furis](https://wfsim.app/weapons/Furis) は幅 `0.48 m`、MK1 は細線、`10–16 m` 減衰、**ランプ無し**）、**[Athodai](https://wfsim.app/weapons/Athodai) / [Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)（セカンダリ射撃）**（幅 `1.6 m`／`4.0 m` マガジン全弾照射、地形貫通 `2 m`＋敵体無限貫通、ヘッド `1×`）、**[Gammacor](https://wfsim.app/weapons/Gammacor) / [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor)**、**[Spectra](https://wfsim.app/weapons/Spectra) / Vandal**、通常 **[Cycron](https://wfsim.app/weapons/Cycron)**（バッテリー）、通常 **[Nukor](https://wfsim.app/weapons/Nukor)**
* **センチネル／アークガン**：**[Verglas](https://wfsim.app/weapons/Verglas) / [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[Artax](https://wfsim.app/weapons/Artax)**、**[Cortege](https://wfsim.app/weapons/Cortege)**（敵体無限貫通）

### 類型 2：固有マルチビーム統合型
* **2A · 全本スケーリング**：**[Quanta](https://wfsim.app/weapons/Quanta) / Vandal / [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta)**（`2` 本、射程 `50 m`）、**[Convectrix](https://wfsim.app/weapons/Convectrix)**（切断ビーム `2` 本、下限 `60% / 80%`、状態異常 `45%`）、**[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（セカンダリ Kitgun）**（自動追尾触手 `5` 本、`1 m` 貫通、**ランプ無し**；基礎状態異常を 5 本で分割 — 例：`39% → 7.8%`/本；追加マルチショットは触手 1 本あたりの状態異常確率を希釈しない）。
* **2B · 外周のみスケーリング（中心固定例外）**：**[Phantasma](https://wfsim.app/weapons/Phantasma) / [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)**（外周 `5`＋中心 `1` = `6` 本、敵体無限貫通、下限 `2%`）、**[Phage](https://wfsim.app/weapons/Phage)**（外周 `6`＋中心 `1` = `7` 本、基礎感染、下限 `70%`）。

### 類型 3：終端ダメージ球体ビーム
着弾点または最大射程端に球状ダメージ領域（`radius > 0`）を生成します。別個の爆発ではなく距離減衰も無し、直撃目標への重複命中無し、球体縁の巻き込み目標は**マルチショット無効・ヘッドショット不可**、貫通距離は **`0`** に固定、**Firestorm / Primed Firestorm** で拡大可能、**プライマリ コンプレッションの効果は 0%** です。
* **対象武器**：**[Ignis](https://wfsim.app/weapons/Ignis) / [Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**（`3.0 m` 球体＋敵体無限貫通）、**[Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal)**（`2.0 m`）、**[Gaze](https://wfsim.app/weapons/gaze_primary)（プライマリ）**（`3.0 m`）、**[Catabolyst](https://wfsim.app/weapons/Catabolyst) / [Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst)**（`0.7 m`＋急減衰＋リロードグレネード）、**[Embolist](https://wfsim.app/weapons/Embolist)**（`1.0 m`、下限 `30%`）。

### 類型 4：連鎖ビーム

| 細分類 | 連鎖ルール | 対象武器と厳密パラメータ |
| --- | --- | --- |
| **4A · 幾何減衰直列** | `k` ホップ目が起点の `decay^k` 倍 | **[Amprex](https://wfsim.app/weapons/Amprex)**（`3` ホップ / `10 m` / `50%`：`50→25→12.5%`）· **[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**（`3` / `8 m` / `50%`）· **[Atomos](https://wfsim.app/weapons/Atomos)**（`3` / `7 m` / `75%`）· **[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime**（`3` / `6 m` / `80%`；アークウイング時 `30 m`）· **[Gaze](https://wfsim.app/weapons/gaze_primary)（セカンダリ）**（`2` / `5 m` / `20%`、貫通 `1 m`）· **[Basmu](https://wfsim.app/weapons/Basmu) セカンダリ射撃**（`2` 本＋`5` / `7 m` / `50%`）· **[Tazicor](https://wfsim.app/weapons/Tazicor)**（`3` / `5 m`） |
| **4B · 固定比率直列** | 全ホップが**固定割合**（累積減衰なし） | **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**（`2` ホップ / `9 m` / 各固定 **`50%`**）· **[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**（`2` ホップ / `8 m` / 各固定 **`60%`**、固有貫通 `1 m`＋バッテリー） |
| **4C · 扇状分岐** | プライマリ目標から同時に複数分岐 | **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（プライマリ Kitgun）**（`6 m` 以内へ同時 `3` 分岐、各固定 **`70%`**） |

### 類型 5：複合マルチ起点連鎖
* **5A · 球体＋連鎖**：**[Torid](https://wfsim.app/weapons/Torid)（インカーノン）** — `2.3 m` 終端球体に入ったすべての敵が、それぞれ独立した 5 ホップ連鎖の起点になります。
* **5B · 自動ロック＋連鎖**：**[Boar](https://wfsim.app/weapons/Boar) / [Boar Prime](https://wfsim.app/weapons/Boar_Prime)（インカーノン）** — `10°` 内の最大 **3 体**を同時ロックし、各目標から **2 ホップ**（`10 m`、`80%` 幾何減衰）連鎖して 1 ティック最大 **9 体**に命中します。

### 類型 6：キル生成独立ビーム
* **[Ocucor](https://wfsim.app/weapons/Ocucor)**：条件を満たすキルごとに **100% 独立したエネルギー触手**を生成（最大 `4` 本、捕捉 `40°`／維持 `60°`、射程 `20 m`、**Ruinous Extension** とマルチショット有効、ヘッドショット不可；リロードまたはマガジン空で消滅）。単体目標に対して触手が曲がって向かう演出は見た目のみで、**追加ダメージ 0・追加状態異常 0** です。

> [!NOTE] 例外的なホールドトリガー武器
> **[Onos](https://wfsim.app/weapons/Onos)（インカーノン）**は物理投射物を連続発射します（貫通 `5 m`＋敵体無限貫通、ランプ無し）。**[Panthera](https://wfsim.app/weapons/Panthera) / [Panthera Prime](https://wfsim.app/weapons/Panthera_Prime) セカンダリ射撃**は浮遊ソーブレードを展開します（下限 `10%`、上昇 `0.8 s`、ビーム共通タイマー）。どちらも標準的なビーム連鎖・球体仕様には従いません。

---

## 5. 代表武器の詳細解説

### Torid（インカーノン）— 球体×連鎖の幾何計算と逆転する GunCO

* **通常形態（グレネード＋毒雲）**：毒直撃 `100`＋`3 m` 毒雲（毒 `40`/秒 × `10 s`）；複数弾の**毒雲は独立重複**します。**直撃 5 回**で `170` のインカーノンゲージが満タン（`34`/ヒット；マルチショット分も加算、毒雲は不可、ヘッドショット不要）。
* **インカーノン形態（ビーム）**：毒 `51` · クリティカル率 `29%` · クリティカル倍率 `3.1×` · 状態異常確率 `39%` · 発射速度 `8` · `1.0` チャージ/ティック（`21.25 s` ゲージ）· 射程 `37 m` · 下限 `20%`（発射速度 `8` で 1 ティック目 **`36.7%`**）· 貫通距離**無効**。
* **5 つの主要仕様**：
  1. **逆転する GunCO 仕様**：通常形態（グレネード＋毒雲）は**乗算**かつ **進化 II 固定基礎値を含む**。インカーノンビームは**加算**かつ **進化 II 固定基礎値を除外**（進化後パネルに対する GunCO の伸びが半減）。
  2. **進化 II Plentiful Mayhem**：追加マルチショットを `1.6×` に拡大（パネル MS `3.3` → 実効 `1 + 2.3 × 1.6 = 4.68`；DoT 約 `2.01×`）する一方、消費も約 `3.3` チャージ/ティックへ増加（ゲージ約 `6.4 s`）。
  3. **`2.3 m` 球体ゲートにより貫通距離は `0` 固定**。
  4. **MOD・アルケイン制限**：**Sinister Reach / Combustion Beam** は装備不可；**プライマリ コンプレッション**は通常毒雲に `100%` 有効、インカーノンビームでは **`0%`**。
  5. **マガジン系進化**：進化 II Final Fusillade の最終弾 `+3` MS と進化 III Extended Volley の `+9` マガジンは通常形態のみ適用。

#### 計算例：Torid（インカーノン）の幾何配置と GunCO 計算

**1. `2.3 m` 球体 × 独立 5 ホップ連鎖（`7 m`、`75%` 幾何減衰）**
完全な 5 ホップ起点 1 つあたりの合計倍率は `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`**（6 ヒット）。敵の胴体半径 `0.25 m` を加味すると（`到達半径 = 球体半径 + 0.25 m`）：
* **単体目標**：常に `1` ヒット（**`1.00×`**）；爆発範囲 MOD は無意味。
* **`3.0 m` 間隔の `3×3` 格子（範囲 MOD なし）**：到達 `2.55 m < 3.0 m` → **`1` 起点**（`6` ヒット、**`3.29×`**）。
* **同配置に Firestorm（`+24%`）／Primed Firestorm（`+44%`）**：到達 `3.10 m`／`3.56 m > 3.0 m` → **`4` 起点**を捕捉（`24` ヒット、**`13.15×`** — 正確に **`4.00×`** 増加）。間隔 `2.34 m` なら `+44%` で **`6` 起点**（`36` ヒット、**`19.73×`**）。
* **`3×` マルチショット時の分離**：直撃起点 1 つ＋その連鎖 5 本（`6` ヒット）のみ `3×` マルチショット（DoT `9×`）を受け、球体縁起点 3 つ＋その連鎖 15 本（`18` ヒット）は **`1×`** のままです。

**2. 進化 II Final Fusillade（`+51` 基礎）を除外する加算 GunCO**
パネル表記は `102`（`51 + 51`）、素のクリティカル（`3.1×`）= `316`。GunCO 1 スタック（`+40%`）＋状態異常 1 種でのヒットは **`380`** = `(102 + 51 × 0.4) × 3.1` となります（`102` 全体に掛けた `443` にはなりません）。


### Phantasma Prime — 下限 2%・ウォームリロード・中心ビーム
* 固有ビーム `6` 本（外周 `5`＋中心 `1`）、`15` ダメージ/本（計 `90`）、状態異常確率 `22.2%`/本、発射速度 `12`、`0.5` 発/ティック（マガジン `11` = `1.83 s`）、**リロード `0.5 s`**、敵体無限貫通、**下限 `2%`**。
* `0.5 s ≤ 0.8 s` の維持猶予内にリロードが終わるため、同じ敵への照射再開時は **100% ランプを維持**でき、下限付近の `15.6%` へ落ちるのは新しい敵へ切り替えたときだけです。

#### 計算例：Phantasma Prime に +120% マルチショット（Hell's Chamber）

1. **発射速度 `12` の 1 ティック目**：`2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → `+90%` 火炎時、1 ティック目の火炎ティックは **`13`**（最大ランプ時は **`85.5`**）。
2. **`+120%` マルチショット追加**：外周のみスケーリングにより `5 × 2.2 + 1 =` **`12.0` 本**（ちょうど `2×`）。ティック状態異常確率は `266.4%` に倍増、最大ランプ時の単スタック火炎も `171.0` に倍増し、最大ランプ火炎 DPS は **`4.0×`** に達します。


### Kuva Nukor と Amprex — 固定連鎖 vs 幾何減衰連鎖と貫通距離
* **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)（固定比率連鎖）**：`2` ホップ / `9 m` / 各固定 **`50%`** → 3 体合計 `100% + 50% + 50% =` **`200%`**（2 ホップ目が `25%` に落ちない）。さらに `5.0×` クリティカル倍率、`50%` 状態異常確率、GunCO に計上される隠し永続**マイクロウェーブ**異常を持ちます。
* **[Amprex](https://wfsim.app/weapons/Amprex)（幾何減衰＋貫通多重起点）**：`3` ホップ / `10 m` / `50%` 幾何減衰 → 単起点合計 `100% + 50% + 25% + 12.5% =` **`187.5%`**。**`+2.2 m` 貫通距離**で並んだ人型敵 3 体（各 `0.5 m`）を貫通すると、3 体すべてが直撃連鎖起点となり合計 **`562.5%`**（**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Larkspur](https://wfsim.app/weapons/Larkspur) / Prime** も同一ルール）。

### Boar Prime（インカーノン）と Ocucor — 自動ロック vs キル触手

| 項目 | [Boar Prime](https://wfsim.app/weapons/Boar_Prime)（インカーノン） | [Ocucor](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **発動条件** | 即時発動（キル不要） | 条件を満たすキルごとに触手 `1` 本（最大 `4`）；リロード／残弾 0 で消滅 |
| **単体目標** | メインビーム `1` 本のみ | メインビーム `1` 本のみ（曲がる触手は見た目のみ — **追加ダメージ・状態異常 `0`**） |
| **複数目標** | `10°` 内の `3` 体をロックし各 `2` ホップ連鎖（`10 m`、`80%` 幾何）→ 最大 **`9` 体**（ピーク `7.32×`） | 触手 `4` 本で **`5` 体**（`40°`）へ各 `100%`（連鎖なし） |
| **マルチショットとヘッドショット** | 全 `3` 本と連鎖に MS 有効；**照準目標のみ**ヘッドショット可能 | 全 `4` 触手に MS 有効、**ヘッドショット不可**；メイン直撃および全状態異常キルで触手生成（触手直撃キルは不可） |
| **貫通距離** | **無効** | メインビームで有効 |

### Ignis Wraith と Vermisplicer（プライマリ／セカンダリ）
* **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)**：射程 `27 m` の敵体無限貫通（貫通した敵にはマルチショット有効）＋距離減衰のない `3.0 m` 終端球体（到達 `30 m`；球体縁はマルチショット・ヘッドショット無効）。`3 m` 半径ゲートにより貫通距離は **`0`** 固定（壁貫通不可、貫通 MOD 無効）。
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（プライマリ）**（類型 4C）：下限 `20%`（上昇 `0.6 s`）；`6 m` 以内に固定 `70%` で最大 `3` 分岐。
* **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（セカンダリ）**（類型 2A）：**ランプ無し（下限 `100%`）**、自動追尾触手 `5` 本＋貫通 `1 m`；基礎状態異常を 5 本で分割（`39% → 7.8%`/本；MOD のマルチショットは 1 本あたりの状態異常確率を希釈しない）。

---

## 6. 主力ビーム武器クイックリファレンス

> [!NOTE]
> **基礎 1 ティック目**は `Floor + (1 - Floor) × min(1, 1 ÷ (Base FR × T_rise))` で算出され、MOD で発射速度を変えると動的に変化します。

| 武器 | 類型 | 基礎 FR | 弾薬/ティック | 下限 → 基礎 1 ティック目 | 範囲拡散 | 貫通 MOD | 主な固有仕様 |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[Torid](https://wfsim.app/weapons/Torid)（インカーノン）** | 5A | 8 | 1.0（ゲージ） | 20% → **36.7%** | `2.3 m` 球体；各敵から 5 ホップ連鎖（`7 m`、75%） | **不可** | 球体は Firestorm 有効；加算 GunCO は進化 II 除外 |
| **[Boar Prime](https://wfsim.app/weapons/Boar_Prime)（インカーノン）** | 5B | 8 | 1.0（ゲージ） | 20% → **36.7%** | `10°` 自動ロック 3 体、各 2 ホップ連鎖（`10 m`、80%） | **不可** | 全 3 本・連鎖に MS 有効；照準目標のみヘッド可 |
| **[Ocucor](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | 最大 4 本 × 100% キル触手（`40°`、`20 m`） | 可 | 触手 MS 有効・ヘッド不可；リロード／残弾 0 で消滅 |
| **[Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | 固有の敵体無限貫通 | 可（壁） | 外周 5＋中心 1 = 6 本；`0.5 s` リロードで 100% 維持 |
| **[Phage](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | エイムで収束するビーム | 可 | 外周 6＋中心 1 = 7 本；基礎感染；ランプ有り最高下限 |
| **[Convectrix](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | なし（固有貫通 `0.6 m`） | 可 | 切断重視の 2 本ビーム、基礎状態異常 `45%` |
| **[Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | なし（通常最長 `50 m`） | 可 | 2 本ビーム；上昇 `1.0 s`、維持猶予 `2.0 s` |
| **[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 ホップ / `9 m` / 固定 **50%** | 可 | `5.0×` クリ倍率；隠しマイクロウェーブが GunCO 対象 |
| **[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 ホップ / `8 m` / 固定 **60%** | 可（`1 m`） | バッテリー式；貫通マルチ起点連鎖 |
| **[Amprex](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 ホップ / `10 m` / 50% 幾何 | 可 | 貫通マルチ起点連鎖 |
| **[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 ホップ / `8 m` / 50% 幾何 | 可 | 貫通マルチ起点連鎖；`2.0 s` リロードでランプ完全消失 |
| **[Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 ホップ / `6 m` / 80% 幾何（`50 m`） | 可 | アークガン（AW 時連鎖 `30 m`）；貫通マルチ起点 |
| **[Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | `3.0 m` 球体＋敵体無限貫通 | **不可** | 敵体貫通は別フラグ；Firestorm 有効；コンプレッション 0% |
| **[Catabolyst](https://wfsim.app/weapons/Catabolyst) / Coda** | 3 | 12 | 0.5 | 20% → **31.1%** | `0.7 m` 球体＋`9–19 m` 減衰＋グレネード | **不可** | `0.7 m` 半径により貫通距離 `0` 固定 |
| **[Furis](https://wfsim.app/weapons/Furis)（インカーノン）** | 1 | 12 | 1.0（ゲージ） | **100%（ランプ無し）** | 幅 `0.48 m`（`10–16 m` 減衰） | 可 | 1 ティック目から 100%；加算 GunCO は進化 II 除外 |
| **[Athodai Prime](https://wfsim.app/weapons/Athodai_Prime)（セカンダリ射撃）** | 1 | 12 | 1.0 | 20% → **31.1%** | 幅 `4.0 m`＋敵体無限貫通（`16 m`） | 可（`2 m`） | マガジン全弾消費；ヘッドショット倍率 `1×` 固定 |
| **[Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary)（プリ／セカ）** | 4C / 2A | 12 | 0.5 | プリ 20%→31.1% / セカ **100%** | プリ：`70%` × 3 分岐（`6 m`）；セカ：5 触手 | 可（セカ `1 m`） | セカンダリはランプ無し；5 触手で基礎状態異常を分割 |
| **[Verglas Prime](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | なし | 可 | `1.0` 発/ティック；センチネルは胴体狙い（ヘッド `0`） |

---

## 7. よくある誤解と真実

> [!MYTH]
> **Myth**: 1 ティック目は常に固定 20%（[Phantasma](https://wfsim.app/weapons/Phantasma) は 15%）であり、トリガーを離すとランプは即座にリセットされる。
> **Reality**: ランプタイマーは 1 ティック目の処理前に `1 ÷ 発射速度` 秒ぶん事前進行するため、1 ティック目の倍率は発射速度に応じて動的に変化します（**[Phantasma](https://wfsim.app/weapons/Phantasma)** の真の下限は `2%` であり、`15.6%` になるのは発射速度 `12` のときのみ）。また射撃停止後も敵ごとに `0.8 s` 間は 100% が維持され、その後線形に減衰します。

> [!MYTH]
> **Myth**: ビーム武器でもマルチショットは通常ライフルと同じ線形スケーリングになる。
> **Reality**: 直撃ダメージと異常発生数は線形（`M`）ですが、統合マルチショットにより異常 1 スタックの基礎ダメージも `M` 倍になるため、DoT（火炎／毒／電気／ガス／切断）は**二乗（`M²`）**で伸びます。例外として **[Phantasma](https://wfsim.app/weapons/Phantasma)**／**[Phage](https://wfsim.app/weapons/Phage)** の中心ビームおよび終端球体の範囲ヒットにはマルチショットが乗りません。

> [!MYTH]
> **Myth**: ビーム武器は 1 ティックで 1 回しか抽選されないため Hunter Munitions が弱い。
> **Reality**: 統合ティックの 30% 抽選は 1 回ですが、発生した切断スタックは統合後の `M×` 基礎ダメージを引き継ぐため、長期期待 DPS は通常武器と完全に一致します。

> [!MYTH]
> **Myth**: ビーム射程 MOD や爆発範囲 MOD で連鎖ホップ距離を伸ばせる。
> **Reality**: **Sinister Reach / Ruinous Extension** が伸ばすのはメインビーム（および **[Ocucor](https://wfsim.app/weapons/Ocucor)** 触手）の長さのみ、**Firestorm** が拡大するのは終端ダメージ球体のみです。どちらも連鎖ホップ距離は一切伸ばしません。

> [!MYTH]
> **Myth**: 貫通距離を積めばどの連鎖ビームでも敵を貫通して連鎖起点を増やせる。
> **Reality**: `radius > 0` のビーム（**[Torid](https://wfsim.app/weapons/Torid) インカーノン**、**[Catabolyst](https://wfsim.app/weapons/Catabolyst)**、**[Ignis](https://wfsim.app/weapons/Ignis)** 等）は貫通距離を強制的に `0` へ制限し、**[Boar](https://wfsim.app/weapons/Boar) インカーノン**も貫通無効です。貫通距離で連鎖起点を増やせるのは `radius == 0` の連鎖ビーム（**[Amprex](https://wfsim.app/weapons/Amprex)**、**[Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion)**、**[Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron)**、**[Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor)**、**[Larkspur](https://wfsim.app/weapons/Larkspur)**）だけです。

> [!MYTH]
> **Myth**: [Torid](https://wfsim.app/weapons/Torid) の通常形態とインカーノン形態は同じ Condition Overload 仕様で計算される。
> **Reality**: 両者は正反対です。通常形態（グレネード＋毒雲）は**乗算**かつ進化 II 固定基礎値を含みますが、インカーノン形態（ビーム）は**加算**かつ進化 II 固定基礎値を除外します。

## Appendix: Complete Continuous Beam Weapon Index

| Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1 |
| --- | :---: | :---: | :---: | :---: |
| [Cortege](https://wfsim.app/weapons/Cortege) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Larkspur](https://wfsim.app/weapons/Larkspur) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Larkspur Prime](https://wfsim.app/weapons/Larkspur_Prime) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [Artax](https://wfsim.app/weapons/Artax) | Companion | 16.67 | 0.5 | 20% → 28.0% |
| [Tazicor](https://wfsim.app/weapons/Tazicor) | Companion | 12 | 0.5 | 20% → 31.1% |
| [Verglas](https://wfsim.app/weapons/Verglas) | Companion | 12 | 1 | 20% → 31.1% |
| [Verglas Prime](https://wfsim.app/weapons/Verglas_Prime) | Companion | 12 | 1 | 20% → 31.1% |
| [Lizzie](https://wfsim.app/weapons/Lizzie) | Exalted | 12 | 0.5 | 20% → 31.1% |
| [Amprex](https://wfsim.app/weapons/Amprex) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Basmu（次要射线）](https://wfsim.app/weapons/Basmu) | Primary | 12 | 1 | 20% → 33.3% |
| [Boar](https://wfsim.app/weapons/Boar) | Primary | 7.5 | 1 | 20% → 37.8% |
| [Boar Prime](https://wfsim.app/weapons/Boar_Prime) | Primary | 8 | 1 | 20% → 36.7% |
| [Coda Synapse](https://wfsim.app/weapons/Coda_Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Convectrix](https://wfsim.app/weapons/Convectrix) | Primary | 12 | 0.5 | 60% → 65.6% |
| [Convectrix（次要）](https://wfsim.app/weapons/Convectrix) | Primary | 16 | 0.5 | 80% → 82.1% |
| [Enkaus](https://wfsim.app/weapons/Enkaus) | Primary | 12 | 0.5 | 40% → 48.3% |
| [Flux Rifle](https://wfsim.app/weapons/Flux_Rifle) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Gaze](https://wfsim.app/weapons/gaze_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Glaxion](https://wfsim.app/weapons/Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Glaxion Vandal](https://wfsim.app/weapons/Glaxion_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Ignis](https://wfsim.app/weapons/Ignis) | Primary | 8 | 1 | 20% → 36.7% |
| [Ignis Wraith](https://wfsim.app/weapons/Ignis_Wraith) | Primary | 8 | 0.5 | 20% → 36.7% |
| [Panthera Prime（次要）](https://wfsim.app/weapons/Panthera_Prime) | Primary | 2 | 1 | 10% → 66.2% |
| [Panthera（次要）](https://wfsim.app/weapons/Panthera) | Primary | 2 | 1 | 10% → 66.2% |
| [Phage](https://wfsim.app/weapons/Phage) | Primary | 12 | 0.5 | 70% → 74.2% |
| [Phantasma](https://wfsim.app/weapons/Phantasma) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Phantasma Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary | 12 | 0.5 | 2% → 15.6% |
| [Quanta](https://wfsim.app/weapons/Quanta) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Quanta Vandal](https://wfsim.app/weapons/Quanta_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Synapse](https://wfsim.app/weapons/Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Tenet Glaxion](https://wfsim.app/weapons/Tenet_Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Tenet Quanta](https://wfsim.app/weapons/Tenet_Quanta) | Primary | 10 | 0.5 | 50% → 55.0% |
| [Torid](https://wfsim.app/weapons/Torid) | Primary | 8 | 1 | 20% → 36.7% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [Athodai Prime（次要）](https://wfsim.app/weapons/Athodai_Prime) | Secondary | 12 | 1 | 20% → 31.1% |
| [Athodai（次要）](https://wfsim.app/weapons/Athodai) | Secondary | 12 | 1 | 20% → 31.1% |
| [Atomos](https://wfsim.app/weapons/Atomos) | Secondary | 8 | 1 | 20% → 36.7% |
| [Catabolyst](https://wfsim.app/weapons/Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Coda Catabolyst](https://wfsim.app/weapons/Coda_Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Cycron](https://wfsim.app/weapons/Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Embolist](https://wfsim.app/weapons/Embolist) | Secondary | 8 | 0.5 | 30% → 44.6% |
| [Furis](https://wfsim.app/weapons/Furis) | Secondary | 12 | 1 | 100% |
| [Gammacor](https://wfsim.app/weapons/Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Gaze](https://wfsim.app/weapons/gaze_secondary) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Kuva Nukor](https://wfsim.app/weapons/Kuva_Nukor) | Secondary | 10 | 0.5 | 20% → 33.3% |
| [MK1-Furis](https://wfsim.app/weapons/MK1-Furis) | Secondary | 12 | 1 | 100% |
| [Nukor](https://wfsim.app/weapons/Nukor) | Secondary | 10 | 1 | 20% → 33.3% |
| [Ocucor](https://wfsim.app/weapons/Ocucor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Onos](https://wfsim.app/weapons/Onos) | Secondary | 2 | 1 | 100% |
| [Spectra](https://wfsim.app/weapons/Spectra) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Spectra Vandal](https://wfsim.app/weapons/Spectra_Vandal) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Synoid Gammacor](https://wfsim.app/weapons/Synoid_Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Tenet Cycron](https://wfsim.app/weapons/Tenet_Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [Vermisplicer](https://wfsim.app/weapons/vermisplicer_secondary) | Secondary | 12 | 0.5 | 100% |
