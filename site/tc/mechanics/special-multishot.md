> Source: WFSim Mechanics Reference | Canonical: https://wfsim.app/tc/mechanics/special-multishot | Simulator: https://wfsim.app/tc/mechanics/special-multishot#multishot-calculator | Updated: 2026-12-23 | English: https://wfsim.app/mechanics/special-multishot | Reuse: https://wfsim.app/tc/reuse

# 特殊多重射擊與異構彈頭

- **核心機制**: 常規多重按 `M×` 複製完全相同的彈片；全遊戲存在 **6 大類特殊多重**，會改寫彈頭屬性、轉成直傷或直接無視多重
- **異構多重彈頭**: 底層 **`MultiShotProjectileType`** 會在 **4 把武器 / 5 個形態** 上把第 `#2+`（**[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**為第 `#11+`）顆多重彈片切換成另一套完全不同的彈頭參數
- **降幅最大**: **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感第 `#2+` 顆彈片直接退化成普通**[拉特昂](https://wfsim.app/weapons/Latron)**（爆炸 `140 → 80`、`44%/3.4× → 32%/3.0×`）；**[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)**完全不弱化
- **多重轉為傷害**: **[栮蓬](https://wfsim.app/weapons/Arbucep)**與**[萬達](https://wfsim.app/weapons/Vondar)**永遠只射 6 發，多重按精確連續倍率 `M ÷ 6` 直接乘進直擊、爆炸與 DoT 基底（不增加異常觸發次數）
- **爆炸不受多重影響**: **17 個即中爆炸形態**（**[布萊頓](https://wfsim.app/weapons/Braton) / [伯斯頓](https://wfsim.app/weapons/Burston) / [賽爾火槍](https://wfsim.app/weapons/Zylok)**應感、**[創痍者](https://wfsim.app/weapons/Trumna)**、**[奧堤克光子槍](https://wfsim.app/weapons/Opticor)**）每扣扳機**固定只炸 1 次**
- **底層結算規則**: 多重彈片沿同一條彈道前進：首彈擊殺後同發餘彈被屍體吞噬；**穿透**在每個穿透目標身上重擲多重；爆炸滿 10 層丟棄同發餘層


> [!TLDR] 一覽重點 — 非均一多重射擊的 5 條規則
> * **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) 應感的多重彈片會退化成普通非 Prime [拉特昂](https://wfsim.app/weapons/Latron)**：第 1 顆彈片是 Prime 完整數值（爆炸 `140`、`44%` 暴率、`3.4×` 暴傷、`30%` 觸發），但**從第 2 顆起每一顆多重彈片都會切換成普通[拉特昂](https://wfsim.app/weapons/Latron)彈頭**（爆炸 `80`、`32%` 暴率、`3.0×` 暴傷、`24%` 觸發——在 `+200%` 暴率 / `+120%` 暴傷下，爆炸期望僅剩第 1 顆的 **`38.1%`**）。**[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)**應感完全無弱化，在相同暴擊加成下，只要多重超過 `1.37`（爆炸超過 `1.58`）即反超 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**。
> * **[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)的多重傷害差異會隨暴擊加成而反轉**：自身前 10 顆彈片為 `26` 輻射（`18%` 暴率、`2.0×` 暴傷、`26–52 m` 衰減），但第 11 顆起每顆多重彈片切換成普通**[德特昂](https://wfsim.app/weapons/Detron)**彈頭（**`40` 輻射、`+53.8%` 基礎傷害**，卻只有 **`4%` 暴率、`1.5×` 暴傷、`13–26 m` 短衰減**）。無暴擊加成時，主射有 **`+23%`** 超線性基礎傷害加成，在 `+187%` 暴率 / `+110%` 暴傷與 `+290%` 多重下，主射與彈匣齊射的差距則為 **`-20.6%`**；而**次要彈匣齊射無弱化**，全額保留 `18% / 2.0×`。
> * **[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)在空戰時的多重收益高於線性預期（單發高出 `+48.8%`）**：第 1 顆 `50 + 155 = 205`（`27% / 2.1×`），多重第 `#2+` 顆提高至 `100 + 205 = 305`（`25% / 2.0×`），插**雙重彈頭 Prime**（`+110%`）實際增傷高達 **`2.58×`**（高於名義 `2.10×`）；而普通**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空戰正好相反（`535 → 305`，降低 `-43.0%`）。
> * **即中武器附帶的爆炸一律不受多重影響（軍械庫顯示有誤）**：包括**[布萊頓 Prime](https://wfsim.app/weapons/Braton_Prime)**、**[伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime)**、**[賽爾火槍 Prime](https://wfsim.app/weapons/Zylok_Prime)** 應感，以及**[創痍者 Prime](https://wfsim.app/weapons/Trumna_Prime)**、**[奧堤克光子槍 破壞者](https://wfsim.app/weapons/Opticor_Vandal)**在內的 **17 個即中爆炸形態**，軍械庫會把爆炸傷害乘以多重顯示，但實戰每次開火**固定只炸 1 次**。`3.3` 多重下**[賽爾火槍 Prime](https://wfsim.app/weapons/Zylok_Prime)** 應感實際總增傷只有 **`1.96×`**（效率損失 **`-40.7%`**）。
> * **[栮蓬](https://wfsim.app/weapons/Arbucep)與[萬達](https://wfsim.app/weapons/Vondar)把多重轉成連續傷害倍率（零隨機波動，也不加觸發頻率）**：兩把武器永遠保持 6 發，不會產生第 7 發，多重按 `(1 + 多重%)` 精確乘進直擊、爆炸與持續異常 `修正基傷`，但單發導彈觸發機率**不變**——既無小數多重擲骰波動，也無法靠多重刷疊層頻率。

## 核心公式與常量速查

| 特殊多重分類 | 實際結算公式 / 常量 | 適用範圍與特例 |
| --- | --- | --- |
| **異構彈頭 `MultiShotProjectileType`** | `單發期望 = B × D_原彈 + (M - B) × D_多重彈`（`M ≥ B`） | 全遊戲僅 **4 把武器 / 5 個形態** 數值不同（**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感、**[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**主射、**[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**大氣/空戰、**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空戰）；另有 **23** 把僅為簡化特效的複本 |
| **多重轉為傷害** | `單發倍率 = M ÷ B = 1 + 多重%` · `單發觸發 = 1×（不變）` | **[栮蓬](https://wfsim.app/weapons/Arbucep)**（`B = 6`）、**[萬達](https://wfsim.app/weapons/Vondar)**主射與次要（`B = 6`）；精確乘進直擊/爆炸與 DoT 基底，不增異常次數 |
| **爆炸不受多重影響（`takes_multishot: false`）** | `單發期望 = M × D_直擊 + 1 × D_爆炸` | **17 個即中爆炸形態**（**[布萊頓](https://wfsim.app/weapons/Braton) / [伯斯頓](https://wfsim.app/weapons/Burston) / [賽爾火槍](https://wfsim.app/weapons/Zylok)**應感、**[創痍者](https://wfsim.app/weapons/Trumna)**、**[奧堤克光子槍](https://wfsim.app/weapons/Opticor)**、**[大使](https://wfsim.app/weapons/Ambassador)**、**[武使之力](https://wfsim.app/weapons/Battacor)**）+ **5** 個投擲/次要攻擊 |
| **中心主光束固定為 `1` 束** | `實際束數 = 1 + (B - 1) × (1 + 多重%)` | **[幻離子](https://wfsim.app/weapons/Phantasma) / [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`B = 6`）、**[噬菌者](https://wfsim.app/weapons/Phage)**（`B = 7`）；外圈受多重影響，中心 `1` 束固定不變 |
| **單部署電球轉連鎖** | `電球數 = 1` · `每跳命中目標 = floor(3 × M)` · `終爆 = 1×` | **[魔典](https://wfsim.app/weapons/Grimoire)**次要電球：永遠 1 顆球，多重轉化為每跳傷害為 `100%` 的連鎖目標數 |
| **光束合併與球緣 `1×`** | `直傷 × M` · `觸發 × M` → **`DoT × M²`**（球體邊緣 `1×`） | 全部持續光束（詳見[光束武器](/tc/mechanics/beam-weapons)）；**31** 個末端球體邊緣固定為 `1×` |

---

## 一、普通多重與 6 大特殊多重分類

常規武器在基礎多重 `B`、總多重 `M = B × (1 + 多重%)` 下的結算非常簡單：
* 每次扣動扳機必出 `floor(M)` 顆彈片，外加 `fract(M)` 概率多出 1 顆（例如 `M = 2.3` 時 70% 出 2 顆、30% 出 3 顆）。
* 所有彈片的**基礎傷害、暴率、暴傷、觸發機率、衰減曲線與爆炸範圍完全一致**。

但在 Warframe 引擎底層，共有 **6 大類特殊多重機制** 打破了均勻 `M×` 線性規律：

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

| 分類 | 底層規則 | 直擊表現 | 爆炸 / 擴散表現 | 觸發頻率 | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · 異構多重彈頭** | 第 `> B` 顆切換 `MultiShotProjectileType` | 原彈 vs 多重彈 | 原彈 vs 多重彈 | 原彈 vs 多重彈 | **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**（應感）、**[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**、**[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**、**[葛拉特勒](https://wfsim.app/weapons/Grattler)** |
| **2 · 多重轉為傷害** | 固定 `B` 發，傷害乘 `M ÷ B` | 線性 `M`（無擲骰） | 線性 `M`（進 DoT） | **`1×`（不增頻）** | **[栮蓬](https://wfsim.app/weapons/Arbucep)**、**[萬達](https://wfsim.app/weapons/Vondar)** |
| **3 · 爆炸不受多重影響** | 爆炸或整段 `takes_multishot: false` | 正常 `M×` | **每槍固定 `1×`** | 直擊 `M×` / 爆炸 `1×` | **[布萊頓](https://wfsim.app/weapons/Braton) / [伯斯頓](https://wfsim.app/weapons/Burston) / [賽爾火槍](https://wfsim.app/weapons/Zylok)**應感、**[創痍者](https://wfsim.app/weapons/Trumna)**、**[奧堤克光子槍](https://wfsim.app/weapons/Opticor)**、**[鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox)** |
| **4 · 中心光束固定** | `1 + (B - 1) × (1 + 多重%)` | 略低於線性 | — | 隨束數合併（`M²` DoT） | **[幻離子](https://wfsim.app/weapons/Phantasma) / Prime**、**[噬菌者](https://wfsim.app/weapons/Phage)** |
| **5 · 單球 / 黏液堆疊上限** | 1 顆球轉連鎖 / 超過上限丟棄餘層 | 僅 `1` 個實體 | `floor(3 × M)` 連鎖 / 封頂 | 按連鎖數 / 封頂 | **[魔典](https://wfsim.app/weapons/Grimoire)**次要、**[史特克](https://wfsim.app/weapons/Stug) / 應感** |
| **6 · 光束合併與球緣** | 同目標合併跳傷；末端球體 `radius_takes_multishot: false` | `M×`（1 次暴擊判定） | 球體邊緣 **`1×`** | 直擊 **`M²` DoT** | **[托里德](https://wfsim.app/weapons/Torid)**應感、**[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)** 應感 |

---

## 二、異構多重彈頭：額外彈片換了另一顆子彈

Warframe 的投射物開火組件（`LotusWeaponProjectileFireBehavior`）裡並排存著兩個彈頭欄位：
* **`projectileType`**：武器自身基礎發射次數（第 `1` 到第 `B` 顆彈片）所用的主彈頭。
* **`MultiShotProjectileType`**：由多重加成**額外生成出來的每一顆彈片**（第 `B + 1` 到第 `N` 顆）所用的次級彈頭。

遊戲中有 **27 把玩家武器** 使用簡化版的 `...MS` 投射物，減少額外彈片的粒子拖尾與循環音效。其中 **23 把武器** 的複本與原彈頭數值完全一致。另有 **4 把武器（5 個部署形態）** 的 `MultiShotProjectileType` 指向其他彈頭，通常沿用普通版的投射物，因此**額外彈片的傷害、暴擊、觸發機率或衰減距離會改變**。


### 拉特昂 Prime（應感）vs 拉特昂 亡魂（應感）

**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感形態的多重彈片降幅最大：
* **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感的主彈頭是 `PrimeLatronIncarnonAltFireWaveProj`，但 `MultiShotProjectileType` 指向了 **`LatronIncAltFireWaveMSProj`——普通非 Prime [拉特昂](https://wfsim.app/weapons/Latron)的應感彈頭**。
* **[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)** 應感的 `MultiShotProjectileType` 留空（`""`），因此**所有多重彈片 100% 保持亡魂完整數值**，且進化 II 的基礎傷害加成也比 Prime 更高（`+12` 對比 `+6`）。

| 武器與彈片序號 | 直擊（衝擊） | 爆炸（穿刺 + 火焰） | 暴擊機率 | 暴擊倍率 | 觸發機率 | 單彈爆炸期望（`+200%` 暴率 / `+120%` 暴傷） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感 — **第 1 顆** | `50` | **`140`**（`70 + 70`） | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`**（`100%`） |
| **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感 — **第 `#2+` 顆** | `50` | **`80`**（`40 + 40`，**`-42.9%`**） | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`**（僅剩第 1 顆的 **`38.1%`**！） |
| **[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)** 應感 — **全部彈片** | `50` | **`100`**（`50 + 50`） | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`**（零弱化！） |
| **[拉特昂](https://wfsim.app/weapons/Latron)** 應感 — **全部彈片** | `50` | `80`（`40 + 40`） | `32%` | `3.0×` | `24%` | `510.1` |

* **進化固定加成同時作用於兩套彈頭**：例如進化 II **Riddled Target** 固定基傷 `+6` 會讓 Prime 第 1 顆變為 `56 + 146`、第 `#2+` 顆變為 `56 + 86`；進化 IV **Critical Parallel** 雙暴（`+24%` 基礎暴率、`+0.2×` 基礎暴傷）會把第 1 顆抬到 `68% / 3.6×`、第 `#2+` 顆抬到 `56% / 3.2×`，略微縮小暴擊差距，但 `140` 對比 `80` 的爆炸基傷差距不變。

#### 手算對比：拉特昂 Prime vs 拉特昂 亡魂 應感形態（+200% 暴率，+120% 暴傷）

按**關鍵延遲**（`+200%` 暴率）與**弱點感應**（`+120%` 暴傷）計算，尚未計入亡魂更高的進化 II 基傷（`+12` 對比 `+6`）與高出 `+10%` 的射速（`3.67` 對比 `3.33`）：

| 總多重 `M` | **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 爆炸期望 | Prime 實際倍率（對比名義 `M`） | **[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)** 爆炸期望 | 亡魂相對 Prime（爆炸） | 亡魂相對 Prime（單發總傷） |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`**（無多重 / **主要敏銳**） | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`**（**分裂膛室** `+90%`） | `1,796.6` | `1.34×`（虧 `-29.3%`） | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`**（**激昂膛室** 滿層） | `2,510.7` | **`1.88×`**（虧 `-43.1%`） | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **單發反超臨界點**：**[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)**在總傷上只需 **`M = 1.37`**（單看爆炸只需 **`M = 1.58`**）即反超 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**——此時的多重加成仍低於滿級**分裂膛室**。若再算上亡魂 `+10%` 的基礎射速（`3.67` 對比 `3.33`）與更高進化 II **Riddled Target** 固定基傷（`+12` 對比 `+6`），實戰持續 DPS 差距會進一步拉大。


### 教條 德特昂：主射 vs 彈匣齊射的兩極反轉

**[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**的多重傷害與線性預期值的差距會隨暴擊加成而**由正轉負**：
* **主射**（`fireIterations = 10`）把 `MultiShotProjectileType` 指向了普通**[德特昂](https://wfsim.app/weapons/Detron)**的 `.../CorpusHandShotgun/CannonProjectileMS`。前 **`#1–#10` 顆**彈片使用教條版數值，從第 **`#11` 顆起**全部變成普通[德特昂](https://wfsim.app/weapons/Detron)彈頭——**輻射基傷提高 `+53.8%`（`26 → 40`），但暴擊大幅降低（`18%/2.0× → 4%/1.5×`），衰減距離攔腰砍半（`26–52 m → 13–26 m`）**！
* **次要彈匣齊射**（Mag Burst）的 `MultiShotProjectileType` 為空——**所有彈片全額保留 `26` 輻射、`18%` 暴率、`2.0×` 暴傷、`10%` 觸發與 `26–52 m` 衰減**。
* 效價元素加成與常規 MOD 會同步作用於兩套彈頭（例如 `+50%` 火焰效價會讓 `#1–#10` 變為 `39`、`#11+` 變為 `60`）。

| 開火模式與彈片區間 | 基礎輻射 | 暴擊機率 | 暴擊倍率 | 觸發機率 | 衰減距離（保底） | 無 MOD 單彈期望 | 雙暴單彈期望（`+187%` 暴率 / `+110%` 暴傷） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **主射 `#1–#10` 顆**（及全部**次要齊射**） | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m`（`18`） | `30.68` | **`68.98`** |
| **主射 `#11+` 顆**（多重額外彈片） | **`40`**（`+53.8%`） | **`4%`**（`-78%`） | **`1.5×`** | `9%` | **`13–26 m`**（`14`） | **`40.80`**（`+33.0%`） | **`49.87`**（`-27.7%`） |

#### 手算對比：教條 德特昂 有無暴擊加成的差異（+230% 與 +290% 多重）

* **無暴擊加成**（`0%` 暴率 / `0%` 暴傷）：
  * `+230%` 多重（共 `33` 彈片 = `10` 原彈 + `23` 多重彈）：主射期望 `10 × 30.68 + 23 × 40.80 =` **`1,245.2`**（相當於 `4.06×` 倍率——比同等單發齊射 `1,012.4` **高出 `+23.0%`**！）。
* **有暴擊加成**（**手槍精通 Prime** `+187%` 暴率 + **弱點專精 Prime** `+110%` 暴傷）：
  * `+290%` 多重（**激昂擴散** `+230%` + **致命洪流** `+60%` = `39` 彈片）：其中 `39` 顆裡有 **`29` 顆（`74.4%`）固定為 `4%` 暴率 / `1.5×` 暴傷**！主射期望僅 `10 × 68.98 + 29 × 49.87 =` **`2,136.1`**（`3.10×`），比同單發齊射 `2,690.3`（`3.90×`）的差距為 ** `-20.6%`**——且超過 `13 m` 後這 29 顆還會提前進入 `13–26 m` 的衰減區間。


### 赤毒 葛拉特勒與葛拉特勒（大氣層 vs 空戰）

兩把[葛拉特勒](https://wfsim.app/weapons/Grattler)重槍在空戰中都指向同一顆多重彈頭 `GrattlerWavProjSpaceMS`（直擊 `100` + 爆炸 `205`、`25%` 暴率、`2.0×` 暴傷、`25%` 觸發），在兩把武器上產生了**截然相反**的結果：

| 武器與部署形態 | 第 `#1` 顆（直擊 + 爆炸） | 第 `#1` 顆雙暴 / 觸發 | 第 `#2+` 顆（直擊 + 爆炸） | 第 `#2+` 顆雙暴 / 觸發 | 單彈比（`#2+ ÷ #1`） | **雙重彈頭 Prime**（`+110%`，`M = 2.1`） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**（大氣層） | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×`（`-1.6%`） | `2.08×`（近乎線性） |
| **[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**（空戰） | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`**（`+48.8%`） | `25% / 2.0× / 25%` | **`1.434×`**（**超線性！**） | **`2.58×`**（額外高出 `+22.7%`！） |
| **[葛拉特勒](https://wfsim.app/weapons/Grattler)**（空戰） | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`**（`-43.0%`） | `25% / 2.0× / 25%` | **`0.570×`**（`-43.0%` 縮水） | **`1.63×`**（效率虧 `-22.5%`） |
| **[葛拉特勒](https://wfsim.app/weapons/Grattler)**（大氣層） | `225 + 310 = 535` | `25% / 2.0× / 25%` | *無替換* | *完全一致* | `1.000×` | `2.10×`（精確線性） |

* 在**空戰**中，**[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**的主彈頭為 `50 + 155`，但 `MultiShotProjectileType` 指向 `GrattlerWavProjSpaceMS`（`100 + 205`），計入暴擊後，每顆額外彈頭的平均傷害提高 **`+43.4%`**。

### 23 把已核驗「僅減特效、數值完全一致」的武器

對用戶端全部玩家武器數據逐一比對確認：以下 **23 把武器** 雖也配置了 `MultiShotProjectileType`，但僅精簡了尾跡與音效，**傷害、雙暴、觸發與衰減 100% 一致**：
* **主武器（15 個形態）**：**[赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma)**、**[龍騎兵](https://wfsim.app/weapons/Drakgoon)**、**[異融西諾斯](https://wfsim.app/weapons/Mutalist_Cernos)**、**[疫囊毒砲](https://wfsim.app/weapons/Bubonico)**、**[勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico)**、**[附肢寄生者](https://wfsim.app/weapons/Paracyst)**、**[雙角蛇](https://wfsim.app/weapons/Basmu)**、**[舍杜](https://wfsim.app/weapons/Shedu)**、**[元滅](https://wfsim.app/weapons/Nataruk)**（蓄力）、**[交電步槍](https://wfsim.app/weapons/Alternox)**、**[交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime)**、**[獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime)**、**[幻離子](https://wfsim.app/weapons/Phantasma)**（次要）、**[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（次要）、**[拉特昂](https://wfsim.app/weapons/Latron)**（應感）。
* **副武器（8 把）**：**[德特昂](https://wfsim.app/weapons/Detron)**、**[苦痛 德特昂](https://wfsim.app/weapons/Mara_Detron)**、**[殺星](https://wfsim.app/weapons/Kulstar)**、**[豪豬](https://wfsim.app/weapons/Hystrix)**（4 鏢）、**[豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime)**（4 鏢）、**[漮浦薩](https://wfsim.app/weapons/Kompressa)**、**[漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[樂銃](https://wfsim.app/weapons/Laetum)**（應感）。

凡在此列中的武器，堆多重**不存在任何隱藏彈頭弱化**。

---

## 三、多重轉為傷害：不加彈片，直接乘進傷害與 DoT

**[栮蓬](https://wfsim.app/weapons/Arbucep)**（`B = 6`，同發射出爆炸、腐蝕、毒氣、磁力、輻射、病毒 6 枚獨立元素追蹤彈）與**[萬達](https://wfsim.app/weapons/Vondar)**（`B = 6`，主射能量波與次要追蹤彈幕）採用 `multishot_adds_damage: true` 機制：

```text
實際發射彈數 = B（恆定 6 發，絕不生出第 7 發）
單彈傷害乘區 = M ÷ B = 1 + 多重%   （精確連續乘數，不擲小數概率）
直擊、爆炸與 DoT 修正基傷全部 × (1 + 多重%)
單彈觸發機率 = 保持不變（1×，不受多重影響放大）
```

1. **零概率波動**：在 `+110%` 多重（`M = 12.6`）下，普通 6 彈片武器每槍會在 12 發（40%）和 13 發（60%）之間隨機波動；**[栮蓬](https://wfsim.app/weapons/Arbucep)**則是固定 6 枚導彈，每枚精確乘以 **`2.10×`**。
2. **倍率也會套用至 DoT 基底**：遊戲內對**[栮蓬](https://wfsim.app/weapons/Arbucep)**實測（`+110%` 多重、毒氣弱點 `×1.5`）確認，毒氣導彈爆炸從 `228 × 1.5 = 342` 精確升至 `228 × 2.1 × 1.5 =` **`718`**，毒氣跳傷同步升至 `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**（完整帶入 `2.1×` 修正基傷）。
3. **不增加異常觸發次數與命中計層**：與光束武器合併後「基傷 × M 且觸發 × M → DoT `M²`」不同，**[栮蓬](https://wfsim.app/weapons/Arbucep)**與**[萬達](https://wfsim.app/weapons/Vondar)**的每枚導彈觸發機率**恆定不變**（**[栮蓬](https://wfsim.app/weapons/Arbucep)**每發 `34.9%`、**[萬達](https://wfsim.app/weapons/Vondar)**每發 `11%`），因此直傷與 DoT 均嚴格按**線性 `(1 + 多重%)`** 增長。多重不會加快異常狀態的堆疊，也不會加快依命中次數累積的充能，例如**[萬達](https://wfsim.app/weapons/Vondar)**次要射擊所需的 18 次命中。

---

## 四、不受多重影響的爆炸與攻擊：每槍固定 1 爆

### 17 個即中爆炸形態：每扣扳機固定只炸 1 次

全遊戲 **17 個非近戰即中爆炸形態** 中，直擊彈道正常受多重影響（`M×`），但附帶的**範圍爆炸每次扣扳機只觸發 1 次（`1×`）**——而軍械庫 UI 會錯誤地把爆炸面板也乘上 `M`：

```text
單發真實總期望 = M × D_直擊 + 1 × D_爆炸
多重實際效率   = (M × D_直擊 + D_爆炸) ÷ (M × (D_直擊 + D_爆炸))
```

| 武器家族（共 17 個形態） | 直擊基傷 | 爆炸基傷（固定 `1×`/槍） | 爆炸半徑 | 名義 `M = 3.3` | **`M = 3.3` 真實倍率** | 效率損失 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[賽爾火槍 Prime](https://wfsim.app/weapons/Zylok_Prime)**（應感）· **[賽爾火槍](https://wfsim.app/weapons/Zylok)**（應感） | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[布萊頓](https://wfsim.app/weapons/Braton)** / **MK1** / **Prime** / **破壞者**（應感） | `50`–`70` | **`50`–`70`**（佔 `50%`） | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[伯斯頓](https://wfsim.app/weapons/Burston)** / **[伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime)**（應感） | `3` · `13` | **`3` · `13`**（佔 `50%`） | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[武使之力](https://wfsim.app/weapons/Battacor)**（蓄力） | `624` | **`624`**（佔 `50%`） | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[大使](https://wfsim.app/weapons/Ambassador)**（蓄力） | `600` | **`800`**（佔 `57%`） | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[創痍者](https://wfsim.app/weapons/Trumna)** / **[創痍者 Prime](https://wfsim.app/weapons/Trumna_Prime)**（主射） | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[奧堤克光子槍](https://wfsim.app/weapons/Opticor)** / **破壞者**（蓄力與速射） | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **實測校准**：**[布萊頓 Prime](https://wfsim.app/weapons/Braton_Prime)** 應感在 `M = 2.5` 下打出最短 2 發點射，產生約 `5` 段直擊，卻**嚴格只出現 `2` 次爆炸**——1 槍 1 爆，與多重無關。

### 5 個整段無視多重的特殊攻擊與 31 個光束球體

1. **整段攻擊 `takes_multishot: false`（5 形態）**：**[鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox)**（投擲）、**[教條 鐵晶磁軌炮](https://wfsim.app/weapons/Tenet_Ferrox)**（投擲）、**[禍根](https://wfsim.app/weapons/Scourge)**（投擲）、**[禍根 Prime](https://wfsim.app/weapons/Scourge_Prime)**（投擲）與**[墨銃](https://wfsim.app/weapons/Enkaus)**（次要）完全不受多重影響，多重對投擲或次要攻擊的傷害加成為 `0%`。
2. **31 個光束末端球體（`radius_takes_multishot: false`）**：帶末端傷害球體的持續光束——包括**[托里德](https://wfsim.app/weapons/Torid)**應感（`2.3 m` 球體）、**[伊格尼斯 亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)** 應感、**[冷凍光束步槍 破壞者](https://wfsim.app/weapons/Glaxion_Vandal)**、**[凝目](https://wfsim.app/weapons/gaze_primary)**（主武器）、**[異化者](https://wfsim.app/weapons/Catabolyst)**等——僅被主光束直接命中的敵人享受合併多重 `M`，僅被球體邊緣擦到的目標（及從球緣發出的連鎖）一律固定為 **`1×`**。完整規則見[光束武器](/tc/mechanics/beam-weapons)。

---

## 五、非等比縮放：中心主光束、單電球與黏液堆疊上限

### 中心主光束固定為 `1` 束（幻離子與噬菌者）

多光束霰彈槍的**中心 1 束**固定不變，只有外圈光束會隨多重增加。

```text
實際光束束數 = 1 + (B - 1) × (1 + 多重%)
```

| 武器 | 基礎束數 `B`（外圈 + 中心） | `+120%` 多重（`2.2×`） | 若線性應得 | `+230%` 多重（`3.3×`） | 若線性應得 |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[幻離子](https://wfsim.app/weapons/Phantasma)** / **[幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | `6`（`5 + 1`） | **`12.0`**（`2.00×`） | `13.2`（`-9.1%`） | **`17.5`**（`2.92×`） | `19.8`（`-11.6%`） |
| **[噬菌者](https://wfsim.app/weapons/Phage)** | `7`（`6 + 1`） | **`14.2`**（`2.03×`） | `15.4`（`-7.8%`） | **`20.8`**（`2.97×`） | `23.1`（`-10.0%`） |

由於中心光束固定為 1 束，實際束數比 `B × (1 + MS)` 少 `8–12%`。光束的合併方式不變，`12.0` 或 `17.5` 束仍會合併為 1 次傷害，DoT 仍按 **`M²`** 成長。

### 單電球轉連鎖目標數（魔典次要）

**[魔典](https://wfsim.app/weapons/Grimoire)**次要攻擊無論多重多高，**永遠只拋出 1 顆電球**（不會增加至 2 顆以上），且 6 秒後的 `200` 電擊終爆固定為 **`1×`**（`takes_multishot: false`）。多重在這裡被用來直接放大每 `1 秒` 脈衝的**連鎖命中人數**（含被電球直接選中的首目標，且每跳均為無衰減 `100%` 傷害）：

```text
單次脈衝命中人數 = floor(3 × M)
```

| 總多重 `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **實測單跳命中人數** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* 面對**單一目標**時，**[魔典](https://wfsim.app/weapons/Grimoire)**次要電球每次脈衝只命中該敵人 1 次，多重的傷害加成為 **`0%`**。面對**敵群**時，每增加 `+1.0` 多重，每秒可多命中 `3` 名敵人，各造成 `280` 電擊傷害並強制觸發電擊異常，也能加快[魔典](https://wfsim.app/weapons/Grimoire)咒語 MOD 的堆疊速度。

### 黏液球的堆疊上限與引爆時間（史特克與應感）

**[史特克](https://wfsim.app/weapons/Stug)**（上限 `10` 層）與**[史特克](https://wfsim.app/weapons/Stug)**應感（上限 `5` 層）的多重彈丸落地即合併為單團黏液。若單發高多重在落地瞬間直接超過堆疊上限（普通 `M > 10` 或應感 `M > 5`），多出來的層數會被**直接丟棄且不會立刻引爆**，這團誕生即滿層的黏液依然要等完 `1.5 秒` 引信才會爆炸。

---

## 六、底層結算規則

### 多重附著於單發彈道：屍體吞彈與穿透重擲

實測確認了多重與擊殺、點射及**穿透**的三條底層規則：
1. **首彈擊殺後，同發餘彈被屍體吞噬**：同一發子彈的所有多重實例沿同一條彈道依次結算；若第 1 顆已打死目標，同發剩餘多重彈片（`#2..N`）全被倒地屍體吸收，絕不會飛向身後敵人（第 1 顆附帶的範圍爆炸仍會波及周圍的敵人）。
2. **點射按單槍吞彈結算**：**[伯斯頓](https://wfsim.app/weapons/Burston)** 3 連發打向 1 血前排敵人時，無穿透下會耗光 3 發彈藥且只殺前排 1 人。
3. **只有穿透能在每個目標身上重擲多重**：帶穿透的子彈穿過敵人 A 打中敵人 B 時，會在敵人 B 身上獨立重新擲骰多重、暴擊與觸發；前排屍體不擋穿透子彈。

### 高多重爆炸滿 10 層同發丟棄

高多重霰彈（例如 **[野豬 Prime](https://wfsim.app/weapons/Boar_Prime)** 單發 `17+` 彈片）在同一幀把敵人身上的**爆炸異常撐滿 10 層**時：
* 第 10 層觸發 `5 m` 聚合引爆後，**同發剩餘彈片打出的額外爆炸層數會被直接丟棄**（不會留進下一輪計數，剩餘 `0` 層）。
* **賦能仍會觸發**。超出上限的爆炸異常仍會顯示圖示，並觸發**連貫賦力**等按異常次數生效的賦能。即使只有 10 層參與引爆，16 次觸發仍會造成 16 段固定傷害。

### 應感進化的 4 種多重乘區

同樣寫著加多重，不同應感進化所處的底層乘區完全不同：

| 乘區類型 | 計算公式 | 代表應感進化 | 縮放機制 |
| --- | --- | --- | --- |
| **基礎多重加法** | `(B + ΔB) × (1 + MS_mods)` | **[野馬](https://wfsim.app/weapons/Bronco) / Prime**（Rain of Lead） | **會被全部多重 MOD 再乘一次** |
| **MOD 加法乘區** | `B × (1 + MS_mods + ΔMS)` | **[錫斯特](https://wfsim.app/weapons/Cestra)**（Fortress Salvo）、**[拉特昂](https://wfsim.app/weapons/Latron)**（Riddled Target）、**[斯特朗](https://wfsim.app/weapons/Strun)**（Blazing Barrel） | 直接與多重 MOD 的加成相加 |
| **後置固定加法** | `B × (1 + MS_mods) + ΔFlat` | **[托里德](https://wfsim.app/weapons/Torid)**（Final Fusillade，末彈 `+3`）、**[盜賊](https://wfsim.app/weapons/Furis)**（Stormburst `+0.4`/層） | 在多重 MOD 結算後加上，不受其縮放，也不被稀釋 |
| **耗彈多重增傷** | 增傷**僅作用於多重額外彈片 `M - B`** | **[托里德](https://wfsim.app/weapons/Torid)**（Plentiful Mayhem）、**[布萊頓](https://wfsim.app/weapons/Braton)**（Munitions Grit） | `M = B` 時增幅為 **`0%`**；額外彈片同步多扣彈藥/充能（光束上放大 `M - 1` 部分） |

---

## 七、常見誤區與事實對照

> [!MYTH]
> **Myth**: [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) 應感在任何多重數值下的單發傷害都比[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)應感高。
> **Reality**: **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感從第 `#2` 顆多重彈片起全部弱化為普通**[拉特昂](https://wfsim.app/weapons/Latron)**（爆炸 `80`、`32%` 暴率、`3.0×` 暴傷、`24%` 觸發，在 `+200%` 暴率 / `+120%` 暴傷下，爆炸期望僅第 1 顆的 `38.1%`），而**[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)**零弱化且進化 II 基傷更高（`+12` 對比 `+6`）。多重超過 `1.6` 後，**[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)**反超（`M = 3.3` 時單發爆炸領先 **`+35.8%`**）。

> [!MYTH]
> **Myth**: 只要用戶端裡帶 `MultiShotProjectileType` 的武器，多重彈片都會被暗削。
> **Reality**: 全部 **27 把** 含該欄位的玩家武器裡，有 **23 把**（**[赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma)**、**[樂銃](https://wfsim.app/weapons/Laetum)**、**[疫囊毒砲](https://wfsim.app/weapons/Bubonico)**、**[勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico)**、**[漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[元滅](https://wfsim.app/weapons/Nataruk)**、**[舍杜](https://wfsim.app/weapons/Shedu)**、**[苦痛 德特昂](https://wfsim.app/weapons/Mara_Detron)**等）純粹是為了省粒子/音效，數值 100% 一致；真正變動的只有 **4 把武器 / 5 個形態**，其中**[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)（空戰）**甚至反向變強了 **`+43.4%`**。

> [!MYTH]
> **Myth**: [教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)的多重彈頭替換只會讓傷害變低。
> **Reality**: 第 `#11+` 顆彈片自帶 **`40` 輻射基傷**（比前 10 顆 `26` 高 `+53.8%`），代價是暴擊跌至 `4% / 1.5×` 且衰減縮短為 `13–26 m`。在 `13 m` 內無暴擊加成時，主射比線性預期值**高出 `+23%`**。在 `+187%` 暴率 / `+110%` 暴傷下，主射與不替換彈頭的**次要彈匣齊射**相比則為 **`-20.6%`**。

> [!MYTH]
> **Myth**: [布萊頓](https://wfsim.app/weapons/Braton)、[伯斯頓](https://wfsim.app/weapons/Burston)、[賽爾火槍](https://wfsim.app/weapons/Zylok)應感在軍械庫裡顯示的爆炸傷害會隨多重成倍觸發。
> **Reality**: 全部 **17 個即中爆炸形態** 底層都是 `takes_multishot: false`——無論多重堆多高，**每扣一次扳機固定只炸 1 次**，軍械庫只是把顯示數字乘了多重。

> [!MYTH]
> **Myth**: 堆多重能讓[栮蓬](https://wfsim.app/weapons/Arbucep)刷出更多異常層數，或讓[魔典](https://wfsim.app/weapons/Grimoire)一次扔出多顆電球。
> **Reality**: **[栮蓬](https://wfsim.app/weapons/Arbucep)**與**[萬達](https://wfsim.app/weapons/Vondar)**把多重轉成固定 6 發上的精確 `(1 + 多重%)` 傷害乘區（進 DoT 基底，觸發頻率增加 `0%`）；**[魔典](https://wfsim.app/weapons/Grimoire)**永遠只扔 **1 顆電球**，多重轉化為每跳 **`floor(3 × M)`** 名連鎖目標。

> [!MYTH]
> **Myth**: 單體槍堆高多重後，打死前排敵人的多餘彈片會自動飛去打後排。
> **Reality**: 多重附著在原彈道上，第 1 顆彈片打死目標後同發餘彈全部被屍體吞噬。只有加**穿透**（每個穿透目標獨立重擲多重）或靠範圍爆炸才能打到後排。

---

## 八、速查總表

| 常見問題 | 結論 |
| --- | --- |
| 全遊戲真正會改寫多重彈片屬性的武器有哪些？ | 僅 **4 把武器 / 5 個形態**：**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 應感（弱化）、**[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**主射（基礎傷害漲、暴擊崩、衰減縮）、**[赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**大氣層（暴/觸微降 `-2%`）與空戰（**提高 `+48.8%`！**）、**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空戰（縮水 `-43%`）。 |
| 為什麼插了激昂膛室後，[拉特昂 亡魂](https://wfsim.app/weapons/Latron_Wraith)應感反超[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)？ | Prime 第 `#2+` 顆彈片退化為普通**[拉特昂](https://wfsim.app/weapons/Latron)**（`80` 爆 / `32%` / `3.0×`），而亡魂全部彈片保持 `100` 爆 / `48%` / `3.4×`。 |
| **[教條 德特昂](https://wfsim.app/weapons/Tenet_Detron)**的**次要彈匣齊射**與主射如何結算多重？ | **次要彈匣齊射**的 `MultiShotProjectileType=""`，因此 `100%` 的彈片都保留 `26` 輻射、`18%` 暴率、`2.0×` 暴傷與 `26–52 m` 衰減。主射第 `#11+` 顆彈片則改為 `40` 輻射、`4%` 暴率、`1.5×` 暴傷與 `13–26 m` 衰減。 |
| 多重能放大[栮蓬](https://wfsim.app/weapons/Arbucep)和[萬達](https://wfsim.app/weapons/Vondar)的 DoT 傷害嗎？ | **能**——精確 `(1 + 多重%)` 乘區直接進入直擊、爆炸與 DoT 修正基傷，零波動，但不增加異常觸發頻率。 |
| 為什麼[布萊頓](https://wfsim.app/weapons/Braton) / [伯斯頓](https://wfsim.app/weapons/Burston) / [賽爾火槍](https://wfsim.app/weapons/Zylok)應感堆多重總收益縮水 35%–41%？ | 它們的即中爆炸全部為 `takes_multishot: false`（每槍固定只炸 1 次），多重只放大直擊半段。 |
| [幻離子](https://wfsim.app/weapons/Phantasma) / [噬菌者](https://wfsim.app/weapons/Phage) 與 [魔典](https://wfsim.app/weapons/Grimoire)次要 的多重有何區別？ | **[幻離子](https://wfsim.app/weapons/Phantasma)** / **[噬菌者](https://wfsim.app/weapons/Phage)**的中心 1 束固定不變（`1 + (B - 1) × (1 + 多重%)`）；**[魔典](https://wfsim.app/weapons/Grimoire)**永遠 1 顆電球，每跳命中 **`floor(3 × M)`** 人。 |
| [赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma)、[樂銃](https://wfsim.app/weapons/Laetum)、[漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime)、[勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico)有多重暗削嗎？ | **沒有**——這 23 把武器的多重彈頭均為純簡化特效的複本，戰鬥數值 100% 一致。 |

## Appendix: Complete Special Multishot & VFX-Clone Weapon Index

### Asymmetric MultiShotProjectileType (4 Weapons / 5 Forms) (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) | Incarnon Form | Pellet #1: 50+140, 44%/3.4×/30% → #2+: 50+80 (-42.9% AoE), 32%/3.0×/24% |
| [教條 德特昂](https://wfsim.app/weapons/Tenet_Detron) | Primary Fire | Pellets #1–#10: 26 Rad, 18%/2.0×, 26–52 m → #11+: 40 Rad (+53.8%), 4%/1.5×, 13–26 m (Mag Burst unaffected) |
| [赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | Atmosphere | Pellet #1: 27% CC / 27% SC → #2+: 25% CC / 25% SC (same 140+235 damage) |
| [赤毒 葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | Archwing | Pellet #1: 50+155 (27%/2.1×) → #2+: 100+205 (+48.8% base!, 25%/2.0×) |
| [葛拉特勒](https://wfsim.app/weapons/Grattler) | Archwing | Pellet #1: 225+310 → #2+: 100+205 (-43.0% base; Atmosphere unaffected) |

### Multishot-to-Damage Conversion (2 Weapons) (2)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [栮蓬](https://wfsim.app/weapons/Arbucep) | Atmosphere & Archwing | Fixed 6 missiles; exact (1+MS) multiplier on direct, explosion & DoT base; 1× status frequency |
| [萬達](https://wfsim.app/weapons/Vondar) | Primary & Alt-Fire | Fixed 6 projectiles; exact (1+MS) multiplier on direct & DoT base; 1× status frequency & gauge hits |

### No-Multishot Explosions & Attacks — takes_multishot: false (19)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [賽爾火槍 Prime](https://wfsim.app/weapons/Zylok_Prime) | Incarnon Form | 500 direct (M×) + 700 Heat blast (fixed 1× / pull; -40.7% eff. at M=3.3) |
| [賽爾火槍](https://wfsim.app/weapons/Zylok) | Incarnon Form | 400 direct (M×) + 600 Heat blast (fixed 1× / pull) |
| [布萊頓 Prime](https://wfsim.app/weapons/Braton_Prime) | Incarnon Form | 70 direct (M×) + 70 Heat blast (fixed 1× / pull, M41 calibrated) |
| [布萊頓 破壞者](https://wfsim.app/weapons/Braton_Vandal) | Incarnon Form | 65 direct (M×) + 65 Heat blast (fixed 1× / pull) |
| [布萊頓](https://wfsim.app/weapons/Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [MK1-布萊頓](https://wfsim.app/weapons/MK1-Braton) | Incarnon Form | 50 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [伯斯頓 Prime](https://wfsim.app/weapons/Burston_Prime) | Incarnon Form | 13 direct (M×) + 13 Heat blast (fixed 1× / pull) |
| [伯斯頓](https://wfsim.app/weapons/Burston) | Incarnon Form | 3 direct (M×) + 3 Heat blast (fixed 1× / pull) |
| [創痍者 Prime](https://wfsim.app/weapons/Trumna_Prime) | Primary Fire | 85 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [創痍者](https://wfsim.app/weapons/Trumna) | Primary Fire | 82 direct (M×) + 50 Heat blast (fixed 1× / pull) |
| [奧堤克光子槍 破壞者](https://wfsim.app/weapons/Opticor_Vandal) | Charged & Quick | 400/160 direct (M×) + 200/80 Magnetic blast (fixed 1× / pull) |
| [奧堤克光子槍](https://wfsim.app/weapons/Opticor) | Charged & Quick | 1000/400 direct (M×) + 400/160 Magnetic blast (fixed 1× / pull) |
| [大使](https://wfsim.app/weapons/Ambassador) | Charged Shot | 600 direct (M×) + 800 Electricity blast (fixed 1× / pull) |
| [武使之力](https://wfsim.app/weapons/Battacor) | Charged Shot | 624 direct (M×) + 624 Radiation blast (fixed 1× / pull) |
| [鐵晶磁軌炮](https://wfsim.app/weapons/Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [教條 鐵晶磁軌炮](https://wfsim.app/weapons/Tenet_Ferrox) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [禍根](https://wfsim.app/weapons/Scourge) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [禍根 Prime](https://wfsim.app/weapons/Scourge_Prime) | Thrown Spear | Whole thrown attack ignores multishot (takes_multishot: false) |
| [墨銃](https://wfsim.app/weapons/Enkaus) | Alt-Fire | Whole alt-fire attack & radial ignore multishot |

### Unscaled Center Beam, Single Orb & Blob Caps (5)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [幻離子](https://wfsim.app/weapons/Phantasma) | Primary Beam | Center 1 beam fixed; 5 outer beams scale: 1 + 5 × (1 + MS) |
| [噬菌者](https://wfsim.app/weapons/Phage) | Primary Beam | Center 1 beam fixed; 6 outer beams scale: 1 + 6 × (1 + MS) |
| [魔典](https://wfsim.app/weapons/Grimoire) | Alt-Fire Orb | Always 1 orb & 1× final blast; pulse chains to floor(3 × M) bodies at 100% damage |
| [史特克](https://wfsim.app/weapons/Stug) | Base & Incarnon | Single-pull stacks past cap (10 base / 5 Incarnon) are discarded and wait 1.5 s fuse |

### Verified VFX-Only MultiShotProjectileType Clones (23 Weapons — Identical Stats) (23)

| Weapon | Mode / Deployment | Special Multishot Behavior |
| --- | :---: | --- |
| [赤毒 布拉瑪](https://wfsim.app/weapons/Kuva_Bramma) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [龍騎兵](https://wfsim.app/weapons/Drakgoon) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [異融西諾斯](https://wfsim.app/weapons/Mutalist_Cernos) | Primary & Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [疫囊毒砲](https://wfsim.app/weapons/Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [勾瘩 疫囊毒砲](https://wfsim.app/weapons/Coda_Bubonico) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [附肢寄生者](https://wfsim.app/weapons/Paracyst) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [雙角蛇](https://wfsim.app/weapons/Basmu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [舍杜](https://wfsim.app/weapons/Shedu) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [元滅](https://wfsim.app/weapons/Nataruk) | Charged | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [交電步槍](https://wfsim.app/weapons/Alternox) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [交電步槍 Prime](https://wfsim.app/weapons/Alternox_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [獵豹 Prime](https://wfsim.app/weapons/Panthera_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [幻離子](https://wfsim.app/weapons/Phantasma) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [幻離子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | Alt-Fire | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [拉特昂](https://wfsim.app/weapons/Latron) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [德特昂](https://wfsim.app/weapons/Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [苦痛 德特昂](https://wfsim.app/weapons/Mara_Detron) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [殺星](https://wfsim.app/weapons/Kulstar) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [豪豬](https://wfsim.app/weapons/Hystrix) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [豪豬 Prime](https://wfsim.app/weapons/Hystrix_Prime) | All 4 Quills | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [漮浦薩](https://wfsim.app/weapons/Kompressa) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [漮浦薩 Prime](https://wfsim.app/weapons/Kompressa_Prime) | Primary | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |
| [樂銃](https://wfsim.app/weapons/Laetum) | Incarnon Form | VFX/audio-only MultiShotProjectileType clone — 100% identical combat stats |

