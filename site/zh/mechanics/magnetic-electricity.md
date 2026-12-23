> 出处：WFSim 机制百科 | 原文：https://wfsim.app/zh/mechanics/magnetic-electricity | Simulator: https://wfsim.app/zh/mechanics/magnetic-electricity#magnetic-calculator | 更新：2026-12-08 | English：https://wfsim.app/mechanics/magnetic-electricity | 引用说明：https://wfsim.app/zh/reuse

# 磁力与电击异常

- **涵盖元素**: **磁力**（冰冻 + 电击）· **电击**（单元素）· **毒气**（同源合并池模型）
- **电击 / 毒气时钟**: **0 秒**瞬间首跳（`t = 0..5 s`，共 **6 跳**），合并显示但**每层独立 6 秒不刷新**
- **磁力破防前增伤**: 1 层 **+100%**，每多 1 层 `+25%`，10 层封顶 **+325%**（`4.25×`），仅对护盾与超宏生效
- **磁力破防源值**: `Q = 池最大值 × 0.5% × N`，除以 `(1 + max(W, 0) × V)` 再乘 `A`（**原生 `W` 越低伤害越高**）
- **异常伤害缩放**: 磁力破防强挂电击对 `+异常伤害` 呈 **`S²` 平方双吃**（第一段与第二段各乘一次 `S`）
- **二次落点锚定 `L`**: 电击 / 毒气**最新一层**的命中部位决定**整池 `L = 1 + 爆头伤%`** 与爆头击杀归属


> [!TLDR] 核心结论速览——改变磁力与电击配装的 5 条铁律
> * **磁力破防本质上是在“制造电击”**：携 `N` 层磁力击破护盾或超宏防护时，会先爆一段纯电击破防直伤，再**强挂 1 层普通电击**并入同一合并池——两段**全部读取击破武器的属性**（吃 `+电击%`、异常伤、歧视、异常持续；`+磁力%` 零收益）。
> * **武器原生弱点 `W` 越低，磁力破防伤害越高**：`W` 位于分母（常规人形净系数 `2 ÷ (1 + W)`），因此 `W = 0` 武器（**全部近战**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[安培克斯](https://wfsim.app/weapons/Amprex)**）的破防电精准是 `W = 1.0` 武器（**[兰卡](https://wfsim.app/weapons/Lanka)**、**[绝路 Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[太始弓](https://wfsim.app/weapons/Nataruk)**）的 **2 倍**；插爆头卡绝不改变 `W`。
> * **`+异常伤害` 在磁力破防电上双吃呈 `S²`**：第一段破防包吃 1 次 `S`，第二段强制电击继承该源值后再吃 1 次 `S`——**`+90%` 异常伤害（`S = 1.9`）让破防电跳伤暴涨 `3.61×`**。
> * **最新一层电击（或毒气）改写整池爆头倍率 `L`**：旧爆头种子不会变小，但手滑打一枪身体挂电会把整池 `L` 瞬间拉回 `1.0` 并丢掉爆头击杀；反之，**磁力破防后补一枪爆头电**，能把巨大的破防电种子一并拉上 **`L = 1 + 爆头伤%`**。
> * **电击不会像火焰那样刷新时间**：虽然合并成一个大数字跳伤，但每层依然各自 6 秒独立过期，且约 3 秒硬直在持续期间无法刷新。

## 核心公式与常量速查

| 机制项 | 公式 / 常量 | 适用范围与特例 |
| --- | --- | --- |
| **电击单层种子** | `Seed_i = 0.5 × 修正基伤 × 暴击 × 命中部位_i × 歧视 × (1 + 电击%) × S` | 触发瞬间快照；6 秒共 6 跳（`t = 0..5 s`，3 m 范围电弧） |
| **电击 / 毒气跳伤** | `Tick(t) = (∑ Seed_i) × 歧视 × L_latest × 减伤(t)` | `L_latest` 由**最新一层**命中部位决定（`1 + 爆头伤%` vs `1.0`） |
| **磁力破防前增伤** | 1 层 `+100%`，每增 1 层 `+25%` → **10 层 `+325%`** | 仅作用于护盾与超宏防护（不对生命生效）；阻止自然回盾 |
| **磁力破防第一段** | `Q = 池最大值 × 0.5% × N` · `Packet1 = Q ÷ (1 + max(W, 0) × V) × S × A × F` | `N ∈ [1, 10]`；常规人形 `(V=1, A=2)` 净系数 **`2 ÷ (1 + W)`** |
| **磁力破防第二段** | 强挂 1 层身体电击（`L_latest → 1.0`）：`Tick = 0.5 × Packet1 × S × (1 + 电击%) × F` | `+异常伤害` 双吃呈 **`S²`**；无视 `+磁力%` |

---

## 一、为什么磁力和电击共享同一套管线

**电击**是单元素，**磁力**（冰冻 + 电击）是复合元素，但在引擎底层两者紧密绑定：

1. **磁力击破护盾或超宏防护会直接生成电击**：立即爆出一段纯电击直伤包，并**强制挂上 1 层普通电击异常**。
2. **两者的电击汇入同一个合并池**：破防强挂的电击与普通电击共享跳伤时钟与种子累加器，并暂时将整池落点 `L` 重置为身体（`1.0`）。
3. **电击与毒气共享“二次爆头落点倍率 `L`”**：两者是全游戏仅有的跳伤本身会落在具体身体部位上的 DoT，理解电击即可一并掌握毒气。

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

## 二、电击异常（特斯拉电弧）

### 基础参数与第三种 DoT 结算模型

Warframe 的持续异常共有**三种**结算模型，电击与毒气属于第 3 种：

| 底层模型 | 代表异常 | 跳伤数字 | 持续时间 |
| --- | --- | --- | --- |
| **1 · 独立跳伤** | 切割、毒素 | 每层各自跳字 | 每层独立 6 秒计时 |
| **2 · 合并 + 全刷新** | 火焰 | 合并成 1 个大数字/秒 | 每次新叠层**刷新全部旧层时间** |
| **3 · 合并但不刷新** | **电击、毒气** | 合并成 1 个大数字/秒 | **各层独立 6 秒过期，绝不互相刷新** |

电击的 5 项硬参数：
* **0 秒延迟瞬间首跳**：挂上瞬间（`t = 0 s`）立刻第 1 跳，之后每秒 1 跳（`t = 0..5 s`，基础共 **6 跳**；极低持续时间下首跳仍结算）。
* **层数无上限**，以宿主为中心固定 **3 米**半径向周围敌人放电。
* **约 3 秒不可刷新硬直**：仅宿主吃硬直（3 米邻居只受伤害不硬直），不受异常持续时间影响，且**硬直期间无法刷新**。

### 电击精确伤害公式

```text
单层种子 S(i) = 修正基伤 × 暴击倍率 × 命中部位倍率 × 歧视倍率 × 异常伤害倍率 S
合并基础跳伤   = 0.5 × (Σ S(i)) × (1 + 电击元素%) × 歧视倍率
最终跳伤       = 合并基础跳伤 × 落点倍率 L × 实时护甲 / 抗性 / 病毒易伤
```

| 符号 | 含义 |
| --- | --- |
| `修正基伤` | 武器基础伤害 × 基伤乘区（不含元素 Mod；射线武器同步乘以合并多重 `M` 与当跳预热） |
| `命中部位倍率` | 身体 `1.0` · 常规头部 `3 × (1 + 爆头伤%)`（爆头暴击时暴伤翻倍：`1 + k × (2×CD - 1)`） |
| `歧视倍率` | 在种子侧与跳伤侧各乘一次（**双吃 `F²`**） |
| `L` | 头部锚定时 `1 + 爆头伤%` · 身体锚定时 `1.0` |

### 二次爆头落点倍率 `L` 与最新层锚定规则

毒素、火焰、切割、爆炸的跳伤不附着身体部位，爆头只在第一层种子算 1 次。**唯独电击与毒气**的跳伤本身落在具体部位上——落点在头部时，整池再乘一次 **`L = 1 + 爆头伤%`**（含死首赋能、进化爆头；不含弱点精准类）。

* **数值对照（`+80%` 爆头伤）**：常规爆头 = `3 × 1.8 = 5.4×`。毒素/火焰爆头为 **`5.4×`**，电击与毒气爆头可达 `5.4 × 1.8 =` **`9.72×`**。
* **最新层锚定两条铁律**：
  1. **旧种子原封不动保留**：先前爆头或暴击爆头打出的大种子绝不会变小。
  2. **整池落点 `L` 与爆头击杀归属完全由最新施加的那一层决定**：先打 10 枪头再打 1 枪身体挂电，整池瞬间跌回 `L = 1.0` 且不算爆头击杀；反过来先打 10 枪身体最后补 1 枪爆头电，整池 11 层全部抬升至 `L = 1 + 爆头伤%` 且计为爆头击杀。
* **3 米邻居电弧**：邻居完整承受宿主的合并种子倍率（含 `5.4×` 爆头种子），不额外挂异常图标；邻居自身是否触发二次 `L` 取决于宿主最新落点到邻居最近部位的 3D 几何关系（头部锚定时约 **5%**；身体锚定或磁力破防时平地恒为 `L = 1.0`）。宿主死亡瞬间电击电弧即刻终止。

> [!BUILD]
> 用**[奏凯](https://wfsim.app/weapons/Laetum)**等高爆头加成武器打电击或毒气时，务必让最后一层异常落在头上：完全相同的 2 头 1 身命中数，仅因最后一击部位不同，跳伤就相差整整 **`1.8×`**。

#### 手算例：混打头身顺序改变电击跳伤 1.8 倍

**设定**：**[奏凯](https://wfsim.app/weapons/Laetum)**普通形态（修正基伤 `160`、基础暴伤 `2.2×`），`+80%` 爆头伤（`P = 5.4`、`L = 1.8`），`+200%` 电击（`×3`），无甲目标。
单层种子（已乘 `0.5`）：身体未暴 **`80`** · 头部未暴 **`432`** · 头部黄暴 **`1,900.8`**。

| 触发顺序 | 合并跳伤算式 | 显示跳伤 | 计为爆头击杀？ |
| --- | --- | :---: | :---: |
| **头 → 头 → 身**（未暴） | `(432 + 432 + 80) × 3 × 1.0` | **2,832** | **否**（末层为身） |
| **身 → 头 → 头**（未暴） | `(80 + 432 + 432) × 3 × 1.8` | **5,098** | **是**（末层为头） |
| **头（暴）→ 头 → 身** | `(1,900.8 + 432 + 80) × 3 × 1.0` | **7,238** | **否**（保暴击种子，失 `1.8×`） |
| **身 → 身 → 头（暴）** | `(80 + 80 + 1,900.8) × 3 × 1.8` | **11,128** | **是**（整池享 `1.8×`） |

毒气遵循完全相同的算式。


---

## 三、对比：毒气与电击的异同

毒气（火焰 + 毒素）与电击共享 **0 秒瞬间首跳**、**合并跳伤/独立 6 秒不刷新**、**最新层决定整池 `L` 与爆头击杀** 及 **击杀归属原武器**，区别在 4 处：

| 对比维度 | 电击 | 毒气 |
| --- | --- | --- |
| **元素卡加成** | **吃** `(1 + 电击%)` | **不吃**（无视火焰与毒素卡） |
| **层数上限与半径** | **无上限** · 固定 **3 米** | **10 层上限** · **3 米** 起，每多 1 层 `+0.3 米`（封顶 **6 米**） |
| **宿主死亡后** | 电弧立刻终止 | **毒云留在原地继续跳完剩余时间** |
| **控制效果** | 宿主约 3 秒硬直（不可刷新） | 无 |

---

## 四、磁力异常与双阶段破防电

磁力必须分两个阶段结算：**破防前增伤** 与 **破防瞬间双阶段电击**。


### 阶段 1：破防前（磁力干扰层数）
* **时长与上限**：每层 **6 秒**，上限 **10 层**（跨来源共享先进先出槽位）。
* **对护盾与超宏增伤**：1 层 **+100%**（`2.00×`），每多 1 层 **+25%**，10 层封顶 **+325%（`4.25×`）**；同时阻止自然回盾。仅对护盾与超宏防护生效，不对生命生效。

### 阶段 2：破防瞬间（4 步双阶段公式）

携 `N` 层磁力（`1 ≤ N ≤ 10`）击破护盾或超宏防护的瞬间，引擎**快照锁定 `N`**，且**全部乘区（原生 `W`、`+电击%`、异常伤害、异常持续、歧视）一律读取完成击破的那把武器**——即便此前是副手挂满的 10 层磁力：

```text
第 1 步 · 基础源值：    Q = 最大护盾或超宏 × 0.5% × N
第 2 步 · 弱点归一化：  Norm = Q ÷ (1 + max(W, 0) × V)
                       破防种子 = Norm × S (第 1 次) × 目标系数 A × 终伤增益
第 3 步 · 第一段直伤包：Packet1 = 破防种子 × 派系歧视 × 实时护甲 / 抗性
第 4 步 · 第二段强制电：电击种子 = 破防种子 × S (第 2 次 → S²) × 派系歧视
```

* **第一段（一次性纯电击破防包）**：固定打身体、不可暴击、无视爆头伤与 `+磁力%`；即使目标免疫电击*异常*，第一段直伤仍照常生效；若击破超宏后的第一段直伤顺带打碎下方护盾，还会**级联触发第二次磁力破防**。
* **第二段（强挂 1 层普通电击——`S²` 双吃）**：汇入普通电击合并池（`0 s` 首跳、`6 s`、`3 m` 电弧）。因 `S` 在第 2 步与第 4 步各乘一次，**异常伤害呈 `S²` 平方级缩放**（`+90%` 异常伤即 **`3.61×`**）。吃击破武器的 **`+电击%`**、异常持续与歧视（`F²`），完全无视 `+磁力%`。

### 全游戏 5 档原生弱点 `W` 与代表武器

**`W`** 是刻在每把武器底层配置里的原生属性（灵化与次要形态继承本体；**完全不受爆头卡、死首或进化词条影响**）。因为 `W` 处于分母 `1 + max(W, 0) × V`，**`W` 越低，磁力破防伤害越高**：

```text
Magnetic Break Humanoid Multiplier  2 / (1 + W)   (lower W = higher break damage)
  W = 0.0  [####################]  2.00x Q  (10.0% pool @ 10 stacks) — All Melee, Kuva Nukor, Amprex
  W = 0.2  [################    ]  1.67x Q  ( 8.3% pool @ 10 stacks) — Torid, Phantasma, Tenet Cycron
  W = 0.4  [##############      ]  1.43x Q  ( 7.1% pool @ 10 stacks) — Vectis / Vulkar / Snipetron
  W = 0.5  [#############       ]  1.33x Q  ( 6.7% pool @ 10 stacks) — Laetum, Burston, Phenmor
  W = 1.0  [##########          ]  1.00x Q  ( 5.0% pool @ 10 stacks) — Lanka, Rubico, Nataruk, Akarius
```

| 原生 `W` | 人形净系数 `2÷(1+W)` | 10 层等价池占比 | 武器类别规律与代表武器 |
| :---: | :---: | :---: | --- |
| **`0.0`** | **`2.00 × Q`** | **10.00%** | **全部近战**（**[战刃 Prime](https://wfsim.app/weapons/Glaive_Prime)**、**[驱魔之刃](https://wfsim.app/weapons/Xoris)**、**[和谐](https://wfsim.app/weapons/Harmony)**、**[憎恨](https://wfsim.app/weapons/Hate)**、**[翁 Prime](https://wfsim.app/weapons/Okina_Prime)**）、多数重枪（**[葛拉特勒](https://wfsim.app/weapons/Grattler)**、**[凯旋将军](https://wfsim.app/weapons/Imperator) 破坏者**、**赤毒·阿扬加**、**[黑鸦 Prime](https://wfsim.app/weapons/Corvas_Prime)**）、无弱点射线与发射器（**[安培克斯](https://wfsim.app/weapons/Amprex)**、**[伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith)**、**[信条·弧电离子枪](https://wfsim.app/weapons/Tenet_Arca_Plasmor)**、**[赤毒·食人女魔](https://wfsim.app/weapons/Kuva_Ogris)**、**[赤毒·征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor)**、**信条·[使节](https://wfsim.app/weapons/Ambassador)**、**[钢刃步枪](https://wfsim.app/weapons/Stahlta)**、**天罚 Prime**、**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**、**[原子矿融炮](https://wfsim.app/weapons/Atomos)**、**[咖玛腕甲枪](https://wfsim.app/weapons/Gammacor)**、**[卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime)**、**[光谱切割器](https://wfsim.app/weapons/Spectra) 破坏者**、**终幕·痘泡**、**[棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum)**） |
| **`0.2`** | **`1.67 × Q`** | **8.33%** | 多数全自动步枪、霰弹、全自动手枪与守护武器（**[托里德](https://wfsim.app/weapons/Torid)**、**[信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion)**、**[幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime)**、**[野猪 Prime](https://wfsim.app/weapons/Boar_Prime)**、**[斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime)**、**[逐枭](https://wfsim.app/weapons/Felarx)**、**[塞多 Prime](https://wfsim.app/weapons/Cedo_Prime)**、**[赤毒·鳄神](https://wfsim.app/weapons/Kuva_Sobek)**、**[赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma)**、**[赤毒·沙皇](https://wfsim.app/weapons/Kuva_Zarr)**、**[赤毒·邪眼](https://wfsim.app/weapons/Kuva_Chakkhurr)**、**[布莱顿 Prime](https://wfsim.app/weapons/Braton_Prime)**、**[螺钉步枪 Prime](https://wfsim.app/weapons/Boltor_Prime)**、**[月神 Prime](https://wfsim.app/weapons/Soma_Prime)**、**[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)**、**[视使之触](https://wfsim.app/weapons/Ocucor)**、**[盗贼](https://wfsim.app/weapons/Furis)**、**[毒囊双枪](https://wfsim.app/weapons/Dual_Toxocyst)**、**[墓指](https://wfsim.app/weapons/tombfinger_primary) Prime**、**[冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime)**、**[赫尔斯壮](https://wfsim.app/weapons/Helstrum)**） |
| **`0.4`** | **`1.43 × Q`** | **7.14%** | **仅 6 把经典狙击枪**：**[守望者](https://wfsim.app/weapons/Vectis) / [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime)**、**[金工火神](https://wfsim.app/weapons/Vulkar) / 亡魂**、**[狙击特昂](https://wfsim.app/weapons/Snipetron) / 破坏者** |
| **`0.5`** | **`1.33 × Q`** | **6.67%** | 半自动/点射步枪、精准手枪、飞刀（**[凤殁](https://wfsim.app/weapons/Phenmor)**、**[伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime)**、**[拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime)**、**[席芭莉丝 Prime](https://wfsim.app/weapons/Sybaris_Prime)**、**[狂鲨 Prime](https://wfsim.app/weapons/Tiberon_Prime)**、**[楞次弓](https://wfsim.app/weapons/Lenz)**、**[铁晶磁轨炮](https://wfsim.app/weapons/Ferrox)**、**[奏凯](https://wfsim.app/weapons/Laetum)**、**[雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime)**、**[暗杀者 Prime](https://wfsim.app/weapons/Sicarus_Prime)**、**[丧钟 Prime](https://wfsim.app/weapons/Knell_Prime)**、**[信条·漫射者](https://wfsim.app/weapons/Tenet_Plinx)**、**[终幕·异化者](https://wfsim.app/weapons/Coda_Catabolyst)**、**[阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime)**、**[魔典](https://wfsim.app/weapons/Grimoire)**、**玛瑞锁定**、**[惩戒者](https://wfsim.app/weapons/Mausolon)**、**[合成燃气炮](https://wfsim.app/weapons/Cyngas)**） |
| **`1.0`** | **`1.00 × Q`** | **5.00%** | 传统弓箭、高档狙击/磁轨炮与少数爆炸特例（**[兰卡](https://wfsim.app/weapons/Lanka)**、**[绝路](https://wfsim.app/weapons/Rubico) / [绝路 Prime](https://wfsim.app/weapons/Rubico_Prime)**、**[月面狂风 Prime](https://wfsim.app/weapons/Perigale_Prime)**、**[奥堤克光子枪](https://wfsim.app/weapons/Opticor) 破坏者**、**[太始弓](https://wfsim.app/weapons/Nataruk)**、**[恐惧](https://wfsim.app/weapons/Dread)**、**[帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime)**、**[西诺斯 Prime](https://wfsim.app/weapons/Cernos_Prime)**、**[大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime)**、**赤风**、**[米特尔](https://wfsim.app/weapons/Miter)**、**[迅发电浆炮 Prime](https://wfsim.app/weapons/Acceltra_Prime)**、**[阿利乌双枪 Prime](https://wfsim.app/weapons/Akarius_Prime)**） |

**目标弱点系数 `(V, A)`**：
* **常规人形**（堕落重型机枪手、堕落船员、凶魂百夫长、遗骸）：`V = 1.0, A = 2.0` → `W = 0.0` 与 `W = 1.0` 拉开完整 `2×` 差距。
* **爆破型吞噬者**：`V = 0.05, A = 2.0` → 全 5 档都在 `2.00 × Q` 的 5% 以内。
* **科腐巴鲍与追随者**：跳过弱点归一化 → 所有武器统一按 **`1.00 × Q`** 结算。

### 磁力破防电与爆头电击池的双向联动

因为第二段强挂电击以**身体落点**汇入合并池：
1. 破防瞬间会把原本头部锚定的电击池暂时拉回 `L = 1.0`（旧爆头种子完好无损）。
2. 破防后只要**补 1 枪普通爆头电击**，整池瞬间切回 `L = 1 + 爆头伤%`——**把巨额护盾/超宏换算出的破防电大种子一并乘上爆头伤加成**。

> [!BUILD]
> 想靠磁力破防电秒杀钢铁之路卓越者：优先用 **`W = 0.0` 或 `W = 0.2`** 的武器完成破防，并给击破武器堆 **`+异常伤害`（`S²`）**与 **`+电击%`**（不要指望 `+磁力%`），带死首时破防后补一枪爆头电即可拉满整池倍率。

---

## 五、完整手算例

#### 逐步演算：奏凯（W=0.5）击破 50 级钢铁之路卓越者超宏（从裸卡到 S² + 歧视 + 破防后爆头拉池）

**目标**：50 级钢铁之路堕落重型机枪手卓越者（已剥甲，最大超宏 **`103,623`**，`V=1, A=2`），10 层磁力。
**击破武器**：**[奏凯](https://wfsim.app/weapons/Laetum)**（`W = 0.5`，`+80%` 爆头伤，`+200%` 磁力）。

1. **基础源值**：`Q = 103,623 × 0.5% × 10 =` **`5,181.15`**
2. **弱点归一化**：`5,181.15 ÷ (1 + 0.5 × 1.0) =` **`3,454.1`**
3. **逐层叠加**：
   * **裸卡基准**：第一段 **`6,908`** · 第二段每跳 **`3,454`**（6 跳 `20,724`；`+200%` 磁力与 `+80%` 爆头此处零收益）。
   * **`+165%` 电击**：第一段仍 **`6,908`** · 第二段每跳 `0.5 × 6,908.2 × 2.65 ≈` **`9,153`**。
   * **再加 `+90%` 异常伤害（`S = 1.9`）**：第一段 **`13,126`**（`1× S`）· 第二段每跳 **`33,044`**（相对 `9,153` 放大 `1.9² = 3.61×`）。
   * **再加 `+55%` 歧视（`F = 1.55`）**：第一段 **`20,345`** · 第二段每跳 **`79,387`**（`F²`）。
   * **若目标有 `900` 护甲**（减伤 `51.96%`，乘 `0.4804`）：第一段 **`9,774`** · 第二段每跳 **`38,138`**。
   * **剥甲后补 1 枪爆头电击（`L = 1.8`）**：仅破防种子自身单跳飙升至 **`142,897`**。


#### 同护盾横向对比：全 5 档 W 击破 100 级钢铁之路堕落船员（最大护盾 19,157 · 10 层 · Q = 957.85）

| 击破武器档位 | 归一化 `Q÷(1+W)` | 裸卡第一段 | 裸卡电跳 | `+165% 电 +90% 异常伤` 第一段 | `+165% 电 +90% 异常伤` 电跳（`S²`） | 相对 `W=1.0` |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`W = 0.0`**：**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)** / **[战刃 Prime](https://wfsim.app/weapons/Glaive_Prime)** | **958** | **1,916** | **958** | **3,640** | **9,163** | **2.00×** |
| **`W = 0.2`**：**[托里德](https://wfsim.app/weapons/Torid)** / **[信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron)** | **798** | **1,596** | **798** | **3,033** | **7,636** | **1.67×** |
| **`W = 0.4`**：**[守望者 Prime](https://wfsim.app/weapons/Vectis_Prime)** / **[金工火神](https://wfsim.app/weapons/Vulkar) 亡魂** | **684** | **1,368** | **684** | **2,600** | **6,545** | **1.43×** |
| **`W = 0.5`**：**[奏凯](https://wfsim.app/weapons/Laetum)** / **[伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime)** | **639** | **1,277** | **639** | **2,427** | **6,109** | **1.33×** |
| **`W = 1.0`**：**[兰卡](https://wfsim.app/weapons/Lanka)** / **[绝路 Prime](https://wfsim.app/weapons/Rubico_Prime)** / **[太始弓](https://wfsim.app/weapons/Nataruk)** | **479** | **958** | **479** | **1,820** | **4,582** | **1.00×** |

跨等级与 1 层速查：**[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)**（`W = 0`、10 层）打 80 级护盾 `16,128` 跳 **`806`**，带护盾瓦解 `-18%`（`13,225`）跳 **`661`**，100 级（`19,157`）跳 **`958`**，120 级（`21,948`）跳 **`1,097`**。1 层磁力打 `14,789` 护盾船员时，**[咖玛腕甲枪](https://wfsim.app/weapons/Gammacor)**（`W = 0`）跳 **`74`** 对比 **[兰卡](https://wfsim.app/weapons/Lanka)**（`W = 1.0`）**`37`**（精英船员 `18,486` 为 `92` 对比 `46`）。


#### 不同目标类别对比（常规人形 vs 爆破型吞噬者 vs 科腐巴鲍/追随者 · 10 万池 · 900 护甲）

**统一设定**：`100,000` 护盾/超宏、10 层磁力（`Q = 5,000`）、`+165%` 电击、`+90%` 异常伤（`S = 1.9`）、`+55%` 歧视（`1.55`）、`+80%` 爆头伤（`L = 1.8`）、`900` 护甲（`× 0.4804`）。

| 目标类型 `(V, A)` | 武器 `W` | 归一化 | 第一段（甲后） | 第二段身体跳 | 破防后爆头拉池（`L=1.8`） |
| --- | :---: | :---: | :---: | :---: | :---: |
| **常规人形**（`V=1.0, A=2.0`） | `0.0` | 5,000 | **14,148** | **55,206** | **99,372** |
| 同上 | `0.5` | 3,333 | **9,432** | **36,804** | **66,248** |
| 同上 | `1.0` | 2,500 | **7,074** | **27,603** | **49,686** |
| **爆破型吞噬者**（`V=0.05, A=2.0`） | `0.0` / `0.5` / `1.0` | 5,000 / 4,878 / 4,762 | **14,148** / **13,803** / **13,474** | **55,206** / **53,860** / **52,578** | **99,372** / **96,948** / **94,640** |
| **科腐巴鲍 / 追随者**（`1.0 × Q`） | 任意 `W` | 5,000 *(×1)* | **7,074** | **27,603** | **49,686** |


---

## 六、磁力 / 电击 / 毒气总表速查

| 对比维度 | 磁力（干扰 + 破防电） | 电击（特斯拉电弧） | 毒气（毒气云） |
| --- | --- | --- | --- |
| **构成元素** | 冰冻 + 电击 | 单元素（电击） | 火焰 + 毒素 |
| **首跳与时长** | 破防包瞬间 + `0 s` 强制电击（`6 s`） | **`0 s`**（`0..5 s`，6 跳） | **`0 s`**（`0..5 s`，6 跳） |
| **层数上限** | `10` 层（先进先出） | **无上限** | **`10` 层** |
| **计时模型** | 破防瞬间锁层；强制电入电击池 | 合并跳伤、各层独立过期不刷新 | 合并跳伤、各层独立过期不刷新 |
| **元素卡缩放** | 无视磁力%；**吃击破武器电击%** | **吃** `(1 + 电击%)` | **不吃**（无视火/毒卡） |
| **异常伤害** | 第一段 `1×`，第二段 **`S²` 双吃** | `1×`（`S`） | `1×`（`S`） |
| **原生弱点 `W`** | **反向归一化**：人形 `2÷(1+W)` | 无 | 无 |
| **二次落点 `L`** | 身体入池；由最新电击层锚定 | **有**（最新一层决定整池） | **有**（最新一层决定整池） |
| **范围与死亡** | 继承 3 米电弧；随宿主消失 | 固定 **3 米**；宿主死即停 | **3 米 → 6 米**；**死后留场续跳** |
| **控制 / 辅助** | 对盾/超宏 `+100%–+325%`，禁回盾 | 宿主约 3 秒硬直（**不可刷新**） | 无 |

---

## 七、常见误区与事实对照

> [!MYTH]
> **Myth**: 磁力破防电固定按最大护盾/超宏的每层 3% 算，所有武器伤害都一样。
> **Reality**: 基础系数为 **每层 0.5%**，先除以 `1 + max(W, 0) × V` 再乘 `A`。对常规人形（`2 ÷ (1 + W)`），**`W = 0` 武器（全部近战、[赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor)）正好是 `W = 1.0` 武器（[兰卡](https://wfsim.app/weapons/Lanka)、[绝路 Prime](https://wfsim.app/weapons/Rubico_Prime)）的 2 倍**。

> [!MYTH]
> **Myth**: 装死首赋能或爆头伤害卡会提高 `W`，反而降低磁力破防伤害。
> **Reality**: `W` 是武器原生固定属性，任何 Mod、赋能、进化都不会改变它；相反，破防后补一枪爆头电还能让爆头伤把整池破防电再放大一轮。

> [!MYTH]
> **Myth**: 磁力破防电读取挂磁力那把武器的属性，而且吃 `+磁力%`。
> **Reality**: 两段全部读取**完成击破的那把武器**。第二段强制电击完全无视 `+磁力%`，而是吃击破武器的 **`+电击%`**、异常持续、歧视与异常伤害。

> [!MYTH]
> **Myth**: 磁力破防电只吃一次 `+异常伤害`。
> **Reality**: 第一段破防包吃 1 次 `S`，第二段强制电击继承该源值后再吃 1 次 `S`，最终持续跳伤呈 **`S²` 平方级缩放**（`+90%` 异常伤 = `3.61×`）。

> [!MYTH]
> **Myth**: 电击像火焰一样可以无限刷新持续时间和硬直控制。
> **Reality**: 电击虽合并跳字，但**每层各自 6 秒独立过期**，且约 3 秒硬直在持续期间**无法刷新**。

> [!MYTH]
> **Myth**: 先打头挂电击，后面不小心打中身体不影响前面的爆头电击层。
> **Reality**: 旧爆头种子不会变小，但**最新一层的命中部位会立刻改写整池二次落点 `L` 与爆头击杀归属**（“头→头→身”与“身→头→头”整整相差 `1 + 爆头伤%`）。

## 附录：全站武器原生弱点加成 W 完整索引

### W = 0.0（常规人形净倍率 2.00× · 87 把非近战武器 + 全部 229 把近战）

[Adarza Claws](https://wfsim.app/weapons/Adarza_Claws), [Chesa Claws](https://wfsim.app/weapons/Chesa_Claws), [Crescent Claws](https://wfsim.app/weapons/Crescent_Claws), [Dex 妖精](https://wfsim.app/weapons/Dex_Pixia), [Garuda Prime 之爪](https://wfsim.app/weapons/Garuda_Prime_Talons), [Garuda 之爪](https://wfsim.app/weapons/Garuda_Talons), [Helminth Claws](https://wfsim.app/weapons/Helminth_Claws), [Huras Claws](https://wfsim.app/weapons/Huras_Claws), [Medjay Claws](https://wfsim.app/weapons/Medjay_Claws), [Panzer Claws](https://wfsim.app/weapons/Panzer_Claws), [Pharaoh Claws](https://wfsim.app/weapons/Pharaoh_Claws), [Raksa Claws](https://wfsim.app/weapons/Raksa_Claws), [Sahasa Claws](https://wfsim.app/weapons/Sahasa_Claws), [Sly Claws](https://wfsim.app/weapons/Sly_Claws), [Smeeta Claws](https://wfsim.app/weapons/Smeeta_Claws), [Sunika Claws](https://wfsim.app/weapons/Sunika_Claws), [Valkyr 的利爪](https://wfsim.app/weapons/Valkyr_Talons), [Vasca Claws](https://wfsim.app/weapons/Vasca_Claws), [Venari Claws](https://wfsim.app/weapons/Venari_Claws), [Venari Prime Claws](https://wfsim.app/weapons/Venari_Prime_Claws), [Vizier Claws](https://wfsim.app/weapons/Vizier_Claws), [丽兹](https://wfsim.app/weapons/Lizzie), [仙女](https://wfsim.app/weapons/Diwata), [伊格尼斯](https://wfsim.app/weapons/Ignis), [伊格尼斯·亡魂](https://wfsim.app/weapons/Ignis_Wraith), [保障·潘塔](https://wfsim.app/weapons/Secura_Penta), [信条·典客](https://wfsim.app/weapons/Tenet_Envoy), [信条·弧电离子枪](https://wfsim.app/weapons/Tenet_Arca_Plasmor), [光谱切割器](https://wfsim.app/weapons/Spectra), [光谱切割器·破坏者](https://wfsim.app/weapons/Spectra_Vandal), [净化者 1](https://wfsim.app/weapons/Purgator_1), [分离](https://wfsim.app/weapons/Deconstructor), [分离 Prime](https://wfsim.app/weapons/Deconstructor_Prime), [努寇微波枪](https://wfsim.app/weapons/Nukor), [卡帕压力枪](https://wfsim.app/weapons/Kompressa), [卡帕压力枪 Prime](https://wfsim.app/weapons/Kompressa_Prime), [原子矿融炮](https://wfsim.app/weapons/Atomos), [史特克](https://wfsim.app/weapons/Stug), [咖玛腕甲枪](https://wfsim.app/weapons/Gammacor), [土石坍方](https://wfsim.app/weapons/Landslide_Fists), [圣洁·雷爆信镖](https://wfsim.app/weapons/Sancti_Castanas), [圣英](https://wfsim.app/weapons/Afentis), [圣英 Prime](https://wfsim.app/weapons/Afentis_Prime), [夜枭](https://wfsim.app/weapons/Noctua), [嫣红·潘塔](https://wfsim.app/weapons/Carmine_Penta), [安培克斯](https://wfsim.app/weapons/Amprex), [安柏勒斯](https://wfsim.app/weapons/Embolist), [安格斯壮](https://wfsim.app/weapons/Angstrum), [定海神针](https://wfsim.app/weapons/Iron_Staff), [幽影之爪](https://wfsim.app/weapons/Shadow_Claws), [弧电离子枪](https://wfsim.app/weapons/Arca_Plasmor), [影分身](https://wfsim.app/weapons/Shadow_Clones), [征服榴炮](https://wfsim.app/weapons/Tonkor), [显赫刀剑](https://wfsim.app/weapons/Exalted_Blade), [晶能放射器](https://wfsim.app/weapons/Exergis), [月神狩弓](https://wfsim.app/weapons/Artemis_Bow), [杀星](https://wfsim.app/weapons/Kulstar), [枢议·咖玛腕甲枪](https://wfsim.app/weapons/Synoid_Gammacor), [枢议·重力奇点拟成枪](https://wfsim.app/weapons/Synoid_Simulor), [棱晶·安格斯壮](https://wfsim.app/weapons/Prisma_Angstrum), [歌颂](https://wfsim.app/weapons/Cantare), [沙漠之风](https://wfsim.app/weapons/Desert_Wind), [潘塔](https://wfsim.app/weapons/Penta), [燃焰标枪](https://wfsim.app/weapons/Javlok), [琉璃碎击](https://wfsim.app/weapons/Shattered_Lash), [监察者双枪](https://wfsim.app/weapons/Regulators), [破核](https://wfsim.app/weapons/Corecracker), [祸根](https://wfsim.app/weapons/Scourge), [祸根 Prime](https://wfsim.app/weapons/Scourge_Prime), [终幕·脓痘](https://wfsim.app/weapons/Coda_Pox), [脓痘](https://wfsim.app/weapons/Pox), [荣耀](https://wfsim.app/weapons/Glory), [赤毒·努寇微波枪](https://wfsim.app/weapons/Kuva_Nukor), [赤毒·征服榴炮](https://wfsim.app/weapons/Kuva_Tonkor), [赤毒·预言者](https://wfsim.app/weapons/Kuva_Seer), [赤毒·食人女魔](https://wfsim.app/weapons/Kuva_Ogris), [重力奇点拟成枪](https://wfsim.app/weapons/Simulor), [野火充能](https://wfsim.app/weapons/Balefire_Charger), [钢刃步枪](https://wfsim.app/weapons/Stahlta), [镰刃刺](https://wfsim.app/weapons/Scyotid), [长鞭利爪](https://wfsim.app/weapons/Whipclaw), [雷爆信镖](https://wfsim.app/weapons/Castanas), [静电能量导引枪](https://wfsim.app/weapons/Staticor), [预言者](https://wfsim.app/weapons/Seer), [食人女魔](https://wfsim.app/weapons/Ogris), [骇敌榴弹](https://wfsim.app/weapons/Aegrit), [鹰爪](https://wfsim.app/weapons/Talons)

### W = 0.2（常规人形净倍率 1.67× · 214 把非近战武器）

[AX-52](https://wfsim.app/weapons/AX-52), [Dex 盗贼双枪](https://wfsim.app/weapons/Dex_Furis), [MK1-布莱顿](https://wfsim.app/weapons/MK1-Braton), [MK1-斯特朗](https://wfsim.app/weapons/MK1-Strun), [MK1-盗贼](https://wfsim.app/weapons/MK1-Furis), [万噩](https://wfsim.app/weapons/Vondar), [什长双枪](https://wfsim.app/weapons/Dual_Decurion), [侦察者](https://wfsim.app/weapons/Reconifex), [保障·锡斯特双枪](https://wfsim.app/weapons/Secura_Dual_Cestra), [信条·冷冻光束步枪](https://wfsim.app/weapons/Tenet_Glaxion), [信条·循环离子枪](https://wfsim.app/weapons/Tenet_Cycron), [信条·德特昂](https://wfsim.app/weapons/Tenet_Detron), [信条·斯派克斯](https://wfsim.app/weapons/Tenet_Spirex), [信条·特拉](https://wfsim.app/weapons/Tenet_Tetra), [信条·纵横双枪](https://wfsim.app/weapons/Tenet_Diplos), [信条·通量步枪](https://wfsim.app/weapons/Tenet_Flux_Rifle), [信条·量子切割器](https://wfsim.app/weapons/Tenet_Quanta), [冰凇](https://wfsim.app/weapons/Verglas), [冰凇 Prime](https://wfsim.app/weapons/Verglas_Prime), [冷冻光束步枪](https://wfsim.app/weapons/Glaxion), [冷冻光束步枪·破坏者](https://wfsim.app/weapons/Glaxion_Vandal), [凯旋将军](https://wfsim.app/weapons/Imperator), [凯旋将军·破坏者](https://wfsim.app/weapons/Imperator_Vandal), [制胜者](https://wfsim.app/weapons/vinquibus), [勇气·海克](https://wfsim.app/weapons/Vaykor_Hek), [卡拉克](https://wfsim.app/weapons/Karak), [卡拉克·亡魂](https://wfsim.app/weapons/Karak_Wraith), [双子寇恩霰机枪](https://wfsim.app/weapons/Twin_Kohmak), [双子小精灵](https://wfsim.app/weapons/Twin_Gremlins), [双子罗格](https://wfsim.app/weapons/Twin_Rogga), [双子葛拉卡达](https://wfsim.app/weapons/Twin_Grakatas), [双子蝰蛇](https://wfsim.app/weapons/Twin_Vipers), [双子蝰蛇·亡魂](https://wfsim.app/weapons/Twin_Vipers_Wraith), [双簧管](https://wfsim.app/weapons/Tenora), [双簧管 Prime](https://wfsim.app/weapons/Tenora_Prime), [史度巴](https://wfsim.app/weapons/Stubba), [史提托双枪](https://wfsim.app/weapons/Akstiletto), [史提托双枪 Prime](https://wfsim.app/weapons/Akstiletto_Prime), [哈帕克](https://wfsim.app/weapons/Harpak), [噬菌者](https://wfsim.app/weapons/Phage), [噬蛇弩](https://wfsim.app/weapons/Nagantaka), [噬蛇弩 Prime](https://wfsim.app/weapons/Nagantaka_Prime), [圣洁·猛虎](https://wfsim.app/weapons/Sancti_Tigris), [塞多](https://wfsim.app/weapons/Cedo), [塞多 Prime](https://wfsim.app/weapons/Cedo_Prime), [多连穿甲枪](https://wfsim.app/weapons/Multron), [夜语者 77](https://wfsim.app/weapons/Vesper_77), [天穹之顶](https://wfsim.app/weapons/Zenith), [夸兹](https://wfsim.app/weapons/Quatz), [夸塔克](https://wfsim.app/weapons/Quartakk), [孢丝感染枪](https://wfsim.app/weapons/Sporothrix), [寇恩热能枪](https://wfsim.app/weapons/Kohm), [寇恩霰机枪](https://wfsim.app/weapons/Kohmak), [导热聚焦枪](https://wfsim.app/weapons/Convectrix), [巨浪](https://wfsim.app/weapons/Fluctus), [巴什穆](https://wfsim.app/weapons/Basmu), [巴兹火枪](https://wfsim.app/weapons/Buzlok), [布拉克](https://wfsim.app/weapons/Brakk), [布莱顿](https://wfsim.app/weapons/Braton), [布莱顿 Prime](https://wfsim.app/weapons/Braton_Prime), [布莱顿·破坏者](https://wfsim.app/weapons/Braton_Vandal), [幻离子](https://wfsim.app/weapons/Phantasma), [幻离子 Prime](https://wfsim.app/weapons/Phantasma_Prime), [异融量子枪](https://wfsim.app/weapons/Mutalist_Quanta), [循环离子枪](https://wfsim.app/weapons/Cycron), [德拉](https://wfsim.app/weapons/Dera), [德拉·破坏者](https://wfsim.app/weapons/Dera_Vandal), [德特昂](https://wfsim.app/weapons/Detron), [急冻喷枪](https://wfsim.app/weapons/Cryotra), [悦音 Prime](https://wfsim.app/weapons/Euphona_Prime), [托里德](https://wfsim.app/weapons/Torid), [扫除者](https://wfsim.app/weapons/Sweeper), [扫除者 Prime](https://wfsim.app/weapons/Sweeper_Prime), [斯特拉迪瓦](https://wfsim.app/weapons/Stradavar), [斯特拉迪瓦 Prime](https://wfsim.app/weapons/Stradavar_Prime), [斯特朗](https://wfsim.app/weapons/Strun), [斯特朗 Prime](https://wfsim.app/weapons/Strun_Prime), [斯特朗·亡魂](https://wfsim.app/weapons/Strun_Wraith), [方位角](https://wfsim.app/weapons/Azima), [晴日伞](https://wfsim.app/weapons/Higasa), [月神](https://wfsim.app/weapons/Soma), [月神 Prime](https://wfsim.app/weapons/Soma_Prime), [杀格 Prime](https://wfsim.app/weapons/Sagek_Prime), [极速电磁步枪](https://wfsim.app/weapons/Velocitus), [棱晶 激光点发](https://wfsim.app/weapons/Prisma_Burst_Laser), [棱晶·什长双枪](https://wfsim.app/weapons/Prisma_Dual_Decurions), [棱晶·双子小精灵](https://wfsim.app/weapons/Prisma_Twin_Gremlins), [棱晶·特拉](https://wfsim.app/weapons/Prisma_Tetra), [棱晶·葛拉卡达](https://wfsim.app/weapons/Prisma_Grakata), [棱晶·蛇发女妖](https://wfsim.app/weapons/Prisma_Gorgon), [横痃重炮](https://wfsim.app/weapons/Bubonico), [武使之力](https://wfsim.app/weapons/Battacor), [死亡机枪](https://wfsim.app/weapons/Deth_Machine_Rifle), [死亡机枪 Prime](https://wfsim.app/weapons/Deth_Machine_Rifle_Prime), [毒刺](https://wfsim.app/weapons/Stinger), [毒囊双枪](https://wfsim.app/weapons/Dual_Toxocyst), [氩格纳克](https://wfsim.app/weapons/Argonak), [氰毒](https://wfsim.app/weapons/Cyanex), [沙皇](https://wfsim.app/weapons/Zarr), [泰瑟步枪](https://wfsim.app/weapons/Tazicor), [海克](https://wfsim.app/weapons/Hek), [激光步枪](https://wfsim.app/weapons/Laser_Rifle), [激光步枪 Prime](https://wfsim.app/weapons/Prime_Laser_Rifle), [激光点发](https://wfsim.app/weapons/Burst_Laser), [激光点发 Prime](https://wfsim.app/weapons/Burst_Laser_Prime), [灭杀者](https://wfsim.app/weapons/Trumna), [灭杀者 Prime](https://wfsim.app/weapons/Trumna_Prime), [特拉](https://wfsim.app/weapons/Tetra), [猎豹](https://wfsim.app/weapons/Panthera), [猎豹 Prime](https://wfsim.app/weapons/Panthera_Prime), [猛毒](https://wfsim.app/weapons/Komorex), [猛虎](https://wfsim.app/weapons/Tigris), [猛虎 Prime](https://wfsim.app/weapons/Tigris_Prime), [瓦德雅 Prime](https://wfsim.app/weapons/Vadarya_Prime), [电幻步枪](https://wfsim.app/weapons/Alternox), [电幻步枪 Prime](https://wfsim.app/weapons/Alternox_Prime), [盗贼](https://wfsim.app/weapons/Furis), [盗贼双枪](https://wfsim.app/weapons/Afuris), [盗贼双枪 Prime](https://wfsim.app/weapons/Afuris_Prime), [碎裂者](https://wfsim.app/weapons/Astilla), [碎裂者 Prime](https://wfsim.app/weapons/Astilla_Prime), [科林斯](https://wfsim.app/weapons/Corinth), [科林斯 Prime](https://wfsim.app/weapons/Corinth_Prime), [突触生化枪](https://wfsim.app/weapons/Synapse), [终幕·低音爆囊](https://wfsim.app/weapons/Coda_Bassocyst), [终幕·孢丝感染枪](https://wfsim.app/weapons/Coda_Sporothrix), [终幕·孢蚀双枪](https://wfsim.app/weapons/Dual_Coda_Torxica), [终幕·横痃重炮](https://wfsim.app/weapons/Coda_Bubonico), [终幕·突触生化枪](https://wfsim.app/weapons/Coda_Synapse), [终幕·血肢](https://wfsim.app/weapons/Coda_Hema), [终极·螺钉步枪](https://wfsim.app/weapons/Telos_Boltor), [绘墨](https://wfsim.app/weapons/Enkaus), [置灵者](https://wfsim.app/weapons/Morgha), [翠雀](https://wfsim.app/weapons/Larkspur), [翠雀 Prime](https://wfsim.app/weapons/Larkspur_Prime), [舍杜](https://wfsim.app/weapons/Shedu), [艾弗旺-5 木星](https://wfsim.app/weapons/EFV-5_Jupiter), [苍鹰](https://wfsim.app/weapons/Baza), [苍鹰 Prime](https://wfsim.app/weapons/Baza_Prime), [苏普拉](https://wfsim.app/weapons/Supra), [苏普拉·破坏者](https://wfsim.app/weapons/Supra_Vandal), [苦痛·德特昂](https://wfsim.app/weapons/Mara_Detron), [荒谬双枪](https://wfsim.app/weapons/Akzani), [菲德菈](https://wfsim.app/weapons/Phaedra), [葛拉卡达](https://wfsim.app/weapons/Grakata), [葛拉特勒](https://wfsim.app/weapons/Grattler), [葬铭](https://wfsim.app/weapons/Epitaph), [葬铭 Prime](https://wfsim.app/weapons/Epitaph_Prime), [蕈菇](https://wfsim.app/weapons/Arbucep), [蛇发女妖](https://wfsim.app/weapons/Gorgon), [蛇发女妖·亡魂](https://wfsim.app/weapons/Gorgon_Wraith), [蝰蛇](https://wfsim.app/weapons/Viper), [蝰蛇·亡魂](https://wfsim.app/weapons/Viper_Wraith), [螺钉步枪](https://wfsim.app/weapons/Boltor), [螺钉步枪 Prime](https://wfsim.app/weapons/Boltor_Prime), [血肢](https://wfsim.app/weapons/Hema), [视使之触](https://wfsim.app/weapons/Ocucor), [觉醒双枪](https://wfsim.app/weapons/Akjagara), [觉醒双枪 Prime](https://wfsim.app/weapons/Akjagara_Prime), [诸葛连弩](https://wfsim.app/weapons/Zhuge), [诸葛连弩 Prime](https://wfsim.app/weapons/Zhuge_Prime), [豪猪](https://wfsim.app/weapons/Hystrix), [豪猪 Prime](https://wfsim.app/weapons/Hystrix_Prime), [赤毒·卡拉克](https://wfsim.app/weapons/Kuva_Karak), [赤毒·双子史度巴](https://wfsim.app/weapons/Kuva_Twin_Stubbas), [赤毒·夸塔克](https://wfsim.app/weapons/Kuva_Quartakk), [赤毒·寇恩热能枪](https://wfsim.app/weapons/Kuva_Kohm), [赤毒·布拉克](https://wfsim.app/weapons/Kuva_Brakk), [赤毒·布拉玛](https://wfsim.app/weapons/Kuva_Bramma), [赤毒·怒雷](https://wfsim.app/weapons/Kuva_Ayanga), [赤毒·沙皇](https://wfsim.app/weapons/Kuva_Zarr), [赤毒·海克](https://wfsim.app/weapons/Kuva_Hek), [赤毒·葛拉特勒](https://wfsim.app/weapons/Kuva_Grattler), [赤毒·邪眼](https://wfsim.app/weapons/Kuva_Chakkhurr), [赤毒·雌鹿](https://wfsim.app/weapons/Kuva_Hind), [赤毒·鳄神](https://wfsim.app/weapons/Kuva_Sobek), [赤毒·龙骑兵](https://wfsim.app/weapons/Kuva_Drakgoon), [赫尔斯壮](https://wfsim.app/weapons/Helstrum), [超音波冲击枪](https://wfsim.app/weapons/Sonicor), [轻灵月神双枪](https://wfsim.app/weapons/Aksomati), [轻灵月神双枪 Prime](https://wfsim.app/weapons/Aksomati_Prime), [辐光弩炮](https://wfsim.app/weapons/Mandonel), [送葬者](https://wfsim.app/weapons/Cortege), [逐枭](https://wfsim.app/weapons/Felarx), [逐电](https://wfsim.app/weapons/Velox), [逐电 Prime](https://wfsim.app/weapons/Velox_Prime), [通量步枪](https://wfsim.app/weapons/Flux_Rifle), [邪莫斯](https://wfsim.app/weapons/Zymos), [野猪](https://wfsim.app/weapons/Boar), [野猪 Prime](https://wfsim.app/weapons/Boar_Prime), [野马](https://wfsim.app/weapons/Bronco), [野马 Prime](https://wfsim.app/weapons/Bronco_Prime), [野马双枪](https://wfsim.app/weapons/Akbronco), [野马双枪 Prime](https://wfsim.app/weapons/Akbronco_Prime), [量子切割器](https://wfsim.app/weapons/Quanta), [量子切割器·破坏者](https://wfsim.app/weapons/Quanta_Vandal), [金工火枪](https://wfsim.app/weapons/Vulklok), [锐铁](https://wfsim.app/weapons/Rauta), [锐铁 Prime](https://wfsim.app/weapons/Rauta_Prime), [锡斯特](https://wfsim.app/weapons/Cestra), [锡斯特双枪](https://wfsim.app/weapons/Dual_Cestra), [阿塔克斯](https://wfsim.app/weapons/Artax), [附肢寄生者](https://wfsim.app/weapons/Paracyst), [雌鹿](https://wfsim.app/weapons/Hind), [雷霆](https://wfsim.app/weapons/Fulmin), [雷霆 Prime](https://wfsim.app/weapons/Fulmin_Prime), [风鸣](https://wfsim.app/weapons/Aeolak), [食人鱼](https://wfsim.app/weapons/Pyrana), [食人鱼 Prime](https://wfsim.app/weapons/Pyrana_Prime), [骨葬 Prime](https://wfsim.app/weapons/Gotva_Prime), [鳄神](https://wfsim.app/weapons/Sobek), [黑鸦](https://wfsim.app/weapons/Corvas), [黑鸦 Prime](https://wfsim.app/weapons/Corvas_Prime), [龙骑兵](https://wfsim.app/weapons/Drakgoon)

### W = 0.4（常规人形净倍率 1.43× · 6 把非近战武器）

[守望者](https://wfsim.app/weapons/Vectis), [守望者 Prime](https://wfsim.app/weapons/Vectis_Prime), [狙击特昂](https://wfsim.app/weapons/Snipetron), [狙击特昂·破坏者](https://wfsim.app/weapons/Snipetron_Vandal), [金工火神](https://wfsim.app/weapons/Vulkar), [金工火神·亡魂](https://wfsim.app/weapons/Vulkar_Wraith)

### W = 0.5（常规人形净倍率 1.33× · 89 把非近战武器）

[Dex 席芭莉丝](https://wfsim.app/weapons/Dex_Sybaris), [MK1-苦无](https://wfsim.app/weapons/MK1-Kunai), [丧钟](https://wfsim.app/weapons/Knell), [丧钟 Prime](https://wfsim.app/weapons/Knell_Prime), [伯斯顿](https://wfsim.app/weapons/Burston), [伯斯顿 Prime](https://wfsim.app/weapons/Burston_Prime), [使节](https://wfsim.app/weapons/Ambassador), [信条·漫射者](https://wfsim.app/weapons/Tenet_Plinx), [信条·铁晶磁轨炮](https://wfsim.app/weapons/Tenet_Ferrox), [凤殁](https://wfsim.app/weapons/Phenmor), [勇气·玛瑞火枪](https://wfsim.app/weapons/Vaykor_Marelok), [北海巨妖](https://wfsim.app/weapons/Kraken), [压制者](https://wfsim.app/weapons/Quellor), [合成燃气炮](https://wfsim.app/weapons/Cyngas), [哈尔武](https://wfsim.app/weapons/Haalvu), [啐沫者](https://wfsim.app/weapons/Tysis), [奏凯](https://wfsim.app/weapons/Laetum), [寒怨刺](https://wfsim.app/weapons/Aksondol), [布里斯提卡](https://wfsim.app/weapons/Ballistica), [布里斯提卡 Prime](https://wfsim.app/weapons/Ballistica_Prime), [席尔火枪](https://wfsim.app/weapons/Zylok), [席尔火枪 Prime](https://wfsim.app/weapons/Zylok_Prime), [席芭莉丝](https://wfsim.app/weapons/Sybaris), [席芭莉丝 Prime](https://wfsim.app/weapons/Sybaris_Prime), [异化者](https://wfsim.app/weapons/Catabolyst), [弧电探知者](https://wfsim.app/weapons/Arca_Scisco), [惩戒者](https://wfsim.app/weapons/Mausolon), [手鼓](https://wfsim.app/weapons/Pandero), [手鼓 Prime](https://wfsim.app/weapons/Pandero_Prime), [拉托](https://wfsim.app/weapons/Lato), [拉托 Prime](https://wfsim.app/weapons/Lato_Prime), [拉托·破坏者](https://wfsim.app/weapons/Lato_Vandal), [拉托双枪](https://wfsim.app/weapons/Aklato), [拉特昂](https://wfsim.app/weapons/Latron), [拉特昂 Prime](https://wfsim.app/weapons/Latron_Prime), [拉特昂·亡魂](https://wfsim.app/weapons/Latron_Wraith), [旋刃飞刀](https://wfsim.app/weapons/Spira), [旋刃飞刀 Prime](https://wfsim.app/weapons/Spira_Prime), [暗杀者](https://wfsim.app/weapons/Sicarus), [暗杀者 Prime](https://wfsim.app/weapons/Sicarus_Prime), [暴乱-848](https://wfsim.app/weapons/Riot-848), [棘背](https://wfsim.app/weapons/Thornbak), [棱晶·楞次弓](https://wfsim.app/weapons/Prisma_Lenz), [棱晶·葛恩火枪](https://wfsim.app/weapons/Prisma_Grinlok), [楞次弓](https://wfsim.app/weapons/Lenz), [毒芽](https://wfsim.app/weapons/Zakti), [毒芽 Prime](https://wfsim.app/weapons/Zakti_Prime), [漫射者](https://wfsim.app/weapons/Plinx), [狂鲨](https://wfsim.app/weapons/Tiberon), [狂鲨 Prime](https://wfsim.app/weapons/Tiberon_Prime), [玛瑞火枪](https://wfsim.app/weapons/Marelok), [瓦斯托](https://wfsim.app/weapons/Vasto), [瓦斯托 Prime](https://wfsim.app/weapons/Vasto_Prime), [瓦斯托双枪](https://wfsim.app/weapons/Akvasto), [瓦斯托双枪 Prime](https://wfsim.app/weapons/Akvasto_Prime), [石晶之花](https://wfsim.app/weapons/Steflos), [石晶之花 Prime](https://wfsim.app/weapons/Steflos_Prime), [终幕·啐沫者](https://wfsim.app/weapons/Coda_Tysis), [终幕·异化者](https://wfsim.app/weapons/Coda_Catabolyst), [终极·螺钉双枪](https://wfsim.app/weapons/Telos_Akbolto), [绝望](https://wfsim.app/weapons/Despair), [绯红·布里斯提卡](https://wfsim.app/weapons/Rakta_Ballistica), [艾弗旺-8 火星](https://wfsim.app/weapons/EFV-8_Mars), [苦无](https://wfsim.app/weapons/Kunai), [草原猎手](https://wfsim.app/weapons/Veldt), [葛恩火枪](https://wfsim.app/weapons/Grinlok), [螺钉双枪](https://wfsim.app/weapons/Akbolto), [螺钉双枪 Prime](https://wfsim.app/weapons/Akbolto_Prime), [螺钉手枪](https://wfsim.app/weapons/Bolto), [赘骨](https://wfsim.app/weapons/Onos), [赤毒·北海巨妖](https://wfsim.app/weapons/Kuva_Kraken), [追击者](https://wfsim.app/weapons/Sepulcrum), [铁晶磁轨炮](https://wfsim.app/weapons/Ferrox), [阿克里德](https://wfsim.app/weapons/Acrid), [阿提卡](https://wfsim.app/weapons/Attica), [阿索代](https://wfsim.app/weapons/Athodai), [阿索代 Prime](https://wfsim.app/weapons/Athodai_Prime), [雷克斯](https://wfsim.app/weapons/Lex), [雷克斯 Prime](https://wfsim.app/weapons/Lex_Prime), [雷克斯双枪](https://wfsim.app/weapons/Aklex), [雷克斯双枪 Prime](https://wfsim.app/weapons/Aklex_Prime), [飞扬](https://wfsim.app/weapons/Hikou), [飞扬 Prime](https://wfsim.app/weapons/Hikou_Prime), [魔典](https://wfsim.app/weapons/Grimoire), [麦格努斯](https://wfsim.app/weapons/Magnus), [麦格努斯 Prime](https://wfsim.app/weapons/Magnus_Prime), [麦格努斯双枪](https://wfsim.app/weapons/Akmagnus), [麦格努斯双枪 Prime](https://wfsim.app/weapons/Akmagnus_Prime), [齐射玻刃](https://wfsim.app/weapons/Fusilai)

### W = 1.0（常规人形净倍率 1.00× · 27 把非近战武器）

[MK1-帕里斯](https://wfsim.app/weapons/MK1-Paris), [兰卡](https://wfsim.app/weapons/Lanka), [刺吸西诺斯](https://wfsim.app/weapons/Proboscis_Cernos), [大久和弓](https://wfsim.app/weapons/Daikyu), [大久和弓 Prime](https://wfsim.app/weapons/Daikyu_Prime), [奥堤克光子枪](https://wfsim.app/weapons/Opticor), [奥堤克光子枪·破坏者](https://wfsim.app/weapons/Opticor_Vandal), [帕里斯](https://wfsim.app/weapons/Paris), [帕里斯 Prime](https://wfsim.app/weapons/Paris_Prime), [异融西诺斯](https://wfsim.app/weapons/Mutalist_Cernos), [恐惧](https://wfsim.app/weapons/Dread), [晚祷](https://wfsim.app/weapons/Evensong), [月面狂风](https://wfsim.app/weapons/Perigale), [月面狂风 Prime](https://wfsim.app/weapons/Perigale_Prime), [米特尔](https://wfsim.app/weapons/Miter), [绝路](https://wfsim.app/weapons/Rubico), [绝路 Prime](https://wfsim.app/weapons/Rubico_Prime), [绯红·西诺斯](https://wfsim.app/weapons/Rakta_Cernos), [西诺斯](https://wfsim.app/weapons/Cernos), [西诺斯 Prime](https://wfsim.app/weapons/Cernos_Prime), [迅发电浆炮](https://wfsim.app/weapons/Acceltra), [迅发电浆炮 Prime](https://wfsim.app/weapons/Acceltra_Prime), [遂心](https://wfsim.app/weapons/Cinta), [金工火舌](https://wfsim.app/weapons/Vulcax), [阿利乌双枪](https://wfsim.app/weapons/Akarius), [阿利乌双枪 Prime](https://wfsim.app/weapons/Akarius_Prime), [霜冥差](https://wfsim.app/weapons/Nunchasa)

### W = 1.5（常规人形净倍率 0.80× · 1 把非近战武器）

[肃清者](https://wfsim.app/weapons/Neutralizer)

