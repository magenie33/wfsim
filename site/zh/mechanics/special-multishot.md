> 出处：WFSim 机制百科 | 原文：https://wfsim.app/zh/mechanics/special-multishot | Simulator: https://wfsim.app/zh/mechanics/special-multishot#multishot-calculator | 更新：2026-12-23 | English：https://wfsim.app/mechanics/special-multishot | 引用说明：https://wfsim.app/zh/reuse

# 特殊多重射击与异构弹头

- **核心机制**: 常规多重按 `M×` 复制完全相同的弹片；全游戏存在 **6 大类特殊多重**，会改写弹头属性、转成直伤或直接无视多重
- **异构多重弹头**: 底层 **`MultiShotProjectileType`** 会在 **4 把武器 / 5 个形态** 上把第 `#2+`（或第 `#11+`）颗多重弹片切换成另一套完全不同的弹头参数
- **最大弹头降档**: **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化第 `#2+` 颗弹片直接退化成普通**[拉特昂](https://wfsim.app/weapons/Latron)**（爆炸 `140 → 80`、`44%/3.4× → 32%/3.0×`）；**[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)**完全不降档
- **多重转直伤**: **[蕈菇](https://wfsim.app/weapons/Arbucep)**与**[万噩](https://wfsim.app/weapons/Vondar)**永远只射 6 发，多重按精确连续倍率 `M ÷ 6` 直接乘进直击、爆炸与 DoT 基底（不增加异常触发次数）
- **爆炸不吃多重**: **17 个即中爆炸形态**（**[布莱顿](https://wfsim.app/weapons/Braton) / [伯斯顿](https://wfsim.app/weapons/Burston) / [席尔火枪](https://wfsim.app/weapons/Zylok)**灵化、**[灭杀者](https://wfsim.app/weapons/Trumna)**、**[奥堤克光子枪](https://wfsim.app/weapons/Opticor)**）每扣扳机**固定只炸 1 次**
- **底层结算铁律**: 多重寄生单发弹道：首弹击杀后同发余弹被尸体吞噬；**穿透**在每个穿透目标身上重掷多重；爆炸满 10 层丢弃同发余层


> [!TLDR] 核心结论速览——打破线性多重的 5 条机制规律
> * **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) 灵化的多重弹片会退化成普通非 Prime [拉特昂](https://wfsim.app/weapons/Latron)**：第 1 颗弹片是 Prime 满血面板（爆炸 `140`、`44%` 暴率、`3.4×` 暴伤、`30%` 触发），但**从第 2 颗起每一颗多重弹片都会切换成普通[拉特昂](https://wfsim.app/weapons/Latron)弹头**（爆炸 `80`、`32%` 暴率、`3.0×` 暴伤、`24%` 触发——在 `+200%` 暴率 / `+120%` 暴伤下爆炸期望仅剩第 1 颗的 **`38.1%`**）。**[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)**灵化完全无降档，在同等双暴倍率下只要多重超过 `1.37`（爆炸超过 `1.58`）即反超 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**。
> * **[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)的多重在无暴击加成与高双暴倍率下呈现正反两极**：自身前 10 颗弹片为 `26` 辐射（`18%` 暴率、`2.0×` 暴伤、`26–52 m` 衰减），但第 11 颗起每颗多重弹片切换成普通**[德特昂](https://wfsim.app/weapons/Detron)**弹头（**`40` 辐射、`+53.8%` 白字**，却只有 **`4%` 暴率、`1.5×` 暴伤、`13–26 m` 短衰减**）。无暴击加成时主射享 **`+23%`** 超线性白字加成，而在 `+187%` 暴率 / `+110%` 暴伤、`+290%` 多重下主射反亏 **`-20.6%`**；**次要弹匣齐射无降档**，全额保留 `18% / 2.0×`。
> * **[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)在空战吃“超线性”多重（单发多赚 `+48.8%`）**：首弹 `50 + 155 = 205`（`27% / 2.1×`），多重第 `#2+` 颗反涨至 `100 + 205 = 305`（`25% / 2.0×`），插**双重弹头 Prime**（`+110%`）实际增伤高达 **`2.58×`**（高于名义 `2.10×`）；而普通**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空战正好相反（`535 → 305`，暴跌 `-43.0%`）。
> * **即中武器附带的爆炸一律不吃多重（军械库面板在撒谎）**：包括**[布莱顿 Prime](https://wfsim.app/weapons/Braton_Prime)**、**[伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime)**、**[席尔火枪 Prime](https://wfsim.app/weapons/Zylok_Prime)** 灵化，以及**[灭杀者 Prime](https://wfsim.app/weapons/Trumna_Prime)**、**[奥堤克光子枪·破坏者](https://wfsim.app/weapons/Opticor_Vandal)**在内的 **17 个即中爆炸形态**，军械库会把爆炸伤害乘以多重显示，但实战每次开火**固定只炸 1 次**。`3.3` 多重下**[席尔火枪 Prime](https://wfsim.app/weapons/Zylok_Prime)** 灵化实际总增伤只有 **`1.96×`**（效率损失 **`-40.7%`**）。
> * **[蕈菇](https://wfsim.app/weapons/Arbucep)与[万噩](https://wfsim.app/weapons/Vondar)把多重转成连续直伤乘区（零随机波动，也不加触发频率）**：两把武器永远保持 6 发弹体，多重按 `(1 + 多重%)` 精确乘进直击、爆炸与持续异常 `修正基伤`，但单发导弹触发几率**不变**——既无小数多重掷骰波动，也无法靠多重刷叠层频率。

## 核心公式与常量速查

| 特殊多重分类 | 实际结算公式 / 常量 | 适用范围与特例 |
| --- | --- | --- |
| **异构弹头 `MultiShotProjectileType`** | `单发期望 = B × D_原弹 + (M - B) × D_多重弹`（`M ≥ B`） | 全游戏仅 **4 把武器 / 5 个形态** 数值不同（**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化、**[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)**主射、**[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**大气/空战、**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空战）；另有 **23** 把仅为减特效克隆 |
| **多重转直伤** | `单发倍率 = M ÷ B = 1 + 多重%` · `单发触发 = 1×（不变）` | **[蕈菇](https://wfsim.app/weapons/Arbucep)**（`B = 6`）、**[万噩](https://wfsim.app/weapons/Vondar)**主射与次要（`B = 6`）；精确乘进直击/爆炸与 DoT 基底，不增异常次数 |
| **爆炸不吃多重（`takes_multishot: false`）** | `单发期望 = M × D_直击 + 1 × D_爆炸` | **17 个即中爆炸形态**（**[布莱顿](https://wfsim.app/weapons/Braton) / [伯斯顿](https://wfsim.app/weapons/Burston) / [席尔火枪](https://wfsim.app/weapons/Zylok)**灵化、**[灭杀者](https://wfsim.app/weapons/Trumna)**、**[奥堤克光子枪](https://wfsim.app/weapons/Opticor)**、**[使节](https://wfsim.app/weapons/Ambassador)**、**[武使之力](https://wfsim.app/weapons/Battacor)**）+ **5** 个投掷/次要攻击 |
| **中心主射线锁死 `1` 束** | `实际束数 = 1 + (B - 1) × (1 + 多重%)` | **[幻离子](https://wfsim.app/weapons/Phantasma) / [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（`B = 6`）、**[噬菌者](https://wfsim.app/weapons/Phage)**（`B = 7`）；外圈吃多重，中心 `1` 束固定不变 |
| **单部署电球转连锁** | `电球数 = 1` · `每跳命中目标 = floor(3 × M)` · `终爆 = 1×` | **[魔典](https://wfsim.app/weapons/Grimoire)**次要电球：永远 1 颗球，多重转化为每跳无衰减连锁目标数 |
| **射线合并与球缘 `1×`** | `直伤 × M` · `触发 × M` → **`DoT × M²`**（球体边缘 `1×`） | 全部持续射线（详见[射线武器](/zh/mechanics/beam-weapons)）；**31** 个末端球体边缘锁死 `1×` |

---

## 一、普通多重与 6 大特殊多重分类

常规武器在基础多重 `B`、总多重 `M = B × (1 + 多重%)` 下的结算非常简单：
* 每次扣动扳机必出 `floor(M)` 颗弹片，外加 `fract(M)` 概率多出 1 颗（例如 `M = 2.3` 时 70% 出 2 颗、30% 出 3 颗）。
* 所有弹片的**基础伤害、暴率、暴伤、触发几率、衰减曲线与爆炸范围完全一致**。

但在 Warframe 引擎底层，共有 **6 大类特殊多重机制** 打破了均匀 `M×` 线性规律：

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

| 分类 | 底层规则 | 直击表现 | 爆炸 / 扩散表现 | 触发频率 | 代表武器 |
| --- | --- | :---: | :---: | :---: | --- |
| **1 · 异构多重弹头** | 第 `> B` 颗切换 `MultiShotProjectileType` | 原弹 vs 多重弹 | 原弹 vs 多重弹 | 原弹 vs 多重弹 | **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**（灵化）、**[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)**、**[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**、**[葛拉特勒](https://wfsim.app/weapons/Grattler)** |
| **2 · 多重转直伤** | 固定 `B` 发，伤害乘 `M ÷ B` | 线性 `M`（无掷骰） | 线性 `M`（进 DoT） | **`1×`（不增频）** | **[蕈菇](https://wfsim.app/weapons/Arbucep)**、**[万噩](https://wfsim.app/weapons/Vondar)** |
| **3 · 爆炸不吃多重** | 爆炸或整段 `takes_multishot: false` | 正常 `M×` | **每枪固定 `1×`** | 直击 `M×` / 爆炸 `1×` | **[布莱顿](https://wfsim.app/weapons/Braton) / [伯斯顿](https://wfsim.app/weapons/Burston) / [席尔火枪](https://wfsim.app/weapons/Zylok)**灵化、**[灭杀者](https://wfsim.app/weapons/Trumna)**、**[奥堤克光子枪](https://wfsim.app/weapons/Opticor)**、**[铁晶磁轨炮](https://wfsim.app/weapons/Ferrox)** |
| **4 · 中心射线锁死** | `1 + (B - 1) × (1 + 多重%)` | 略低于线性 | — | 随束数合并（`M²` DoT） | **[幻离子](https://wfsim.app/weapons/Phantasma) / Prime**、**[噬菌者](https://wfsim.app/weapons/Phage)** |
| **5 · 单球 / 黏液帽** | 1 颗球转连锁 / 超帽丢弃余层 | 仅 `1` 个实体 | `floor(3 × M)` 连锁 / 封顶 | 按连锁数 / 封顶 | **[魔典](https://wfsim.app/weapons/Grimoire)**次要、**[史特克](https://wfsim.app/weapons/Stug) / 灵化** |
| **6 · 射线合并与球缘** | 同目标合并跳伤；末端球体 `1×` | `M×`（单次暴击判定） | 球体边缘 **`1×`** | 直击 **`M²` DoT** | **[托里德](https://wfsim.app/weapons/Torid)**灵化、**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)** 灵化 |

---

## 二、异构多重弹头：额外弹片换了另一颗子弹

Warframe 的投射物开火组件（`LotusWeaponProjectileFireBehavior`）里并排存着两个弹头字段：
* **`projectileType`**：武器自身基础发射次数（第 `1` 到第 `B` 颗弹片）所用的主弹头。
* **`MultiShotProjectileType`**：由多重加成**额外生成出来的每一颗弹片**（第 `B + 1` 到第 `N` 颗）所用的次级弹头。

官方最初设计这个字段是为了**优化性能**：全游戏共有 **27 把玩家武器** 配置了精简粒子与音效的 `...MS` 多重克隆弹头，避免一枪射出几十颗满特效弹片导致掉帧。其中 **23 把武器** 的 `...MS` 克隆体与主弹头数值完全一致，纯粹省特效；唯独在 **4 把武器（5 个部署形态）** 上，变体升级时 `MultiShotProjectileType` 仍指向旧母版的弹头资源——导致**额外多重弹片的伤害、双暴、触发甚至衰减距离全部变了样**。


### 拉特昂 Prime（灵化）vs 拉特昂·亡魂（灵化）

全军械库最隐蔽也最致命的多重陷阱，就藏在 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化形态上：
* **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化的主弹头是 `PrimeLatronIncarnonAltFireWaveProj`，但 `MultiShotProjectileType` 指向了 **`LatronIncAltFireWaveMSProj`——普通非 Prime [拉特昂](https://wfsim.app/weapons/Latron)的灵化弹头**。
* **[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)** 灵化的 `MultiShotProjectileType` 留空（`""`），因此**所有多重弹片 100% 保持亡魂满血面板**，且进化 II 的基础伤害加成也比 Prime 更高（`+12` 对比 `+6`）。

| 武器与弹片序号 | 直击（冲击） | 爆炸（穿刺 + 火焰） | 暴击几率 | 暴击倍率 | 触发几率 | 单弹爆炸期望（`+200%` 暴率 / `+120%` 暴伤） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化 — **第 1 颗** | `50` | **`140`**（`70 + 70`） | **`44%`** | **`3.4×`** | **`30%`** | **`1,337.5`**（`100%`） |
| **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化 — **第 `#2+` 颗** | `50` | **`80`**（`40 + 40`，**`-42.9%`**） | **`32%`** | **`3.0×`** | **`24%`** | **`510.1`**（仅剩首弹 **`38.1%`**！） |
| **[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)** 灵化 — **全部弹片** | `50` | **`100`**（`50 + 50`） | **`48%`** | **`3.4×`** | **`28%`** | **`1,033.1`**（零降档！） |
| **[拉特昂](https://wfsim.app/weapons/Latron)** 灵化 — **全部弹片** | `50` | `80`（`40 + 40`） | `32%` | `3.0×` | `24%` | `510.1` |

* **进化固定加成同时作用于两套弹头**：例如进化 II 固定基伤 `+6` 会让 Prime 第 1 颗变为 `56 + 146`、第 `#2+` 颗变为 `56 + 86`；进化 IV 双暴（`+24%` 基础暴率、`+0.2×` 基础暴伤）会把第 1 颗抬到 `68% / 3.6×`、第 `#2+` 颗抬到 `56% / 3.2×`，略微缩小暴击差距，但 `140` 对比 `80` 的爆炸基伤断崖纹丝不动。

#### 手算对比：拉特昂 Prime vs 拉特昂·亡魂 灵化形态（+200% 暴率，+120% 暴伤）

按 `+200%` 暴率、`+120%` 暴伤计算，尚未计入亡魂更高的进化 II 基伤（`+12` 对比 `+6`）与更高的射速（`3.67` 对比 `3.33`）：

| 总多重 `M` | **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 爆炸期望 | Prime 实际倍率（对比名义 `M`） | **[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)** 爆炸期望 | 亡魂相对 Prime（爆炸） | 亡魂相对 Prime（单发总伤） |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **`1.0`**（无多重 / **敏锐主武**） | **`1,337.5`** | `1.00×` | `1,033.1` | `-22.8%` | `-14.6%` |
| **`1.9`**（**分裂膛室** `+90%`） | `1,796.6` | `1.34×`（亏 `-29.3%`） | **`1,962.9`** | **`+9.3%`** | **`+15.0%`** |
| **`3.3`**（**镀层 分裂膛室** 满层） | `2,510.7` | **`1.88×`**（亏 `-43.1%`） | **`3,409.3`** | **`+35.8%`** | **`+37.4%`** |

* **单发反超临界点**：**[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)**在总伤上只需 **`M = 1.37`**（单看爆炸只需 **`M = 1.58`**）即反超 **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**——甚至还没堆满一张**分裂膛室**。若再算上亡魂 `+10%` 的基础射速（`3.67` 对比 `3.33`）与更高进化 II 固定基伤，持续输出差距会进一步拉大。


### 信条·德特昂：主射 vs 弹匣齐射的两极反转

**[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)**是全游戏唯一一把**会因是否走双暴而彻底翻转正负收益**的异构多重武器：
* **主射**（基础 `10` 发弹片）把 `MultiShotProjectileType` 指向了普通**[德特昂](https://wfsim.app/weapons/Detron)**的 `CannonProjectileMS`。前 **`#1–#10` 颗**弹片使用信条面板，从第 **`#11` 颗起**全部变成普通[德特昂](https://wfsim.app/weapons/Detron)弹头——**辐射基伤反涨 `+53.8%`（`26 → 40`），但暴击断崖暴跌（`18%/2.0× → 4%/1.5×`），衰减距离拦腰砍半（`26–52 m → 13–26 m`）**！
* **次要弹匣齐射**（Mag Burst）的 `MultiShotProjectileType` 为空——**所有弹片全额保留 `26` 辐射、`18%` 暴率、`2.0×` 暴伤、`10%` 触发与 `26–52 m` 衰减**。
* 效价元素加成与常规 Mod 会同步作用于两套弹头（例如 `+50%` 火焰效价会让 `#1–#10` 变为 `39`、`#11+` 变为 `60`）。

| 开火模式与弹片区间 | 基础辐射 | 暴击几率 | 暴击倍率 | 触发几率 | 衰减距离（保底） | 裸暴单弹期望 | 双暴单弹期望（`+187%` 暴率 / `+110%` 暴伤） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **主射 `#1–#10` 颗**（及全部**次要齐射**） | `26` | **`18%`** | **`2.0×`** | `10%` | `26–52 m`（`18`） | `30.68` | **`68.98`** |
| **主射 `#11+` 颗**（多重额外弹片） | **`40`**（`+53.8%`） | **`4%`**（`-78%`） | **`1.5×`** | `9%` | **`13–26 m`**（`14`） | **`40.80`**（`+33.0%`） | **`49.87`**（`-27.7%`） |

#### 手算对比：信条·德特昂 无暴击加成 vs 双暴倍率（+230% 与 +290% 多重）

* **无暴击加成**（`0%` 暴率 / `0%` 暴伤）：
  * `+230%` 多重（共 `33` 弹片 = `10` 原弹 + `23` 多重弹）：主射期望 `10 × 30.68 + 23 × 40.80 =` **`1,245.2`**（相当于 `4.06×` 倍率——比同等单发齐射 `1,012.4` **多赚 `+23.0%`**！）。
* **计入双暴倍率**（`+187%` 暴率 + `+110%` 暴伤）：
  * `+290%` 多重（**镀层 弹头扩散** `+230%` + **致命洪流** `+60%` = `39` 弹片）：其中 **`29` 颗（`74.4%`）按 `4%` 暴率 / `1.5×` 暴伤结算**。主射期望仅 `10 × 68.98 + 29 × 49.87 =` **`2,136.1`**（`3.10×`），比同单发齐射 `2,690.3`（`3.90×`）直接**低 `-20.6%`**——且超过 `13 m` 后这 29 颗还会提前触发衰减。


### 赤毒·葛拉特勒与葛拉特勒（大气层 vs 空战）

两把[葛拉特勒](https://wfsim.app/weapons/Grattler)重枪在空战中都指向同一颗多重弹头 `GrattlerWavProjSpaceMS`（直击 `100` + 爆炸 `205`、`25%` 暴率、`2.0×` 暴伤、`25%` 触发），在两把武器上产生了**截然相反**的结果：

| 武器与部署形态 | 首弹（直击 + 爆炸） | 首弹双暴 / 触发 | 第 `#2+` 颗（直击 + 爆炸） | 第 `#2+` 颗双暴 / 触发 | 单弹比（`#2+ ÷ #1`） | **双重弹头 Prime**（`+110%`，`M = 2.1`） |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**（大气层） | `140 + 235 = 375` | `27% / 2.0× / 27%` | `140 + 235 = 375` | **`25% / 2.0× / 25%`** | `0.984×`（`-1.6%`） | `2.08×`（近乎线性） |
| **[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**（空战） | `50 + 155 = 205` | `27% / 2.1× / 27%` | **`100 + 205 = 305`**（`+48.8%`） | `25% / 2.0× / 25%` | **`1.434×`**（**超线性！**） | **`2.58×`**（额外多赚 `+22.7%`！） |
| **[葛拉特勒](https://wfsim.app/weapons/Grattler)**（空战） | `225 + 310 = 535` | `25% / 2.0× / 25%` | **`100 + 205 = 305`**（`-43.0%`） | `25% / 2.0× / 25%` | **`0.570×`**（`-43.0%` 缩水） | **`1.63×`**（效率亏 `-22.5%`） |
| **[葛拉特勒](https://wfsim.app/weapons/Grattler)**（大气层） | `225 + 310 = 535` | `25% / 2.0× / 25%` | *无替换* | *完全一致* | `1.000×` | `2.10×`（精确线性） |

* 在**空战**中，**[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**的主弹头被下调到 `50 + 155`，但 `MultiShotProjectileType` 仍保留着 `100 + 205` 的旧多重弹头，反而使多重射击成为全游戏最夸张的**超线性增伤乘区**。

### 23 把已核验“仅减特效、数值完全一致”的武器

对客户端全部玩家武器数据逐一比对确认：以下 **23 把武器** 虽也配置了 `MultiShotProjectileType`，但仅精简了尾迹与音效，**伤害、双暴、触发与衰减 100% 一致**：
* **主武器（15 把）**：**[赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma)**、**[龙骑兵](https://wfsim.app/weapons/Drakgoon)**、**[异融西诺斯](https://wfsim.app/weapons/Mutalist_Cernos)**、**[横痃重炮](https://wfsim.app/weapons/Bubonico)**、**[终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico)**、**[附肢寄生者](https://wfsim.app/weapons/Paracyst)**、**[巴什穆](https://wfsim.app/weapons/Basmu)**、**[舍杜](https://wfsim.app/weapons/Shedu)**、**[太始弓](https://wfsim.app/weapons/Nataruk)**（蓄力）、**[电幻步枪](https://wfsim.app/weapons/Alternox)**、**[电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime)**、**[猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime)**、**[幻离子](https://wfsim.app/weapons/Phantasma)**（次要）、**[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**（次要）、**[拉特昂](https://wfsim.app/weapons/Latron)**（灵化）。
* **副武器（8 把）**：**[德特昂](https://wfsim.app/weapons/Detron)**、**[苦痛·德特昂](https://wfsim.app/weapons/Mara_Detron)**、**[杀星](https://wfsim.app/weapons/Kulstar)**、**[豪猪](https://wfsim.app/weapons/Hystrix)**（4 镖）、**[豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime)**（4 镖）、**[卡帕压力枪](https://wfsim.app/weapons/Kompressa)**、**[卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[奏凯](https://wfsim.app/weapons/Laetum)**（灵化）。

凡在此列中的武器，堆多重**不存在任何隐藏弹头降档**。

---

## 三、多重转直伤：不加弹片，直接乘进伤害与 DoT

**[蕈菇](https://wfsim.app/weapons/Arbucep)**（`B = 6`，同发射出爆炸、腐蚀、毒气、磁力、辐射、病毒 6 枚独立元素追踪弹）与**[万噩](https://wfsim.app/weapons/Vondar)**（`B = 6`，主射能量波与次要追踪弹幕）采用 `multishot_adds_damage: true` 机制：

```text
实际发射弹数 = B（恒定 6 发，绝不生出第 7 发）
单弹伤害乘区 = M ÷ B = 1 + 多重%   （精确连续乘数，不掷小数概率）
直击、爆炸与 DoT 修正基伤全部 × (1 + 多重%)
单弹触发几率 = 保持不变（1×，不吃多重放大）
```

1. **零概率波动**：在 `+110%` 多重（`M = 12.6`）下，普通 6 弹片武器每枪会在 12 发（40%）和 13 发（60%）之间随机波动；**[蕈菇](https://wfsim.app/weapons/Arbucep)**则是固定 6 枚导弹，每枚精确乘以 **`2.10×`**。
2. **穿透进入 DoT 基底**：游戏内对**[蕈菇](https://wfsim.app/weapons/Arbucep)**实测（`+110%` 多重、毒气弱点 `×1.5`）确认，毒气导弹爆炸从 `228 × 1.5 = 342` 精确升至 `228 × 2.1 × 1.5 =` **`718`**，毒气跳伤同步升至 `0.5 × (228 × 2.1 + 1) × 1.5 =` **`360`**（完整带入 `2.1×` 修正基伤）。
3. **不增加异常触发次数与命中计层**：与射线武器合并后“基伤 × M 且触发 × M → DoT `M²`”不同，**[蕈菇](https://wfsim.app/weapons/Arbucep)**与**[万噩](https://wfsim.app/weapons/Vondar)**的每枚导弹触发几率**恒定不变**（**[蕈菇](https://wfsim.app/weapons/Arbucep)**每发 `34.9%`、**[万噩](https://wfsim.app/weapons/Vondar)**每发 `11%`），因此直伤与 DoT 均严格按**线性 `(1 + 多重%)`** 增长，也不加快**[万噩](https://wfsim.app/weapons/Vondar)**的 18 次直击充能。

---

## 四、不吃多重的爆炸与攻击：每枪固定 1 爆

### 17 个即中爆炸形态：每扣扳机固定只炸 1 次

全游戏 **17 个非近战即中爆炸形态** 中，直击弹道正常吃多重（`M×`），但附带的**范围爆炸每次扣扳机只触发 1 次（`1×`）**——而军械库 UI 会错误地把爆炸面板也乘上 `M`：

```text
单发真实总期望 = M × D_直击 + 1 × D_爆炸
多重实际效率   = (M × D_直击 + D_爆炸) ÷ (M × (D_直击 + D_爆炸))
```

| 武器家族（共 17 个形态） | 直击基伤 | 爆炸基伤（固定 `1×`/枪） | 爆炸半径 | 名义 `M = 3.3` | **`M = 3.3` 真实倍率** | 效率损失 |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **[席尔火枪 Prime](https://wfsim.app/weapons/Zylok_Prime)**（灵化）· **[席尔火枪](https://wfsim.app/weapons/Zylok)**（灵化） | `500` · `400` | **`700`** · **`600`** | `6.0 m` | `3.30×` | **`1.96×`** · **`1.92×`** | **`-40.7%`** · **`-41.8%`** |
| **[布莱顿](https://wfsim.app/weapons/Braton)** / **MK1** / **Prime** / **破坏者**（灵化） | `50`–`70` | **`50`–`70`**（占 `50%`） | `3.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[伯斯顿](https://wfsim.app/weapons/Burston)** / **[伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime)**（灵化） | `3` · `13` | **`3` · `13`**（占 `50%`） | `2.0 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[武使之力](https://wfsim.app/weapons/Battacor)**（蓄力） | `624` | **`624`**（占 `50%`） | `3.4 m` | `3.30×` | **`2.15×`** | **`-34.8%`** |
| **[使节](https://wfsim.app/weapons/Ambassador)**（蓄力） | `600` | **`800`**（占 `57%`） | `6.0 m` | `3.30×` | **`1.99×`** | **`-39.8%`** |
| **[灭杀者](https://wfsim.app/weapons/Trumna)** / **[灭杀者 Prime](https://wfsim.app/weapons/Trumna_Prime)**（主射） | `82` · `85` | **`50`** | `1.6 m` | `3.30×` | **`2.43×`–`2.45×`** | **`-25.8%`** |
| **[奥堤克光子枪](https://wfsim.app/weapons/Opticor)** / **破坏者**（蓄力与速射） | `1000` · `400` | **`400` · `200`** | `6.0` / `4.6 m` | `3.30×` | **`2.64×` · `2.53×`** | **`-20.0%`–`-23.2%`** |

* **实测校准**：**[布莱顿 Prime](https://wfsim.app/weapons/Braton_Prime)** 灵化在 `M = 2.5` 下打出最短 2 发点射，产生约 `5` 段直击，却**严格只出现 `2` 次爆炸**——1 枪 1 爆，与多重无关。

### 5 个整段无视多重的特殊攻击与 31 个射线球体

1. **整段攻击 `takes_multishot: false`（5 形态）**：**[铁晶磁轨炮](https://wfsim.app/weapons/Ferrox)**（投掷）、**[信条·铁晶磁轨炮](https://wfsim.app/weapons/Tenet_Ferrox)**（投掷）、**[祸根](https://wfsim.app/weapons/Scourge)**（投掷）、**[祸根 Prime](https://wfsim.app/weapons/Scourge_Prime)**（投掷）与**[绘墨](https://wfsim.app/weapons/Enkaus)**（次要）完全不吃多重，堆多重对其投掷/次要段零收益。
2. **31 个射线末端球体（`radius_takes_multishot: false`）**：带末端伤害球体的持续射线——包括**[托里德](https://wfsim.app/weapons/Torid)**灵化（`2.3 m` 球体）、**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)** 灵化、**[异化者](https://wfsim.app/weapons/Catabolyst)**等——仅被主射线直接命中的敌人享受合并多重 `M`，仅被球体边缘擦到的目标（及从球缘发出的连锁）一律锁死 **`1×`**。完整规则见[射线武器](/zh/mechanics/beam-weapons)。

---

## 五、非等比缩放：中心主射线、单电球与黏液帽

### 中心主射线锁死 `1` 束（幻离子与噬菌者）

多光束射线霰弹把**中心第 1 束**从多重缩放里踢了出来，多重只放大外圈光束：

```text
实际射线束数 = 1 + (B - 1) × (1 + 多重%)
```

| 武器 | 基础束数 `B`（外圈 + 中心） | `+120%` 多重（`2.2×`） | 若线性应得 | `+230%` 多重（`3.3×`） | 若线性应得 |
| --- | :---: | :---: | :---: | :---: | :---: |
| **[幻离子](https://wfsim.app/weapons/Phantasma)** / **[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)** | `6`（`5 + 1`） | **`12.0`**（`2.00×`） | `13.2`（`-9.1%`） | **`17.5`**（`2.92×`） | `19.8`（`-11.6%`） |
| **[噬菌者](https://wfsim.app/weapons/Phage)** | `7`（`6 + 1`） | **`14.2`**（`2.03×`） | `15.4`（`-7.8%`） | **`20.8`**（`2.97×`） | `23.1`（`-10.0%`） |

虽然总束数比线性少 `8–12%`，但全部光束仍合并进单次跳伤并按束数平方（`M²`）放大持续异常。

### 单电球转连锁目标数（魔典次要）

**[魔典](https://wfsim.app/weapons/Grimoire)**次要攻击无论多重多高，**永远只抛出 1 颗电球**，且 6 秒后的 `200` 电击终爆固定为 **`1×`**（`takes_multishot: false`）。多重在这里被用来直接放大每 `1 秒` 脉冲的**连锁命中人数**（含被电球直接选中的首目标，且每跳均为无衰减 `100%` 伤害）：

```text
单次脉冲命中人数 = floor(3 × M)
```

| 总多重 `M` | `1.0` | `1.6` | `2.1` | `2.7` | `3.6` | `3.9` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **实测单跳命中人数** | **`3`** | **`4`** | **`6`** | **`8`** | **`10`** | **`11`** |

* 对**单体 Boss**，多重给**[魔典](https://wfsim.app/weapons/Grimoire)**次要电球提供的直伤增幅是 **`0%`**；但在**怪堆**里，每多 `+1.0` 多重每秒就多劈 `3` 名敌人（附带强制电击异常），同时直接放大[魔典](https://wfsim.app/weapons/Grimoire)咒语卡的叠层速度。

### 黏液球诞生溢出等待引信（史特克与灵化）

**[史特克](https://wfsim.app/weapons/Stug)**（上限 `10` 层）与**[史特克](https://wfsim.app/weapons/Stug)**灵化（上限 `5` 层）的多重弹丸落地即合并为单团黏液。若单发高多重在落地瞬间直接超过堆叠上限（普通 `M > 10` 或灵化 `M > 5`），多出来的层数会被**直接丢弃且不会立刻引爆**，这团诞生即满层的黏液依然要等完 `1.5 秒` 引信才会爆炸。

---

## 六、底层结算规则

### 多重寄生于单发弹道：尸体吞弹与穿透重掷

实测确认了多重与击杀、点射及**穿透**的三条底层铁律：
1. **首弹击杀后，同发余弹被尸体吞噬**：同一发子弹的所有多重实例沿同一条弹道依次结算；若第 1 颗已打死目标，同发剩余多重弹片全被倒地尸体吸收，绝不会飞向身后敌人（第 1 颗附带的范围爆炸仍会波及活着的邻居）。
2. **点射按单枪吞弹结算**：**[伯斯顿](https://wfsim.app/weapons/Burston)** 3 连发打向 1 血前排敌人时，无穿透下会耗光 3 发弹药且只杀前排 1 人。
3. **只有穿透能在每个目标身上重掷多重**：带穿透的子弹穿过敌人 A 打中敌人 B 时，会在敌人 B 身上独立重新掷骰多重、暴击与触发；前排尸体不挡穿透子弹。

### 高多重爆炸满 10 层同发丢弃

高多重霰弹（例如 **[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)** 单发 `17+` 弹片）在同一帧把敌人身上的**爆炸异常撑满 10 层**时：
* 第 10 层触发 `5 m` 聚合引爆后，**同发剩余弹片打出的额外爆炸层数会被直接丢弃**（不会留进下一轮计数，直接清零）。
* **但赋能回调照常触发**：被丢弃的爆炸异常依然会弹图标，并照常触发**瀑流·强化**等按触发次数计次的赋能（16 次触发照样爆出 16 段固定伤害）。

### 灵化进化的 4 种多重乘区

同样写着加多重，不同灵化进化所处的底层乘区完全不同：

| 乘区类型 | 计算公式 | 代表灵化进化 | 缩放机制 |
| --- | --- | --- | --- |
| **基础多重加法** | `(B + ΔB) × (1 + 多重Mod%)` | **[野马](https://wfsim.app/weapons/Bronco) / Prime**（铅雨） | 会被全部多重 Mod 乘区再次放大 |
| **Mod 加法乘区** | `B × (1 + 多重Mod% + ΔMS)` | **[锡斯特](https://wfsim.app/weapons/Cestra)**（堡垒齐射）、**[拉特昂](https://wfsim.app/weapons/Latron)**（千疮百孔）、**[斯特朗](https://wfsim.app/weapons/Strun)**（炽热枪管） | 直接并入常规多重 Mod 加法乘区 |
| **后置固定加法** | `B × (1 + 多重Mod%) + Δ固定` | **[托里德](https://wfsim.app/weapons/Torid)**（末发齐射，末弹 `+3`）、**[盗贼](https://wfsim.app/weapons/Furis)**（风暴爆发 `+0.4`/层） | 叠加在多重 Mod 之后，不受倍率缩放或稀释 |
| **耗弹多重增伤** | 增伤**仅作用于多重额外弹片 `M - B`** | **[托里德](https://wfsim.app/weapons/Torid)**（丰沛浩劫）、**[布莱顿](https://wfsim.app/weapons/Braton)**（弹药勇毅） | `M = B` 时增幅为 **`0%`**；额外弹片同步多扣弹药/充能（射线上放大 `M - 1` 部分） |

---

## 七、常见误区与事实对照

> [!MYTH]
> **Myth**: [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) 灵化在任意多重下都比[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)灵化单发更高。
> **Reality**: **[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化从第 `#2` 颗多重弹片起全部降档为普通**[拉特昂](https://wfsim.app/weapons/Latron)**（爆炸 `80`、`32%` 暴率、`3.0×` 暴伤、`24%` 触发，在 `+200%` 暴率 / `+120%` 暴伤下爆炸期望仅首弹 `38.1%`），而**[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)**零降档且进化 II 基伤更高（`+12` 对比 `+6`）。多重超过 `1.6` 后，**[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)**反超（`M = 3.3` 时单发爆炸高 **`+35.8%`**）。

> [!MYTH]
> **Myth**: 只要客户端里带 `MultiShotProjectileType` 的武器，多重弹片都会被暗削。
> **Reality**: 全部 **27 把** 含该字段的玩家武器里，有 **23 把**（**[赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma)**、**[奏凯](https://wfsim.app/weapons/Laetum)**、**[横痃重炮](https://wfsim.app/weapons/Bubonico)**、**[终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico)**、**[卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[太始弓](https://wfsim.app/weapons/Nataruk)**、**[舍杜](https://wfsim.app/weapons/Shedu)**、**[苦痛·德特昂](https://wfsim.app/weapons/Mara_Detron)**等）纯粹是为了省粒子/音效，数值 100% 一致；真正变动的只有 **4 把武器 / 5 个形态**，其中**[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)（空战）**甚至反向变强了 **`+43.4%`**。

> [!MYTH]
> **Myth**: [信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)的多重弹头错位只会让伤害变低。
> **Reality**: 第 `#11+` 颗弹片自带 **`40` 辐射基伤**（比前 10 颗 `26` 高 `+53.8%`），代价是暴击跌至 `4% / 1.5×` 且衰减缩短为 `13–26 m`。在 `13 m` 内无暴击加成时主射反而**多出 `+23%`**；而在 `+187%` 暴率 / `+110%` 暴伤下则低于无替换的**次要弹匣齐射** **`-20.6%`**。

> [!MYTH]
> **Myth**: [布莱顿](https://wfsim.app/weapons/Braton)、[伯斯顿](https://wfsim.app/weapons/Burston)、[席尔火枪](https://wfsim.app/weapons/Zylok)灵化在军械库里显示的爆炸伤害会随多重成倍触发。
> **Reality**: 全部 **17 个即中爆炸形态** 底层都是 `takes_multishot: false`——无论多重堆多高，**每扣一次扳机固定只炸 1 次**，军械库只是把显示数字乘了多重。

> [!MYTH]
> **Myth**: 堆多重能让[蕈菇](https://wfsim.app/weapons/Arbucep)刷出更多异常层数，或让[魔典](https://wfsim.app/weapons/Grimoire)一次扔出多颗电球。
> **Reality**: **[蕈菇](https://wfsim.app/weapons/Arbucep)**与**[万噩](https://wfsim.app/weapons/Vondar)**把多重转成固定 6 发上的精确 `(1 + 多重%)` 伤害乘区（进 DoT 基底，但不加触发次数）；**[魔典](https://wfsim.app/weapons/Grimoire)**永远只扔 **1 颗电球**，多重转化为每跳 **`floor(3 × M)`** 名连锁目标。

> [!MYTH]
> **Myth**: 单体枪堆高多重后，打死前排敌人的多余弹片会自动飞去打后排。
> **Reality**: 多重寄生在原弹道上，首弹打死目标后同发余弹全部被尸体吞噬。只有加**穿透**（每个穿透目标独立重掷多重）或靠范围爆炸才能打到后排。

---

## 八、速查总表

| 常见问题 | 结论 |
| --- | --- |
| 全游戏真正会改写多重弹片属性的武器有哪些？ | 仅 **4 把武器 / 5 个形态**：**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)** 灵化（降档）、**[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)**主射（白字涨、暴击崩、衰减缩）、**[赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler)**大气层（暴/触微降 `-2%`）与空战（**反涨 `+48.8%`！**）、**[葛拉特勒](https://wfsim.app/weapons/Grattler)**空战（缩水 `-43%`）。 |
| 为什么插了镀层分裂膛室后，[拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith)灵化反超[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)？ | Prime 第 `#2+` 颗弹片退化为普通**[拉特昂](https://wfsim.app/weapons/Latron)**（`80` 爆 / `32%` / `3.0×`），而亡魂全部弹片保持 `100` 爆 / `48%` / `3.4×`。 |
| **[信条·德特昂](https://wfsim.app/weapons/Tenet_Detron)**的**次要弹匣齐射**与主射在多重结算上有何区别？ | **次要弹匣齐射**未配置 `MultiShotProjectileType`，全部弹片保留 `26` 辐射、`18%` 暴率、`2.0×` 暴伤与 `26–52 m` 衰减；主射第 `#11+` 颗切换为 `40` 辐射、`4%` 暴率、`1.5×` 暴伤与 `13–26 m` 衰减。 |
| 多重能放大[蕈菇](https://wfsim.app/weapons/Arbucep)和[万噩](https://wfsim.app/weapons/Vondar)的 DoT 伤害吗？ | **能**——精确 `(1 + 多重%)` 乘区直接进入直击、爆炸与 DoT 修正基伤，零波动，但不增加异常触发频率。 |
| 为什么[布莱顿](https://wfsim.app/weapons/Braton) / [伯斯顿](https://wfsim.app/weapons/Burston) / [席尔火枪](https://wfsim.app/weapons/Zylok)灵化堆多重总收益缩水 35%–41%？ | 它们的即中爆炸全部为 `takes_multishot: false`（每枪固定只炸 1 次），多重只放大直击半段。 |
| [幻离子](https://wfsim.app/weapons/Phantasma) / [噬菌者](https://wfsim.app/weapons/Phage) 与 [魔典](https://wfsim.app/weapons/Grimoire)次要 的多重有何区别？ | **[幻离子](https://wfsim.app/weapons/Phantasma)** / **[噬菌者](https://wfsim.app/weapons/Phage)**锁死中心 1 束（`1 + (B - 1) × (1 + 多重%)`）；**[魔典](https://wfsim.app/weapons/Grimoire)**永远 1 颗电球，每跳命中 **`floor(3 × M)`** 人。 |
| [赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma)、[奏凯](https://wfsim.app/weapons/Laetum)、[卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime)、[终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico)有多重暗削吗？ | **没有**——这 23 把武器的多重弹头均为纯减特效克隆，战斗数值 100% 一致。 |

## 附录：全武器特殊多重与减特效克隆完整索引

### 异构多重弹头 MultiShotProjectileType（4 把武器 / 5 形态）（5）

| 武器 | 形态 / 部署 | 特殊多重规则 |
| --- | :---: | --- |
| [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime) | 灵化形态 | 第 1 颗 50+140（44%/3.4×/30%）→ 第 #2+ 颗退化为 50+80（-42.9% 爆）、32%/3.0×/24% |
| [信条·德特昂](https://wfsim.app/weapons/Tenet_Detron) | 主射（非齐射） | 第 #1–#10 颗 26 辐射（18%/2.0×、26–52 m）→ 第 #11+ 颗 40 辐射（+53.8%）、4%/1.5×、13–26 m（次要齐射不受影响） |
| [赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | 大气层 | 第 1 颗 27% 暴/触 → 第 #2+ 颗微降至 25% 暴/触（140+235 伤害相同） |
| [赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler) | 空战 | 第 1 颗 50+155（27%/2.1×）→ 第 #2+ 颗反涨至 100+205（基伤 +48.8%！25%/2.0×） |
| [葛拉特勒](https://wfsim.app/weapons/Grattler) | 空战 | 第 1 颗 225+310 → 第 #2+ 颗缩水至 100+205（-43.0%；大气层不受影响） |

### 多重转连续直伤（2 把武器）（2）

| 武器 | 形态 / 部署 | 特殊多重规则 |
| --- | :---: | --- |
| [蕈菇](https://wfsim.app/weapons/Arbucep) | 大气层与空战 | 恒定 6 枚导弹；直击、爆炸与 DoT 基底精确乘 (1+多重%)；单弹触发频率不变 |
| [万噩](https://wfsim.app/weapons/Vondar) | 主射与次要追踪弹 | 恒定 6 发；直击与 DoT 基底精确乘 (1+多重%)；不增加异常触发与充能命中数 |

### 不吃多重的爆炸与特殊攻击（takes_multishot: false）（19）

| 武器 | 形态 / 部署 | 特殊多重规则 |
| --- | :---: | --- |
| [席尔火枪 Prime](https://wfsim.app/weapons/Zylok_Prime) | 灵化形态 | 500 直击吃多重 + 700 火焰爆炸固定每枪 1 次（3.3 多重效率 -40.7%） |
| [席尔火枪](https://wfsim.app/weapons/Zylok) | 灵化形态 | 400 直击吃多重 + 600 火焰爆炸固定每枪 1 次 |
| [布莱顿 Prime](https://wfsim.app/weapons/Braton_Prime) | 灵化形态 | 70 直击吃多重 + 70 火焰爆炸固定每枪 1 次（实测校准） |
| [布莱顿·破坏者](https://wfsim.app/weapons/Braton_Vandal) | 灵化形态 | 65 直击吃多重 + 65 火焰爆炸固定每枪 1 次 |
| [布莱顿](https://wfsim.app/weapons/Braton) | 灵化形态 | 50 直击吃多重 + 50 火焰爆炸固定每枪 1 次 |
| [MK1-布莱顿](https://wfsim.app/weapons/MK1-Braton) | 灵化形态 | 50 直击吃多重 + 50 火焰爆炸固定每枪 1 次 |
| [伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime) | 灵化形态 | 13 直击吃多重 + 13 火焰爆炸固定每枪 1 次 |
| [伯斯顿](https://wfsim.app/weapons/Burston) | 灵化形态 | 3 直击吃多重 + 3 火焰爆炸固定每枪 1 次 |
| [灭杀者 Prime](https://wfsim.app/weapons/Trumna_Prime) | 主射 | 85 直击吃多重 + 50 火焰爆炸固定每枪 1 次 |
| [灭杀者](https://wfsim.app/weapons/Trumna) | 主射 | 82 直击吃多重 + 50 火焰爆炸固定每枪 1 次 |
| [奥堤克光子枪·破坏者](https://wfsim.app/weapons/Opticor_Vandal) | 蓄力与速射 | 400/160 直击吃多重 + 200/80 磁力爆炸固定每枪 1 次 |
| [奥堤克光子枪](https://wfsim.app/weapons/Opticor) | 蓄力与速射 | 1000/400 直击吃多重 + 400/160 磁力爆炸固定每枪 1 次 |
| [使节](https://wfsim.app/weapons/Ambassador) | 蓄力模式 | 600 直击吃多重 + 800 电击爆炸固定每枪 1 次 |
| [武使之力](https://wfsim.app/weapons/Battacor) | 蓄力射线 | 624 直击吃多重 + 624 辐射爆炸固定每枪 1 次 |
| [铁晶磁轨炮](https://wfsim.app/weapons/Ferrox) | 投掷矛枪 | 整段投掷攻击完全不吃多重 |
| [信条·铁晶磁轨炮](https://wfsim.app/weapons/Tenet_Ferrox) | 投掷矛枪 | 整段投掷攻击完全不吃多重 |
| [祸根](https://wfsim.app/weapons/Scourge) | 投掷矛枪 | 整段投掷攻击完全不吃多重 |
| [祸根 Prime](https://wfsim.app/weapons/Scourge_Prime) | 投掷矛枪 | 整段投掷攻击完全不吃多重 |
| [绘墨](https://wfsim.app/weapons/Enkaus) | 次要模式 | 整段次要与爆炸完全不吃多重 |

### 中心主射线锁死、单电球与黏液帽（5）

| 武器 | 形态 / 部署 | 特殊多重规则 |
| --- | :---: | --- |
| [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | 主射射线 | 中心 1 束锁死，5 外圈吃多重：1 + 5 × (1 + 多重%) |
| [幻离子](https://wfsim.app/weapons/Phantasma) | 主射射线 | 中心 1 束锁死，5 外圈吃多重：1 + 5 × (1 + 多重%) |
| [噬菌者](https://wfsim.app/weapons/Phage) | 主射射线 | 中心 1 束锁死，6 外圈吃多重：1 + 6 × (1 + 多重%) |
| [魔典](https://wfsim.app/weapons/Grimoire) | 次要电球 | 永远 1 颗电球与 1× 终爆；单跳无衰减连锁 floor(3 × M) 名敌人 |
| [史特克](https://wfsim.app/weapons/Stug) | 普通与灵化 | 单发溢出堆叠帽（普通 10 / 灵化 5）时丢弃余层且仍等待 1.5 秒引信 |

### 已核验纯减特效克隆（23 把武器 — 数值完全一致）（23）

| 武器 | 形态 / 部署 | 特殊多重规则 |
| --- | :---: | --- |
| [赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [龙骑兵](https://wfsim.app/weapons/Drakgoon) | 主射与蓄力 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [异融西诺斯](https://wfsim.app/weapons/Mutalist_Cernos) | 主射与蓄力 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [横痃重炮](https://wfsim.app/weapons/Bubonico) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [附肢寄生者](https://wfsim.app/weapons/Paracyst) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [巴什穆](https://wfsim.app/weapons/Basmu) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [舍杜](https://wfsim.app/weapons/Shedu) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [太始弓](https://wfsim.app/weapons/Nataruk) | 蓄力 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [电幻步枪](https://wfsim.app/weapons/Alternox) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [幻离子](https://wfsim.app/weapons/Phantasma) | 次要 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime) | 次要 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [拉特昂](https://wfsim.app/weapons/Latron) | 灵化形态 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [德特昂](https://wfsim.app/weapons/Detron) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [苦痛·德特昂](https://wfsim.app/weapons/Mara_Detron) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [杀星](https://wfsim.app/weapons/Kulstar) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [豪猪](https://wfsim.app/weapons/Hystrix) | 全 4 镖 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime) | 全 4 镖 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [卡帕压力枪](https://wfsim.app/weapons/Kompressa) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime) | 主射 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |
| [奏凯](https://wfsim.app/weapons/Laetum) | 灵化形态 | 仅精简粒子与音效的 MultiShotProjectileType 克隆 — 战斗数值 100% 一致 |

