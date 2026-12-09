> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/tc/mechanics/beam-weapons | Simulator: https://wfsim.app/tc/mechanics/beam-weapons#beam-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/beam-weapons | Reuse: https://wfsim.app/tc/reuse

# 光束武器

- **扳機類型**: `按住`（持續射擊 / `Held`）— 每 `1 ÷ 射速` 秒結算 1 次傷害跳動
- **彈藥消耗**: 標準 **0.5 發/跳** · 應感充能槽與少數光束為 **1.0 發/跳**
- **預熱曲線**: 自武器基礎下限（通常 **20%**）起跳，經 **0.6 秒** 爬升至滿值；停火保持 **0.8 秒** 後於 **1.2 秒** 內衰減
- **多重射擊規則**: 光束合併為 **1 跳** 結算：直擊 `× M`、觸發 `× M`、暴擊 **1 次** → **持續異常呈 `M²` 成長**
- **穿透門控**: 只要帶有末端傷害球體（`radius > 0`），穿透深度一律鎖死為 **0**
- **爆頭判定**: 僅主光束直擊與穿透命中可爆頭（球體、連鎖、觸鬚均鎖定軀幹）


> [!TLDR] 一覽重點 — 改變光束武器配裝思路的 5 條鐵則
> * **多重射擊讓持續異常（DoT）呈平方成長（`M²`）**：額外多重光束會合併為單一跳動——同時將異常觸發次數乘以 `M`，並把每層異常的基底傷害再乘以 `M`。對火焰、毒素、電擊、毒氣與切割異常而言，**3× 多重射擊可帶來 9× DoT DPS**（是一般步槍的 3 倍）。
> * **第 1 跳絕非固定 20%**：預熱計時器會在第 1 跳結算*之前*先推進 `1 ÷ 射速` 秒，因此射速越高，第 1 跳的單跳百分比反而越低（純粹因為第 1 跳提早落地）——而預熱期間掛上的每一層 DoT 都會永久快照該跳較低的傷害倍率。
> * **短裝填不會掉預熱**：停火後，每個目標會完整保留 100% 預熱達 **0.8 秒**。**[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（0.5 秒裝填）換彈後依然維持 100%；**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**（2.0 秒裝填）則會徹底冷卻歸零。
> * **穿透在球體光束上完全無效**：凡是具備末端傷害半徑（`radius > 0`）的光束——包含 **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**、**[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)** 與 **[異化者](https://wfsim.app/weapons/Catabolyst)**——都會把穿透深度強制鎖死為 **0**。請把穿透 MOD 留給 `radius == 0` 的連鎖光束（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[翠雀](https://wfsim.app/weapons/Larkspur)**）。
> * **光束長度 ≠ 連鎖距離**：**兇惡延伸** / **毀滅擴展** 僅延長主光束（以及 **[視使之觸](https://wfsim.app/weapons/Ocucor)** 觸鬚）的射程；**烈焰風暴** 僅擴大末端傷害球體。兩者都不會增加連鎖跳躍距離。

## 核心公式

| 機制 | 公式 / 常數 | 適用範圍與例外 |
| --- | --- | --- |
| **跳動頻率與耗彈** | `每秒跳數 = 射速` · `0.5 發/跳` | 所有應感充能槽、基礎 **[伊格尼斯](https://wfsim.app/weapons/Ignis)**、**[原子礦融砲](https://wfsim.app/weapons/Atomos)**、基礎 **[努寇微波槍](https://wfsim.app/weapons/Nukor)**、**[雨淞](https://wfsim.app/weapons/Verglas)**、**[雙角蛇](https://wfsim.app/weapons/Basmu)** / **[厄索戴](https://wfsim.app/weapons/Athodai)** 次要射擊為 `1.0 發/跳` |
| **第 `k` 跳預熱倍率** | `R(k) = Floor + (1 - Floor) × min(1, k ÷ (FR × T_rise))` | 預設 `Floor = 0.20`、`T_rise = 0.6 秒`；`Floor = 1.0` 跳過預熱（**[盜賊](https://wfsim.app/weapons/Furis) 應感形態**、**[接蟲](https://wfsim.app/weapons/vermisplicer_primary) 次要**、**[荷骨](https://wfsim.app/weapons/Onos) 應感形態**） |
| **保持與衰減** | 停火保持 `0.8 秒` → 於 `1.2 秒` 內線性衰減至 `0`（合計 `2.0 秒`） | 每名敵人獨立計時；衰減途中重新開火會觸發溫啟動 |
| **合併多重射擊** | 直擊 `× M` · 觸發 `× M` · 暴擊 `1×` → **DoT `× M²`** | **[幻離子](https://wfsim.app/weapons/Phantasma)** / **[噬菌者](https://wfsim.app/weapons/Phage)** 僅外圍光束吃多重：`1 + (B - 1) × (1 + MS)` |
| **穿透門控** | `radius > 0` ⇒ 穿透深度鎖死為 `0` | 無限軀體穿透（**[伊格尼斯](https://wfsim.app/weapons/Ignis)**、**[幻離子](https://wfsim.app/weapons/Phantasma)**、**[頌葬者](https://wfsim.app/weapons/Cortege)**、**[荷骨](https://wfsim.app/weapons/Onos)**、**[厄索戴](https://wfsim.app/weapons/Athodai) 次要射擊**）為獨立旗標 |

---

## 1. 光束單次跳動的結算方式

**光束武器**（`按住` / `Held` 扳機）並不發射離散彈丸。按住開火期間，它每 `1 ÷ 射速` 秒結算一次傷害跳動，並將命中同一目標的所有隨機多重光束合併為單一跳動。

```text
Hold Trigger (1 tick every 1/FR s)
  -> Advance target ramp clock (+1/FR s), roll integer multishot M
  -> Merge M beams into 1 tick:
       * Direct damage  x M x Ramp
       * Status chance  x M  (can proc >1 stack/tick)
       * Crit chance    x 1  (single crit roll for the tick)
       * DoT base       x M x Ramp  --> Expected DoT scales as M^2
```

### 射速與彈藥經濟

* **每秒跳動次數**等於配裝後的**射速**。
* **單匣總跳數** = `彈匣容量 ÷ 每跳耗彈`（多數光束為 `0.5`；例外武器為 `1.0`）。
* **次級命中免費**：連鎖、末端傷害球體與自動鎖定光束皆消耗 **0 額外彈藥**。
* **1.0 發/跳的例外武器**：基礎 **[伊格尼斯](https://wfsim.app/weapons/Ignis)**（**[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)** 為 `0.5`）、**[原子礦融砲](https://wfsim.app/weapons/Atomos)**、基礎 **[努寇微波槍](https://wfsim.app/weapons/Nukor)**、**[雙角蛇](https://wfsim.app/weapons/Basmu)**（次要射擊）、**[厄索戴](https://wfsim.app/weapons/Athodai) / [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)**（次要射擊）、守護武器 **[雨淞](https://wfsim.app/weapons/Verglas) / [雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)**，以及**所有應感形態光束的充能槽**。

#### 實戰算例：彈匣與應感充能持續時間

* **[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**（`0.5` 發/跳）：`90` 彈匣 ÷ `0.5` = `180` 跳 ÷ `12` 射速 = **`15.0 秒`** 連續射擊。
* **[雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)**（`1.0` 發/跳）：`80` 彈匣 ÷ `12` 射速 = **`6.67 秒`**（不是 `13.33 秒`）。
* **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**（`1.0` 充能/跳）：`170` 充能 ÷ `8` 射速 = **`21.25 秒`**。應感充能槽不受彈匣容量與彈藥效率影響（例如 **主要要害** 的彈藥效率半邊效果無效，但其觸發機率加成仍正常生效）。


### 合併多重射擊與平方級（`M²`）持續異常

在一般步槍上，`3.0` 多重射擊會射出 3 顆獨立子彈，各自擲骰計算暴擊與異常觸發。在光束武器命中單一目標時，當跳擲出的整數多重 `M`（例如 `2.8` 有 20% 機率擲出 `M = 2`、80% 機率擲出 `M = 3`）會**合併為同一跳**：

| 目標承受統計 | 一般步槍（`M` 顆彈丸） | 光束武器（1 次合併跳動） |
| --- | :---: | :---: |
| **直擊傷害** | `M` 次命中 × `1×` 傷害 = **`M×`** | `1` 次命中 × `M×` 傷害 = **`M×`** |
| **每次觸發的異常層數** | `M` 次擲骰 × `SC` = **`M×`** | `1` 跳 × `(M × SC)` = **`M×`**（`>100%` 可多重觸發） |
| **單層 DoT 基底傷害** | `1×` 單彈丸基底 | **`M×` 合併基底** |
| **期望 DoT DPS（火/毒/電/毒氣/切割）** | **`M×`** | **`M²`**（`×M` 觸發次數 × `×M` 單層基底） |
| **暴擊擲骰** | `M` 次獨立擲骰 | 整跳**僅 1 次擲骰**（均值相同，波動更大） |

**兩項關鍵多重射擊例外：**
1. **中心主光束霰彈（**[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[噬菌者](https://wfsim.app/weapons/Phage)**）**：多重射擊**僅縮放外圍光束**，中間的 1 條中心光束維持固定：
   ```text
   實際光束數 = (基礎光束數 - 1) × (1 + 多重射擊加成) + 1
   ```
2. **球體邊緣命中不吃多重**：主光束直擊、穿透命中、由直擊衍生的連鎖、**[野豬](https://wfsim.app/weapons/Boar) 應感形態** 的自動鎖定光束與連鎖，以及 **[視使之觸](https://wfsim.app/weapons/Ocucor)** 的觸鬚，全都會隨多重射擊縮放。但被末端**傷害球體（`radius > 0`）**波及的非直擊目標——以及從這些目標衍生的連鎖——皆**不吃多重射擊**（僅維持 `1×`）。

> [!BUILD]
> 在任何仰賴 DoT 的光束武器上，多重射擊都是單一收益最高的屬性，因為它能讓持續異常 DPS 呈平方放大（`M²`）。即使是 **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**，`+120%` 多重射擊也能把光束從 `6` 條提升到 `12` 條（`2×`）——依然能讓滿預熱火焰 DPS 暴增為 **`4×`**。

#### 演算驗證：M² 火焰縮放、獵者 戰備與中心光束計算

**1. 步槍 vs. 光束的火焰 DoT（`100` 基礎、`+100%` 火焰、`30%` 觸發、`M = 3`）**
* **步槍**：`3 × 30% = 0.9` 層 × `100` 單跳傷害（`100 × 0.5 × 2.0`）= **`90`** 期望火焰跳傷（`3×`）。
* **光束**：`90%` 合併觸發（`0.9` 層）× `300` 單跳傷害（`300 × 0.5 × 2.0`）= **`270`** 期望火焰跳傷（**`9×` — 為步槍的 3 倍**）。

**2. 強制觸發 MOD（獵者 戰備、內部出血）於 100% 暴擊、`M = 3`、`30%` 切割下**
* **步槍**：`3` 次擲骰 × `30%` = `0.9` 層 × `100` 基底 = **`90`**。
* **光束**：`1` 次合併擲骰 × `30%` = `0.3` 層 × `300` 合併基底 = **`90`**。
* 長期期望 DPS **完全相同**——光束只是改為產出層數較少、但單層為 3 倍大的切割異常。

**3. `+120%` 多重射擊（`2.2×`）下的外圍中心光束算法**
* **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（5 外圍 + 1 中心）：`5 × 2.2 + 1 =` **`12.0` 條光束**（而非 `13.2`）。
* **[噬菌者](https://wfsim.app/weapons/Phage)**（6 外圍 + 1 中心）：`6 × 2.2 + 1 =` **`14.2` 條光束**（而非 `15.4`）。


### 精確單跳直擊與 DoT 公式

```text
直擊單跳 = 單光束配裝後傷害 × M × Ramp × Crit × Part × Faction × Final × Armor/Res

DoT 單跳 = 單光束基礎傷害 × M × Ramp × Crit × Part × Faction
         × StatusCoeff × (1 + 對應元素%) × Faction × (1 + 異常狀態傷害%)
```

| 項目 | 含義 |
| --- | --- |
| `單光束基礎傷害` | 武器基礎傷害 × 僅含基礎傷害 MOD（不含元素 MOD） |
| `M` | 該跳隨機擲出的整數多重射擊數 |
| `Ramp` | 目標當前的預熱倍率（`Floor` 至 `1.0`），每一層 DoT 都會**永久快照**此倍率 |
| `Crit` | `1 + 暴擊階級 × (暴擊傷害 - 1)`（爆頭暴擊會讓暴擊傷害翻倍：`1 + k × (2×CD - 1)`） |
| `StatusCoeff` | 切割為 `0.35` · 火焰、毒素、電擊與毒氣為 `0.50`（切割的 `對應元素% = 0`） |
| `Faction` | `1 + 派系傷害 MOD + 戰吼` — 在 DoT 跳傷中進入**兩次（`F²`）** |

---

## 2. 傷害預熱生命週期

傷害預熱並不是單純的「20% → 100%」進度條，而是**針對每名敵人獨立追蹤的 5 階段狀態機**：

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


### 階段 1：為何第 1 跳會隨射速變動（預先推進）

當光束接觸一名全新目標時，第 1 跳需等待 `1 ÷ 射速` 秒——而引擎會**在結算第 1 跳之前，先將預熱時鐘推進 `1 ÷ 射速`**：

```text
第 k 跳預熱進度 = min(1, k ÷ (射速 × T_rise))
第 k 跳預熱倍率 = Floor + (1 - Floor) × min(1, k ÷ (射速 × T_rise))
```

提高射速會讓第 1 跳的*百分比*降低，純粹是因為第 1 跳提早落地（例如 `0.066 秒` 對比 `0.156 秒`）。放眼整段 `0.6 秒` 的預熱視窗，高射速依然能打出更多跳數並造成更高總傷害。

#### 實戰算例：托里德（應感形態）與幻離子 Prime 的第 1 跳

**[托里德](https://wfsim.app/weapons/Torid)（應感形態）**（`Floor = 20%`、`T_rise = 0.6 秒`）：
* **`6.4` 射速**（間隔 `0.156 秒`）：`1 ÷ (6.4 × 0.6) = 26.04%` 進度 → 第 1 跳 = **`40.8%`**。
* **`8.0` 射速**（基礎，間隔 `0.125 秒`）：第 1 跳 **`36.7%`** → 第 2 跳 **`53.3%`** → 第 3 跳 **`70.0%`** → 第 4 跳 **`86.7%`** → 第 5 跳（`0.625 秒`）**`100.0%`**。
* **`15.2` 射速**（`+90%` 射速，間隔 `0.066 秒`）：`1 ÷ (15.2 × 0.6) = 10.96%` 進度 → 第 1 跳 = **`28.8%`**（於 `0.658 秒` 第 10 跳達滿值）。

**[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`Floor = 2%`、`T_rise = 0.6 秒`）：
* 基礎 **`12` 射速**：`1 ÷ 7.2 = 13.89%` → 第 1 跳 = `2% + 98% × 13.89% =` **`15.61%`**（這正是坊間常傳「起手約 15%」的真正由來）。
* 配裝後 **`24` 射速**：`1 ÷ 14.4 = 6.94%` → 第 1 跳 = **`8.81%`**。


### 階段 2：持續異常（DoT）快照鎖定

預熱期間施加的每一層火焰、毒素、電擊、毒氣或切割異常，都會把**該跳當下的預熱倍率永久鎖定**在自身的基底傷害中。即使後續達到 100% 預熱，也不會回頭升級先前已經掛上的層數。

#### 實戰算例：幻離子 Prime 在預熱視窗內疊加火焰異常

基礎 `12` 射速、`2%` 下限、`90` 總基礎傷害、`+90%` 火焰：
* 第 1 跳（`0.083 秒`，**`15.6%`**）→ 單層基底 `14.05`
* 第 2 跳（`0.167 秒`，**`29.2%`**）→ 單層基底 `26.30`
* 第 4 跳（`0.333 秒`，**`56.4%`**）→ 單層基底 `50.80`
* 第 7 跳（`0.583 秒`，**`97.3%`**）→ 單層基底 `87.55`
* 第 8 跳起（`0.667 秒`，**`100.0%`**）→ 單層基底 `90.00`

結果：從冷啟動疊上的前 10 層火焰總跳傷僅 **`669–690`**（遠低於滿預熱的 `855`），而隨後在 100% 預熱下追加的下 10 層則完整加上 **`+855`**（`687 → 1,542`）。


### 階段 3 與 4：停火保持、線性衰減與溫啟動

停火時（裝填、閃避、轉移準心），目標的預熱時鐘會檢查**空窗時間（`idle`）**：

```text
idle = 本次命中時間 - 上次命中時間 - (1 ÷ 射速)

若 idle ≤ 保持延遲（預設 0.8 秒）：
    進度不變 → 100% 完整保留（零衰減）

若 idle > 保持延遲：
    decay_duration = T_rise × 衰減倍率（預設 0.6 × 2 = 1.2 秒；含延遲共 2.0 秒）
    progress = max(0, prev_progress - (idle - 保持延遲) ÷ decay_duration)
```

在衰減中途重新開火會觸發**溫啟動**，從剩餘進度出發（再加上一次 `1 ÷ FR` 的預先推進）：
* **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)（`0.5 秒` 裝填）**：`idle ≈ 0.5 秒 ≤ 0.8 秒` → 換彈完畢直接以 **100% 預熱無損銜接**。
* **[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)（`2.0 秒` 裝填）**：`idle ≈ 2.0 秒` 耗盡了 `0.8 秒` 延遲與 `1.2 秒` 衰減 → 徹底冷卻重置回 **`31.1%`**。

### 階段 5：群戰中的逐敵獨立時鐘

1. **一敵一時鐘**：每名敵人都維護各自的預熱計時器（極少數例外如 **[泰瑟步槍](https://wfsim.app/weapons/Tazicor)** 與 **[獵豹](https://wfsim.app/weapons/Panthera) 次要射擊** 採用整條光束共用單一時鐘）。
2. **所有命中段落共用該敵時鐘**：主光束、末端球體、穿透與連鎖都會推進目標 X 的同一個計時器。
3. **同跳多條連鎖只推進一次**：即使同一跳有 3 個連鎖起點同時打中敵人 B，敵人 B 也只會前進一個 `1 ÷ FR` 步距——絕不會前進 3 倍。
4. **死亡會銷毀時鐘**：新生成的敵人永遠從 `progress = 0` 的冷狀態起步。

#### 實戰時間軸：4 敵人托里德（應感形態）戰鬥（溫啟動 vs. 冷重置）

**條件**：**[托里德](https://wfsim.app/weapons/Torid)（應感形態）** `8` 射速（`0.125 秒/跳`，每跳 `+20.83%` 進度）、`20%` 下限、`0.6 秒` 預熱、`0.8 秒` 保持、`1.2 秒` 衰減。
**目標**：**A**（主光束直擊）· **B**（距 A `2 m`，位於 `2.3 m` 球體內 + 吃 A 的 `75%` 連鎖）· **C**（`5 m`，吃 B 的 `75%` 連鎖）· **D**（`12 m`，於 `t = 0.750 秒` 走進 B 的 `56.25%` 第二跳連鎖範圍）。

| 時間與事件 | 敵人 A（直擊） | 敵人 B（球體 + 連鎖） | 敵人 C（75% 連鎖） | 敵人 D（晚入場） |
| --- | --- | --- | --- | --- |
| **`0.125 秒`（第 1 跳）** 開始射擊 A | `20.8%` 進度 → **36.7%** | 雙重命中僅推進**一次** → **36.7%**（連鎖 `27.5%`） | `20.8%` 進度 → **36.7%**（`27.5%`） | 未命中 |
| **`0.625 秒`（第 5 跳）** 持續射擊 | **100.0%** | **100.0%** | **100.0%** | 未命中 |
| **`0.750 秒`（第 6 跳）** A 陣亡；轉火 B；D 入場 | **陣亡**（新怪冷啟動） | 成為主目標；**保持 100.0%** | 保持 **100.0%**（`75.0%`） | 冷啟動 → **36.7%**（`20.6%`） |
| **`1.250 秒`（停火 `0.5 秒`）** `idle = 0.375 秒 ≤ 0.8 秒` | — | **零衰減 → 100.0%** | **零衰減 → 100.0%** | 零衰減 → `41.7%` 進度 → **53.3%** |
| **`2.750 秒`（停火 `1.5 秒`）** 進度衰減 `-47.9%` | — | `52.1% + 20.8%` → **溫啟動 78.3%** | **溫啟動 78.3%** | `0% + 20.8%` → **冷重置 36.7%** |

經歷完全相同的 `1.5 秒` 停火後，已滿預熱的敵人 B 與 C 會以 **78.3%** 溫啟動（2 跳即回 100%），而只吃過 2 跳的敵人 D 則跌回冷啟動的 **36.7%**。


### 各類光束武器的預熱基礎下限一覽

| 基礎下限 | 代表武器 | 特殊曲線參數（預設：`0.6 秒` 爬升 / `0.8 秒` 保持 / `1.2 秒` 衰減） |
| :---: | --- | --- |
| **100%（無預熱）** | **[盜賊](https://wfsim.app/weapons/Furis) / [MK1-盜賊](https://wfsim.app/weapons/MK1-Furis)（應感形態）**、**[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（次要）**、**[荷骨](https://wfsim.app/weapons/Onos)（應感形態）** | 第 1 跳起即造成 100% 完整傷害 |
| **2%** | **[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 基礎 `12` 射速 → 第 1 跳 **15.6%** · `24` 射速 → 第 1 跳 **8.8%** |
| **10%** | **[獵豹](https://wfsim.app/weapons/Panthera) / [獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime)（次要射擊）** | `0.8 秒` 爬升、`0 秒` 保持延遲，整條光束共用時鐘 |
| **20%** | **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**、**[野豬](https://wfsim.app/weapons/Boar)（應感形態）**、**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[努寇微波槍](https://wfsim.app/weapons/Nukor)**、**[光譜切割器](https://wfsim.app/weapons/Spectra) / [光譜切割器 破壞者](https://wfsim.app/weapons/Spectra_Vandal)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[伊格尼斯](https://wfsim.app/weapons/Ignis) / [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[視使之觸](https://wfsim.app/weapons/Ocucor)**、**[厄索戴](https://wfsim.app/weapons/Athodai) / [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要射擊）**、**[翠雀](https://wfsim.app/weapons/Larkspur) / [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**、**[雨淞](https://wfsim.app/weapons/Verglas) / [雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)** | **[雙角蛇](https://wfsim.app/weapons/Basmu)** 次要射擊為 `0.5 秒` 爬升（`1.0 秒` 衰減）；**[泰瑟步槍](https://wfsim.app/weapons/Tazicor)** 採整條光束共用時鐘 |
| **30%** | **[安柏勒斯](https://wfsim.app/weapons/Embolist)** | 標準 `0.6 秒` 曲線 |
| **40%** | **[墨銃](https://wfsim.app/weapons/Enkaus)** | 標準 `0.6 秒` 曲線 |
| **50%** | **[教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta)** | **`1.0 秒` 爬升**、**`2.0 秒` 保持延遲**、**`2.0 秒` 衰減** |
| **60% / 80%** | **[導熱聚焦槍](https://wfsim.app/weapons/Convectrix)**（主要 `60%` / 次要 `80%`） | 標準 `0.6 秒` 曲線 |
| **70%** | **[噬菌者](https://wfsim.app/weapons/Phage)** | 仍有預熱機制的光束中基礎下限最高 |

> [!BUILD]
> 面對 1–2 跳就倒下的小怪群時，低基礎下限的光束大部分時間都處於未滿預熱狀態——這讓無預熱的 **[盜賊](https://wfsim.app/weapons/Furis)（應感形態）**（`100%` 下限）與極短換彈的 **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`0.5 秒 ≤ 0.8 秒` 保持延遲）在實戰中大幅超越紙面 DPS。

---

## 3. 射程、穿透與連鎖尋路規則

### 硬性射程截斷與罕見距離衰減
* 幾乎所有光束在最大射程內皆造成 **100% 傷害**，超過射程後立即跌落至 **0**。
* **極少數具距離衰減的光束**：**[盜賊](https://wfsim.app/weapons/Furis)（應感形態）**（`10–16 m` 線性衰減）、**[異化者](https://wfsim.app/weapons/Catabolyst) / [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst)**（`9–19 m` 衰減至約 `2%`）。
* **兇惡延伸 / 毀滅擴展** 僅延長主光束長度（以及 **[視使之觸](https://wfsim.app/weapons/Ocucor)** 觸鬚長度）——**絕不會延長連鎖跳躍距離**。

### 兩套各自獨立的穿透規則

| 機制 | 運作方式 | 受影響武器 |
| --- | --- | --- |
| **末端半徑門控（`radius > 0`）** | 強制把穿透深度鎖死為 **`0`** — 同時覆蓋原生穿透與 MOD 穿透。 | **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**、**[伊格尼斯](https://wfsim.app/weapons/Ignis) / [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal)**、**[凝目](https://wfsim.app/weapons/gaze_primary)（主要）**、**[異化者](https://wfsim.app/weapons/Catabolyst) / [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst)**、**[安柏勒斯](https://wfsim.app/weapons/Embolist)**、**[頌葬者](https://wfsim.app/weapons/Cortege)**。（**[野豬](https://wfsim.app/weapons/Boar) 應感形態** 亦禁用穿透。） |
| **原生無限軀體穿透** | 獨立的碰撞忽略旗標，不消耗穿透深度即可無限穿透敵人軀體（但遇到牆面仍會停止，除非 `radius == 0` 且具備地形穿透）。 | **[伊格尼斯](https://wfsim.app/weapons/Ignis) / [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[頌葬者](https://wfsim.app/weapons/Cortege)**、**[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[荷骨](https://wfsim.app/weapons/Onos)（應感形態）**、**[厄索戴](https://wfsim.app/weapons/Athodai) / [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要射擊）**（含 `+2 m` 地形穿透）。 |
| **多起點穿透連鎖（`radius == 0`）** | 人形敵人軀幹厚約 `0.5 m`。每穿透一名敵人都視為**直接命中**（吃多重、可爆頭），並**各自衍生完整一套連鎖**。 | **[安培克斯](https://wfsim.app/weapons/Amprex)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[翠雀](https://wfsim.app/weapons/Larkspur) / [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**。 |

### 爆頭邊界
**只有主光束直擊（含穿透命中）能夠爆頭**（**[厄索戴](https://wfsim.app/weapons/Athodai) / [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime) 次要射擊** 鎖定 `1×`）。末端球體、連鎖、自動鎖定副光束與擊殺觸鬚一律鎖定軀幹部位。

### 連鎖尋路規則
1. **無視地形與視線（LoS）**：僅檢查敵人之間的 3D 空間距離是否在跳躍半徑內。
2. **優先未命中目標，其次最近者**：當同跳有多個起點同時發起連鎖時，每條連鎖會優先挑選該跳尚未被任何連鎖擊中的敵人（由近到遠）；只有範圍內再無新目標時，才允許重複擊中已被其他連鎖打過的敵人。
3. **單條連鎖絕不折返**：同一目標在同跳內承受多次連鎖，只能來自**不同的起點**。
4. **靜止站位下完全確定**：敵人位置不變時，連鎖路徑是確定性的。

> [!BUILD]
> 千萬別在 **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**、**[野豬](https://wfsim.app/weapons/Boar)（應感形態）** 或 **[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)** 上插穿透 MOD——它不會增加任何連鎖起點。相反地，在 **[安培克斯](https://wfsim.app/weapons/Amprex)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)** 或 **[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)** 上裝 **`+2.2 m` 穿透**，只要穿過排成一列的敵人即可產生 3 個獨立的直擊連鎖起點，讓群體總輸出翻成 3 倍。

---

## 4. 光束武器 6 大分類

| 類型 | 擴散機制 | 次級吃多重？ | 可爆頭？ | 穿透 MOD 有效？ | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1. 直擊 / 寬幅** | 單條光束（少數具寬幅掃掠或軀體穿透） | 僅主光束 | 僅主光束 | 是 | **[盜賊](https://wfsim.app/weapons/Furis)（應感形態）**、**[突觸生化槍](https://wfsim.app/weapons/Synapse)**、**[雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要射擊）** |
| **2. 原生多光束** | `2–7` 條光束合併於單一目標 | 全部（2A）/ 僅外圍（2B） | 僅主光束 | 是 | **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[噬菌者](https://wfsim.app/weapons/Phage)**、**[導熱聚焦槍](https://wfsim.app/weapons/Convectrix)**、**[教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta)**、**[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（次要）** |
| **3. 末端傷害球體** | 在命中點產生 `radius > 0` 球體 | **否**（球體邊緣 `1×`） | 僅主光束 | **否**（`0`） | **[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal)**、**[凝目](https://wfsim.app/weapons/gaze_primary)（主要）**、**[異化者](https://wfsim.app/weapons/Catabolyst)**、**[安柏勒斯](https://wfsim.app/weapons/Embolist)** |
| **4. 連鎖型** | 等比衰減（4A）、固定比例（4B）或扇形分叉（4C） | **是**（來自直擊起點） | 僅主光束 | **是** | **[安培克斯](https://wfsim.app/weapons/Amprex)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**、**[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（主要）** |
| **5. 混合多起點** | 球體 + 連鎖（5A）或自動鎖定 + 連鎖（5B） | 直擊/鎖定：**是** · 球體邊緣：**否** | 僅準心目標 | **否** | **[托里德](https://wfsim.app/weapons/Torid)（應感形態）**、**[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)（應感形態）** |
| **6. 擊殺觸鬚** | 擊殺生成獨立的 100% 光束 | **是** | 僅主光束 | 是 | **[視使之觸](https://wfsim.app/weapons/Ocucor)** |

### 類型 1：直擊與寬幅光束
* **主要武器**：**[突觸生化槍](https://wfsim.app/weapons/Synapse) / [勾瘩 突觸生化槍](https://wfsim.app/weapons/Coda_Synapse)**、**[通量步槍](https://wfsim.app/weapons/Flux_Rifle)**、基礎 **[冷凍光束步槍](https://wfsim.app/weapons/Glaxion)**、**[墨銃](https://wfsim.app/weapons/Enkaus)**
* **次要武器**：**[盜賊](https://wfsim.app/weapons/Furis) / [MK1-盜賊](https://wfsim.app/weapons/MK1-Furis)（應感形態）**（[盜賊](https://wfsim.app/weapons/Furis)具 `0.48 m` 寬幅掃掠，MK1 為細射線，`10–16 m` 距離衰減，**無預熱**）、**[厄索戴](https://wfsim.app/weapons/Athodai) / [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要射擊）**（`1.6 m` / `4.0 m` 寬幅傾瀉整匣，`2 m` 地形穿透 + 無限軀體穿透，爆頭鎖定 `1×`）、**[咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor) / [樞議 咖瑪腕甲槍](https://wfsim.app/weapons/Synoid_Gammacor)**、**[光譜切割器](https://wfsim.app/weapons/Spectra) / [光譜切割器 破壞者](https://wfsim.app/weapons/Spectra_Vandal)**、基礎 **[循環離子槍](https://wfsim.app/weapons/Cycron)**（蓄電池）、基礎 **[努寇微波槍](https://wfsim.app/weapons/Nukor)**
* **守護 / Archwing 槍械**：**[雨淞](https://wfsim.app/weapons/Verglas) / [雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[阿塔克斯](https://wfsim.app/weapons/Artax)**、**[頌葬者](https://wfsim.app/weapons/Cortege)**（無限軀體穿透）

### 類型 2：原生多光束合併武器
* **2A · 全光束縮放**：**[量子切割器](https://wfsim.app/weapons/Quanta) / [量子切割器 破壞者](https://wfsim.app/weapons/Quanta_Vandal) / [教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta)**（`2` 條光束，`50 m` 射程）、**[導熱聚焦槍](https://wfsim.app/weapons/Convectrix)**（`2` 條切割導向光束，`60% / 80%` 下限，`45%` 觸發）、**[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（次要組合槍）**（`5` 條自動尋敵觸鬚，`1 m` 穿透，**無預熱**；將基礎觸發機率均分給 5 條觸鬚——如 `39% → 每條 7.8%`；額外多重射擊不會稀釋單條觸鬚的觸發機率）。
* **2B · 僅外圍縮放的中心主光束例外**：**[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`5` 外圍 + `1` 中心 = `6`，無限軀體穿透，`2%` 下限）、**[噬菌者](https://wfsim.app/weapons/Phage)**（`6` 外圍 + `1` 中心 = `7`，原生病毒，`70%` 下限）。

### 類型 3：末端傷害球體光束
在命中點或最大射程末端生成一個球形判定區（`radius > 0`）：它並非獨立爆炸、無徑向距離衰減、直擊目標僅結算一次，球體邊緣目標**不吃多重且無法爆頭**，穿透深度鎖死為 **`0`**，範圍受 **烈焰風暴 / 烈焰風暴 Prime** 加成，且 **主要壓縮** 對其**效果為 0%**。
* **代表武器**：**[伊格尼斯](https://wfsim.app/weapons/Ignis) / [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**（`3.0 m` 球體 + 無限軀體穿透）、**[冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal)**（`2.0 m`）、**[凝目](https://wfsim.app/weapons/gaze_primary)（主要）**（`3.0 m`）、**[異化者](https://wfsim.app/weapons/Catabolyst) / [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst)**（`0.7 m` + 陡峭距離衰減 + 裝填手榴彈）、**[安柏勒斯](https://wfsim.app/weapons/Embolist)**（`1.0 m`，`30%` 下限）。

### 類型 4：連鎖光束

| 子類 | 連鎖規則 | 代表武器與精確參數 |
| --- | --- | --- |
| **4A · 等比串行連鎖** | 第 `k` 跳造成起點的 `decay^k` 倍 | **[安培克斯](https://wfsim.app/weapons/Amprex)**（`3` 跳 / `10 m` / `50%`：`50→25→12.5%`）· **[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**（`3` / `8 m` / `50%`）· **[原子礦融砲](https://wfsim.app/weapons/Atomos)**（`3` / `7 m` / `75%`）· **[翠雀](https://wfsim.app/weapons/Larkspur) / [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)**（`3` / `6 m` / `80%`；Archwing 下 `30 m`）· **[凝目](https://wfsim.app/weapons/gaze_primary)（次要）**（`2` / `5 m` / `20%`，`1 m` 穿透）· **[雙角蛇](https://wfsim.app/weapons/Basmu) 次要射擊**（`2` 條光束 + `5` / `7 m` / `50%`）· **[泰瑟步槍](https://wfsim.app/weapons/Tazicor)**（`3` / `5 m`） |
| **4B · 固定比例串行** | 每一跳皆為**固定百分比**（不累乘衰減） | **[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**（`2` 跳 / `9 m` / 每跳固定 **`50%`**）· **[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**（`2` 跳 / `8 m` / 每跳固定 **`60%`**，內建 `1 m` 穿透 + 蓄電池） |
| **4C · 扇形分叉** | 自主要目標同時分叉射向周邊 | **[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（主要組合槍）**（`6 m` 內同時分叉 `3` 條，每條固定 **`70%`**） |

### 類型 5：混合多起點連鎖
* **5A · 球體 + 連鎖**：**[托里德](https://wfsim.app/weapons/Torid)（應感形態）** — 凡是進入 `2.3 m` 末端球體內的每名敵人，都會各自成為起點衍生獨立的 5 跳連鎖。
* **5B · 自動鎖定 + 連鎖**：**[野豬](https://wfsim.app/weapons/Boar) / [野豬 Prime](https://wfsim.app/weapons/Boar_Prime)（應感形態）** — 在 `10°` 視角內同時鎖定最多 **3 名目標**，每名各自連鎖 **2 跳**（`10 m`、`80%` 等比），單跳最多覆蓋 **9 名目標**。

### 類型 6：擊殺生成的獨立光束
* **[視使之觸](https://wfsim.app/weapons/Ocucor)**：每次符合條件的擊殺會生成一條 **100% 傷害的獨立能量觸鬚**（最多 `4` 條，`40°` 鎖定 / `60°` 維持，`20 m` 射程，受 **毀滅擴展** 與多重射擊加成，不可爆頭；裝填或打空彈匣時清空）。面對單一目標時，彎曲回繞的觸鬚純屬視覺效果（**0 額外傷害、0 額外觸發**）。

> [!NOTE] 非典型持續扳機武器
> **[荷骨](https://wfsim.app/weapons/Onos)（應感形態）** 實際上持續發射實體投射物（`5 m` 穿透 + 無限軀體穿透，無預熱）。**[獵豹](https://wfsim.app/weapons/Panthera) / [獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime) 次要射擊** 投射懸浮鋸片（`10%` 下限、`0.8 秒` 爬升、共用光束時鐘）。兩者均不套用標準光束的連鎖或球體規則。

---

## 5. 旗艦武器深度拆解

### 托里德（應感形態）— 球體 × 連鎖幾何與相反的槍械異況規則

* **基礎形態（榴彈 + 毒雲）**：`100` 毒素直擊 + `3 m` 毒雲（每秒 `40` 毒素 × `10 秒`）；多發榴彈會**疊加各自獨立的毒雲**。**5 次直擊**即可填滿 `170` 點應感充能條（每次 `34` 點；多重彈丸各自計入；毒雲不充能；無需爆頭）。
* **應感形態（光束）**：`51` 毒素 · `29%` 暴擊機率 · `3.1×` 暴擊傷害 · `39%` 觸發機率 · `8` 射速 · `1.0` 充能/跳（滿槽 `21.25 秒`）· `37 m` 射程 · `20%` 下限（`8` 射速下第 1 跳 **`36.7%`**）· 穿透**禁用**。
* **五大關鍵特性**：
  1. **截然相反的槍械異況（GunCO）規則**：基礎形態（榴彈 + 毒雲）為**乘算**且**計入進化二固定基礎傷害**；應感形態光束則為**加算**且**排除進化二固定基礎傷害**（使槍械異況對進化後面版的等效增幅折半）。
  2. **進化二 Plentiful Mayhem**：將額外多重加成部分放大 `1.6×`（面板 `3.3` 多重 → `1 + 2.3 × 1.6 = 4.68` 有效多重，DoT 期望約 `2.01×`），同時每跳消耗約 `3.3` 充能（滿槽約 `6.4 秒`）。
  3. **穿透深度被 `2.3 m` 球體門控強制鎖死為 `0`**。
  4. **MOD 排除項**：無法裝備 **兇惡延伸 / 灼熱光束**；**主要壓縮** 對基礎毒雲為 `100%` 生效，在應感形態光束下為 **`0%`**。
  5. **彈匣詞條限制**：進化二 Final Fusillade 末發 `+3` 多重與進化三 Extended Volley `+9` 彈匣僅對基礎形態生效。

#### 實戰算例：托里德（應感形態）的幾何倍增與槍械異況計算

**1. `2.3 m` 球體 × 獨立 5 跳連鎖（`7 m`、`75%` 等比）**
單一完整 5 跳起點總倍率為 `1 + 0.75 + 0.75² + 0.75³ + 0.75⁴ + 0.75⁵ =` **`3.288×`**（6 次命中）。計入 `0.25 m` 敵人軀幹半徑（`觸及 = 球體半徑 + 0.25 m`）：
* **單體目標**：永遠為 `1` 次命中（**`1.00×`**）；範圍 MOD 無任何效果。
* **`3×3` 方陣、`3.0 m` 間距（不裝範圍 MOD）**：觸及 `2.55 m < 3.0 m` → **`1` 個起點**（`6` 次命中，**`3.29×`**）。
* **同方陣裝上 烈焰風暴（`+24%`）/ 烈焰風暴 Prime（`+44%`）**：觸及 `3.10 m` / `3.56 m > 3.0 m` → 捕獲 **`4` 個起點**（`24` 次命中，**`13.15×`** — 精準 **`4.00×`** 增幅）。在 `2.34 m` 間距下，`+44%` 可命中 **`6` 個起點**（`36` 次命中，**`19.73×`**）。
* **`3×` 多重下的縮放分流**：只有 1 個直擊起點與其 5 條連鎖（`6` 次命中）吃 `3×` 多重（`9×` DoT）；其餘 3 個球體邊緣起點與其 15 條連鎖（`18` 次命中）維持 **`1×`**。

**2. 排除進化二 Final Fusillade（`+51` 基礎傷害）的加算槍械異況**
面板顯示 `102`（`51 + 51`）；裸暴擊（`3.1×`）為 `316`。在 1 層（`+40%`）與 1 種異常下，實際傷害跳字為 **`380`** = `(102 + 51 × 0.4) × 3.1`（並非乘算 `102` 得到的 `443`）。


### 幻離子 Prime — 2% 下限、溫啟動換彈與中心主光束
* 原生 `6` 條光束（`5` 外圍 + `1` 中心），每條 `15` 傷害（合計 `90`），每條 `22.2%` 觸發，`12` 射速，`0.5` 發/跳（`11` 彈匣 = `1.83 秒`），**`0.5 秒` 裝填**，無限軀體穿透，**`2%` 基礎下限**。
* 由於 `0.5 秒 ≤ 0.8 秒` 保持延遲，對同一目標換彈後可完整維持 **100% 預熱**；只有切換至全新敵人時才會從 `15.6%` 重新預熱。

#### 實戰推演：幻離子 Prime 裝上 +120% 多重射擊（地獄彈膛）

1. **`12` 射速下的第 1 跳**：`2% + 98% × (1 ÷ 7.2) =` **`15.61%`** → 搭配 `+90%` 火焰時，第 1 跳觸發的火焰單跳為 **`13`**，滿預熱時則為 **`85.5`**。
2. **裝上 `+120%` 多重射擊**：依僅外圍縮放規則，實際光束為 `5 × 2.2 + 1 =` **`12.0` 條**（精準 `2×`）。單跳觸發翻倍至 `266.4%`，滿預熱單層火焰翻倍至 `171.0`，滿預熱火焰 DPS 直接躍升 **`4.0×`**。


### 赤毒 努寇微波槍 vs. 安培克斯 — 固定連鎖、等比連鎖與穿透疊加
* **[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)（固定比例連鎖）**：`2` 跳 / `9 m` / 每跳固定 **`50%`** → 3 目標合計 `100% + 50% + 50% =` **`200%`**（第 2 跳不會衰減為 `25%`），外加 `5.0×` 暴擊傷害、`50%` 觸發機率，以及隱藏永久異常**微波**（計入異況種類）。
* **[安培克斯](https://wfsim.app/weapons/Amprex)（等比連鎖 + 穿透疊加）**：`3` 跳 / `10 m` / `50%` 等比 → 單起點合計 `100% + 50% + 25% + 12.5% =` **`187.5%`**。裝上 **`+2.2 m` 穿透** 貫穿 3 名排成一列的人形敵人（每人厚 `0.5 m`）時，3 人皆成為直擊連鎖起點 → 總倍率達 **`562.5%`**（**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)** 與 **[翠雀](https://wfsim.app/weapons/Larkspur) / [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)** 遵循完全相同的規則）。

### 野豬 Prime（應感形態） vs. 視使之觸 — 自動鎖定與擊殺觸鬚對照

| 維度 | [野豬 Prime](https://wfsim.app/weapons/Boar_Prime)（應感形態） | [視使之觸](https://wfsim.app/weapons/Ocucor) |
| --- | --- | --- |
| **啟動條件** | 立即生效，無需擊殺 | 每符合條件的擊殺生成 `1` 條觸鬚（最多 `4` 條）；裝填或打空即清空 |
| **單體目標** | 僅 `1` 條主光束 | 僅 `1` 條主光束（彎曲觸鬚純為視覺 — **`0` 額外傷害/觸發**） |
| **群體目標** | `10°` 內鎖定 `3` 名目標，各自連鎖 `2` 跳（`10 m`、`80%` 等比）→ 最多 **`9` 名目標**（峰值 `7.32×`） | `4` 條觸鬚覆蓋 **`5` 名目標**（`40°`），各為 `100%`（無連鎖） |
| **多重與爆頭** | 全部 `3` 條光束與連鎖皆吃多重；**僅準心目標**可爆頭 | 全部 `4` 條觸鬚皆吃多重，**不可爆頭**；主光束與任意異常擊殺可生觸鬚（觸鬚直擊擊殺不可） |
| **穿透** | **禁用** | 主光束有效 |

### 伊格尼斯 亡魂 vs. 接蟲（主要 / 次要）
* **[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**：`27 m` 內無限軀體穿透（被穿透軀體皆吃多重）+ `3.0 m` 無衰減末端球體（最遠觸及 `30 m`；邊緣不吃多重與爆頭）；穿透深度被 `3 m` 球體門控鎖死為 **`0`**（無法穿牆，穿透 MOD 無任何效果）。
* **[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（主要）**（類型 4C）：`20%` 下限（`0.6 秒` 爬升）；在 `6 m` 內最多分叉 `3` 條固定 `70%` 傷害的光束。
* **[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（次要）**（類型 2A）：**無預熱（`100%` 下限）**，`5` 條自動尋敵觸鬚 + `1 m` 穿透；基礎觸發機率均分給 5 條觸鬚（`39% → 每條 7.8%`；MOD 多重射擊不會稀釋單條觸鬚的觸發機率）。

---

## 6. 主流光束武器速查表

> [!NOTE]
> **基礎第 1 跳** 依 `Floor + (1 - Floor) × min(1, 1 ÷ (基礎射速 × T_rise))` 算出，並會隨配裝後的射速動態變動。

| 武器 | 類型 | 基礎射速 | 耗彈/跳 | 下限 → 基礎第 1 跳 | 範圍擴散 | 穿透 MOD？ | 核心特性 |
| --- | --- | :---: | :---: | :---: | --- | :---: | --- |
| **[托里德](https://wfsim.app/weapons/Torid)（應感形態）** | 5A | 8 | 1.0（充能） | 20% → **36.7%** | `2.3 m` 球體；內含每敵各自連鎖 5 跳（`7 m`，75%） | **否** | 球體吃烈焰風暴；加算槍械異況排除進化二 |
| **[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)（應感形態）** | 5B | 8 | 1.0（充能） | 20% → **36.7%** | `10°` 自動鎖定 3 敵，各自連鎖 2 跳（`10 m`，80%） | **否** | 3 條光束與連鎖皆吃多重；僅準心目標可爆頭 |
| **[視使之觸](https://wfsim.app/weapons/Ocucor)** | 6 | 12 | 0.5 | 20% → **31.1%** | 最多 4 條 × 100% 擊殺觸鬚（`40°`，`20 m`） | 是 | 觸鬚吃多重、不可爆頭；裝填/打空清空 |
| **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | 2B | 12 | 0.5 | **2%** → **15.6%** | 原生無限軀體穿透 | 是（穿牆） | 5 外圍 + 1 中心 = 6 光束；`0.5 秒` 裝填保 100% 預熱 |
| **[噬菌者](https://wfsim.app/weapons/Phage)** | 2B | 12 | 0.5 | **70%** → **74.2%** | 瞄準時光束收束 | 是 | 6 外圍 + 1 中心 = 7 光束；原生病毒；有預熱中下限最高 |
| **[導熱聚焦槍](https://wfsim.app/weapons/Convectrix)** | 2A | 12 / 16 | 0.5 | **60%/80%** → **65.6%/82.1%** | 無（原生 `0.6 m` 穿透） | 是 | 2 條高切割光束，`45%` 基礎觸發 |
| **[教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta)** | 2A | 10 | 0.5 | **50%** → **55.0%** | 無（`50 m` 標準最長射程） | 是 | 2 條光束；`1.0 秒` 爬升、`2.0 秒` 保持延遲 |
| **[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)** | 4B | 10 | 0.5 | 20% → **33.3%** | 2 跳 / `9 m` / 固定 **50%** | 是 | `5.0×` 暴傷；隱藏微波計入異況種類 |
| **[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)** | 4B | 12 | 0.5 | 20% → **31.1%** | 2 跳 / `8 m` / 固定 **60%** | 是（`1 m`） | 蓄電池充能；支援穿透多起點連鎖 |
| **[安培克斯](https://wfsim.app/weapons/Amprex)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `10 m` / 50% 等比 | 是 | 支援穿透多起點連鎖 |
| **[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `8 m` / 50% 等比 | 是 | 支援穿透多起點連鎖；`2.0 秒` 裝填歸零預熱 |
| **[翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime)** | 4A | 12 | 0.5 | 20% → **31.1%** | 3 跳 / `6 m` / 80% 等比（`50 m`） | 是 | Archwing 槍械（空戰連鎖 `30 m`）；穿透多起點 |
| **[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)** | 3 | 8 | 0.5 | 20% → **36.7%** | `3.0 m` 球體 + 無限軀體穿透 | **否** | 獨立軀體穿透旗標；吃烈焰風暴；主要壓縮 0% |
| **[異化者](https://wfsim.app/weapons/Catabolyst) / [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst)** | 3 | 12 | 0.5 | 20% → **31.1%** | `0.7 m` 球體 + `9–19 m` 衰減 + 手榴彈 | **否** | `0.7 m` 半徑把穿透深度鎖死為 `0` |
| **[盜賊](https://wfsim.app/weapons/Furis)（應感形態）** | 1 | 12 | 1.0（充能） | **100%（無預熱）** | `0.48 m` 寬幅掃掠（`10–16 m` 衰減） | 是 | 第 1 跳即 100% 傷害；加算槍械異況排除進化二 |
| **[厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)（次要射擊）** | 1 | 12 | 1.0 | 20% → **31.1%** | `4.0 m` 寬幅 + 無限軀體穿透（`16 m`） | 是（`2 m`） | 傾瀉整匣；爆頭倍率鎖定 `1×` |
| **[接蟲](https://wfsim.app/weapons/vermisplicer_primary)（主要 / 次要）** | 4C / 2A | 12 | 0.5 | 主 20%→31.1% / 次 **100%** | 主：3 × 70% 分叉（`6 m`）；次：5 條觸鬚 | 是（次 `1 m`） | 次要無預熱；5 條觸鬚均分基礎觸發機率 |
| **[雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)** | 1 | 12 | **1.0** | 20% → **31.1%** | 無 | 是 | `1.0` 發/跳；守護瞄準軀幹（`0` 爆頭） |

---

## 7. 常見迷思與真相

> [!MYTH]
> **Myth**: 第 1 跳永遠是固定的 20%（[幻離子](https://wfsim.app/weapons/Phantasma)則是 15%），而且一鬆開開火鍵預熱就會瞬間歸零。
> **Reality**: 預熱時鐘在第 1 跳結算前就會先推進 `1 ÷ 射速`，因此第 1 跳倍率會隨射速動態改變（**[幻離子](https://wfsim.app/weapons/Phantasma)** 的真實下限其實是 `2%`，僅在 `12` 射速時才剛好得出 `15.6%`）。停火後每個目標會保留 100% 預熱長達 `0.8 秒`，之後才線性衰減。

> [!MYTH]
> **Myth**: 多重射擊對光束武器只像步槍一樣呈線性提升。
> **Reality**: 直擊與觸發次數確實呈線性（`M`），但合併多重同時把單層異常的基底傷害也乘以 `M`，導致 DoT（火焰/毒素/電擊/毒氣/切割）呈**平方級（`M²`）**成長。例外是 **[幻離子](https://wfsim.app/weapons/Phantasma)** / **[噬菌者](https://wfsim.app/weapons/Phage)** 的中心主光束與末端傷害球體邊緣不吃多重。

> [!MYTH]
> **Myth**: 獵者 戰備在光束武器上比較弱，因為每跳只擲骰一次。
> **Reality**: 每次合併跳動確實只做一次 30% 擲骰，但觸發出的切割異常直接繼承合併後的 `M×` 基底傷害——長期期望 DPS 與一般武器完全一致。

> [!MYTH]
> **Myth**: 光束長度 MOD 或爆炸半徑 MOD 可以延長連鎖跳躍距離。
> **Reality**: **兇惡延伸 / 毀滅擴展** 只延長主光束（與 **[視使之觸](https://wfsim.app/weapons/Ocucor)** 觸鬚）的射程；**烈焰風暴** 只擴大末端傷害球體。兩者都不會增加連鎖跳躍距離。

> [!MYTH]
> **Myth**: 只要裝上穿透 MOD，任何連鎖光束都能穿透敵人產生額外連鎖起點。
> **Reality**: 凡是帶有 `radius > 0` 末端球體的光束（包含 **[托里德](https://wfsim.app/weapons/Torid) 應感形態**、**[異化者](https://wfsim.app/weapons/Catabolyst)**、**[伊格尼斯](https://wfsim.app/weapons/Ignis)**）都會將穿透深度鎖死為 `0`，**[野豬](https://wfsim.app/weapons/Boar) 應感形態** 亦禁用穿透。只有 `radius == 0` 的連鎖光束（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[翠雀](https://wfsim.app/weapons/Larkspur)**）能靠穿透疊加額外連鎖起點。

> [!MYTH]
> **Myth**: [托里德](https://wfsim.app/weapons/Torid)的基礎形態與應感形態套用相同的異況超量規則。
> **Reality**: 兩者完全相反：基礎形態（榴彈 + 毒雲）為**乘算**且計入進化二固定基礎傷害；應感形態（光束）為**加算**且排除進化二固定基礎傷害。

## Appendix: Complete Continuous Beam Weapon Index

| Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1 |
| --- | :---: | :---: | :---: | :---: |
| [翠雀](https://wfsim.app/weapons/Larkspur) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [頌葬者](https://wfsim.app/weapons/Cortege) | Archgun | 12 | 0.5 | 20% → 31.1% |
| [泰瑟步槍](https://wfsim.app/weapons/Tazicor) | Companion | 12 | 0.5 | 20% → 31.1% |
| [阿塔克斯](https://wfsim.app/weapons/Artax) | Companion | 16.67 | 0.5 | 20% → 28.0% |
| [雨淞](https://wfsim.app/weapons/Verglas) | Companion | 12 | 1 | 20% → 31.1% |
| [雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime) | Companion | 12 | 1 | 20% → 31.1% |
| [Lizzie](https://wfsim.app/weapons/Lizzie) | Exalted | 12 | 0.5 | 20% → 31.1% |
| [伊格尼斯](https://wfsim.app/weapons/Ignis) | Primary | 8 | 1 | 20% → 36.7% |
| [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith) | Primary | 8 | 0.5 | 20% → 36.7% |
| [冷凍光束步槍](https://wfsim.app/weapons/Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [凝目](https://wfsim.app/weapons/gaze_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [勾瘩 突觸生化槍](https://wfsim.app/weapons/Coda_Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [噬菌者](https://wfsim.app/weapons/Phage) | Primary | 12 | 0.5 | 70% → 74.2% |
| [墨銃](https://wfsim.app/weapons/Enkaus) | Primary | 12 | 0.5 | 40% → 48.3% |
| [安培克斯](https://wfsim.app/weapons/Amprex) | Primary | 12 | 0.5 | 20% → 31.1% |
| [導熱聚焦槍](https://wfsim.app/weapons/Convectrix) | Primary | 12 | 0.5 | 60% → 65.6% |
| [導熱聚焦槍（次要）](https://wfsim.app/weapons/Convectrix) | Primary | 16 | 0.5 | 80% → 82.1% |
| [幻離子](https://wfsim.app/weapons/Phantasma) | Primary | 12 | 0.5 | 2% → 15.6% |
| [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary | 12 | 0.5 | 2% → 15.6% |
| [托里德](https://wfsim.app/weapons/Torid) | Primary | 8 | 1 | 20% → 36.7% |
| [接蟲](https://wfsim.app/weapons/vermisplicer_primary) | Primary | 12 | 0.5 | 20% → 31.1% |
| [教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion) | Primary | 12 | 0.5 | 20% → 31.1% |
| [教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta) | Primary | 10 | 0.5 | 50% → 55.0% |
| [獵豹 Prime（次要）](https://wfsim.app/weapons/Panthera_Prime) | Primary | 2 | 1 | 10% → 66.2% |
| [獵豹（次要）](https://wfsim.app/weapons/Panthera) | Primary | 2 | 1 | 10% → 66.2% |
| [突觸生化槍](https://wfsim.app/weapons/Synapse) | Primary | 12 | 0.5 | 20% → 31.1% |
| [通量步槍](https://wfsim.app/weapons/Flux_Rifle) | Primary | 12 | 0.5 | 20% → 31.1% |
| [野豬](https://wfsim.app/weapons/Boar) | Primary | 7.5 | 1 | 20% → 37.8% |
| [野豬 Prime](https://wfsim.app/weapons/Boar_Prime) | Primary | 8 | 1 | 20% → 36.7% |
| [量子切割器](https://wfsim.app/weapons/Quanta) | Primary | 12 | 0.5 | 20% → 31.1% |
| [量子切割器 破壞者](https://wfsim.app/weapons/Quanta_Vandal) | Primary | 12 | 0.5 | 20% → 31.1% |
| [雙角蛇（次要射线）](https://wfsim.app/weapons/Basmu) | Primary | 12 | 1 | 20% → 33.3% |
| [MK1-盜賊](https://wfsim.app/weapons/MK1-Furis) | Secondary | 12 | 1 | 100% |
| [光譜切割器](https://wfsim.app/weapons/Spectra) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [光譜切割器 破壞者](https://wfsim.app/weapons/Spectra_Vandal) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [凝目](https://wfsim.app/weapons/gaze_secondary) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [努寇微波槍](https://wfsim.app/weapons/Nukor) | Secondary | 10 | 1 | 20% → 33.3% |
| [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [厄索戴 Prime（次要）](https://wfsim.app/weapons/Athodai_Prime) | Secondary | 12 | 1 | 20% → 31.1% |
| [厄索戴（次要）](https://wfsim.app/weapons/Athodai) | Secondary | 12 | 1 | 20% → 31.1% |
| [原子礦融砲](https://wfsim.app/weapons/Atomos) | Secondary | 8 | 1 | 20% → 36.7% |
| [咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [安柏勒斯](https://wfsim.app/weapons/Embolist) | Secondary | 8 | 0.5 | 30% → 44.6% |
| [循環離子槍](https://wfsim.app/weapons/Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [接蟲](https://wfsim.app/weapons/vermisplicer_secondary) | Secondary | 12 | 0.5 | 100% |
| [教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [樞議 咖瑪腕甲槍](https://wfsim.app/weapons/Synoid_Gammacor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [異化者](https://wfsim.app/weapons/Catabolyst) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [盜賊](https://wfsim.app/weapons/Furis) | Secondary | 12 | 1 | 100% |
| [荷骨](https://wfsim.app/weapons/Onos) | Secondary | 2 | 1 | 100% |
| [視使之觸](https://wfsim.app/weapons/Ocucor) | Secondary | 12 | 0.5 | 20% → 31.1% |
| [赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor) | Secondary | 10 | 0.5 | 20% → 33.3% |
