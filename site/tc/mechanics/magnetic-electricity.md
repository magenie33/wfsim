> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/tc/mechanics/magnetic-electricity | Simulator: https://wfsim.app/tc/mechanics/magnetic-electricity#magnetic-calculator | Updated: 2026-12-08 | English: https://wfsim.app/mechanics/magnetic-electricity | Reuse: https://wfsim.app/tc/reuse

# 磁力與電擊異常

- **涵蓋元素**: **磁力**（冰凍 + 電擊）· **電擊**（基礎元素）· **毒氣**（共用範圍合併池模型）
- **電擊 / 毒氣計時**: **0 秒**即刻首跳（`t = 0..5 秒`，**6 跳**），合併跳字但**各自獨立 6 秒計時**（不刷新）
- **磁力破防前增傷**: 1 層 **+100%**，每多 1 層 `+25%`，10 層達 **+325%**（`4.25×`），作用於護盾與超量防護
- **磁力破防基底**: `Q = 最大池值 × 0.5% × N`，經 `÷ (1 + max(W, 0) × V) × A` 歸一化（**`W` 越低傷害越高**）
- **異常狀態傷害縮放**: 磁力破防強制觸發的電擊 DoT 呈現**平方級 `S²`**（第 1 階段與第 2 階段各乘一次）
- **爆頭落點錨點 `L`**: 最新一層電擊 / 毒氣決定**整個合併池**的 **`L = 1 + 爆頭傷害%`** 與爆頭擊殺歸屬


> [!TLDR] 一覽重點 — 改變磁力與電擊配裝思路的 5 條鐵則
> * **磁力狀態下擊破護盾 / 超量防護會生成電擊**：帶著 `N` 層磁力破防時，會立即觸發一段一次性破防電擊傷害，*並*強制向目標的共用電擊池寫入 1 層普通電擊異常——全程**只吃擊破武器的配裝**（`+電擊%`、異常狀態傷害、派系傷害、觸發時間；`+磁力%` 完全無效）。
> * **武器原生弱點加成 `W` 越低，磁力破防傷害反而越高**：由於 `W` 位於分母（對標準人形目標為 `2 ÷ (1 + W)`），`W = 0` 武器（**全部近戰**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[安培克斯](https://wfsim.app/weapons/Amprex)**）的磁力破防傷害**剛好是** `W = 1.0` 武器（**[蘭卡](https://wfsim.app/weapons/Lanka)**、**[絕路 Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[元滅](https://wfsim.app/weapons/Nataruk)**）的 **2 倍**。爆頭 MOD 永遠不會改變 `W`。
> * **`+異常狀態傷害` 對磁力破防 DoT 雙吃（`S²`）**：第 1 階段先乘 1 次 `S`，第 2 階段的強制電擊異常再乘第 2 次 `S`——**`+90%` 異常狀態傷害（`S = 1.9`）會把破防 DoT 跳傷放大至 `3.61×`**。
> * **最新一層電擊（或毒氣）決定整座池子的爆頭落點倍率 `L`**：先前累積的爆頭種子不會縮水，但只要補上一發誤打軀幹的異常，整個池子的二次落點倍率便立刻跌回 `L = 1.0` 且喪失爆頭擊殺判定——反之，在磁力破防*之後*補一發爆頭電擊，就能把龐大的破防種子一併拉上 **`L = 1 + 爆頭傷害%`**。
> * **電擊不會像火焰一樣刷新持續時間**：所有層數雖合併為單一跳字，但每一層都依各自的 6 秒計時器獨立過期，且約 3 秒的宿主眩暈在生效期間無法刷新。

## 核心公式

| 機制 | 公式 / 常數 | 適用範圍與例外 |
| --- | --- | --- |
| **電擊單層種子** | `Seed_i = 0.5 × ModdedBase × Crit × HitPart_i × Faction × (1 + ElecMod) × S` | 觸發瞬間快照；6 秒內跳 6 次（`t = 0..5 秒`，3 m 範圍） |
| **電擊 / 毒氣跳傷** | `Tick(t) = (∑ Seed_i) × Faction × L_latest × Mitigation(t)` | `L_latest` 取決於**最新一層**的命中部位（`1 + 爆頭傷害%` 或 `1.0`） |
| **磁力破防前增傷** | `+100%`（1 層）+ 每額外 1 層 `25%` → **10 層 `+325%`** | 僅對護盾與超量防護乘算增傷（不含生命值）；阻斷自然回盾 |
| **磁力破防第 1 階段** | `Q = MaxPool × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`；標準人形 `(V=1, A=2)` → 淨係數 **`2 ÷ (1 + W)`** |
| **磁力破防第 2 階段** | 強制 1 層電擊（軀幹命中，將 `L_latest` 設為 `1.0`）：`Tick = 0.5 × Packet1 × S × (1 + ElecMod) × F` | `+異常狀態傷害` **`S²` 雙吃**；完全無視 `+磁力%` |

---

## 1. 為何磁力與電擊共用同一條結算管線

**電擊**是基礎元素，**磁力**（冰凍 + 電擊）是複合元素，但兩者在引擎底層緊密相連：

1. **磁力狀態下擊破護盾或超量防護會直接產出電擊**：一段立即結算的純電擊破防傷害包，**外加**一層強制施加的普通電擊異常。
2. **兩者匯入完全相同的合併電擊池**：這層強制破防電擊與普通電擊共用同一個時鐘與累加池——同時會把整個池子的落點錨點 `L` 暫時重設為軀幹（`1.0`）。
3. **電擊與毒氣共用「第二層爆頭落點倍率」**：它們是全遊戲唯二會把跳傷實際落在身體部位上的 DoT 異常，因此掌握電擊的最新一層錨點規則，也就同步掌握了毒氣。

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

## 2. 電擊異常（特斯拉電弧）

### 基礎特性與第三類 DoT 模型

Warframe 的持續傷害異常在引擎中分為**三種**截然不同的模型——電擊（與毒氣）屬於第 3 類：

| 引擎模型 | 對應異常 | 跳字顯示 | 持續時間計時 |
| --- | --- | --- | --- |
| **1 · 各自獨立** | 切割、毒素 | 每層各自跳字 | 每層獨立 6 秒計時 |
| **2 · 合併 + 刷新** | 火焰 | 每秒 1 個合併跳字 | 每次新疊層都會**刷新全部舊層** |
| **3 · 合併、不刷新** | **電擊、毒氣** | 每秒 1 個合併跳字 | **各自獨立 6 秒計時——舊層永不刷新** |

電擊異常的五項硬性參數：
* **0 秒延遲（即刻首跳）**：於 `t = 0, 1, 2, 3, 4, 5 秒` 各跳一次（基礎 6 秒共 **6 跳**；就算異常持續時間大幅為負，`t = 0` 的首跳仍會結算）。
* **層數無上限**，並以宿主為圓心維持固定 **3 m** 電弧半徑。
* **約 3 秒不可刷新眩暈**：僅受異常宿主本人被眩暈（3 m 鄰近敵人僅吃傷害）。眩暈時長不受觸發時間影響，且**生效中無法刷新**。

### 精確電擊傷害公式

```text
單層種子 S(i) = 配裝後基礎傷害 × 暴擊 × 命中部位 × 派系 × 異常狀態傷害 S
基礎跳傷      = 0.5 × (Σ S(i)) × (1 + 電擊 MOD%) × 派系
最終跳傷      = 基礎跳傷 × 落點倍率 L × 即時護甲 / 抗性 / 病毒
```

| 項目 | 含義 |
| --- | --- |
| `配裝後基礎傷害` | 武器基礎傷害 × 僅含基礎傷害 MOD（不含元素 MOD；光束武器另乘合併多重 `M` 與當前預熱） |
| `命中部位` | 軀幹為 `1.0` · 標準頭部為 `3 × (1 + 爆頭傷害%)`（爆頭暴擊會令暴擊傷害翻倍：`1 + k × (2×CD - 1)`） |
| `派系` | 進入**兩次（`F²`）** — 一次在 `S(i)` 內，另一次在合併池跳傷時 |
| `L` | 池子錨定頭部時為 `1 + 爆頭傷害%` · 錨定軀幹時為 `1.0` |

### 第二層爆頭落點倍率 `L` 與最新層錨點規則

毒素、火焰、切割與爆炸的跳傷不會落在具體身體部位上——爆頭加成只在初始種子內生效一次。**唯有電擊與毒氣的跳傷會落地在身體部位上**，因此在頭部錨定時，會把*整座合併池*再乘上第二次 **`L = 1 + 爆頭傷害%`**（來自摘首類賦能、應感爆頭進化；不含弱點敏銳類 MOD）。

* **舉例（`+80%` 爆頭傷害）**：標準頭部命中部位倍率為 `3 × 1.8 = 5.4×`。毒素 / 火焰爆頭停在 **`5.4×`**，而電擊與毒氣爆頭則可達 `5.4 × 1.8 =` **`9.72×`**。
* **最新一層錨點規則**：
  1. **舊種子永不縮水**：先前已經寫入的爆頭或爆頭暴擊種子會完整保留快照。
  2. **最新疊上的那一層決定整座池子的 `L` 與爆頭擊殺歸屬**：先掛 10 層爆頭再誤打 1 層身體，整座池子會瞬間降回 `L = 1.0`（且不算爆頭擊殺）；先掛 10 層身體再補 1 層爆頭，全部 11 層立刻拉上 `L = 1 + 爆頭傷害%`（致命跳傷亦算作爆頭擊殺）。
* **3 m 鄰近電弧**：周圍敵人直接承受宿主完整的合併種子（含頭部種子），但自身不會獲得異常圖示。鄰近敵人是否也能吃到 `L`，取決於從宿主最新觸發部位指向鄰近敵人最近命中部位的 3D 幾何判定（頭部錨定群戰姿勢約 **5%**；平地軀幹錨定或磁力破防電弧為 **0%** / `L = 1.0`）。宿主死亡時電弧立即中止。

> [!BUILD]
> 使用偏重爆頭的電擊或毒氣武器（例如搭配摘首賦能的 **[樂銃](https://wfsim.app/weapons/Laetum)**）時，務必讓最後一層觸發留在頭部：完全相同的命中組成（`2` 頭 + `1` 身體），光靠最後一發打頭或打身就能拉開整整 **`1.8×`** 的差距。

#### 實戰算例：混打頭與身體的順序如何讓電擊跳傷相差 1.8 倍

**條件**：**[樂銃](https://wfsim.app/weapons/Laetum)** 基礎形態（`160` 配裝後基礎傷害、`2.2×` 基礎暴傷）、`+80%` 爆頭傷害（`P = 5.4`、`L = 1.8`）、`+200%` 電擊（`×3`）、無護甲目標。
單層種子（`× 0.5`）：身體非暴 **`80`** · 頭部非暴 **`432`** · 頭部黃暴 **`1,900.8`**。

| 觸發順序 | 合併池算式 | 顯示跳傷 | 算爆頭擊殺？ |
| --- | --- | :---: | :---: |
| **頭 → 頭 → 身**（非暴） | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **否**（最後 = 身體） |
| **身 → 頭 → 頭**（非暴） | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **是**（最後 = 頭部） |
| **頭（暴）→ 頭 → 身** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **否**（保留暴擊種子，失去 `1.8×`） |
| **身 → 身 → 頭（暴）** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **是**（整池獲得 `1.8×`） |

毒氣遵循完全相同的算式。


---

## 3. 毒氣與電擊對照

毒氣（火焰 + 毒素）與電擊共用 **0 秒即刻首跳**、**合併跳字 / 獨立 6 秒計時**、**最新一層 `L` 錨點**，以及**武器擊殺歸屬**，但有 4 項關鍵差異：

| 維度 | 電擊 | 毒氣 |
| --- | --- | --- |
| **元素 MOD 縮放** | **是** — `(1 + 電擊%)` | **否** — 無視火焰與毒素 MOD |
| **層數上限與半徑** | **無上限** · 固定 **3 m** | **10 層** · **3 m** + 每層 `0.3 m`（上限 **6 m**） |
| **宿主陣亡後** | 電弧立即消失 | **毒氣雲原地殘留並跳完剩餘次數** |
| **控場效果** | 約 3 秒宿主眩暈（不可刷新） | 無 |

---

## 4. 磁力異常與兩階段破防觸發

磁力異常分為兩個截然不同的階段：**破防前增傷**與**兩階段破防爆發**。


### 階段 1：破防前（磁力干擾疊層）
* **持續與上限**：每層 **6 秒**，上限 **10 層**（跨來源先進先出覆蓋）。
* **護盾與超量防護倍率**：1 層 **+100%**（`2.00×`），每額外 1 層 **+25%**，10 層達 **+325%（`4.25×`）**；同時阻斷護盾自然回復。嚴格僅對護盾與超量防護生效——絕不影響生命值。

### 階段 2：破防瞬間（4 步精確公式）

當目標帶著 `N` 層磁力（`1 ≤ N ≤ 10`）被擊破護盾或超量防護的瞬間，引擎會**快照當下層數 `N`**，並把**所有屬性乘區（`W`、`+電擊%`、異常狀態傷害、觸發時間、派系傷害）全數歸屬給完成擊破的那把武器**——即使全部 10 層磁力都是另一把上異常武器打上去的：

```text
步驟 1 · 原始源值：       Q = 最大護盾或超量防護 × 0.5% × N
步驟 2 · 弱點歸一化：     Norm = Q ÷ (1 + max(W, 0) × V)
                         破防基底種子 = Norm × S（第 1 次）× 目標係數 A × 最終增益
步驟 3 · 第 1 階段傷害包： Packet1 = 破防基底種子 × 派系 × 護甲 / 抗性
步驟 4 · 第 2 階段電擊：   強制電擊種子 = 破防基底種子 × S（第 2 次 → S²）× 派系
```

* **第 1 階段（一次性破防傷害包）**：固定命中軀幹、不可暴擊、無視爆頭加成與 `+磁力%`；就算目標免疫電擊*異常*仍會照常造成此段傷害；若擊破超量防護所產生的破防傷害包順勢打碎底下護盾，還會**連鎖觸發**第二次磁力破防。
* **第 2 階段（強制電擊異常 — `S²` 雙吃）**：向共用電擊池推入 1 層普通電擊（`0 秒` 首跳、`6 秒`、`3 m` 電弧）。因為 `S` 在步驟 2 與步驟 4 各乘一次，**異常狀態傷害對破防 DoT 呈平方級縮放（`S²`）**——`+90%` 異常狀態傷害（`S = 1.9`）會把破防 DoT 跳傷放大 **`3.61×`**。此段套用擊破武器的 **`+電擊%`**、觸發時間與派系傷害（`F²`），完全無視 `+磁力%`。

### 全遊戲 5 檔原生弱點加成（`W`）武器分類

**`W`** 是寫死在每把武器基礎設定中的隱藏原生屬性（應感形態與次要射擊會一併繼承；**完全不受爆頭 MOD、摘首賦能或進化詞條影響**）。由於 `W` 位於分母 `1 + max(W, 0) × V`，**`W` 越低，磁力破防傷害越高**：

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| 原生 `W` | 人形淨倍率 `2÷(1+W)` | 10 層佔最大池 % | 類別規律與代表武器 |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **全部近戰**（**[戰刃 Prime](https://wfsim.app/weapons/Glaive_Prime)**、**[索瑞絲](https://wfsim.app/weapons/Xoris)**、**[和睦](https://wfsim.app/weapons/Harmony)**、**[憎恨](https://wfsim.app/weapons/Hate)**、**[翁 Prime](https://wfsim.app/weapons/Okina_Prime)**）、多數 Archwing 槍械（**[葛拉特勒](https://wfsim.app/weapons/Grattler)**、**[凱旋將軍 破壞者](https://wfsim.app/weapons/Imperator_Vandal)**、**[赤毒 阿陽加](https://wfsim.app/weapons/Kuva_Ayanga)**、**[黑鴉 Prime](https://wfsim.app/weapons/Corvas_Prime)**）、無弱點光束 / 發射器（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[教條 弧電離子槍](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**、**[赤毒 食人女魔](https://wfsim.app/weapons/Kuva_Ogris)**、**[赤毒 征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor)**、**[教條 使節](https://wfsim.app/weapons/Tenet_Envoy)**、**[鋼砲步槍](https://wfsim.app/weapons/Stahlta)**、**[禍根 Prime](https://wfsim.app/weapons/Scourge_Prime)**、**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**、**[原子礦融砲](https://wfsim.app/weapons/Atomos)**、**[咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor)**、**[漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[光譜切割器 破壞者](https://wfsim.app/weapons/Spectra_Vandal)**、**[勾瘩 膿痘](https://wfsim.app/weapons/Coda_Pox)**、**[棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum)**） |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | 自動步槍、霰彈槍、全自動手槍、守護武器（**[托里德](https://wfsim.app/weapons/Torid)**、**[教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion)**、**[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)**、**[斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime)**、**[斐獵](https://wfsim.app/weapons/Felarx)**、**[席多 Prime](https://wfsim.app/weapons/Cedo_Prime)**、**[赤毒 鱷神](https://wfsim.app/weapons/Kuva_Sobek)**、**[赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma)**、**[赤毒 沙皇](https://wfsim.app/weapons/Kuva_Zarr)**、**[赤毒 查庫爾](https://wfsim.app/weapons/Kuva_Chakkhurr)**、**[布萊頓 Prime](https://wfsim.app/weapons/Braton_Prime)**、**[螺釘步槍 Prime](https://wfsim.app/weapons/Boltor_Prime)**、**[月神 Prime](https://wfsim.app/weapons/Soma_Prime)**、**[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)**、**[視使之觸](https://wfsim.app/weapons/Ocucor)**、**[盜賊](https://wfsim.app/weapons/Furis)**、**[毒囊雙槍](https://wfsim.app/weapons/Dual_Toxocyst)**、**[墓悼者 Prime](https://wfsim.app/weapons/Epitaph_Prime)**、**[雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[海爾斯壯](https://wfsim.app/weapons/Helstrum)**） |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **正好 6 把經典狙擊槍**：**[守望者](https://wfsim.app/weapons/Vectis) / [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime)**、**[金工火神](https://wfsim.app/weapons/Vulkar) / [金工火神 亡魂](https://wfsim.app/weapons/Vulkar_Wraith)**、**[狙擊特昂](https://wfsim.app/weapons/Snipetron) / [狙擊特昂 破壞者](https://wfsim.app/weapons/Snipetron_Vandal)** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | 半自動 / 點放步槍、精準手槍、飛刀（**[梵魔](https://wfsim.app/weapons/Phenmor)**、**[伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime)**、**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**、**[席芭莉絲 Prime](https://wfsim.app/weapons/Sybaris_Prime)**、**[狂鯊 Prime](https://wfsim.app/weapons/Tiberon_Prime)**、**[冷次弓](https://wfsim.app/weapons/Lenz)**、**[鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox)**、**[樂銃](https://wfsim.app/weapons/Laetum)**、**[雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime)**、**[暗殺者 Prime](https://wfsim.app/weapons/Sicarus_Prime)**、**[喪鐘 Prime](https://wfsim.app/weapons/Knell_Prime)**、**[教條 漫射者](https://wfsim.app/weapons/Tenet_Plinx)**、**[勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst)**、**[厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime)**、**[魔典](https://wfsim.app/weapons/Grimoire)**、**[瑪瑞火槍](https://wfsim.app/weapons/Marelok)**、**[造陵者](https://wfsim.app/weapons/Mausolon)**、**[合成燃氣砲](https://wfsim.app/weapons/Cyngas)**） |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | 弓箭、高階狙擊槍 / 磁軌炮與少數爆裂特例（**[蘭卡](https://wfsim.app/weapons/Lanka)**、**[絕路](https://wfsim.app/weapons/Rubico) / [絕路 Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[肆飆 Prime](https://wfsim.app/weapons/Perigale_Prime)**、**[奧堤克光子槍 破壞者](https://wfsim.app/weapons/Opticor_Vandal)**、**[元滅](https://wfsim.app/weapons/Nataruk)**、**[恐懼](https://wfsim.app/weapons/Dread)**、**[帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime)**、**[西諾斯 Prime](https://wfsim.app/weapons/Cernos_Prime)**、**[大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime)**、**[如意](https://wfsim.app/weapons/Cinta)**、**[米特爾](https://wfsim.app/weapons/Miter)**、**[迅發電漿炮 Prime](https://wfsim.app/weapons/Acceltra_Prime)**、**[阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime)**） |

**目標弱點係數 `(V, A)`**：
* **標準人形目標**（重型機槍手、船員、兇魂、Legacyte）：`V = 1.0, A = 2.0` → 從 `W = 0.0` 到 `W = 1.0` 拉出完整 2 倍落差。
* **爆破型吞噬者**：`V = 0.05, A = 2.0` → `2 ÷ (1 + 0.05W)`（全部 5 檔都在 `2.00 × Q` 的 5% 範圍內）。
* **Techrot Babau 與追隨者**：跳過歸一化 → 不論 `W` 一律為固定 **`1.00 × Q`**。

### 與爆頭電擊池的交互作用

由於第 2 階段強制生成的電擊異常是以**軀幹命中**寫入共用池：
1. 破防瞬間會暫時把原本錨定頭部的電擊池拉回 `L = 1.0`（先前累積的頭部種子照常保留）。
2. 在**破防後補上 1 次普通爆頭電擊觸發**，即可立刻把整座池子重新翻回 `L = 1 + 爆頭傷害%`——**連同由護盾 / 超量防護換算而來的龐大磁力破防種子，也會一併吃滿你的爆頭傷害加成**。

> [!BUILD]
> 想在鋼鐵之路對卓越者超量防護打出極致磁力破防爆發：請用 **`W = 0.0` 或 `W = 0.2`** 的武器執行擊破，並搭配 **`+異常狀態傷害`（`S²`）** 與 **`+電擊%`**（千萬別指望堆 `+磁力%` 能提高破防傷害）；若有裝摘首類賦能，破防後記得補一發爆頭電擊。

---

## 5. 完整手算算例

#### 逐步拆解超量防護破防：樂銃（W=0.5）從裸裝到 S² + 派系 + 破防後爆頭拉升

**目標**：50 級鋼鐵之路卓越者墮落重型機槍手（已剝甲、最大超量防護 **`103,623`**，`V=1, A=2`），帶有 **10 層磁力**。
**擊破武器**：**[樂銃](https://wfsim.app/weapons/Laetum)**（`W = 0.5`、`+80%` 爆頭傷害、`+200%` 磁力）。

1. **原始源值**：`Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **弱點歸一化**：`5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **逐層疊加演變**：
   * **裸裝**（無電擊、無 S、無派系）：第 1 階段 **`6,908`** · 第 2 階段每跳 **`3,454`**（6 跳合計 `20,724`；`+200%` 磁力與 `+80%` 爆頭於此皆為 0 效果）。
   * **加上 `+165%` 電擊**：第 1 階段仍為 **`6,908`** · 第 2 階段每跳 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**。
   * **再加 `+90%` 異常狀態傷害（`S = 1.9`）**：第 1 階段 **`13,126`**（`1× S`）· 第 2 階段每跳 **`33,044`**（相對 `9,153` 為 `1.9² = 3.61×`）。
   * **再加 `+55%` 派系傷害（`F = 1.55`）**：第 1 階段 **`20,345`** · 第 2 階段每跳 **`79,387`**（`F²`）。
   * **若目標具 `900` 護甲**（`51.96%` 減傷，`× 0.4804`）：第 1 階段 **`9,774`** · 第 2 階段每跳 **`38,138`**。
   * **剝甲 + 破防後補 1 次爆頭電擊觸發（`L = 1.8`）**：光破防種子單跳即飆升至 **`142,897`/跳**。


#### 全部 5 檔 W 擊破同一名 100 級鋼鐵之路船員護盾（最大護盾 19,157 · 10 層 · Q = 957.85）

| 擊破武器檔位 | 歸一化 `Q÷(1+W)` | 裸裝第 1 階段 | 裸裝電擊跳傷 | `+165% 電 +90% S`：第 1 階段 | `+165% 電 +90% S`：跳傷（`S²`） | 對比 `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**：**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)** / **[戰刃 Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**：**[托里德](https://wfsim.app/weapons/Torid)** / **[教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**：**[守望者 Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[金工火神 亡魂](https://wfsim.app/weapons/Vulkar_Wraith)** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**：**[樂銃](https://wfsim.app/weapons/Laetum)** / **[伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**：**[蘭卡](https://wfsim.app/weapons/Lanka)** / **[絕路 Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[元滅](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

跨等級與 1 層抽檢：**[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)**（`W = 0`，10 層）在 80 級（`16,128` 護盾）每跳 `806`、搭 `-18%` **護盾瓦解**（`13,225`）每跳 `661`、100 級（`19,157`）每跳 `958`、120 級（`21,948`）每跳 `1,097`。在 `14,789` 護盾的船員上僅掛 1 層（`Q = 73.95`）時，**[咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor)**（`W = 0`）每跳 **`74`** 對比 **[蘭卡](https://wfsim.app/weapons/Lanka)**（`W = 1.0`）**`37`**（在 `18,486` 護盾的菁英船員上則為 `92` 對比 `46`）。


#### 目標類別對照（標準人形 vs. 爆破型吞噬者 vs. Babau / 追隨者 · 10 萬池值 · 900 護甲）

**條件**：`100,000` 護盾 / 超量防護、10 層磁力（`Q = 5,000`）、`+165%` 電擊、`+90%` 異常狀態傷害（`S = 1.9`）、`+55%` 派系（`1.55`）、`+80%` 爆頭（`L = 1.8`）、`900` 護甲（`× 0.4804`）。

| 目標類別 `(V, A)` | 武器 `W` | 歸一化 | 第 1 階段（護甲後） | 第 2 階段軀幹跳傷 | 破防後爆頭拉升（`L=1.8`） |
| --- | :---: | :---: | :---: | :---: | :---: |
| **標準人形**（`V=1.0, A=2.0`） | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| 同上 | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| 同上 | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **爆破型吞噬者**（`V=0.05, A=2.0`） | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **Techrot Babau / 追隨者**（`1.0 × Q`） | 任意 `W` | 5,000 *(`×1`)* | **7,074** | **27,603** | **49,686** |


---

## 6. 速查對照表

| 維度 | 磁力（干擾 + 破防） | 電擊（特斯拉電弧） | 毒氣（毒氣雲） |
| --- | --- | --- | --- |
| **元素組成** | 冰凍 + 電擊 | 基礎元素（電擊） | 火焰 + 毒素 |
| **首跳與持續時間** | 即刻傷害包 + `0 秒` 強制電擊（`6 秒`） | **`0 秒`**（`0..5 秒`，6 跳） | **`0 秒`**（`0..5 秒`，6 跳） |
| **層數上限** | `10` 層（先進先出） | **無上限** | **`10` 層** |
| **計時模型** | 破防瞬間快照 `N`；併入電擊池 | 合併跳字，各自獨立計時（不刷新） | 合併跳字，各自獨立計時（不刷新） |
| **元素 MOD 縮放** | 無視磁力%；**吃擊破武器的電擊%** | **是** `(1 + 電擊%)` | **否**（無視火焰與毒素） |
| **異常狀態傷害** | 傷害包 `1×`，強制電擊 **`S²` 雙吃** | `1×`（`S`） | `1×`（`S`） |
| **原生弱點 `W`** | **反向縮放**：對人形 `2÷(1+W)` | 無 | 無 |
| **二次落點層 `L`** | 以軀幹進入；由最新電擊層錨定 | **是**（最新一層決定全池） | **是**（最新一層決定全池） |
| **範圍與死亡** | 繼承 3 m 電弧；宿主死後消失 | 固定 **3 m**；宿主死後消失 | **3 m → 6 m**；**宿主死後持續殘留** |
| **控場 / 功能** | 對護盾/超量防護 `+100%–+325%`，阻斷回盾 | 約 3 秒宿主眩暈（**不可刷新**） | 無 |

---

## 7. 常見迷思與真相

> [!MYTH]
> **Myth**: 磁力破防永遠造成最大護盾 / 超量防護每層 3% 的傷害，而且每把武器都一樣。
> **Reality**: 基礎係數是 **0.5%/層**，還須除以 `1 + max(W, 0) × V` 再乘上目標係數 `A`。對標準人形目標（`2 ÷ (1 + W)`）而言，**`W = 0` 武器（全部近戰、[赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor)）的破防傷害是 `W = 1.0` 武器（[蘭卡](https://wfsim.app/weapons/Lanka)、[絕路 Prime](https://wfsim.app/weapons/Rubico_Prime)）的整整 2 倍**。

> [!MYTH]
> **Myth**: 裝備摘首賦能或爆頭 MOD 會拉高 `W`，反而降低磁力破防傷害。
> **Reality**: `W` 是固定寫死的武器原生屬性，不受任何 MOD、賦能或進化詞條影響。爆頭傷害永遠不會降低磁力破防——反而能在破防後補一發爆頭電擊時，透過 `L` 進一步放大破防傷害。

> [!MYTH]
> **Myth**: 磁力破防吃的是上磁力武器的配裝，而且吃 `+磁力%` 加成。
> **Reality**: 所有屬性一律取自**完成擊破護盾或超量防護的那把武器**。第 2 階段完全無視 `+磁力%`，而是吃擊破武器的 **`+電擊%`**、觸發時間、派系傷害與異常狀態傷害。

> [!MYTH]
> **Myth**: 異常狀態傷害對磁力破防電擊只生效一次。
> **Reality**: 第 1 階段傷害包先乘 1 次 `S`，第 2 階段強制電擊再乘第 2 次 `S`——讓跳傷享有 **`S²` 平方級成長**（`+90%` 異常狀態傷害 = `3.61×` 跳傷）。

> [!MYTH]
> **Myth**: 電擊異常可以像火焰一樣無限刷新持續時間與眩暈。
> **Reality**: 電擊雖合併為單一跳字顯示，但**每一層都按各自的 6 秒計時器獨立到期**，且約 3 秒的眩暈在**生效期間無法刷新**。

> [!MYTH]
> **Myth**: 爆頭之後再打中身體，不會影響之前已經掛上的爆頭電擊或毒氣層數。
> **Reality**: 先前的爆頭種子確實保留不變，但**最新一層異常的命中部位會立即決定整座池子的二次落點倍率 `L` 與爆頭擊殺判定**（`頭 → 頭 → 身` 與 `身 → 頭 → 頭` 直接相差 `1 + 爆頭傷害%` 倍）。

## Appendix: Complete Weapon Native Weakpoint (W) Index

### W = 0.0 (Humanoid net 2.00× · 87 non-melee + all 229 melee)

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Dex 妖精](https://wfsim.app/weapons/Dex_Pixia), [Garuda Prime 利爪](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garuda 利爪](https://wfsim.app/weapons/Garuda_Talons), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Lizzie](https://wfsim.app/weapons/Lizzie), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Valkyr 的利爪](https://wfsim.app/weapons/Valkyr_Talons), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [仙女](https://wfsim.app/weapons/Diwata), [伊格尼斯](https://wfsim.app/weapons/Ignis), [伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith), [保障 潘塔](https://wfsim.app/weapons/Secura_Penta), [光榮](https://wfsim.app/weapons/Glory), [光譜切割器](https://wfsim.app/weapons/Spectra), [光譜切割器 破壞者](https://wfsim.app/weapons/Spectra_Vandal), [分離](https://wfsim.app/weapons/Deconstructor), [分離 Prime](https://wfsim.app/weapons/Deconstructor_Prime), [努寇微波槍](https://wfsim.app/weapons/Nukor), [勾瘩 膿痘](https://wfsim.app/weapons/Coda_Pox), [原子礦融砲](https://wfsim.app/weapons/Atomos), [史特克](https://wfsim.app/weapons/Stug), [咖瑪腕甲槍](https://wfsim.app/weapons/Gammacor), [土坍衝拳](https://wfsim.app/weapons/Landslide_Fists), [威膽](https://wfsim.app/weapons/Aegrit), [嫣紅 潘塔](https://wfsim.app/weapons/Carmine_Penta), [安培克斯](https://wfsim.app/weapons/Amprex), [安柏勒斯](https://wfsim.app/weapons/Embolist), [安格斯壯](https://wfsim.app/weapons/Angstrum), [幻影之爪](https://wfsim.app/weapons/Shadow_Claws), [弧電離子槍](https://wfsim.app/weapons/Arca_Plasmor), [影分身](https://wfsim.app/weapons/Shadow_Clones), [征服榴炮](https://wfsim.app/weapons/Tonkor), [教條 使節](https://wfsim.app/weapons/Tenet_Envoy), [教條 弧電離子槍](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [晶能放射器](https://wfsim.app/weapons/Exergis), [智典](https://wfsim.app/weapons/Noctua), [月神狩弓](https://wfsim.app/weapons/Artemis_Bow), [棱晶 安格斯壯](https://wfsim.app/weapons/Prisma_Angstrum), [樞議 咖瑪腕甲槍](https://wfsim.app/weapons/Synoid_Gammacor), [樞議 重力奇點擬成槍](https://wfsim.app/weapons/Synoid_Simulor), [殺星](https://wfsim.app/weapons/Kulstar), [沙漠之風](https://wfsim.app/weapons/Desert_Wind), [淨罪者－1](https://wfsim.app/weapons/Purgator_1), [漮浦薩](https://wfsim.app/weapons/Kompressa), [漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime), [潘塔](https://wfsim.app/weapons/Penta), [燃焰標槍](https://wfsim.app/weapons/Javlok), [琉璃碎擊](https://wfsim.app/weapons/Shattered_Lash), [監察者雙槍](https://wfsim.app/weapons/Regulators), [破核者](https://wfsim.app/weapons/Corecracker), [禍根](https://wfsim.app/weapons/Scourge), [禍根 Prime](https://wfsim.app/weapons/Scourge_Prime), [聖潔 雷爆信鏢](https://wfsim.app/weapons/Sancti_Castanas), [膿痘](https://wfsim.app/weapons/Pox), [螯鏢](https://wfsim.app/weapons/Scyotid), [赤毒 努寇微波槍](https://wfsim.app/weapons/Kuva_Nukor), [赤毒 征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor), [赤毒 預言者](https://wfsim.app/weapons/Kuva_Seer), [赤毒 食人女魔](https://wfsim.app/weapons/Kuva_Ogris), [重力奇點擬成槍](https://wfsim.app/weapons/Simulor), [野火充能](https://wfsim.app/weapons/Balefire_Charger), [金箍鐵棒](https://wfsim.app/weapons/Iron_Staff), [鋼砲步槍](https://wfsim.app/weapons/Stahlta), [長鞭利爪](https://wfsim.app/weapons/Whipclaw), [阿凡提](https://wfsim.app/weapons/Afentis), [阿凡提 Prime](https://wfsim.app/weapons/Afentis_Prime), [雷爆信鏢](https://wfsim.app/weapons/Castanas), [靜電能量導引槍](https://wfsim.app/weapons/Staticor), [預言者](https://wfsim.app/weapons/Seer), [顯赫刀劍](https://wfsim.app/weapons/Exalted_Blade), [食人女魔](https://wfsim.app/weapons/Ogris), [高歌](https://wfsim.app/weapons/Cantare), [鷹爪](https://wfsim.app/weapons/Talons)

### W = 0.2 (Humanoid net 1.67× · 214 non-melee)

[AX-52](https://wfsim.app/weapons/AX-52), [Dex 盜賊雙槍](https://wfsim.app/weapons/Dex_Furis), [MK1-布萊頓](https://wfsim.app/weapons/MK1-Braton), [MK1-斯特朗](https://wfsim.app/weapons/MK1-Strun), [MK1-盜賊](https://wfsim.app/weapons/MK1-Furis), [交電步槍](https://wfsim.app/weapons/Alternox), [交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime), [什長雙槍](https://wfsim.app/weapons/Dual_Decurion), [保護傘](https://wfsim.app/weapons/Higasa), [保障 錫斯特雙槍](https://wfsim.app/weapons/Secura_Dual_Cestra), [偵察佐](https://wfsim.app/weapons/Reconifex), [冷凍光束步槍](https://wfsim.app/weapons/Glaxion), [冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal), [凱旋將軍](https://wfsim.app/weapons/Imperator), [凱旋將軍 破壞者](https://wfsim.app/weapons/Imperator_Vandal), [剋魘](https://wfsim.app/weapons/vinquibus), [創痍者](https://wfsim.app/weapons/Trumna), [創痍者 Prime](https://wfsim.app/weapons/Trumna_Prime), [勇氣 海克](https://wfsim.app/weapons/Vaykor_Hek), [勾瘩 冰孢雙槍](https://wfsim.app/weapons/Dual_Coda_Torxica), [勾瘩 孢索肢囊](https://wfsim.app/weapons/Coda_Bassocyst), [勾瘩 毒孢步槍](https://wfsim.app/weapons/Coda_Sporothrix), [勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico), [勾瘩 突觸生化槍](https://wfsim.app/weapons/Coda_Synapse), [勾瘩 血肢](https://wfsim.app/weapons/Coda_Hema), [卡拉克](https://wfsim.app/weapons/Karak), [卡拉克 亡魂](https://wfsim.app/weapons/Karak_Wraith), [史度巴](https://wfsim.app/weapons/Stubba), [史提托雙槍](https://wfsim.app/weapons/Akstiletto), [史提托雙槍 Prime](https://wfsim.app/weapons/Akstiletto_Prime), [哈帕克](https://wfsim.app/weapons/Harpak), [噬菌者](https://wfsim.app/weapons/Phage), [噬蛇弩](https://wfsim.app/weapons/Nagantaka), [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime), [墓悼者](https://wfsim.app/weapons/Epitaph), [墓悼者 Prime](https://wfsim.app/weapons/Epitaph_Prime), [墨銃](https://wfsim.app/weapons/Enkaus), [多連穿甲槍](https://wfsim.app/weapons/Multron), [天穹之頂](https://wfsim.app/weapons/Zenith), [夸塔克](https://wfsim.app/weapons/Quartakk), [夸茲](https://wfsim.app/weapons/Quatz), [威斯珀 77](https://wfsim.app/weapons/Vesper_77), [宰魔](https://wfsim.app/weapons/Zymos), [寇恩熱能槍](https://wfsim.app/weapons/Kohm), [寇恩霰機槍](https://wfsim.app/weapons/Kohmak), [導熱聚焦槍](https://wfsim.app/weapons/Convectrix), [巨浪](https://wfsim.app/weapons/Fluctus), [巴茲火槍](https://wfsim.app/weapons/Buzlok), [布拉克](https://wfsim.app/weapons/Brakk), [布萊頓](https://wfsim.app/weapons/Braton), [布萊頓 Prime](https://wfsim.app/weapons/Braton_Prime), [布萊頓 破壞者](https://wfsim.app/weapons/Braton_Vandal), [席多](https://wfsim.app/weapons/Cedo), [席多 Prime](https://wfsim.app/weapons/Cedo_Prime), [幻離子](https://wfsim.app/weapons/Phantasma), [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime), [循環離子槍](https://wfsim.app/weapons/Cycron), [德拉](https://wfsim.app/weapons/Dera), [德拉 破壞者](https://wfsim.app/weapons/Dera_Vandal), [德特昂](https://wfsim.app/weapons/Detron), [急凍噴槍](https://wfsim.app/weapons/Cryotra), [悅音 Prime](https://wfsim.app/weapons/Euphona_Prime), [惡沸患－5 木星](https://wfsim.app/weapons/EFV-5_Jupiter), [戈伐 Prime](https://wfsim.app/weapons/Gotva_Prime), [托里德](https://wfsim.app/weapons/Torid), [掃除者](https://wfsim.app/weapons/Sweeper), [掃除者 Prime](https://wfsim.app/weapons/Sweeper_Prime), [教條 冷凍光束步槍](https://wfsim.app/weapons/Tenet_Glaxion), [教條 史派瑞](https://wfsim.app/weapons/Tenet_Spirex), [教條 循環離子槍](https://wfsim.app/weapons/Tenet_Cycron), [教條 德特昂](https://wfsim.app/weapons/Tenet_Detron), [教條 敵對](https://wfsim.app/weapons/Tenet_Diplos), [教條 特拉](https://wfsim.app/weapons/Tenet_Tetra), [教條 通量步槍](https://wfsim.app/weapons/Tenet_Flux_Rifle), [教條 量子切割器](https://wfsim.app/weapons/Tenet_Quanta), [斐獵](https://wfsim.app/weapons/Felarx), [斯特拉迪瓦](https://wfsim.app/weapons/Stradavar), [斯特拉迪瓦 Prime](https://wfsim.app/weapons/Stradavar_Prime), [斯特朗](https://wfsim.app/weapons/Strun), [斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime), [斯特朗 亡魂](https://wfsim.app/weapons/Strun_Wraith), [方位角](https://wfsim.app/weapons/Azima), [曼多重砲](https://wfsim.app/weapons/Mandonel), [月神](https://wfsim.app/weapons/Soma), [月神 Prime](https://wfsim.app/weapons/Soma_Prime), [栮蓬](https://wfsim.app/weapons/Arbucep), [棱晶 什長雙槍](https://wfsim.app/weapons/Prisma_Dual_Decurions), [棱晶 特拉](https://wfsim.app/weapons/Prisma_Tetra), [棱晶 葛拉卡達](https://wfsim.app/weapons/Prisma_Grakata), [棱晶 蛇髮女妖](https://wfsim.app/weapons/Prisma_Gorgon), [棱晶 雙子小精靈](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [棱晶 雷射點發](https://wfsim.app/weapons/Prisma_Burst_Laser), [極速電磁步槍](https://wfsim.app/weapons/Velocitus), [武使之力](https://wfsim.app/weapons/Battacor), [死亡機槍](https://wfsim.app/weapons/Deth_Machine_Rifle), [死亡機槍 Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [殺刻 Prime](https://wfsim.app/weapons/Sagek_Prime), [毒刺](https://wfsim.app/weapons/Stinger), [毒囊雙槍](https://wfsim.app/weapons/Dual_Toxocyst), [毒孢步槍](https://wfsim.app/weapons/Sporothrix), [氬格納克](https://wfsim.app/weapons/Argonak), [氰毒](https://wfsim.app/weapons/Cyanex), [沙皇](https://wfsim.app/weapons/Zarr), [泰瑟步槍](https://wfsim.app/weapons/Tazicor), [海克](https://wfsim.app/weapons/Hek), [海爾斯壯](https://wfsim.app/weapons/Helstrum), [牢銕](https://wfsim.app/weapons/Rauta), [牢銕 Prime](https://wfsim.app/weapons/Rauta_Prime), [特拉](https://wfsim.app/weapons/Tetra), [猛毒](https://wfsim.app/weapons/Komorex), [猛虎](https://wfsim.app/weapons/Tigris), [猛虎 Prime](https://wfsim.app/weapons/Tigris_Prime), [獵豹](https://wfsim.app/weapons/Panthera), [獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime), [瓦達雅 Prime](https://wfsim.app/weapons/Vadarya_Prime), [異融量子槍](https://wfsim.app/weapons/Mutalist_Quanta), [疫囊毒砲](https://wfsim.app/weapons/Bubonico), [盜賊](https://wfsim.app/weapons/Furis), [盜賊雙槍](https://wfsim.app/weapons/Afuris), [盜賊雙槍 Prime](https://wfsim.app/weapons/Afuris_Prime), [碎裂者](https://wfsim.app/weapons/Astilla), [碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime), [科林斯](https://wfsim.app/weapons/Corinth), [科林斯 Prime](https://wfsim.app/weapons/Corinth_Prime), [突觸生化槍](https://wfsim.app/weapons/Synapse), [終極 螺釘步槍](https://wfsim.app/weapons/Telos_Boltor), [翠雀](https://wfsim.app/weapons/Larkspur), [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime), [聖潔 猛虎](https://wfsim.app/weapons/Sancti_Tigris), [舍杜](https://wfsim.app/weapons/Shedu), [苦痛 德特昂](https://wfsim.app/weapons/Mara_Detron), [荒謬雙槍](https://wfsim.app/weapons/Akzani), [菲德菈](https://wfsim.app/weapons/Phaedra), [萬達](https://wfsim.app/weapons/Vondar), [葛拉卡達](https://wfsim.app/weapons/Grakata), [葛拉特勒](https://wfsim.app/weapons/Grattler), [葬棺者](https://wfsim.app/weapons/Morgha), [蒼鷹](https://wfsim.app/weapons/Baza), [蒼鷹 Prime](https://wfsim.app/weapons/Baza_Prime), [蘇普拉](https://wfsim.app/weapons/Supra), [蘇普拉 破壞者](https://wfsim.app/weapons/Supra_Vandal), [蛇髮女妖](https://wfsim.app/weapons/Gorgon), [蛇髮女妖 亡魂](https://wfsim.app/weapons/Gorgon_Wraith), [蝰蛇](https://wfsim.app/weapons/Viper), [蝰蛇 亡魂](https://wfsim.app/weapons/Viper_Wraith), [螺釘步槍](https://wfsim.app/weapons/Boltor), [螺釘步槍 Prime](https://wfsim.app/weapons/Boltor_Prime), [血肢](https://wfsim.app/weapons/Hema), [視使之觸](https://wfsim.app/weapons/Ocucor), [覺醒雙槍](https://wfsim.app/weapons/Akjagara), [覺醒雙槍 Prime](https://wfsim.app/weapons/Akjagara_Prime), [諸葛連弩](https://wfsim.app/weapons/Zhuge), [諸葛連弩 Prime](https://wfsim.app/weapons/Zhuge_Prime), [豪豬](https://wfsim.app/weapons/Hystrix), [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime), [赤毒 卡拉克](https://wfsim.app/weapons/Kuva_Karak), [赤毒 夸塔克](https://wfsim.app/weapons/Kuva_Quartakk), [赤毒 寇恩熱能槍](https://wfsim.app/weapons/Kuva_Kohm), [赤毒 布拉克](https://wfsim.app/weapons/Kuva_Brakk), [赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma), [赤毒 查庫爾](https://wfsim.app/weapons/Kuva_Chakkhurr), [赤毒 沙皇](https://wfsim.app/weapons/Kuva_Zarr), [赤毒 海克](https://wfsim.app/weapons/Kuva_Hek), [赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler), [赤毒 阿陽加](https://wfsim.app/weapons/Kuva_Ayanga), [赤毒 雌鹿](https://wfsim.app/weapons/Kuva_Hind), [赤毒 雙子史度巴](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [赤毒 鱷神](https://wfsim.app/weapons/Kuva_Sobek), [赤毒 龍騎兵](https://wfsim.app/weapons/Kuva_Drakgoon), [超音波衝擊槍](https://wfsim.app/weapons/Sonicor), [輕靈月神雙槍](https://wfsim.app/weapons/Aksomati), [輕靈月神雙槍 Prime](https://wfsim.app/weapons/Aksomati_Prime), [迅敏屠夫](https://wfsim.app/weapons/Velox), [迅敏屠夫 Prime](https://wfsim.app/weapons/Velox_Prime), [通量步槍](https://wfsim.app/weapons/Flux_Rifle), [野豬](https://wfsim.app/weapons/Boar), [野豬 Prime](https://wfsim.app/weapons/Boar_Prime), [野馬](https://wfsim.app/weapons/Bronco), [野馬 Prime](https://wfsim.app/weapons/Bronco_Prime), [野馬雙槍](https://wfsim.app/weapons/Akbronco), [野馬雙槍 Prime](https://wfsim.app/weapons/Akbronco_Prime), [量子切割器](https://wfsim.app/weapons/Quanta), [量子切割器 破壞者](https://wfsim.app/weapons/Quanta_Vandal), [金工火槍](https://wfsim.app/weapons/Vulklok), [錫斯特](https://wfsim.app/weapons/Cestra), [錫斯特雙槍](https://wfsim.app/weapons/Dual_Cestra), [阿塔克斯](https://wfsim.app/weapons/Artax), [附肢寄生者](https://wfsim.app/weapons/Paracyst), [雌鹿](https://wfsim.app/weapons/Hind), [雙子寇恩霰機槍](https://wfsim.app/weapons/Twin_Kohmak), [雙子小精靈](https://wfsim.app/weapons/Twin_Gremlins), [雙子羅格](https://wfsim.app/weapons/Twin_Rogga), [雙子葛拉卡達](https://wfsim.app/weapons/Twin_Grakatas), [雙子蝰蛇](https://wfsim.app/weapons/Twin_Vipers), [雙子蝰蛇 亡魂](https://wfsim.app/weapons/Twin_Vipers_Wraith), [雙簧管](https://wfsim.app/weapons/Tenora), [雙簧管 Prime](https://wfsim.app/weapons/Tenora_Prime), [雙角蛇](https://wfsim.app/weapons/Basmu), [雨淞](https://wfsim.app/weapons/Verglas), [雨淞 Prime](https://wfsim.app/weapons/Verglas_Prime), [雷射步槍](https://wfsim.app/weapons/Laser_Rifle), [雷射步槍 Prime](https://wfsim.app/weapons/Prime_Laser_Rifle), [雷射點發](https://wfsim.app/weapons/Burst_Laser), [雷射點發 Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [雷霆](https://wfsim.app/weapons/Fulmin), [雷霆 Prime](https://wfsim.app/weapons/Fulmin_Prime), [頌葬者](https://wfsim.app/weapons/Cortege), [食人魚](https://wfsim.app/weapons/Pyrana), [食人魚 Prime](https://wfsim.app/weapons/Pyrana_Prime), [馭風](https://wfsim.app/weapons/Aeolak), [鱷神](https://wfsim.app/weapons/Sobek), [黑鴉](https://wfsim.app/weapons/Corvas), [黑鴉 Prime](https://wfsim.app/weapons/Corvas_Prime), [龍騎兵](https://wfsim.app/weapons/Drakgoon)

### W = 0.4 (Humanoid net 1.43× · 6 non-melee)

[守望者](https://wfsim.app/weapons/Vectis), [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime), [狙擊特昂](https://wfsim.app/weapons/Snipetron), [狙擊特昂 破壞者](https://wfsim.app/weapons/Snipetron_Vandal), [金工火神](https://wfsim.app/weapons/Vulkar), [金工火神 亡魂](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5 (Humanoid net 1.33× · 89 non-melee)

[Dex 席芭莉絲](https://wfsim.app/weapons/Dex_Sybaris), [MK1-苦無](https://wfsim.app/weapons/MK1-Kunai), [伯斯頓](https://wfsim.app/weapons/Burston), [伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime), [冷次弓](https://wfsim.app/weapons/Lenz), [刺棘](https://wfsim.app/weapons/Thornbak), [勇氣 瑪瑞火槍](https://wfsim.app/weapons/Vaykor_Marelok), [勾瘩 啐沫者](https://wfsim.app/weapons/Coda_Tysis), [勾瘩 異化者](https://wfsim.app/weapons/Coda_Catabolyst), [北海巨妖](https://wfsim.app/weapons/Kraken), [厄索戴](https://wfsim.app/weapons/Athodai), [厄索戴 Prime](https://wfsim.app/weapons/Athodai_Prime), [厲風](https://wfsim.app/weapons/Aksondol), [合成燃氣砲](https://wfsim.app/weapons/Cyngas), [合武](https://wfsim.app/weapons/Haalvu), [啐沫者](https://wfsim.app/weapons/Tysis), [喪鐘](https://wfsim.app/weapons/Knell), [喪鐘 Prime](https://wfsim.app/weapons/Knell_Prime), [大使](https://wfsim.app/weapons/Ambassador), [奇葩](https://wfsim.app/weapons/Steflos), [奇葩 Prime](https://wfsim.app/weapons/Steflos_Prime), [布里斯提卡](https://wfsim.app/weapons/Ballistica), [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime), [席芭莉絲](https://wfsim.app/weapons/Sybaris), [席芭莉絲 Prime](https://wfsim.app/weapons/Sybaris_Prime), [弧電探知者](https://wfsim.app/weapons/Arca_Scisco), [惡沸患－8 火星](https://wfsim.app/weapons/EFV-8_Mars), [手鼓](https://wfsim.app/weapons/Pandero), [手鼓 Prime](https://wfsim.app/weapons/Pandero_Prime), [拉托](https://wfsim.app/weapons/Lato), [拉托 Prime](https://wfsim.app/weapons/Lato_Prime), [拉托 破壞者](https://wfsim.app/weapons/Lato_Vandal), [拉托雙槍](https://wfsim.app/weapons/Aklato), [拉特昂](https://wfsim.app/weapons/Latron), [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime), [拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith), [教條 漫射者](https://wfsim.app/weapons/Tenet_Plinx), [教條 鐵晶磁軌炮](https://wfsim.app/weapons/Tenet_Ferrox), [旋刃飛刀](https://wfsim.app/weapons/Spira), [旋刃飛刀 Prime](https://wfsim.app/weapons/Spira_Prime), [暗殺者](https://wfsim.app/weapons/Sicarus), [暗殺者 Prime](https://wfsim.app/weapons/Sicarus_Prime), [暴動－848](https://wfsim.app/weapons/Riot-848), [梵魔](https://wfsim.app/weapons/Phenmor), [棱晶 冷次弓](https://wfsim.app/weapons/Prisma_Lenz), [棱晶 葛恩火槍](https://wfsim.app/weapons/Prisma_Grinlok), [樂銃](https://wfsim.app/weapons/Laetum), [毒芽](https://wfsim.app/weapons/Zakti), [毒芽 Prime](https://wfsim.app/weapons/Zakti_Prime), [漫射者](https://wfsim.app/weapons/Plinx), [狂鯊](https://wfsim.app/weapons/Tiberon), [狂鯊 Prime](https://wfsim.app/weapons/Tiberon_Prime), [瑪瑞火槍](https://wfsim.app/weapons/Marelok), [瓦斯托](https://wfsim.app/weapons/Vasto), [瓦斯托 Prime](https://wfsim.app/weapons/Vasto_Prime), [瓦斯托雙槍](https://wfsim.app/weapons/Akvasto), [瓦斯托雙槍 Prime](https://wfsim.app/weapons/Akvasto_Prime), [異化者](https://wfsim.app/weapons/Catabolyst), [終極 螺釘雙槍](https://wfsim.app/weapons/Telos_Akbolto), [絕望](https://wfsim.app/weapons/Despair), [緋紅 布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica), [苦無](https://wfsim.app/weapons/Kunai), [草原獵手](https://wfsim.app/weapons/Veldt), [荷骨](https://wfsim.app/weapons/Onos), [葛恩火槍](https://wfsim.app/weapons/Grinlok), [螺釘手槍](https://wfsim.app/weapons/Bolto), [螺釘雙槍](https://wfsim.app/weapons/Akbolto), [螺釘雙槍 Prime](https://wfsim.app/weapons/Akbolto_Prime), [賽爾火槍](https://wfsim.app/weapons/Zylok), [賽爾火槍 Prime](https://wfsim.app/weapons/Zylok_Prime), [赤毒 北海巨妖](https://wfsim.app/weapons/Kuva_Kraken), [造陵者](https://wfsim.app/weapons/Mausolon), [鎮壓者](https://wfsim.app/weapons/Quellor), [鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox), [鑿墓者](https://wfsim.app/weapons/Sepulcrum), [阿克里德](https://wfsim.app/weapons/Acrid), [阿提卡](https://wfsim.app/weapons/Attica), [雷克斯](https://wfsim.app/weapons/Lex), [雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime), [雷克斯雙槍](https://wfsim.app/weapons/Aklex), [雷克斯雙槍 Prime](https://wfsim.app/weapons/Aklex_Prime), [飛揚](https://wfsim.app/weapons/Hikou), [飛揚 Prime](https://wfsim.app/weapons/Hikou_Prime), [魔典](https://wfsim.app/weapons/Grimoire), [麥格努斯](https://wfsim.app/weapons/Magnus), [麥格努斯 Prime](https://wfsim.app/weapons/Magnus_Prime), [麥格努斯雙槍](https://wfsim.app/weapons/Akmagnus), [麥格努斯雙槍 Prime](https://wfsim.app/weapons/Akmagnus_Prime), [齊射玻刃](https://wfsim.app/weapons/Fusilai)

### W = 1.0 (Humanoid net 1.00× · 27 non-melee)

[MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris), [大久和弓](https://wfsim.app/weapons/Daikyu), [大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime), [奧堤克光子槍](https://wfsim.app/weapons/Opticor), [奧堤克光子槍 破壞者](https://wfsim.app/weapons/Opticor_Vandal), [如意](https://wfsim.app/weapons/Cinta), [帕里斯](https://wfsim.app/weapons/Paris), [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime), [恐懼](https://wfsim.app/weapons/Dread), [攀吻西諾斯](https://wfsim.app/weapons/Proboscis_Cernos), [晚禱](https://wfsim.app/weapons/Evensong), [朔風](https://wfsim.app/weapons/Nunchasa), [異融西諾斯](https://wfsim.app/weapons/Mutalist_Cernos), [米特爾](https://wfsim.app/weapons/Miter), [絕路](https://wfsim.app/weapons/Rubico), [絕路 Prime](https://wfsim.app/weapons/Rubico_Prime), [緋紅西諾斯](https://wfsim.app/weapons/Rakta_Cernos), [肆飆](https://wfsim.app/weapons/Perigale), [肆飆 Prime](https://wfsim.app/weapons/Perigale_Prime), [蘭卡](https://wfsim.app/weapons/Lanka), [西諾斯](https://wfsim.app/weapons/Cernos), [西諾斯 Prime](https://wfsim.app/weapons/Cernos_Prime), [迅發電漿炮](https://wfsim.app/weapons/Acceltra), [迅發電漿炮 Prime](https://wfsim.app/weapons/Acceltra_Prime), [金工火舌](https://wfsim.app/weapons/Vulcax), [阿利烏雙槍](https://wfsim.app/weapons/Akarius), [阿利烏雙槍 Prime](https://wfsim.app/weapons/Akarius_Prime)

### W = 1.5 (Humanoid net 0.80× · 1 non-melee)

[抹殺者](https://wfsim.app/weapons/Neutralizer)

